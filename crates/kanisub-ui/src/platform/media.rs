//! Pixels on their way to the screen: pictures of the video, and what the
//! audio display shows of a sound.

use std::sync::{Arc, Mutex};

pub use kanisub_media::subtitles::Layer;

/// One picture: straight RGBA, rows from the top without padding.
#[derive(Clone)]
pub struct Frame {
    pub width: usize,
    pub height: usize,
    /// Another number for another picture.
    pub stamp: i64,
    /// When it comes in the video, in milliseconds.
    pub time: i32,
    pub pixels: Arc<Vec<u8>>,
    /// What goes over it: an edit changes only this.
    pub over: Arc<Layer>,
}

impl Frame {
    /// The picture with what goes over it, for a host that draws one image.
    pub fn flat(&self) -> Arc<Vec<u8>> {
        if self.over.is_empty() {
            return self.pixels.clone();
        }
        let mut pixels = self.pixels.to_vec();
        self.over.over(&mut pixels, self.width);
        Arc::new(pixels)
    }
}

/// The pixels are lent to nsh.
impl AsRef<[u8]> for Frame {
    fn as_ref(&self) -> &[u8] {
        &self.pixels
    }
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

    /// There is nothing to draw any more.
    pub fn clear(&self) {
        let newest = self.newest.lock().unwrap_or_else(|e| e.into_inner()).take();
        // Outside of the lock.
        drop(newest);
    }

    pub fn on_new(&self, wake: impl Fn() + Send + 'static) {
        *self.wake.lock().unwrap_or_else(|e| e.into_inner()) = Some(Box::new(wake));
    }
}
