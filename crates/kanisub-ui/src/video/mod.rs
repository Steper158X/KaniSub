//! The picture: the open video, what is shown of it, and moving through it.

mod command;
mod panel;
mod tables;
mod visual;
mod zoom;

use std::{cell::RefCell, rc::Rc, sync::Arc};

use kanisub_core::{
    Document, Format, Selection, Span,
    timecodes::{Framerate, Rounding},
    visual::{Frame, at},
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
    tables::{EXTENSIONS as TABLES, Table, TableKind},
    visual::{Visual, VisualCommand, help as visual_help},
};
use crate::{
    editor::{Editor, Status, Why},
    platform::{
        files::Place,
        media::{Frame as Shot, Screen},
        video::{self as platform, Known, News, Output},
        work::{self, Receiver},
    },
    settings::{Kept, kept},
};

/// An open video. It closes when this goes.
pub struct Loaded {
    pub place: Option<Place>,
    pub info: Info,
    /// How it was made up, without a file.
    pub blank: Option<Blank>,
    /// What makes the pictures. Not in a tab that nobody sees.
    works: RefCell<Option<Works>>,
    /// The picture shown last, for the moment until there is one again.
    last: RefCell<Option<Shot>>,
}

struct Works {
    video: platform::Video,
    output: Arc<Output>,
}

impl Drop for Works {
    fn drop(&mut self) {
        self.output.show(false);
    }
}

/// So large may a picture be that waits in a tab in the background, in bytes:
/// one of 1920 × 1080.
const MOST: usize = 1920 * 1080 * 4;

impl Loaded {
    fn new(place: Option<Place>, blank: Option<Blank>, video: platform::Video, output: Arc<Output>) -> Self {
        let info = video.info().clone();
        Loaded { place, info, blank, works: RefCell::new(Some(Works { video, output })), last: RefCell::default() }
    }

    fn with(&self, tell: impl FnOnce(&platform::Video)) {
        if let Some(works) = &*self.works.borrow() {
            tell(&works.video);
        }
    }

    fn shows(&self, shows: bool) {
        if let Some(works) = &*self.works.borrow() {
            works.output.show(shows);
        }
    }

    /// Whether these are its pictures.
    fn is_from(&self, output: &Arc<Output>) -> bool {
        self.works.borrow().as_ref().is_some_and(|works| Arc::ptr_eq(&works.output, output))
    }

    /// Whether it has a decoder now.
    pub fn is_awake(&self) -> bool {
        self.works.borrow().is_some()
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
    Failed(String, Why),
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
    /// Files that say when the frames are, and where scenes begin, better than
    /// the video does.
    pub timecodes: Signal<Option<Table<Framerate>>>,
    pub keyframe_file: Signal<Option<Table<Vec<i32>>>>,
    /// Whether each of the three goes into the open script when it is saved,
    /// or that there is none: not what was opened for another script.
    pub is_linked: Signal<bool>,
    pub are_timecodes_linked: Signal<bool>,
    pub are_keyframes_linked: Signal<bool>,
    /// The frame to show first, and the time it was thought to be at before
    /// the file was read to its end.
    arrives: Signal<Option<(i32, i32)>>,
    /// The script and the two shapes the user leaves as they are.
    pub(crate) left_apart: Signal<Option<Shapes>>,
    /// What the subtitles ask for and is not here, or why there are none.
    pub lacking: Signal<Option<Result<Lacking, Missing>>>,
    pub size: Signal<Size>,
    /// The video goes to the line that becomes the active one.
    pub scroll: Kept<bool>,
    /// The next line that becomes the active one leaves the picture alone.
    pub stays: Signal<bool>,
    /// The blank video made last, as scripts name one.
    pub blank: Kept<String>,
    /// A video brings its sound.
    pub with_sound: Kept<bool>,
    /// The slider shows where scenes begin.
    pub slider_keyframes: Kept<bool>,
    /// The frames of a long step.
    pub step: Kept<u32>,
    zoom: Signal<Zoom>,
    /// Of the panel, in pixels of the screen.
    room: Signal<zoom::Size>,
    /// The tools on the picture.
    pub visual: Visual,
    /// The picture, where the host has no component of its own for it.
    image: Signal<Option<ImageSrc>>,
    /// The script and its line that the video went to last.
    went: Signal<Option<(u32, usize)>>,
}

impl Video {
    pub fn new() -> Self {
        Video {
            loaded: signal_with(None, SignalEquals::Never),
            stage: signal(Stage::Empty),
            turn: signal(0),
            known: signal(Known::at_first(None)),
            timecodes: signal_with(None, SignalEquals::Never),
            keyframe_file: signal_with(None, SignalEquals::Never),
            is_linked: signal(false),
            are_timecodes_linked: signal(false),
            are_keyframes_linked: signal(false),
            arrives: signal(None),
            left_apart: signal(None),
            lacking: signal(None),
            size: signal(Size::Beside),
            scroll: kept("video_scroll", true),
            stays: signal(false),
            blank: kept("blank_video", String::new()),
            with_sound: kept("video_sound", true),
            slider_keyframes: kept("slider_keyframes", true),
            step: kept("video_step", 10),
            zoom: signal(Zoom::default()),
            room: signal((0.0, 0.0)),
            visual: Visual::new(),
            image: signal_with(None, SignalEquals::Never),
            went: signal(None),
        }
    }

