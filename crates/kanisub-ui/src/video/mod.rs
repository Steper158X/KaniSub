//! The picture: the open video, what is shown of it, and moving through it.

mod command;
mod panel;
mod zoom;

use std::{rc::Rc, sync::Arc};

use kanisub_core::{
    Selection, Span,
    timecodes::{Framerate, Rounding},
};
use kanisub_media::{
    Missing,
    subtitles::Lacking,
    video::{Blank, Error, Info, Want},
};
use nsh_core::{
    element::{ImageSrc, SignalEquals},
    prelude::*,
};

use self::zoom::Zoom;
pub use self::{
    command::{VideoCommand, missing},
    panel::video,
};
use crate::{
    editor::{Editor, Status},
    platform::{
        files::Place,
        media::Screen,
        video::{self as platform, Known, News, Output},
        work::{self, Receiver},
    },
    settings::kept,
};

/// An open video. It closes when this goes.
pub struct Loaded {
    pub place: Option<Place>,
    pub info: Info,
    video: platform::Video,
    output: Arc<Output>,
}

impl Drop for Loaded {
    fn drop(&mut self) {
        self.output.show(false);
    }
}

/// How far a file is on its way to being seen.
#[derive(Debug, Clone, PartialEq)]
pub enum Stage {
    Empty,
    Opening(String),
    Open,
    /// The file, and what is missing of FFmpeg.
    NeedsFfmpeg(String, Missing),
    NoPicture(String),
    /// The file and its codec.
    NoDecoder(String, String),
    Undecodable(String),
    Failed(String, String),
    /// The picture is there and what draws on it is not.
    NoSubtitles(Missing),
    /// Fonts the subtitles ask for, one after another.
    NoFonts(String),
}

/// How much of the window the video has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Size {
    Beside,
    /// Over its whole width, with the edit box below.
    Large,
    /// There is nothing else.
    Whole,
}

#[derive(Clone, Copy, PartialEq)]
pub struct Video {
    pub loaded: Signal<Option<Rc<Loaded>>>,
    pub stage: Signal<Stage>,
    /// Counts what was opened or closed: a file that was slow to open is not
    /// wanted any more once another one was.
    turn: Signal<u32>,
    pub known: Signal<Known>,
    /// What the subtitles ask for and is not here, or why there are none.
    pub lacking: Signal<Option<Result<Lacking, Missing>>>,
    pub size: Signal<Size>,
    /// The video goes to the line that becomes the active one.
    pub scroll: Signal<bool>,
    /// The next line that becomes the active one leaves the picture alone.
    pub stays: Signal<bool>,
    /// The blank video made last, in Aegisub's words for one.
    pub blank: Signal<String>,
    zoom: Signal<Zoom>,
    /// Of the panel, in pixels of the screen.
    room: Signal<zoom::Size>,
    /// The picture, where the host has no component of its own for it.
    image: Signal<Option<ImageSrc>>,
}

impl Video {
    pub fn new() -> Self {
        Video {
            loaded: signal_with(None, SignalEquals::Never),
            stage: signal(Stage::Empty),
            turn: signal(0),
            known: signal(Known::at_first(None)),
            lacking: signal(None),
            size: signal(Size::Beside),
            scroll: kept("video_scroll", true),
            stays: signal(false),
            blank: kept("blank_video", String::new()),
            zoom: signal(Zoom::default()),
            room: signal((0.0, 0.0)),
            image: signal_with(None, SignalEquals::Never),
        }
    }

    pub fn is_open(&self) -> bool {
        self.loaded.with(Option::is_some)
    }

    pub(crate) fn is_open_now(&self) -> bool {
        self.loaded.with_untracked(Option::is_some)
    }

    // --- Frames and times ---

    pub fn rate(&self) -> Arc<Framerate> {
        self.known.with(|known| known.rate.clone())
    }

    pub fn last_frame(&self) -> i32 {
        self.known.with(|known| known.count - 1).max(0)
    }

    /// The end of the last frame, in milliseconds. Zero without a video.
    pub fn length(&self) -> i32 {
        self.known.with(|known| if known.count > 0 { known.rate.time_at(known.count, Rounding::Exact) } else { 0 })
    }

    /// The frame shown at `ms`.
    pub fn frame_at(&self, ms: i32) -> i32 {
        self.known.with(|known| known.rate.frame_at(ms, Rounding::Exact)).clamp(0, self.last_frame())
    }

