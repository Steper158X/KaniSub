//! Reads a whole sound for its waveform, on threads of its own: the part that
//! is showing first, then the rest.

use std::ops::Range;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, RwLock, RwLockReadGuard};

use kanisub_core::peaks::{self, BASE, Peak, Peaks};

use crate::cache::Cache;
use crate::{Error, Reader, Sound};

/// Seconds of sound that are read as one part.
const PART: i64 = 10;
/// Parts from the one that is showing that go before all others.
const NEAR: usize = 3;

#[derive(Clone, Copy, PartialEq)]
enum State {
    Missing,
    /// Being read.
    Taken,
    /// There, but its place may still be off by a fraction of a millisecond.
    Rough,
    Done,
}

struct Shared {
    sound: Arc<Sound>,
    peaks: RwLock<Peaks>,
    parts: Mutex<Vec<State>>,
    /// Samples in a part: whole stretches of the finest peaks.
    size: i64,
    /// Sample that is showing.
    focus: AtomicI64,
    stop: AtomicBool,
    /// Grows whenever there is more to draw.
    revision: AtomicU32,
    /// Hundredths of the sound that are there.
    percent: AtomicU32,
    whole: AtomicBool,
    cache: Option<Cache>,
}

/// The waveform of a sound, more of it from moment to moment. Reading stops
/// when this is dropped.
pub struct Wave(Arc<Shared>);

fn lock<T>(what: &Mutex<T>) -> MutexGuard<'_, T> {
    what.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The average of the channels, as Aegisub draws and plays them.
pub(crate) fn mono(samples: &[f32], channels: usize, out: &mut Vec<i16>) {
    out.clear();
    let scale = 32_768.0 / channels as f32;
    // Whole numbers for one and two, so that lossless stays lossless.
    match channels {
        1 => out.extend(samples.iter().map(|s| (s * scale) as i16)),
        2 => out.extend(samples.as_chunks().0.iter().map(|[l, r]| ((l + r) * scale) as i16)),
        _ => out.extend(samples.chunks_exact(channels).map(|s| (s.iter().sum::<f32>() * scale) as i16)),
    }
}

impl Wave {
    /// Starts reading. What an earlier run kept in `cache` is there at once.
    pub fn start(sound: Arc<Sound>, cache: Option<Cache>) -> Self {
        let size = i64::from(sound.rate()) * PART / BASE as i64 * BASE as i64;
        let kept = cache.as_ref().and_then(|cache| cache.load(&sound));
        let is_kept = kept.is_some();
        let peaks = kept.unwrap_or_else(|| Peaks::silent(sound.length().max(0) as usize));
        let parts = (sound.length().max(1) as u64).div_ceil(size as u64) as usize;
        let shared = Arc::new(Shared {
            sound,
            peaks: RwLock::new(peaks),
            parts: Mutex::new(vec![if is_kept { State::Done } else { State::Missing }; parts]),
            size,
            focus: AtomicI64::new(0),
            stop: AtomicBool::new(false),
            revision: AtomicU32::new(1),
            percent: AtomicU32::new(if is_kept { 100 } else { 0 }),
            whole: AtomicBool::new(is_kept),
            cache,
        });
        if !is_kept {
            #[cfg(not(target_arch = "wasm32"))]
            shared.clone().read_on_threads();
        }
        Wave(shared)
    }

    pub fn sound(&self) -> &Arc<Sound> {
        &self.0.sound
    }