    pub fn is_open(&self) -> bool {
        self.loaded.with(Option::is_some)
    }

    /// Of its pictures, as they are in the file.
    pub fn size(&self) -> Option<(usize, usize)> {
        self.loaded.with(|loaded| loaded.as_ref().map(|loaded| (loaded.info.width, loaded.info.height)))
    }

    pub(crate) fn is_open_now(&self) -> bool {
        self.loaded.with_untracked(Option::is_some)
    }

    // --- Frames and times ---

    pub fn rate(&self) -> Arc<Framerate> {
        let own = self.timecodes.with(|file| file.as_ref().map(|file| file.what.clone()));
        own.unwrap_or_else(|| self.known.with(|known| known.rate.clone()))
    }

    /// Whether frames have times at all.
    pub fn has_rate(&self) -> bool {
        self.is_open() || self.timecodes.with(Option::is_some)
    }

    /// Where scenes begin, as far as that is known.
    pub fn keyframes(&self) -> Arc<Vec<i32>> {
        let own = self.keyframe_file.with(|file| file.as_ref().map(|file| file.what.clone()));
        own.unwrap_or_else(|| self.known.with(|known| known.keyframes.clone()))
    }

    pub fn last_frame(&self) -> i32 {
        self.known.with(|known| known.count - 1).max(0)
    }

    /// The end of the last frame, in milliseconds. Zero without a video.
    pub fn length(&self) -> i32 {
        let count = self.known.with(|known| known.count);
        if count > 0 { self.rate().time_at(count, Rounding::Exact) } else { 0 }
    }

    /// The frame shown at `ms`.
    pub fn frame_at(&self, ms: i32) -> i32 {
        self.rate().frame_at(ms, Rounding::Exact).clamp(0, self.last_frame())
    }

    /// When `frame` comes on the screen.
    pub fn time_of(&self, frame: i32) -> i32 {
        self.rate().time_at(frame, Rounding::Exact).max(0)
    }

    /// When a line has to start and end to show in `frame` alone.
    pub fn span_of(&self, frame: i32) -> Span {
        kanisub_core::scenes::span_of(&self.rate(), frame..frame + 1)
    }

    // --- Opening ---

    fn next_turn(&self) -> u32 {
        self.turn.update(|turn| *turn += 1);
        self.turn.get_untracked()
    }

    /// Opens a video and the sound in it. The one that is open stays until
    /// then.
    pub fn open(self, editor: Editor, place: Place) {
        work::start(async move {
            self.load(editor, place, 0, self.with_sound.get_untracked()).await;
        });
    }