    /// When `frame` comes on the screen.
    pub fn time_of(&self, frame: i32) -> i32 {
        self.known.with(|known| known.rate.time_at(frame, Rounding::Exact)).max(0)
    }

    /// When a line has to start and end to show in `frame` alone.
    pub fn span_of(&self, frame: i32) -> Span {
        let at = |rounding| self.known.with(|known| known.rate.time_at(frame, rounding)).max(0);
        Span { start: at(Rounding::Start), end: at(Rounding::End) }
    }

    // --- Opening ---

    fn next_turn(&self) -> u32 {
        self.turn.update(|turn| *turn += 1);
        self.turn.get_untracked()
    }

    /// Opens a video and the sound in it. The one that is open stays until
    /// then.
    pub fn open(self, editor: Editor, place: Place) {
        editor.make_room(true);
        let turn = self.next_turn();
        let name = place.name();
        self.stage.set(Stage::Opening(name.clone()));
        let (to, mail) = work::mail();
        let output = Arc::new(Output::default());
        work::start(async move {
            let (from, out, kept) = (place.clone(), output.clone(), platform::indexes());
            let opened = work::run(move || platform::Video::open(&from, kept, out, to)).await;
            if self.turn.get_untracked() != turn {
                return;
            }
            let stage = match opened {
                Some(Ok(video)) => {
                    let old = self.loaded.with_untracked(|old| old.as_ref()?.place.clone());
                    let sounds = editor.audio.loaded.with_untracked(|sound| sound.as_ref()?.place.clone());
                    if old.is_some() && old == sounds {
                        editor.audio.close();
                    }
                    editor.audio.open_with_video(editor, place.clone());
                    let info = video.info().clone();
                    let known = Known::at_first(Some(&info));
                    return self.take(editor, Loaded { place: Some(place), info, video, output }, known, mail);
                }
                Some(Err(Error::NeedsFfmpeg(missing))) => Stage::NeedsFfmpeg(name, missing),
                Some(Err(Error::NoPicture)) => {
                    // It can still have a sound, and that is worth something.
                    editor.audio.open_with_video(editor, place);
                    Stage::NoPicture(name)
                }
                Some(Err(Error::NoDecoder(codec))) => Stage::NoDecoder(name, codec),
                Some(Err(Error::Undecodable)) => Stage::Undecodable(name),
                Some(Err(error)) => Stage::Failed(name, error.to_string()),
                None => Stage::Failed(name, "it stopped halfway".to_owned()),
            };
            log::warn!("{stage:?}");
            editor.status.set(Status::Video(stage.clone()));
            self.stage.set(if self.is_open_now() { Stage::Open } else { stage });
        });
    }

    /// A video of one colour, to time against and to see subtitles on.
    pub fn open_blank(self, editor: Editor, blank: Blank) {
        editor.make_room(true);
        self.next_turn();
        let (to, mail) = work::mail();
        let output = Arc::new(Output::default());
        let Some(video) = platform::Video::blank(blank, output.clone(), to) else { return };
        let info = video.info().clone();
        let known = Known { count: blank.count as i32, ..Known::at_first(Some(&info)) };
        self.take(editor, Loaded { place: None, info, video, output }, known, mail);
    }

    fn take(self, editor: Editor, loaded: Loaded, known: Known, mut mail: Receiver<News>) {
        editor.stop_playing();
        if let Some(old) = self.loaded.with_untracked(Clone::clone) {
            old.output.show(false);
        }
        loaded.output.show(true);
        let loaded = Rc::new(loaded);
        let this = Rc::downgrade(&loaded);
        batch(|| {
            self.loaded.set(Some(loaded));
            self.known.set(known);
            self.lacking.set(None);
            self.zoom.set(Zoom::default());
            self.stage.set(Stage::Open);
            editor.time.set(0);
        });
        work::start(async move {
            while let Some(news) = mail.next().await {
                if this.strong_count() == 0 {
                    break;
                }
                match news {
                    // Until all of it is read, what the file says of itself is
                    // nearer than what was read so far.
                    News::Known(new) if !new.whole => self.known.update(|known| known.keyframes = new.keyframes),
                    News::Known(new) => self.known.set(new),
                    News::Lacking(found) => self.tell_lacking(editor, found),
                    News::Picture(frame) => {
                        self.image.set(Some(ImageSrc::rgba(frame.width as u32, frame.height as u32, frame)));
                    }
                }
            }
        });
    }

