//! The threads of an open video.

use std::collections::VecDeque;
use std::path::Path;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use super::convert::{Colours, Turn, convert};
use super::index::{Index, Indexes};
use super::{Error, Info, Shown, Want};
use crate::ffmpeg::{
    self, Ffmpeg,
    pictures::{Pictures, Still, scan},
};

/// How much memory decoded pictures may take, and how many there are at
/// least, for videos whose pictures are huge.
const MEMORY: usize = 128 * 1024 * 1024;
const FEWEST: usize = 6;
const MOST: usize = 64;

/// Whom an open video tells what happens, each from a thread of its own.
pub struct Tellers {
    /// The picture that was asked for, or one on the way there.
    pub picture: Box<dyn FnMut(Shown) + Send>,
    /// More is known about which pictures there are.
    pub index: Box<dyn FnMut(Arc<Index>) + Send>,
}

/// An open video. Closes when dropped.
pub struct Video {
    info: Info,
    shared: Arc<Shared>,
}

struct Shared {
    info: Info,
    state: Mutex<State>,
    changed: Condvar,
}

struct State {
    closed: bool,
    want: Want,
    /// What was wanted before, in ticks.
    before: i64,
    colours: Colours,
    /// By time. A picture and the next belong together if the one is shown
    /// until the other.
    near: VecDeque<Arc<Still>>,
    /// The picture asked for some time ago, for when the one that is wanted
    /// by now is not there yet.
    reached: Option<Arc<Still>>,
    /// No picture could be decoded for this place.
    given_up: Option<i64>,
    index: Arc<Index>,
}

impl State {
    /// The place that is wanted, as far as it is known.
    fn ticks(&self, info: &Info) -> Option<i64> {
        match self.want {
            Want::At(ms) => Some(info.ticks(ms)),
            Want::Number(number) => {
                let times = &self.index.times;
                let last = if self.index.whole { times.last() } else { None };
                times.get(number as usize).or(last).copied()
            }
        }
    }

    fn find(&self, ticks: i64) -> Option<usize> {
        let at = self.near.partition_point(|still| still.time <= ticks).checked_sub(1)?;
        (ticks < self.near[at].until).then_some(at)
    }

    /// How many pictures fit, and how many of them come after the current.
    fn room(&self) -> (usize, usize) {
        let bytes = self.near.front().map_or(1, |still| still.bytes().max(1));
        let all = (MEMORY / bytes).clamp(FEWEST, MOST);
        (all, (all / 3).min(12))
    }

    fn keep(&mut self, still: Arc<Still>, ticks: i64) {
        let at = self.near.partition_point(|other| other.time < still.time);
        match self.near.get_mut(at) {
            Some(same) if same.time == still.time => *same = still,
            _ => self.near.insert(at, still),
        }
        let (all, ahead) = self.room();
        while self.near.len() > all {
            let before = self.near.partition_point(|other| other.time <= ticks);
            if before > all - ahead {
                self.near.pop_front()
            } else {
                self.near.pop_back()
            };
        }
    }

    /// What to decode now, given what the decoder would give next.
    fn job(&self, info: &Info, next: Option<i64>) -> Option<Job> {
        let ticks = self.ticks(info)?;
        if self.given_up == Some(ticks) {
            return None;
        }
        let Some(at) = self.find(ticks) else { return Some(Job::Get(ticks)) };
        let mut end = at;
        while self.near.get(end + 1).is_some_and(|following| following.time == self.near[end].until) {
            end += 1;
        }
        let (until, ahead) = (self.near[end].until, end - at);
        if until == i64::MAX || ahead >= self.room().1 || self.given_up == Some(until) {
            return None;
        }
        if next == Some(until) {
            return Some(Job::Next);
        }
        // Beyond what is kept from before: soon it will be needed.
        (ahead < 4).then_some(Job::Get(until))
    }
}

#[derive(Debug, Clone, Copy)]
enum Job {
    /// The picture that is shown at this time.
    Get(i64),
    /// The one after the last, ahead of time.
    Next,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn change(&self, change: impl FnOnce(&mut State)) {
        change(&mut self.lock());
        self.changed.notify_all();
    }

    /// Waits until `look` finds something to do. None once it is closed.
    fn wait<T>(&self, mut look: impl FnMut(&mut State) -> Option<T>) -> Option<T> {
        let mut state = self.lock();
        loop {
            if state.closed {
                return None;
            }
            if let Some(found) = look(&mut state) {
                return Some(found);
            }
            state = self.changed.wait(state).unwrap_or_else(|e| e.into_inner());
        }
    }
}

