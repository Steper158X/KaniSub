//! Pictures and sound. Until decoders exist both are made up, and the
//! panels say so. A decoder replaces [`picture`] and [`sound`]; how a picture
//! reaches the screen stays.

use std::sync::{Arc, Mutex, OnceLock};

use kanisub_core::{
    Span,
    timecodes::{Framerate, Rounding},
};

pub const WIDTH: usize = 1920;
pub const HEIGHT: usize = 1080;
/// Samples of [`sound`] per second.
pub const RATE: usize = 8000;
/// How long the made-up video and sound last, in milliseconds.
pub const LENGTH: i32 = 10 * 60 * 1000;

/// Pictures of the made-up video in a second.
pub const FPS: i32 = 60;

/// The times of the video's frames.
pub fn framerate() -> Framerate {
    Framerate::constant(f64::from(FPS)).expect("a rate in range")
}

/// The frame shown at `ms`.
pub fn frame_at(ms: i32) -> i32 {
    framerate().frame_at(ms, Rounding::Exact)
}

/// When `frame` comes on the screen.
pub fn time_of(frame: i32) -> i32 {
    framerate().time_at(frame, Rounding::Exact)
}

/// When a line has to start and end to show in `frame` alone.
pub fn span_of(frame: i32) -> Span {
    let rate = framerate();
    Span { start: rate.time_at(frame, Rounding::Start).max(0), end: rate.time_at(frame, Rounding::End).max(0) }
}

/// One picture: straight RGBA, rows from the top without padding.
#[derive(Clone)]
pub struct Frame {
    pub ms: i32,
    pub pixels: Arc<Vec<u8>>,
}

/// The picture at `ms`: colour bars with a line that crosses them every two
/// seconds, so a dropped frame shows as a jump.
pub fn picture(ms: i32) -> Frame {
    const BARS: [[u8; 4]; 8] = [
        [235, 235, 235, 255],
        [235, 235, 16, 255],
        [16, 235, 235, 255],
        [16, 235, 16, 255],
        [235, 16, 235, 255],
        [235, 16, 16, 255],
        [16, 16, 235, 255],
        [16, 16, 16, 255],
    ];
    let line = (ms.rem_euclid(2000) as usize * WIDTH) / 2000;
    let mut row = Vec::with_capacity(WIDTH * 4);
    for x in 0..WIDTH {
        let pixel = if x.abs_diff(line) < 6 { [255, 128, 0, 255] } else { BARS[x * 8 / WIDTH] };
        row.extend_from_slice(&pixel);
    }
    let mut pixels = Vec::with_capacity(row.len() * HEIGHT);
    for y in 0..HEIGHT {
        // A grey ramp that moves down, so that every row changes too.
        if y * 8 / HEIGHT == 7 {
            let grey = ((y * 4 + ms as usize / 8) % 256) as u8;
            pixels.extend(std::iter::repeat_n([grey, grey, grey, 255], WIDTH).flatten());
        } else {
            pixels.extend_from_slice(&row);
        }
    }
    Frame { ms, pixels: Arc::new(pixels) }
}

/// Ten minutes of something shaped like speech.
pub fn sound() -> Vec<i16> {
    let count = LENGTH as usize / 1000 * RATE;
    let mut noise = 1_u32;
    (0..count)
        .map(|i| {
            noise = noise.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let t = i as f32 / RATE as f32;
            let words = (t * 9.0).sin().max(0.0) * (t * 1.7).sin().max(0.0);
            let level = 600.0 + words * 22_000.0;
            ((noise >> 16) as f32 / 32_768.0 - 1.0).mul_add(level, 0.0) as i16
        })
        .collect()
}

/// A host's own way to show pictures, faster than handing nsh an image each
/// time: the newest picture and who to tell about it. The host registers a
/// native component named [`Screen::COMPONENT`] that draws it.
#[derive(Default)]
pub struct Screen {
    newest: Mutex<Option<Frame>>,
    wake: Mutex<Option<Box<dyn Fn() + Send>>>,
}

static SCREEN: OnceLock<Screen> = OnceLock::new();

impl Screen {
    pub const COMPONENT: &str = "kanisub.screen";

    /// Called by a host before the app starts, when it has the component.
    pub fn provide() -> &'static Screen {
        SCREEN.get_or_init(Screen::default)
    }

    pub fn provided() -> Option<&'static Screen> {
        SCREEN.get()
    }

    pub fn show(&self, frame: Frame) {
        *self.newest.lock().unwrap_or_else(|e| e.into_inner()) = Some(frame);
        if let Some(wake) = &*self.wake.lock().unwrap_or_else(|e| e.into_inner()) {
            wake();
        }
    }

    pub fn newest(&self) -> Option<Frame> {
        self.newest.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub fn on_new(&self, wake: impl Fn() + Send + 'static) {
        *self.wake.lock().unwrap_or_else(|e| e.into_inner()) = Some(Box::new(wake));
    }
}
