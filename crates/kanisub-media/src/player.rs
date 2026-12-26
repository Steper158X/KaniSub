//! Plays parts of a sound and says which sample is being heard now, which is
//! the clock that the picture follows.
//!
//! The device asks for samples on a thread that must never wait, so another
//! one decodes ahead of it. Every sample is counted: what is asked for starts
//! and ends on the very sample, however late the threads are.

use std::collections::VecDeque;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

use crate::{Reader, Sound};

/// Where the sound goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Output {
    /// The device the system plays on.
    Device,
    /// The same, but always at no volume.
    Silent,
    /// Nowhere, in the time it would take. For tests and machines without a
    /// device.
    Nowhere,
}

impl Output {
    /// The device, unless `KANISUB_AUDIO` is `silent` or `nowhere`.
    pub fn wanted() -> Self {
        match std::env::var("KANISUB_AUDIO").as_deref() {
            Ok("silent") => Output::Silent,
            Ok("nowhere") => Output::Nowhere,
            _ => Output::Device,
        }
    }
}

/// How much is decoded ahead, in parts of a second.
const AHEAD: i64 = 4;
/// How long the device goes on after the end, to start faster the next time.
/// Longer would keep the computer awake for nothing.
const LINGER: Duration = Duration::from_secs(2);

/// What the thread of the device needs, and nothing that takes long.
struct Line {
    /// Left and right, from sample `head` on.
    ready: VecDeque<[f32; 2]>,
    head: i64,
    /// The first sample that is not played.
    until: i64,
    playing: bool,
    volume: f32,
    /// A sample and when it is heard.
    heard: Option<(i64, Instant)>,
    /// The latest position that was told: a clock does not go back, even when
    /// the device changes its mind about how late it is.
    from: i64,
    /// Samples the output was given, and those that were not ready in time.
    given: u64,
    late: u64,
    /// When playing was asked for, and how long until the first sample was
    /// given and until it is heard.
    asked: Instant,
    started: Option<(Duration, Duration)>,
    trouble: Option<String>,
    /// The device is gone or is another one now.
    lost: bool,
    keep: Option<Vec<[f32; 2]>>,
}

type Shared = Arc<Mutex<Line>>;

fn lock(line: &Shared) -> MutexGuard<'_, Line> {
    line.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Line {
    /// Fills what the output asked for, which will be heard at `at`.
    fn give(&mut self, out: &mut [f32], channels: usize, at: Instant) {
        out.fill(0.0);
        if !self.playing {
            return;
        }
        let wanted = (out.len() / channels) as i64;
        let count = wanted.min(self.until - self.head).max(0).min(self.ready.len() as i64);
        if count > 0 {
            if self.started.is_none() {
                let now = Instant::now();
                self.started = Some((now - self.asked, at.saturating_duration_since(self.asked)));
            }
            self.heard = Some((self.head, at));
        }
        for (to, sample) in out.chunks_exact_mut(channels).zip(self.ready.drain(..count as usize)) {
            if let Some(keep) = &mut self.keep {
                keep.push(sample);
            }
            // One channel hears both; more than two stay silent.
            match to {
                [one] => *one = (sample[0] + sample[1]) / 2.0 * self.volume,
                [left, right, ..] => (*left, *right) = (sample[0] * self.volume, sample[1] * self.volume),
                [] => {}
            }
        }
        self.head += count;
        self.given += count as u64;
        if count < wanted && self.head < self.until {
            self.late += (wanted - count) as u64;
        }
    }

    /// The sample heard at `now`; nothing once the last one was.
    fn position(&mut self, now: Instant, rate: u32) -> Option<i64> {
        if !self.playing {
            return None;
        }
        let Some((sample, at)) = self.heard else { return Some(self.from) };
        // Most of the time it is heard only later, and what is heard now was
        // given before it.
        let gone = now.saturating_duration_since(at).as_secs_f64() - at.saturating_duration_since(now).as_secs_f64();
        let gone = (gone * f64::from(rate)) as i64;
        // Not past what was given, when more of it comes late.
        let position = (sample + gone).min(self.head).max(self.from);
        self.from = position;
        (position < self.until).then_some(position)
    }
}

enum Command {
    Play,
    /// There may be more to decode than before.
    Longer,
    Stop,
}

/// How the last start went, for measuring.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Start {
    /// Until the output took the first sample.
    pub given: Duration,
    /// Until it is heard, as the device says.
    pub heard: Duration,
}

