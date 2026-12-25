//! The pictures of a file: any of them, exactly, and quickly the ones around
//! the last.
//!
//! Three threads of their own do the work. One reads the whole file once to
//! learn which picture has which number; one decodes, a little ahead of what
//! is asked for; one turns the picture that is wanted now into colours for
//! the screen. Asking for a picture never waits for any of them.

pub mod convert;
pub mod index;

#[cfg(not(target_arch = "wasm32"))]
mod engine;

use std::fmt;
use std::sync::Arc;

use convert::{Colours, Matrix, Turn};
use index::Clock;

use crate::missing::Missing;
use crate::subtitles::Layer;

#[cfg(not(target_arch = "wasm32"))]
pub use crate::ffmpeg::pictures::{Pictures, Still, scan};
#[cfg(not(target_arch = "wasm32"))]
pub use engine::{Tellers, Video};

/// Why a file has no picture to give.
#[derive(Debug)]
pub enum Error {
    /// The file cannot be read.
    File(std::io::Error),
    /// Only FFmpeg reads videos, and it is not here.
    NeedsFfmpeg(Missing),
    /// There is no decoder here for this codec.
    NoDecoder(String),
    /// It has no video track.
    NoPicture,
    /// It has one, but no picture of it can be decoded.
    Undecodable,
    /// Nothing here can read it, for this reason.
    Unknown(String),
}

impl Error {
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn memory() -> Self {
        Error::Unknown("out of memory".into())
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::File(e) => e.fmt(f),
            Error::NeedsFfmpeg(why) => write!(f, "videos need FFmpeg: {why}"),
            Error::NoDecoder(codec) => write!(f, "no decoder for {codec}"),
            Error::NoPicture => f.write_str("no video track"),
            Error::Undecodable => f.write_str("no picture can be decoded"),
            Error::Unknown(why) => f.write_str(why),
        }
    }
}

impl std::error::Error for Error {}

/// What is known about a video as soon as it is open.
#[derive(Debug, Clone)]
pub struct Info {
    /// Upright, in pixels.
    pub width: usize,
    pub height: usize,
    /// The width of a pixel compared with its height.
    pub shape: f64,
    pub turn: Turn,
    pub clock: Clock,
    /// When the first picture is shown, in ticks: zero for subtitles.
    pub first: i64,
    /// Pictures a second, as a fraction, going by the file.
    pub rate: Option<(i64, i64)>,
    /// How long it is, going by the file.
    pub seconds: f64,
    pub codec: String,
    /// Whether the graphics card decodes it.
    pub hardware: bool,
    /// The colours the file says it has.
    pub matrix: Option<Matrix>,
    pub full: Option<bool>,
    /// HDR, or colours beyond those of an ordinary screen.
    pub wide: bool,
}

impl Info {
    /// The colours to show it with: a file that says nothing is taken as
    /// Aegisub takes it, by its size.
    pub fn colours(&self) -> Colours {
        let large = self.width > 1024 || self.height >= 600;
        Colours {
            matrix: self.matrix.unwrap_or(if large { Matrix::Bt709 } else { Matrix::Bt601 }),
            full: self.full.unwrap_or(false),
        }
    }

    /// Ticks in milliseconds from the first picture.
    pub fn milliseconds(&self, ticks: i64) -> i32 {
        (self.clock.milliseconds(ticks) - self.clock.milliseconds(self.first)).clamp(0, i32::MAX.into()) as i32
    }

    /// The last tick in the millisecond `ms` after the first picture.
    pub fn ticks(&self, ms: i32) -> i64 {
        self.clock.last_tick(i64::from(ms) + self.clock.milliseconds(self.first)).max(self.first)
    }
}

/// Which picture is wanted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Want {
    /// The one shown this many milliseconds after the first.
    At(i32),
    /// By its number. Has to wait until the index gets there.
    Number(u32),
}

/// A picture for the screen: red, green, blue and 255, rows from the top.
#[derive(Debug, Clone)]
pub struct Shown {
    pub width: usize,
    pub height: usize,
    pub pixels: Arc<Vec<u8>>,
    /// Since the first picture.
    pub milliseconds: i32,
    /// In ticks of the file: the same for the same picture.
    pub ticks: i64,
    /// What goes over it. An edit brings the same picture with another one.
    pub subtitles: Arc<Layer>,
}

/// A video of one colour, to make subtitles without one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Blank {
    pub width: usize,
    pub height: usize,
    /// Pictures a second, as a fraction.
    pub rate: (i64, i64),
    pub count: usize,
    /// Red, green and blue.
    pub colour: [u8; 3],
    /// Squares of the colour and one near it.
    pub squares: bool,
}
