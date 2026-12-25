//! A sound file and reading from it. Every position is a sample since the
//! time that subtitles call zero.

use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, OnceLock};

#[cfg(not(target_arch = "wasm32"))]
use crate::{ffmpeg, mp3, native};

use crate::missing::Missing;

/// One of the sounds in a file.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Track {
    /// Its number in the file.
    pub stream: usize,
    pub codec: String,
    /// As the file says it: often three letters, sometimes nothing.
    pub language: String,
    pub title: String,
    pub channels: usize,
    pub rate: u32,
}

impl std::fmt::Display for Track {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for part in [&self.title, &self.language].into_iter().filter(|part| !part.is_empty()) {
            write!(f, "{part}, ")?;
        }
        write!(f, "{}", self.codec)
    }
}

/// Why a file has no sound to give.
#[derive(Debug)]
pub enum Error {
    /// The file cannot be read.
    File(std::io::Error),
    /// Only FFmpeg reads this, and it is not here.
    NeedsFfmpeg(Missing),
    /// Nothing here can read it, for this reason.
    Unknown(String),
    /// It has no sound.
    Silent,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::File(e) => e.fmt(f),
            Error::NeedsFfmpeg(why) => write!(f, "this format needs FFmpeg: {why}"),
            Error::Unknown(why) => f.write_str(why),
            Error::Silent => f.write_str("no audio track"),
        }
    }
}

impl std::error::Error for Error {}

/// Decodes one track from front to back, or on from somewhere in it.
pub(crate) trait Decoder: Send {
    /// Decodes a little further into `out`, the channels of a sample beside
    /// each other, and returns the position of its first sample. Positions
    /// only grow; what lies between two pieces is silence.
    fn next(&mut self, out: &mut Vec<f32>) -> Option<i64>;

    /// Goes on so that everything from `to` is right.
    fn seek(&mut self, to: i64);

    /// Where things are, learnt on the way from the first sample to the last.
    fn index(&mut self) -> Option<Index> {
        None
    }
}

/// A place in a file with the sample it stands for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mark {
    pub at: i64,
    /// In the file's own clock.
    pub time: i64,
    pub byte: i64,
}

pub type Index = Vec<Mark>;

/// A sound that is made up, to work without a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Made {
    Blank,
    Noise,
}

/// The sample number `at` is the same whenever it is asked for.
struct Maker(Made, i64, i64);

impl Decoder for Maker {
    fn next(&mut self, out: &mut Vec<f32>) -> Option<i64> {
        let at = self.1;
        self.1 = (at + 4096).min(self.2);
        out.extend((at..self.1).map(|i| match self.0 {
            Made::Blank => 0.0,
            Made::Noise => {
                // Bits of the number, stirred: a step of SplitMix64.
                let x = (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
                let x = (x ^ x >> 30).wrapping_mul(0xBF58_476D_1CE4_E5B9);
                (((x >> 40) as f32) / 8_388_608.0 - 1.0) * 0.5
            }
        }));
        (!out.is_empty()).then_some(at)
    }

    fn seek(&mut self, to: i64) {
        self.1 = to.min(self.2);
    }
}

enum Kind {
    Made(Made),
    #[cfg(not(target_arch = "wasm32"))]
    Native,
    #[cfg(not(target_arch = "wasm32"))]
    Mp3(Arc<mp3::Frames>),
    #[cfg(not(target_arch = "wasm32"))]
    Ffmpeg,
}

/// A file opened for its sound. Reading goes through any number of
/// [`Reader`]s, each with its own place.
pub struct Sound {
    path: PathBuf,
    kind: Kind,
    tracks: Vec<Track>,
    /// Which of `tracks` this is.
    chosen: usize,
    length: AtomicI64,
    index: OnceLock<Arc<Index>>,
}

impl fmt::Debug for Sound {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Sound").field("path", &self.path).field("track", self.track()).finish()
    }
}

impl Sound {
    /// A sound without a file, this many seconds long.
    pub fn made(what: Made, seconds: u32) -> Self {
        let rate = 44_100;
        Sound {
            path: PathBuf::new(),
            kind: Kind::Made(what),
            tracks: vec![Track { channels: 1, rate, ..Track::default() }],
            chosen: 0,
            length: AtomicI64::new(i64::from(seconds) * i64::from(rate)),
            index: OnceLock::new(),
        }
    }