/// Plays one sound. Nothing here waits for the device or for decoding.
pub struct Player {
    line: Shared,
    commands: Sender<Command>,
    rate: u32,
}

impl Player {
    pub fn new(sound: Arc<Sound>, output: Output) -> Self {
        let now = Instant::now();
        let line = Arc::new(Mutex::new(Line {
            ready: VecDeque::new(),
            head: 0,
            until: 0,
            playing: false,
            volume: 1.0,
            heard: None,
            from: 0,
            given: 0,
            late: 0,
            asked: now,
            started: None,
            trouble: None,
            lost: false,
            keep: None,
        }));
        let (commands, inbox) = channel();
        let rate = sound.rate();
        let shared = line.clone();
        let run = move || {
            crate::priority::step_up();
            Feeder { sound, line: shared, output, stream: None, reader: None, next: 0 }.run(&inbox);
        };
        if let Err(e) = std::thread::Builder::new().name("player".into()).spawn(run) {
            log::error!("no thread to play on: {e}");
        }
        Player { line, commands, rate }
    }

    /// Plays from one sample up to another, instead of what is playing.
    pub fn play(&self, from: i64, until: i64) {
        {
            let mut line = lock(&self.line);
            line.ready.clear();
            (line.head, line.from, line.until) = (from, from, until);
            line.playing = from < until;
            (line.heard, line.started, line.asked) = (None, None, Instant::now());
        }
        let _ = self.commands.send(Command::Play);
    }

    /// Moves the end of what is playing. An end that has passed stops it.
    pub fn play_until(&self, until: i64) {
        lock(&self.line).until = until;
        let _ = self.commands.send(Command::Longer);
    }

    pub fn stop(&self) {
        {
            let mut line = lock(&self.line);
            line.playing = false;
            line.ready.clear();
        }
        let _ = self.commands.send(Command::Stop);
    }

    /// The sample that is heard now, or nothing if it is not playing.
    pub fn position(&self) -> Option<i64> {
        lock(&self.line).position(Instant::now(), self.rate)
    }

    /// From 0 to as loud as wanted; 1 is as it is in the file.
    pub fn set_volume(&self, volume: f32) {
        lock(&self.line).volume = volume;
    }

    /// What went wrong since this was asked last.
    pub fn trouble(&self) -> Option<String> {
        lock(&self.line).trouble.take()
    }

    pub fn start(&self) -> Option<Start> {
        lock(&self.line).started.map(|(given, heard)| Start { given, heard })
    }

    /// Samples given to the output, and those that came too late for it.
    pub fn counted(&self) -> (u64, u64) {
        let line = lock(&self.line);
        (line.given, line.late)
    }

    /// Keeps what the output is given from now on, before the volume.
    pub fn record(&self) {
        lock(&self.line).keep = Some(Vec::new());
    }

    pub fn recorded(&self) -> Vec<[f32; 2]> {
        lock(&self.line).keep.take().unwrap_or_default()
    }
}

/// Decodes ahead, and has the device.
struct Feeder {
    sound: Arc<Sound>,
    line: Shared,
    output: Output,
    stream: Option<Device>,
    reader: Option<Reader>,
    /// The next sample to decode.
    next: i64,
}

/// What asks for samples while it lives.
enum Device {
    Cpal(cpal::Stream),
    /// Told to end by its sender being gone.
    Nowhere {
        _alive: Sender<()>,
    },
}