    /// Opens a video at one of its frames, with the sound in it or without.
    /// Whether it is open now.
    pub async fn load(self, editor: Editor, place: Place, frame: i32, with_sound: bool) -> bool {
        editor.make_room(true);
        let turn = self.next_turn();
        let name = place.name();
        self.stage.set(Stage::Opening(name.clone()));
        let (to, mail) = work::mail();
        let output = Arc::new(Output::default());
        let (from, out, kept) = (place.clone(), output.clone(), platform::indexes());
        let opened = work::run(move || platform::Video::open(&from, kept, out, to)).await;
        if self.turn.get_untracked() != turn {
            return false;
        }
        let stage = match opened {
            Some(Ok(video)) => {
                let old = self.loaded.with_untracked(|old| old.as_ref()?.place.clone());
                let sounds = editor.audio.loaded.with_untracked(|sound| sound.as_ref()?.place.clone());
                if old.is_some() && old == sounds {
                    editor.audio.close();
                }
                if with_sound {
                    editor.audio.open_with_video(editor, place.clone());
                }
                let known = Known::at_first(Some(video.info()));
                self.take(editor, Loaded::new(Some(place), None, video, output), known, mail);
                self.arrive(editor, frame);
                return true;
            }
            Some(Err(Error::NeedsFfmpeg(missing))) => Stage::NeedsFfmpeg(name, missing),
            Some(Err(Error::NoPicture)) => {
                // It can still have a sound, and that is worth something.
                if with_sound {
                    editor.audio.open_with_video(editor, place);
                }
                Stage::NoPicture(name)
            }
            Some(Err(Error::NoDecoder(codec))) => Stage::NoDecoder(name, codec),
            Some(Err(Error::Undecodable)) => Stage::Undecodable(name),
            Some(Err(error)) => Stage::Failed(name, error.to_string().into()),
            None => Stage::Failed(name, Why::Halfway),
        };
        log::warn!("{stage:?}");
        editor.status.set(Status::Video(stage.clone()));
        self.stage.set(if self.is_open_now() { Stage::Open } else { stage });
        false
    }

    /// Shows `frame` of a video that was just opened. Which one that is may
    /// be known only once the file is read.
    pub(crate) fn arrive(&self, editor: Editor, frame: i32) {
        if frame > 0 {
            editor.seek_frame(frame);
            let is_certain = self.known.with_untracked(|known| known.whole);
            self.arrives.set((!is_certain).then(|| (frame, editor.time.get_untracked())));
        }
    }

    /// A video of one colour, to time against and to see subtitles on.
    pub fn open_blank(self, editor: Editor, blank: Blank) {
        editor.make_room(true);
        self.next_turn();
        let (to, mail) = work::mail();
        let output = Arc::new(Output::default());
        let Some(video) = platform::Video::blank(blank, output.clone(), to) else { return };
        let known = Known { count: blank.count as i32, ..Known::at_first(Some(video.info())) };
        self.take(editor, Loaded::new(None, Some(blank), video, output), known, mail);
    }

    fn take(self, editor: Editor, loaded: Loaded, known: Known, mail: Receiver<News>) {
        editor.stop_playing();
        if let Some(old) = self.loaded.with_untracked(Clone::clone) {
            old.shows(false);
        }
        let place = loaded.place.clone();
        let loaded = Rc::new(loaded);
        self.hear(editor, &loaded, mail);
        batch(|| {
            editor.carried.follow_video(editor, place.as_ref());
            self.loaded.set(Some(loaded));
            self.known.set(known);
            self.lacking.set(None);
            self.zoom.set(Zoom::default());
            self.stage.set(Stage::Open);
            self.arrives.set(None);
            self.forget_tables();
            self.is_linked.set(true);
            editor.time.set(0);
        });
        if !editor.is_in_view_now() {
            // The user went to another tab before it was open.
            self.rest(editor);
        }
    }

