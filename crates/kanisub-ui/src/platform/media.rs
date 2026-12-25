//! Pictures. Until a decoder exists they are made up, and the panel says so.
//! A decoder replaces [`picture`]; how a picture reaches the screen stays.

use std::sync::{Arc, Mutex};

use kanisub_core::{
    Span,
    timecodes::{Framerate, Rounding},
};

pub const WIDTH: usize = 1920;
pub const HEIGHT: usize = 1080;
/// How long the made-up video lasts, in milliseconds.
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
    pub width: usize,
    pub height: usize,
    /// Another number for another picture.
    pub stamp: i64,
    pub pixels: Arc<Vec<u8>>,
}

/// The pixels are lent to nsh.
impl AsRef<[u8]> for Frame {
    fn as_ref(&self) -> &[u8] {
        &self.pixels
    }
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
    Frame { width: WIDTH, height: HEIGHT, stamp: ms.into(), pixels: Arc::new(pixels) }
}

/// A host's own way to show pixels, faster than handing nsh an image each
/// time: the newest picture and who to tell about it. The host registers a
/// native component of the screen's name that draws it.
pub struct Screen {
    pub name: &'static str,
    newest: Mutex<Option<Frame>>,
    wake: Mutex<Option<Box<dyn Fn() + Send>>>,
}

static SCREENS: Mutex<Vec<&'static Screen>> = Mutex::new(Vec::new());

impl Screen {
    /// The picture of the video.
    pub const VIDEO: &str = "kanisub.screen";
    /// What the audio display shows of the sound.
    pub const SOUND: &str = "kanisub.sound";
    /// The same in the colours of the active line.
    pub const SOUND_OF_LINE: &str = "kanisub.sound.line";
    pub const EACH: [&str; 3] = [Screen::VIDEO, Screen::SOUND, Screen::SOUND_OF_LINE];

    /// Called by a host before the app starts, when it has the component.
    pub fn provide(name: &'static str) -> &'static Screen {
        Screen::provided(name).unwrap_or_else(|| {
            let screen: &Screen =
                Box::leak(Box::new(Screen { name, newest: Mutex::default(), wake: Mutex::default() }));
            SCREENS.lock().unwrap_or_else(|e| e.into_inner()).push(screen);
            screen
        })
    }

    pub fn provided(name: &str) -> Option<&'static Screen> {
        SCREENS.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|screen| screen.name == name).copied()
    }

    /// Has the window draw this now, whatever else it does.
    pub fn show(&self, frame: Frame) {
        self.keep(frame);
        if let Some(wake) = &*self.wake.lock().unwrap_or_else(|e| e.into_inner()) {
            wake();
        }
    }

    /// For the next time the component is drawn.
    pub fn keep(&self, frame: Frame) {
        *self.newest.lock().unwrap_or_else(|e| e.into_inner()) = Some(frame);
    }

    pub fn newest(&self) -> Option<Frame> {
        self.newest.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub fn on_new(&self, wake: impl Fn() + Send + 'static) {
        *self.wake.lock().unwrap_or_else(|e| e.into_inner()) = Some(Box::new(wake));
    }
}
