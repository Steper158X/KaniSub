//! Opening videos. A browser does not yet: there none can be opened.

use std::sync::{Arc, Mutex};

use kanisub_core::{
    Document,
    attachment::Font,
    timecodes::{Framerate, Rounding},
};
use kanisub_media::{
    Missing,
    subtitles::Lacking,
    video::{Blank, Error, Info, Want},
};

use super::{
    files::Place,
    media::{Frame, Screen},
    work::Sender,
};

/// Whether this machine opens videos at all.
pub const HERE: bool = cfg!(not(target_arch = "wasm32"));

/// Files that have pictures in them.
pub const EXTENSIONS: [&str; 19] = [
    "asf", "avi", "flv", "m2ts", "m2v", "m4v", "mkv", "mov", "mp4", "mpeg", "mpg", "mts", "ogm", "ogv", "ts", "vob",
    "webm", "wmv", "y4m",
];

/// Which pictures there are, as far as that is known.
#[derive(Debug, Clone, PartialEq)]
pub struct Known {
    pub rate: Arc<Framerate>,
    pub count: i32,
    /// Those that decoding can start at, by number.
    pub keyframes: Arc<Vec<i32>>,
    /// The file was read to its end: all of it is certain.
    pub whole: bool,
}

impl Known {
    /// Until the file is read: what it says of itself, or the rate of most films.
    pub fn at_first(info: Option<&Info>) -> Self {
        let (num, den) = info.and_then(|info| info.rate).unwrap_or((24000, 1001));
        let rate = Framerate::rational(num, den, false)
            .or_else(|_| Framerate::rational(24000, 1001, false))
            .expect("a rate in range");
        let ms = info.map_or(0.0, |info| info.seconds * 1000.0) as i32;
        let count = info.map_or(0, |_| rate.frame_at(ms, Rounding::Exact).max(1));
        Known { rate: Arc::new(rate), count, keyframes: Arc::default(), whole: false }
    }
}

/// What an open video tells the interface.
pub enum News {
    Known(Known),
    Lacking(Result<Lacking, Missing>),
    /// A picture, where the host has no component of its own for it.
    Picture(Frame),
}

/// Where the pictures of a video go. Not to the screen until it is told to:
/// while a video opens, another one may still show.
#[derive(Default)]
pub struct Output(Mutex<(bool, Option<Frame>)>);

impl Output {
    #[cfg(not(target_arch = "wasm32"))]
    fn put(&self, frame: Frame, to: &Sender<News>) {
        let mut state = self.0.lock().unwrap_or_else(|e| e.into_inner());
        match Screen::provided(Screen::VIDEO) {
            Some(screen) if state.0 => {
                crate::bench::gave_picture(frame.time);
                screen.show(frame.clone());
            }
            Some(_) => {}
            None => to.send(News::Picture(Frame { pixels: frame.flat(), over: Arc::default(), ..frame.clone() })),
        }
        state.1 = Some(frame);
    }

    /// The picture it had last, unless that takes more than `most` bytes.
    pub fn last(&self, most: usize) -> Option<Frame> {
        let state = self.0.lock().unwrap_or_else(|e| e.into_inner());
        state.1.clone().filter(|frame| frame.pixels.len() <= most)
    }

    /// Has this one to show until there is a newer one.
    pub fn starts_with(last: Option<Frame>) -> Self {
        Output(Mutex::new((false, last)))
    }