    /// Shows the pictures and learns what is found out about them, until
    /// others take their place.
    fn hear(self, editor: Editor, loaded: &Rc<Loaded>, mut mail: Receiver<News>) {
        let Some(output) = loaded.works.borrow().as_ref().map(|works| works.output.clone()) else { return };
        if editor.is_in_view_now() {
            output.show(true);
        }
        let this = Rc::downgrade(loaded);
        work::start(async move {
            while let Some(news) = mail.next().await {
                if !this.upgrade().is_some_and(|loaded| loaded.is_from(&output)) {
                    break;
                }
                match news {
                    // What is known already is all there is to know.
                    News::Known(new) if !new.whole && self.known.with_untracked(|known| known.whole) => {}
                    // Until all of it is read, what the file says of itself is
                    // nearer than what was read so far.
                    News::Known(new) if !new.whole => self.known.update(|known| known.keyframes = new.keyframes),
                    News::Known(new) => {
                        self.known.set(new);
                        // Unless the user went elsewhere meanwhile.
                        let arrives = self.arrives.get_untracked();
                        self.arrives.set(None);
                        if let Some((frame, time)) = arrives
                            && editor.time.get_untracked() == time
                        {
                            editor.seek_frame(frame);
                        }
                    }
                    News::Lacking(found) => self.tell_lacking(editor, found),
                    News::Picture(frame) => {
                        self.image.set(Some(ImageSrc::rgba(frame.width as u32, frame.height as u32, frame)));
                    }
                }
            }
        });
    }

    /// Lets go of the decoder and its pictures while nobody sees them. What
    /// is known of the file stays.
    pub(crate) fn rest(self, editor: Editor) {
        let Some(loaded) = self.loaded.get_untracked() else { return };
        let Some(works) = loaded.works.take() else { return };
        *loaded.last.borrow_mut() = works.output.last(MOST);
        drop(works);
        self.image.set(None);
        if editor.is_in_view_now()
            && let Some(screen) = Screen::provided(Screen::VIDEO)
        {
            screen.clear();
        }
    }