    /// What is there so far. Held only while drawing: reading waits for it.
    pub fn peaks(&self) -> RwLockReadGuard<'_, Peaks> {
        self.0.peaks.read().unwrap_or_else(PoisonError::into_inner)
    }

    /// Another number than before when there is more to draw.
    pub fn revision(&self) -> u32 {
        self.0.revision.load(Ordering::Acquire)
    }

    /// How much is there, of 100.
    pub fn percent(&self) -> u32 {
        self.0.percent.load(Ordering::Relaxed)
    }

    /// Whether all of it is there and in its exact place.
    pub fn whole(&self) -> bool {
        self.0.whole.load(Ordering::Acquire)
    }

    /// Reads on from this sample first.
    pub fn show(&self, sample: i64) {
        self.0.focus.store(sample.max(0), Ordering::Relaxed);
    }

    /// Whether these samples can be drawn.
    pub fn has(&self, samples: Range<i64>) -> bool {
        self.are(samples, &[State::Rough, State::Done])
    }

    /// Whether these samples are as they will stay.
    pub fn settled(&self, samples: Range<i64>) -> bool {
        self.are(samples, &[State::Done])
    }

    fn are(&self, samples: Range<i64>, wanted: &[State]) -> bool {
        let parts = lock(&self.0.parts);
        let first = (samples.start.max(0) / self.0.size) as usize;
        let last = ((samples.end.max(1) - 1) / self.0.size) as usize;
        parts.iter().skip(first).take(last - first + 1).all(|s| wanted.contains(s))
    }
}

impl Drop for Wave {
    fn drop(&mut self) {
        self.0.stop.store(true, Ordering::Relaxed);
    }
}

/// Reads parts one after the other; one for each thread.
struct Hand {
    reader: Reader,
    samples: Vec<f32>,
    mono: Vec<i16>,
}

impl Hand {
    fn new(sound: &Sound) -> Result<Self, Error> {
        Ok(Hand { reader: sound.reader()?, samples: Vec::new(), mono: Vec::new() })
    }

    /// The peaks of `count` samples from `from`, and the end if it was there.
    fn peaks(&mut self, from: i64, count: usize, channels: usize) -> (Vec<Peak>, Option<i64>) {
        self.samples.resize(count * channels, 0.0);
        let end = self.reader.read(from, &mut self.samples);
        mono(&self.samples, channels, &mut self.mono);
        (peaks::of(&self.mono).collect(), end)
    }
}

impl Shared {
    #[cfg(not(target_arch = "wasm32"))]
    fn read_on_threads(self: Arc<Self>) {
        let run = |name: &str, work: fn(&Shared) -> Result<(), Error>| {
            let shared = self.clone();
            let work = move || {
                step_back();
                if let Err(e) = work(&shared) {
                    log::warn!("cannot read {}: {e}", shared.sound.path().display());
                }
            };
            if let Err(e) = std::thread::Builder::new().name(name.into()).spawn(work) {
                log::error!("no thread to read sound: {e}");
            }
        };
        if self.sound.exact() {
            let cores = std::thread::available_parallelism().map_or(2, usize::from);
            for _ in 0..(cores / 2).clamp(1, 8) {
                run("sound", |shared| shared.read_parts(false));
            }
        } else {
            // One goes through all of it, which is what finds the exact
            // places; the other fetches what is showing meanwhile.
            run("sound", Self::read_through);
            run("sound ahead", |shared| shared.read_parts(true));
        }
    }

    fn stopped(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }

    /// The next part to read: near the one that is showing, otherwise the one
    /// after `last`, otherwise any. A `scout` reads only what is near.
    fn take(&self, last: Option<usize>, scout: bool) -> Option<usize> {
        let mut parts = lock(&self.parts);
        let focus = (self.focus.load(Ordering::Relaxed) / self.size) as usize;
        let missing = |i: &usize| parts.get(*i) == Some(&State::Missing);
        let near = (focus..focus + NEAR).chain(focus.checked_sub(1)).find(missing);
        let next = near.or_else(|| {
            let on = last.map(|i| i + 1).filter(missing);
            on.or_else(|| (0..parts.len()).find(missing)).filter(|_| !scout)
        })?;
        parts[next] = State::Taken;
        Some(next)
    }

    /// Puts peaks from sample `from` where they are drawn from.
    fn put(&self, from: i64, peaks: &[Peak]) {
        self.peaks.write().unwrap_or_else(PoisonError::into_inner).fill(from as usize / BASE, peaks);
        self.revision.fetch_add(1, Ordering::Release);
    }