    fn tell_lacking(&self, editor: Editor, found: Result<Lacking, Missing>) {
        let stage = match &found {
            Err(missing) => Some(Stage::NoSubtitles(missing.clone())),
            Ok(lacking) if !lacking.fonts.is_empty() => Some(Stage::NoFonts(lacking.fonts.join(", "))),
            Ok(_) => None,
        };
        // Once for the same fonts: characters come one by one.
        let fonts = |of: &Result<Lacking, Missing>| of.as_ref().ok().map(|lacking| lacking.fonts.clone());
        let is_new = self.lacking.with_untracked(|old| old.as_ref().map(fonts) != Some(fonts(&found)));
        if let Some(stage) = stage.filter(|_| is_new) {
            log::warn!("{stage:?}");
            editor.status.set(Status::Video(stage));
        }
        self.lacking.set(Some(found));
    }

    pub fn close(self, editor: Editor) {
        self.next_turn();
        editor.stop_playing();
        batch(|| {
            self.loaded.set(None);
            self.known.set(Known::at_first(None));
            self.lacking.set(None);
            self.image.set(None);
            self.stage.set(Stage::Empty);
            self.size.set(Size::Beside);
            editor.time.set(0);
            editor.by_frame.set(false);
        });
        if let Some(screen) = Screen::provided(Screen::VIDEO) {
            screen.clear();
        }
    }

    // --- Following ---

    /// Asks for the picture of the time and for the subtitles of the script,
    /// and goes where the active line is.
    pub fn follow(self, editor: Editor) {
        let want = computed(move || {
            let ms = editor.time.get();
            // The number is exact, also where a file of times says other ones;
            // the numbers are known once the file is read.
            if self.known.with(|known| known.whole) {
                Want::Number(self.frame_at(ms).max(0) as u32)
            } else {
                Want::At(ms)
            }
        });
        effect(move || {
            let want = want.get();
            self.loaded.with(|loaded| {
                if let Some(loaded) = loaded {
                    loaded.video.want(want);
                }
            });
        });
        effect(move || {
            self.loaded.with(|loaded| {
                if let Some(loaded) = loaded {
                    loaded.video.set_script(editor.with_document(Clone::clone));
                }
            });
        });
        let line = computed(move || (editor.opened.get(), editor.selection.with(Selection::active)));
        let before = std::cell::Cell::new(None);
        effect(move || {
            let now = line.get();
            let old = before.replace(Some(now));
            // Not for a script that was just opened, and not away from what is
            // played.
            let stays = self.stays.get_untracked();
            self.stays.set(false);
            let is_other = !stays && old.is_some_and(|old| old.0 == now.0 && old.1 != now.1);
            if is_other
                && untracked(|| !editor.is_translating() && self.scroll.get())
                && self.is_open_now()
                && !editor.playing.get_untracked()
                && let Some((span, _)) = untracked(|| editor.active_line())
                // One without times yet is nowhere.
                && span.end > 0
            {
                let rate = untracked(|| self.rate());
                editor.seek_frame(rate.frame_at(span.start, Rounding::Start));
            }
        });
    }

    // --- Zooming ---

    /// Of the shown picture, in pixels of the screen at 100 %.
    fn picture_size(&self) -> zoom::Size {
        let of = |loaded: &Rc<Loaded>| {
            let info = &loaded.info;
            (info.width as f64 * info.shape, info.height as f64)
        };
        self.loaded.with(|loaded| loaded.as_ref().map(of)).unwrap_or((16.0, 9.0))
    }

    fn change_zoom(&self, percent: impl FnOnce(Zoom, zoom::Size, zoom::Size) -> Option<f64>, at: Option<zoom::Size>) {
        let (picture, room) = untracked(|| (self.picture_size(), self.room.get()));
        let at = at.unwrap_or((room.0 / 2.0, room.1 / 2.0));
        self.zoom.update(|zoom| *zoom = zoom.at(percent(*zoom, picture, room), at, picture, room));
    }

    /// `at` stays where it is in the panel; without one, the middle does.
    fn zoom_by(&self, steps: i32, at: Option<zoom::Size>) {
        self.change_zoom(|zoom, picture, room| Some(zoom.step(steps, picture, room)), at);
    }