    /// Opens a file. Without a `track` it takes the one the file prefers.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn open(path: &Path, track: Option<usize>) -> Result<Self, Error> {
        std::fs::File::open(path).map_err(Error::File)?;
        let sound = |kind, tracks, chosen, length| Sound {
            path: path.to_owned(),
            kind,
            tracks,
            chosen,
            length: AtomicI64::new(length),
            index: OnceLock::new(),
        };
        if let Some(frames) = mp3::Frames::scan(path) {
            let track = frames.track();
            let length = frames.length();
            return Ok(sound(Kind::Mp3(Arc::new(frames)), vec![track], 0, length));
        }
        if let Some((track, length)) = native::look(path) {
            return Ok(sound(Kind::Native, vec![track], 0, length));
        }
        let ffmpeg = ffmpeg::get().map_err(|missing| Error::NeedsFfmpeg(missing.clone()))?;
        let contents = ffmpeg::Source::look(ffmpeg, path)?;
        let chosen = track.filter(|&t| t < contents.tracks.len()).unwrap_or(contents.preferred);
        let length = contents.tracks[chosen].1;
        // Says now that there is no decoder, not when it is read.
        ffmpeg::Source::open(ffmpeg, path, contents.tracks[chosen].0.stream, None)?;
        Ok(sound(Kind::Ffmpeg, contents.tracks.into_iter().map(|(track, _)| track).collect(), chosen, length))
    }

    /// Browsers have no files to open this way.
    #[cfg(target_arch = "wasm32")]
    pub fn open(_path: &Path, _track: Option<usize>) -> Result<Self, Error> {
        Err(Error::Unknown("not in the browser".into()))
    }

    /// The file; empty for a sound that was [`made`](Self::made).
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Everything in the file one can listen to.
    pub fn tracks(&self) -> &[Track] {
        &self.tracks
    }

    /// Which of [`tracks`](Self::tracks) this is.
    pub fn chosen(&self) -> usize {
        self.chosen
    }

    pub fn track(&self) -> &Track {
        &self.tracks[self.chosen]
    }

    pub fn rate(&self) -> u32 {
        self.track().rate
    }

    pub fn channels(&self) -> usize {
        self.track().channels
    }

    /// Samples from time zero to the end: what the file claims, until
    /// [`learn`](Self::learn) knows.
    pub fn length(&self) -> i64 {
        self.length.load(Ordering::Relaxed)
    }

    pub fn milliseconds(&self) -> u64 {
        (self.length().max(0) as u64 * 1000).div_ceil(u64::from(self.rate()))
    }

    /// Whether any part can be read exactly now. Otherwise the file has to be
    /// read once from front to back, and until then parts may be off by the
    /// rounding of the times in it, half a millisecond.
    pub fn exact(&self) -> bool {
        match self.kind {
            #[cfg(not(target_arch = "wasm32"))]
            Kind::Ffmpeg => self.index.get().is_some(),
            _ => true,
        }
    }

    /// Takes what one reading from front to back has found.
    pub fn learn(&self, index: Index, length: i64) {
        self.length.store(length, Ordering::Relaxed);
        let _ = self.index.set(Arc::new(index));
    }

    /// What was learnt, to keep for the next time.
    pub fn index(&self) -> Option<&Index> {
        self.index.get().map(|index| &**index)
    }

    /// A new place to read from.
    pub fn reader(&self) -> Result<Reader, Error> {
        let decoder: Box<dyn Decoder> = match &self.kind {
            Kind::Made(what) => Box::new(Maker(*what, 0, self.length())),
            #[cfg(not(target_arch = "wasm32"))]
            Kind::Native => Box::new(native::Native::open(&self.path)?),
            #[cfg(not(target_arch = "wasm32"))]
            Kind::Mp3(frames) => Box::new(mp3::Mp3::open(&self.path, frames.clone())?),
            #[cfg(not(target_arch = "wasm32"))]
            Kind::Ffmpeg => {
                let ffmpeg = ffmpeg::get().map_err(|missing| Error::NeedsFfmpeg(missing.clone()))?;
                Box::new(ffmpeg::Source::open(ffmpeg, &self.path, self.track().stream, self.index.get().cloned())?)
            }
        };
        Ok(Reader::new(decoder, self.channels(), self.rate()))
    }
}

/// Reads any part of a sound. Going on from the last part is cheapest.
pub struct Reader {
    decoder: Box<dyn Decoder>,
    channels: usize,
    /// How far ahead it is cheaper to decode than to seek, in samples.
    near: i64,
    piece: Vec<f32>,
    /// Position of the first sample of `piece`.
    at: i64,
    /// Where the piece before it ended: between the two is silence.
    since: i64,
    ended: bool,
}

impl Reader {
    pub(crate) fn new(decoder: Box<dyn Decoder>, channels: usize, rate: u32) -> Self {
        Reader { decoder, channels, near: i64::from(rate) / 2, piece: Vec::new(), at: 0, since: 0, ended: false }
    }

    fn end(&self) -> i64 {
        self.at + (self.piece.len() / self.channels) as i64
    }

    /// Fills `out` with the samples from `from`, the channels of a sample
    /// beside each other, with silence outside the sound. Returns the end of
    /// the sound if it was reached.
    pub fn read(&mut self, from: i64, out: &mut [f32]) -> Option<i64> {
        debug_assert_eq!(out.len() % self.channels, 0);
        out.fill(0.0);
        let until = from + (out.len() / self.channels) as i64;
        let wanted = from.max(0);
        if wanted < self.since || wanted > self.end() + self.near {
            self.piece.clear();
            self.decoder.seek(wanted);
            (self.at, self.since) = (wanted, wanted);
            self.ended = false;
        }
        loop {
            // Nothing is heard before time zero.
            let (first, last) = (self.at.max(from).max(0), self.end().min(until));
            if first < last {
                let source = (first - self.at) as usize * self.channels..(last - self.at) as usize * self.channels;
                let target = (first - from) as usize * self.channels;
                out[target..target + source.len()].copy_from_slice(&self.piece[source]);
            }
            if self.ended {
                return Some(self.end());
            }
            if self.end() >= until {
                return None;
            }
            self.since = self.end();
            self.piece.clear();
            match self.decoder.next(&mut self.piece) {
                Some(at) => self.at = at,
                None => {
                    self.at = self.since;
                    self.ended = true;
                }
            }
        }
    }

    /// What this reader learnt by going through the whole sound.
    pub fn index(&mut self) -> Index {
        self.decoder.index().unwrap_or_default()
    }
}