    fn set(&self, part: usize, state: State) {
        let mut parts = lock(&self.parts);
        if let Some(slot) = parts.get_mut(part) {
            *slot = state;
        }
        let there = parts.iter().filter(|s| matches!(s, State::Rough | State::Done)).count();
        self.percent.store((there * 100 / parts.len().max(1)) as u32, Ordering::Relaxed);
    }

    /// Reads parts until there are none left, or for a `scout` until the
    /// other thread is through.
    fn read_parts(&self, scout: bool) -> Result<(), Error> {
        let mut hand = Hand::new(&self.sound)?;
        let channels = self.sound.channels();
        // A second at a time, so that it stops soon and shows soon.
        let step = (self.size / PART).max(BASE as i64) / BASE as i64 * BASE as i64;
        let mut last = None;
        while !self.stopped() && !(scout && self.whole.load(Ordering::Relaxed)) {
            let Some(part) = self.take(last, scout) else {
                if !scout {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(20));
                continue;
            };
            let end = ((part as i64 + 1) * self.size).min(self.sound.length());
            let mut from = part as i64 * self.size;
            while from < end && !self.stopped() {
                let (peaks, _) = hand.peaks(from, step.min(end - from) as usize, channels);
                self.put(from, &peaks);
                from += step;
            }
            if !self.stopped() {
                self.set(part, if scout { State::Rough } else { State::Done });
            }
            last = Some(part);
        }
        let done = lock(&self.parts).iter().all(|s| *s == State::Done);
        if done && !scout {
            self.finish();
        }
        Ok(())
    }

    /// Reads from the first sample to the last.
    fn read_through(&self) -> Result<(), Error> {
        let mut hand = Hand::new(&self.sound)?;
        let channels = self.sound.channels();
        let step = i64::from(self.sound.rate()) / BASE as i64 * BASE as i64;
        let mut from = 0;
        let end = loop {
            if self.stopped() {
                return Ok(());
            }
            let (peaks, end) = hand.peaks(from, step as usize, channels);
            // It can be longer than it claims.
            if from + step > self.peaks.read().unwrap_or_else(PoisonError::into_inner).samples() as i64 {
                let length = end.unwrap_or(from + step * 60);
                self.peaks.write().unwrap_or_else(PoisonError::into_inner).resize(length.max(0) as usize);
                lock(&self.parts).resize((length.max(1) as u64).div_ceil(self.size as u64) as usize, State::Missing);
            }
            self.put(from, &peaks);
            if (from + step) / self.size != from / self.size || end.is_some() {
                self.set((from / self.size) as usize, State::Done);
            }
            from += step;
            if let Some(end) = end {
                break end;
            }
        };
        self.peaks.write().unwrap_or_else(PoisonError::into_inner).resize(end as usize);
        *lock(&self.parts) = vec![State::Done; (end.max(1) as u64).div_ceil(self.size as u64) as usize];
        self.percent.store(100, Ordering::Relaxed);
        self.sound.learn(hand.reader.index(), end);
        self.finish();
        Ok(())
    }

    fn finish(&self) {
        // Several threads can see that nothing is left; one says so.
        if self.whole.swap(true, Ordering::AcqRel) {
            return;
        }
        self.revision.fetch_add(1, Ordering::Release);
        if let Some(cache) = &self.cache {
            let peaks = self.peaks.read().unwrap_or_else(PoisonError::into_inner);
            if let Err(e) = cache.save(&self.sound, &peaks) {
                log::warn!("cannot keep the waveform: {e}");
            }
        }
    }
}

/// Lets everything else go before this thread, typing above all.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn step_back() {
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetCurrentThread() -> *mut std::ffi::c_void;
            fn SetThreadPriority(thread: *mut std::ffi::c_void, priority: i32) -> i32;
        }
        const BELOW_NORMAL: i32 = -1;
        // SAFETY: this thread's own handle, and a value the function knows.
        unsafe { SetThreadPriority(GetCurrentThread(), BELOW_NORMAL) };
    }
}