impl Feeder {
    fn run(mut self, inbox: &Receiver<Command>) {
        self.reader = self.sound.reader().ok();
        // Ready before the first line is played: opened, and run once with
        // nothing to play, as the very first start takes 50 ms longer.
        self.open();
        if let Some(Device::Cpal(stream)) = &self.stream {
            let _ = stream.play();
        }
        let mut idle: Option<Instant> = Some(Instant::now());
        loop {
            let (is_playing, is_lost) = {
                let mut line = lock(&self.line);
                let is_over = line.playing && line.position(Instant::now(), self.sound.rate()).is_none();
                if is_over {
                    line.playing = false;
                    line.ready.clear();
                }
                (line.playing, std::mem::take(&mut line.lost))
            };
            if is_lost {
                self.replace(is_playing);
            }
            if is_playing {
                idle = None;
            } else if idle.get_or_insert_with(Instant::now).elapsed() > LINGER
                && let Some(Device::Cpal(stream)) = &self.stream
            {
                // Cannot be paused: then it plays nothing.
                let _ = stream.pause();
            }
            let wait = match (is_playing, idle) {
                (true, _) => Duration::from_millis(5),
                (false, Some(since)) if since.elapsed() <= LINGER => Duration::from_millis(500),
                // Only to see that the device is gone.
                _ => Duration::from_secs(5),
            };
            match inbox.recv_timeout(wait) {
                Ok(Command::Play) => {
                    // Not from where this command said: when it was followed
                    // by another at once, the first took up what that wants.
                    {
                        let line = lock(&self.line);
                        self.next = line.head + line.ready.len() as i64;
                    }
                    // A little first: the rest while that is heard.
                    self.fill(i64::from(self.sound.rate()) / 20);
                    self.go();
                }
                Ok(Command::Longer | Command::Stop) | Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
            self.fill(i64::from(self.sound.rate()) / AHEAD);
        }
    }

    /// Decodes until `ahead` samples are ready, or up to the end.
    fn fill(&mut self, ahead: i64) {
        loop {
            let count = {
                let line = lock(&self.line);
                // Something else was asked for meanwhile; its command follows.
                if !line.playing || self.next != line.head + line.ready.len() as i64 {
                    return;
                }
                (ahead - line.ready.len() as i64).min(line.until - self.next)
            };
            if count <= 0 {
                return;
            }
            if self.reader.is_none() {
                match self.sound.reader() {
                    Ok(reader) => self.reader = Some(reader),
                    Err(e) => return self.fail(e.to_string()),
                }
            }
            let Some(reader) = &mut self.reader else { return };
            let channels = self.sound.channels();
            let mut samples = vec![0.0; count.min(8192) as usize * channels];
            reader.read(self.next, &mut samples);
            let mut line = lock(&self.line);
            if !line.playing || self.next != line.head + line.ready.len() as i64 {
                return;
            }
            line.ready.extend(samples.chunks_exact(channels).map(both));
            self.next += (samples.len() / channels) as i64;
        }
    }

    fn fail(&self, why: String) {
        log::warn!("cannot play: {why}");
        let mut line = lock(&self.line);
        line.playing = false;
        line.trouble = Some(why);
    }

    fn go(&mut self) {
        if self.stream.is_none() {
            self.open();
        }
        if let Some(Device::Cpal(stream)) = &self.stream {
            if stream.play().is_ok() {
                return;
            }
            // Gone without a word while it was paused.
            self.stream = None;
            self.open();
            if let Some(Device::Cpal(stream)) = &self.stream
                && let Err(e) = stream.play()
            {
                self.fail(e.to_string());
            }
        }
    }

    /// After the device has gone: on with the one there is now, from where
    /// the sound was heard last.
    fn replace(&mut self, is_playing: bool) {
        log::info!("the sound device is another one");
        self.stream = None;
        if !is_playing {
            return;
        }
        {
            let mut line = lock(&self.line);
            let at = line.position(Instant::now(), self.sound.rate()).unwrap_or(line.head);
            line.ready.clear();
            (line.head, line.heard) = (at, None);
            line.from = at;
            self.next = at;
        }
        self.fill(i64::from(self.sound.rate()) / 20);
        self.go();
    }

    /// Opens the device without playing. Fails quietly unless something is to
    /// be played.
    fn open(&mut self) {
        match self.device() {
            Ok(device) => self.stream = Some(device),
            Err(e) => {
                log::warn!("no sound device: {e}");
                let mut line = lock(&self.line);
                if line.playing {
                    line.playing = false;
                    line.trouble = Some(e);
                }
            }
        }
    }

    fn device(&self) -> Result<Device, String> {
        let line = self.line.clone();
        let rate = self.sound.rate();
        if self.output == Output::Nowhere {
            let (alive, over) = channel();
            let run = move || nowhere(&line, rate, &over);
            std::thread::Builder::new().name("no output".into()).spawn(run).map_err(|e| e.to_string())?;
            return Ok(Device::Nowhere { _alive: alive });
        }
        let is_silent = self.output == Output::Silent;
        let device = cpal::default_host().default_output_device().ok_or("no output device")?;
        // Shared devices take any rate and number of channels and convert.
        let config = cpal::StreamConfig { channels: 2, sample_rate: rate, buffer_size: queue(rate) };
        let lost = line.clone();
        let stream = device.build_output_stream(
            config,
            move |out: &mut [f32], info: &cpal::OutputCallbackInfo| {
                let time = info.timestamp();
                let at = Instant::now() + time.playback.saturating_duration_since(time.callback);
                lock(&line).give(out, 2, at);
                if is_silent {
                    out.fill(0.0);
                }
            },
            move |e: cpal::Error| match e.kind() {
                cpal::ErrorKind::Xrun | cpal::ErrorKind::RealtimeDenied | cpal::ErrorKind::DeviceChanged => {
                    log::debug!("{e}");
                }
                _ => {
                    log::warn!("{e}");
                    lock(&lost).lost = true;
                }
            },
            None,
        );
        Ok(Device::Cpal(stream.map_err(|e| e.to_string())?))
    }
}

/// How much the device is given ahead. A sound server on Linux would take two
/// seconds by itself and go on playing them after a stop.
fn queue(rate: u32) -> cpal::BufferSize {
    if cfg!(target_os = "linux") { cpal::BufferSize::Fixed(rate / 40) } else { cpal::BufferSize::Default }
}

/// Takes samples as a device does, ten milliseconds at a time.
fn nowhere(line: &Shared, rate: u32, over: &Receiver<()>) {
    let step = rate as usize / 100;
    let mut out = vec![0.0; step * 2];
    let mut at = Instant::now();
    loop {
        at += Duration::from_millis(10);
        let wait = at.saturating_duration_since(Instant::now());
        if !matches!(over.recv_timeout(wait), Err(RecvTimeoutError::Timeout)) {
            return;
        }
        // Not everything that was missed while the computer slept.
        at = at.max(Instant::now() - Duration::from_millis(50));
        lock(line).give(&mut out, 2, at);
    }
}

/// A sample for the left and the right ear. The order is that of WAV files:
/// left, right, middle, low, then pairs for the back and the sides.
fn both(sample: &[f32]) -> [f32; 2] {
    match *sample {
        [] => [0.0; 2],
        [one] => [one; 2],
        [left, right] => [left, right],
        _ => {
            let half = std::f32::consts::FRAC_1_SQRT_2;
            let has_low = sample.len() >= 6;
            let has_middle = sample.len() != 4;
            let (mut left, mut right, mut most) = (sample[0], sample[1], 1.0);
            if has_middle {
                left += sample[2] * half;
                right += sample[2] * half;
                most += half;
            }
            let first = 2 + usize::from(has_middle) + usize::from(has_low);
            for pair in sample[first..].chunks(2) {
                left += pair[0] * half;
                right += pair[pair.len() - 1] * half;
                most += half;
            }
            // Never louder than the loudest channel can be.
            [left / most, right / most]
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn many_channels_are_heard_with_two() {
        assert_eq!(both(&[0.5]), [0.5, 0.5]);
        assert_eq!(both(&[0.5, -0.5]), [0.5, -0.5]);
        // Full on all of them is not more than full; the low one is left out.
        let all = both(&[1.0, 1.0, 1.0, 9.0, 1.0, 1.0]);
        assert!((all[0] - 1.0).abs() < 1e-6 && (all[1] - 1.0).abs() < 1e-6);
        let middle = both(&[0.0, 0.0, 1.0, 0.0, 0.0, 0.0]);
        assert!(middle[0] > 0.0 && middle[0] == middle[1]);
        let left = both(&[0.0, 0.0, 1.0, 0.0]);
        assert!(left[0] > 0.0 && left[1] == 0.0);
    }

    #[test]
    fn what_waits_in_the_device_is_not_heard_yet() {
        let now = Instant::now();
        let ms = Duration::from_millis;
        let mut line = Line {
            ready: VecDeque::new(),
            head: 1000,
            until: 1480,
            playing: true,
            volume: 1.0,
            // At 1000 samples a second: the last 20 were given at `now`, and
            // are heard after the 40 that wait in the device.
            heard: Some((980, now + ms(40))),
            from: 900,
            given: 0,
            late: 0,
            asked: now,
            started: None,
            trouble: None,
            lost: false,
            keep: None,
        };
        assert_eq!(line.position(now, 1000), Some(940));
        assert_eq!(line.position(now + ms(40), 1000), Some(980));
        // Nothing more was given: it waits there.
        assert_eq!(line.position(now + ms(90), 1000), Some(1000));
        // Before the first sample is heard it has not moved.
        (line.from, line.heard) = (980, Some((980, now + ms(40))));
        assert_eq!(line.position(now, 1000), Some(980));
    }
}