    pub fn show(&self, shows: bool) {
        let mut state = self.0.lock().unwrap_or_else(|e| e.into_inner());
        state.0 = shows;
        if let (true, Some(frame), Some(screen)) = (shows, &state.1, Screen::provided(Screen::VIDEO)) {
            screen.show(frame.clone());
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod here {
    use std::sync::atomic::{AtomicI64, Ordering};

    use kanisub_media::video::{
        Shown, Tellers,
        index::{Index, Indexes},
    };

    use super::*;

    /// Where what is known of a video waits for the next time.
    pub fn indexes() -> Option<Indexes> {
        Some(Indexes(crate::platform::caches()?.join("video-index")))
    }

    /// Counts the pictures of all videos.
    static STAMP: AtomicI64 = AtomicI64::new(0);

    pub struct Video(kanisub_media::Video);

    /// `exact` is the rate where it is known better than from the times.
    fn tellers(output: Arc<Output>, to: Sender<News>, exact: Option<Arc<Framerate>>) -> Tellers {
        let (known, lacking) = (to.clone(), to.clone());
        let mut last: Option<(Frame, i64)> = None;
        let picture = move |shown: Shown| {
            let is_same =
                last.as_ref().is_some_and(|(f, ticks)| Arc::ptr_eq(&f.pixels, &shown.pixels) && *ticks == shown.ticks);
            let stamp = match &last {
                Some((frame, _)) if is_same => frame.stamp,
                _ => STAMP.fetch_add(1, Ordering::Relaxed),
            };
            let Shown { width, height, pixels, milliseconds: time, subtitles: over, ticks } = shown;
            let frame = Frame { width, height, stamp, time, pixels, over };
            last = Some((frame.clone(), ticks));
            output.put(frame, &to);
        };
        let index = move |index: Arc<Index>| {
            let keyframes = Arc::new(index.keyframes());
            let rate = exact.clone().or_else(|| index.framerate().map(Arc::new));
            // One picture has no rate of its own.
            let rate = rate.unwrap_or_else(|| Known::at_first(None).rate);
            known.send(News::Known(Known { rate, count: index.times.len() as i32, keyframes, whole: index.whole }));
        };
        Tellers {
            picture: Box::new(picture),
            index: Box::new(index),
            lacking: Box::new(move |found| lacking.send(News::Lacking(found))),
        }
    }

    impl Video {
        /// Takes a moment: not for the interface's thread.
        pub fn open(
            place: &Place,
            kept: Option<Indexes>,
            output: Arc<Output>,
            to: Sender<News>,
        ) -> Result<Self, Error> {
            // The software decoder shows the same: for finding out what is
            // wrong with a graphics card.
            let hardware = std::env::var_os("KANISUB_SOFTWARE_VIDEO").is_none();
            kanisub_media::Video::open(place.path(), hardware, kept, tellers(output, to, None)).map(Video)
        }

        pub fn blank(blank: Blank, output: Arc<Output>, to: Sender<News>) -> Option<Self> {
            let rate = Framerate::rational(blank.rate.0, blank.rate.1, false).ok().map(Arc::new);
            Some(Video(kanisub_media::Video::blank(blank, tellers(output, to, rate))))
        }

        pub fn info(&self) -> &Info {
            self.0.info()
        }

        pub fn want(&self, want: Want) {
            self.0.want(want);
        }

        pub fn set_script(&self, script: Document) {
            self.0.set_script(script);
        }

        /// Fonts besides those of the computer and of the script.
        pub fn set_fonts(&self, fonts: Arc<Vec<Font>>) {
            self.0.set_fonts(fonts);
        }

        /// They are being read.
        pub fn await_fonts(&self) {
            self.0.await_fonts();
        }

        /// Other times for its pictures than those of the file.
        pub fn set_rate(&self, rate: Option<Arc<Framerate>>) {
            self.0.set_rate(rate);
        }
    }
}

#[cfg(target_arch = "wasm32")]
mod here {
    use super::*;

    /// There are none.
    pub enum Video {}
    pub enum Indexes {}

    pub fn indexes() -> Option<Indexes> {
        None
    }

    impl Video {
        pub fn open(_: &Place, _: Option<Indexes>, _: Arc<Output>, _: Sender<News>) -> Result<Self, Error> {
            Err(Error::NoPicture)
        }

        pub fn blank(_: Blank, _: Arc<Output>, _: Sender<News>) -> Option<Self> {
            None
        }

        pub fn info(&self) -> &Info {
            match *self {}
        }

        pub fn want(&self, _: Want) {}

        pub fn set_script(&self, _: Document) {}

        pub fn set_fonts(&self, _: Arc<Vec<Font>>) {}

        pub fn await_fonts(&self) {}

        pub fn set_rate(&self, _: Option<Arc<Framerate>>) {}
    }
}

pub use here::{Video, indexes};