impl Video {
    /// Opens a file and decodes its first picture, which takes a while. The
    /// index comes later, unless one was kept from before.
    pub fn open(path: &Path, hardware: bool, kept: Option<Indexes>, tell: Tellers) -> Result<Self, Error> {
        std::fs::File::open(path).map_err(Error::File)?;
        let ffmpeg = ffmpeg::get().map_err(|missing| Error::NeedsFfmpeg(missing.clone()))?;
        let index = kept.as_ref().and_then(|kept| kept.load(path));
        let (pictures, first, info) = Pictures::open(ffmpeg, path, hardware)?;
        // One of another version of the file's reader does not fit.
        let index = index.filter(|index| index.clock == info.clock && index.times[0] == info.first);
        let known = index.is_some();
        let index = Arc::new(index.unwrap_or_else(|| Index::new(info.clock, &[], info.first, false)));
        let shared = Arc::new(Shared {
            info: info.clone(),
            state: Mutex::new(State {
                closed: false,
                want: Want::At(0),
                before: info.first,
                colours: info.colours(),
                near: VecDeque::new(),
                reached: None,
                given_up: None,
                index: index.clone(),
            }),
            changed: Condvar::new(),
        });
        let next = first.until;
        shared.lock().keep(Arc::new(first), info.first);
        let Tellers { picture, index: mut tell_index } = tell;
        let video = Video { info, shared: shared.clone() };
        let of = shared.clone();
        thread("video-decode", move || decode(&of, pictures, next));
        let of = shared.clone();
        thread("video-show", move || show(&of, picture));
        let path = path.to_owned();
        thread("video-index", move || {
            if known {
                return tell_index(index);
            }
            learn(ffmpeg, &path, &shared, kept, tell_index);
        });
        Ok(video)
    }

    pub fn info(&self) -> &Info {
        &self.info
    }

    /// Asks for a picture. It goes to the teller unless another one is asked
    /// for before it is ready.
    pub fn want(&self, want: Want) {
        let info = &self.info;
        self.shared.change(|state| {
            if state.want != want {
                state.before = state.ticks(info).unwrap_or(info.first);
                (state.want, state.given_up) = (want, None);
            }
        });
    }

    /// Shows the video with these colours from now on.
    pub fn set_colours(&self, colours: Colours) {
        self.shared.change(|state| state.colours = colours);
    }

    /// What is known by now about the pictures there are.
    pub fn index(&self) -> Arc<Index> {
        self.shared.lock().index.clone()
    }
}

impl Drop for Video {
    fn drop(&mut self) {
        self.shared.change(|state| {
            state.closed = true;
            state.near.clear();
            state.reached = None;
        });
    }
}

fn thread(name: &str, run: impl FnOnce() + Send + 'static) {
    if let Err(error) = std::thread::Builder::new().name(name.into()).spawn(run) {
        log::error!("{name}: {error}");
    }
}

fn learn(
    ffmpeg: &'static Ffmpeg,
    path: &Path,
    shared: &Shared,
    kept: Option<Indexes>,
    mut tell: Box<dyn FnMut(Arc<Index>) + Send>,
) {
    let result = scan(ffmpeg, path, shared.info.first, |index| {
        let index = Arc::new(index);
        shared.change(|state| state.index = index.clone());
        if index.whole
            && let Some(kept) = &kept
            && let Err(error) = kept.save(path, &index)
        {
            log::warn!("the index of a video is not kept: {error}");
        }
        let closed = shared.lock().closed;
        if !closed {
            tell(index);
        }
        !closed
    });
    if let Err(error) = result {
        log::warn!("{} has no index: {error}", path.display());
    }
}

/// Decodes what is wanted, and then what comes after it.
fn decode(shared: &Shared, mut pictures: Pictures, next: i64) {
    let info = &shared.info;
    let mut next = Some(next);
    while let Some(job) = shared.wait(|state| state.job(info, next)) {
        let result = match job {
            Job::Next => pictures.next(i64::MIN).map(|still| {
                next = still.as_ref().map(|still| still.until);
                let ended = still.is_none();
                shared.change(|state| {
                    let ticks = state.ticks(info).unwrap_or(info.first);
                    if let Some(still) = still {
                        state.keep(Arc::new(still), ticks);
                    } else if let (true, Some(last)) = (ended, state.near.back()) {
                        state.given_up = Some(last.until);
                    }
                });
            }),
            Job::Get(ticks) => get(shared, &mut pictures, ticks, &mut next),
        };
        let Err(error) = result else { continue };
        next = None;
        if pictures.is_hardware() {
            log::warn!("decoding goes on without the graphics card: {error}");
            if pictures.give_up_hardware().is_ok() {
                continue;
            }
        }
        log::warn!("a picture cannot be decoded: {error}");
        shared.change(|state| state.given_up = state.ticks(info));
    }
}