    fn zoom_to(&self, percent: Option<f64>, at: Option<zoom::Size>) {
        self.change_zoom(|_, _, _| percent, at);
    }

    fn pan(&self, by: zoom::Size) {
        let (picture, room) = untracked(|| (self.picture_size(), self.room.get()));
        self.zoom.update(|zoom| *zoom = zoom.moved(by, picture, room));
    }
}

/// How a blank video is kept for the next time, in Aegisub's words for one.
pub mod blank {
    use kanisub_media::video::Blank;

    /// What Aegisub offers at first.
    pub const FIRST: Blank =
        Blank { width: 1280, height: 720, rate: (24000, 1001), count: 40_000, colour: [47, 163, 254], squares: false };
    /// Longer than any film, and still a list that fits in memory.
    pub const MOST: usize = 5_000_000;

    /// `23.976`, `25` or `30000/1001`.
    pub fn rate(text: &str) -> Option<(i64, i64)> {
        let text = text.trim();
        let (num, den) = if let Some((num, den)) = text.split_once('/') {
            (num.trim().parse().ok()?, den.trim().parse().ok()?)
        } else {
            let fps: f64 = text.replace(',', ".").parse().ok()?;
            // What is written short for a rate of television.
            let whole = fps.ceil();
            let is_short = whole != fps && (whole * 1000.0 / 1001.0 - fps).abs() < 0.005;
            if is_short { (whole as i64 * 1000, 1001) } else { ((fps * 1000.0).round() as i64, 1000) }
        };
        (num > 0 && den > 0 && num <= 1_000_000_000 && num / den <= 1000).then(|| {
            let (mut a, mut b) = (num, den);
            while b != 0 {
                (a, b) = (b, a % b);
            }
            (num / a, den / a)
        })
    }

    /// The rate as the user would write it.
    pub fn rate_text((num, den): (i64, i64)) -> String {
        let text = format!("{:.3}", num as f64 / den as f64);
        text.trim_end_matches('0').trim_end_matches('.').to_owned()
    }

    pub fn write(blank: Blank) -> String {
        let ([r, g, b], (num, den)) = (blank.colour, blank.rate);
        let squares = if blank.squares { "c" } else { "" };
        format!("?dummy:{num}/{den}:{}:{}:{}:{r}:{g}:{b}:{squares}", blank.count, blank.width, blank.height)
    }

    pub fn read(text: &str) -> Option<Blank> {
        let mut parts = text.strip_prefix("?dummy:")?.split(':');
        let rate = rate(parts.next()?)?;
        let mut number = || parts.next()?.trim().parse::<usize>().ok();
        let (count, width, height) = (number()?, number()?, number()?);
        let mut part = || Some(number()?.min(255) as u8);
        let colour = [part()?, part()?, part()?];
        let squares = parts.next().is_some_and(|part| part.starts_with('c'));
        let is_possible = (1..=MOST).contains(&count) && size(width) == width && size(height) == height;
        is_possible.then_some(Blank { width, height, rate, count, colour, squares })
    }

    /// A width or a height that can be shown.
    pub fn size(wanted: usize) -> usize {
        wanted.clamp(16, 7680)
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn rates_are_read_as_people_write_them() {
            let read = ["23.976", "24", "29.97", "25", "30000/1001", "59,94", "12.5"].map(rate);
            let are = [(24000, 1001), (24, 1), (30000, 1001), (25, 1), (30000, 1001), (60000, 1001), (25, 2)];
            assert_eq!(read, are.map(Some));
            assert_eq!(["", "0", "-5", "1/0", "abc", "5000"].map(rate), [None; 6]);
            assert_eq!([(24000, 1001), (25, 1), (25, 2)].map(rate_text), ["23.976", "25", "12.5"]);
        }

        #[test]
        fn it_is_written_as_aegisub_writes_it() {
            assert_eq!(write(FIRST), "?dummy:24000/1001:40000:1280:720:47:163:254:");
            assert_eq!(read(&write(FIRST)), Some(FIRST));
            let written = "?dummy:23.976000:40000:640:480:0:0:0:c";
            assert_eq!(read(written).map(|b| (b.rate, b.width, b.squares)), Some(((24000, 1001), 640, true)));
            assert_eq!(read("?dummy:25:0:640:480:0:0:0:"), None);
            assert_eq!(read("video.mkv"), None);
        }
    }
}