    /// Opens the file again where it was left.
    pub(crate) fn wake(self, editor: Editor) {
        let Some(loaded) = self.loaded.get_untracked().filter(|loaded| !loaded.is_awake()) else { return };
        let turn = self.turn.get_untracked();
        let last = loaded.last.take();
        if let (Some(last), Some(screen)) = (&last, Screen::provided(Screen::VIDEO)) {
            screen.show(last.clone());
        }
        let output = Arc::new(Output::starts_with(last));
        let (to, mail) = work::mail();
        work::start(async move {
            // Only this thread knows where they are kept.
            let kept = platform::indexes();
            let (place, blank, out) = (loaded.place.clone(), loaded.blank, output.clone());
            let opened = work::run(move || match (place, blank) {
                (Some(place), _) => platform::Video::open(&place, kept, out, to),
                (None, Some(blank)) => platform::Video::blank(blank, out, to).ok_or(Error::NoPicture),
                (None, None) => Err(Error::NoPicture),
            })
            .await;
            // Another one was opened, or the user is elsewhere again.
            if self.turn.get_untracked() != turn || loaded.is_awake() {
                return;
            }
            let video = match opened {
                Some(Ok(video)) => video,
                failed => {
                    let why = match failed {
                        Some(Err(error)) => error.to_string().into(),
                        _ => Why::Halfway,
                    };
                    let stage = Stage::Failed(loaded.name(), why);
                    log::warn!("{stage:?}");
                    editor.status.set(Status::Video(stage));
                    return;
                }
            };
            if !editor.is_in_view_now() {
                *loaded.last.borrow_mut() = output.last(MOST);
                return;
            }
            *loaded.works.borrow_mut() = Some(Works { video, output });
            self.hear(editor, &loaded, mail);
            // Whoever follows it tells it again what it has to show.
            self.loaded.set(Some(loaded));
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
            editor.carried.follow_video(editor, None);
            self.loaded.set(None);
            self.known.set(Known::at_first(None));
            self.lacking.set(None);
            self.image.set(None);
            self.stage.set(Stage::Empty);
            self.forget_tables();
            self.is_linked.set(true);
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
                    loaded.with(|video| video.want(want));
                }
            });
        });
        effect(move || {
            self.loaded.with(|loaded| {
                if let Some(loaded) = loaded {
                    let script = editor.shown_script();
                    loaded.with(|video| video.set_script(script));
                }
            });
        });
        effect(move || {
            let fonts = editor.carried.fonts();
            self.loaded.with(|loaded| {
                if let Some(loaded) = loaded {
                    loaded.with(|video| match &fonts {
                        Some(fonts) => video.set_fonts(fonts.clone()),
                        None => video.await_fonts(),
                    });
                }
            });
        });
        effect(move || {
            let rate = self.timecodes.with(|file| file.as_ref().map(|file| file.what.clone()));
            self.loaded.with(|loaded| {
                if let Some(loaded) = loaded {
                    loaded.with(|video| video.set_rate(rate));
                }
            });
        });
        let line = computed(move || (editor.opened.get(), editor.selection.with(Selection::active)));
        // Not a cell of its own: the panel is made anew when the tab comes into
        // view, and the video stays where it was.
        effect(move || {
            let now = line.get();
            let old = self.went.get_untracked();
            self.went.set(Some(now));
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

    // --- The shape of the script ---

    /// The size of the open script and of the video, where a picture of the
    /// one is not as wide as one of the other: subtitles are then not where,
    /// or as wide, as they were meant to be.
    pub fn apart(&self, editor: Editor) -> Option<Shapes> {
        let has_size =
            |file: &crate::scripts::File| !matches!(Format::of(&file.name), Some(Format::Srt | Format::Text));
        // A blank video is whatever shape it was made.
        let video = self.loaded.with(|loaded| {
            let info = &loaded.as_ref().filter(|loaded| loaded.place.is_some())?.info;
            Some(((info.width as f64 * info.shape).round() as i32, info.height as i32))
        })?;
        let script = editor.file.with(has_size).then(|| editor.with_document(script_size))?;
        let shapes = Shapes { opened: editor.opened.get(), script, video };
        let (own, other) = (shape(script), shape(video));
        ((own - other).abs() / other > 0.01 && self.left_apart.get() != Some(shapes)).then_some(shapes)
    }

    /// What the open script is written for.
    pub fn script_size(&self, editor: Editor) -> (i32, i32) {
        editor.with_document(script_size)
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

    /// Where the picture is in the panel, in pixels of the screen.
    fn area(&self) -> zoom::Area {
        self.zoom.get().area(self.picture_size(), self.room.get())
    }

    /// The same for the tools on it: how places there are places of the
    /// script.
    pub(crate) fn frame(&self, editor: Editor) -> Frame {
        let (area, room, script) = (self.area(), self.room.get(), self.script_size(editor));
        Frame {
            start: at(area.left as f32, area.top as f32),
            size: at(area.width.max(1.0) as f32, area.height.max(1.0) as f32),
            script: at(script.0 as f32, script.1 as f32),
            panel: at(room.0 as f32, room.1 as f32),
            density: pixel_ratio(),
        }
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

/// The size a script is written for, and that of the video under it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shapes {
    opened: u32,
    pub script: (i32, i32),
    pub video: (i32, i32),
}

impl Shapes {
    /// As wide as the video and as high as before: texts keep their size.
    pub fn mended(&self) -> (i32, i32) {
        ((f64::from(self.script.1) * shape(self.video)).round() as i32, self.script.1)
    }
}

fn shape((width, height): (i32, i32)) -> f64 {
    f64::from(width) / f64::from(height.max(1))
}

/// The size a script says it is written for, or what every program takes it
/// for when it does not say.
fn script_size(script: &Document) -> (i32, i32) {
    let side = |key| script.value("Script Info", key).and_then(|value| value.parse().ok()).filter(|side| *side > 0);
    match (side("PlayResX"), side("PlayResY")) {
        (Some(x), Some(y)) => (x, y),
        (Some(x), None) => (x, (x * 3 / 4).max(1)),
        (None, Some(y)) => (y * 4 / 3, y),
        (None, None) => (384, 288),
    }
}

/// How a blank video is written in a script, and kept for the next time.
pub mod blank {
    use kanisub_media::video::Blank;

    /// What is offered at first.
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
        fn it_is_written_as_scripts_name_one() {
            assert_eq!(write(FIRST), "?dummy:24000/1001:40000:1280:720:47:163:254:");
            assert_eq!(read(&write(FIRST)), Some(FIRST));
            let written = "?dummy:23.976000:40000:640:480:0:0:0:c";
            assert_eq!(read(written).map(|b| (b.rate, b.width, b.squares)), Some(((24000, 1001), 640, true)));
            assert_eq!(read("?dummy:25:0:640:480:0:0:0:"), None);
            assert_eq!(read("video.mkv"), None);
        }
    }
}