/// Decodes up to the picture shown at `ticks`.
fn get(shared: &Shared, pictures: &mut Pictures, ticks: i64, next: &mut Option<i64>) -> Result<(), Error> {
    let info = &shared.info;
    let started = Instant::now();
    let (index, from) = {
        let state = shared.lock();
        // Whoever goes back will go back further.
        let back = state.before > ticks && info.clock.seconds(state.before - ticks) < 2.0;
        let (all, ahead) = state.room();
        let count = if back { all - ahead - 1 } else { 1 };
        let index = state.index.clone();
        let from = match index.number(ticks) {
            Some(number) => index.times[(number as usize).saturating_sub(count)],
            None => {
                let (num, den) = info.rate.unwrap_or((25, 1));
                ticks - info.clock.ticks(count as f64 * den as f64 / num as f64)
            }
        };
        (index, from)
    };
    // Going on is quicker than to start again at a key on the way.
    let on_the_way = next.is_some_and(|next| {
        next <= ticks
            && match index.key(ticks, 0) {
                Some(key) => key.time <= next,
                None => info.clock.seconds(ticks - next) < 1.0,
            }
    });
    let mut tries = 0;
    if !on_the_way {
        pictures.seek(ticks, &index, tries)?;
    }
    *next = None;
    loop {
        let still = pictures.next(from)?;
        // The file does not start where its index says, or the place was
        // only a guess.
        let nothing = still.is_none() && pictures.last.is_none();
        if tries < 8 && !on_the_way && (nothing || pictures.is_too_far(ticks) && ticks > info.first) {
            tries += 1;
            pictures.seek(ticks, &index, tries)?;
            continue;
        }
        let Some(still) = still else {
            shared.change(|state| state.given_up = Some(ticks));
            return Ok(());
        };
        let still = Arc::new(still);
        *next = Some(still.until);
        let (reached, missed) = (ticks < still.until, still.time > ticks);
        let mut leave = false;
        shared.change(|state| {
            let wanted = state.ticks(info).unwrap_or(ticks);
            state.keep(still.clone(), ticks);
            if reached {
                state.reached = Some(still);
            }
            if missed {
                state.given_up = Some(ticks);
            }
            // Something else is wanted by now, and this takes long.
            leave = state.closed || wanted < from && started.elapsed() > Duration::from_millis(250);
        });
        if reached || leave {
            return Ok(());
        }
    }
}

/// Turns decoded pictures into colours, one for each that is wanted.
fn show(shared: &Shared, mut tell: Box<dyn FnMut(Shown) + Send>) {
    let info = &shared.info;
    let mut buffers = Buffers::default();
    let mut shown = None;
    let mut upright = Vec::new();
    loop {
        let found = shared.wait(|state| {
            let ticks = state.ticks(info)?;
            let still = match state.find(ticks) {
                Some(at) => state.near[at].clone(),
                None => state.reached.take()?,
            };
            state.reached = None;
            (shown != Some((still.time, state.colours))).then_some((still, state.colours))
        });
        let Some((still, colours)) = found else { return };
        shown = Some((still.time, colours));
        let Some((image, fixed)) = still.image() else { continue };
        // The size can change on the way; then the picture is as large as it
        // is, and the window fits it into the same place.
        let bytes = image.width * image.height * 4;
        let mut pixels = buffers.take(bytes);
        let Some(out) = Arc::get_mut(&mut pixels) else { continue };
        let colours = fixed.unwrap_or(colours);
        let (mut width, mut height) = (image.width, image.height);
        // SAFETY: the still keeps the planes, and `image` describes them.
        unsafe {
            if info.turn == Turn::NONE {
                convert(&image, colours, out);
            } else {
                upright.resize(bytes, 0);
                convert(&image, colours, &mut upright);
                info.turn.apply(&upright, image.width, out);
            }
        }
        if info.turn.swaps_sides() {
            std::mem::swap(&mut width, &mut height);
        }
        buffers.0.push(pixels.clone());
        tell(Shown { width, height, pixels, milliseconds: info.milliseconds(still.time), ticks: still.time });
    }
}

/// Memory for pictures that is used again once nobody looks at them:
/// getting new memory takes as long as filling it.
#[derive(Default)]
struct Buffers(Vec<Arc<Vec<u8>>>);

impl Buffers {
    fn take(&mut self, bytes: usize) -> Arc<Vec<u8>> {
        self.0.retain(|buffer| buffer.len() == bytes);
        let free = self.0.iter().position(|buffer| Arc::strong_count(buffer) == 1);
        match free {
            Some(at) => self.0.swap_remove(at),
            None => {
                // Whoever holds on to these has them for good.
                self.0.truncate(3);
                Arc::new(vec![0; bytes])
            }
        }
    }
}
