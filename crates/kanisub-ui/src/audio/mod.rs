//! Sound: the open file, playing it, and setting when lines start and end
//! against it.

mod command;
mod help;
mod karaoke;
mod paint;
mod panel;

use std::{
    cell::{Cell, RefCell},
    ops::Range,
    rc::Rc,
    sync::Arc,
    time::Duration,
};

use kanisub_core::{
    Karaoke, Sight, Span, Timing,
    timecodes::Rounding,
    timing::{Around, End, Others},
};
use kanisub_media::{Error, Made, Missing, Sound, Spectrum, Track, Wave};
use nsh_core::{element::SignalEquals, prelude::*};

pub use self::{command::AudioCommand, help::help as karaoke_help, karaoke::ROW as SYLLABLES, panel::audio};
use crate::{
    editor::{Editor, Status, Why},
    platform::{files::Place, sound, work},
    settings::{Kept, kept},
    theme::Scheme,
};

/// What the user chose about sound, kept for the next launch.
#[derive(Clone, Copy, PartialEq)]
pub struct Options {
    /// What is moved goes into the script at once.
    pub commit: Kept<bool>,
    /// A commit goes on to the next line.
    pub next: Kept<bool>,
    /// The display goes where the active line is.
    pub scroll: Kept<bool>,
    pub spectrum: Kept<bool>,
    /// The volume follows the height of the wave.
    pub link: Kept<bool>,
    /// The display takes the keyboard when the pointer comes over it.
    pub focus: Kept<bool>,
    /// The wheel zooms, and scrolls with Ctrl.
    pub wheel_zooms: Kept<bool>,
    /// Marks stop at others; with Shift the other way around.
    pub snap: Kept<bool>,
    pub others: Kept<u32>,
    /// How near the pointer has to be, in points: to a mark to take it, and a
    /// mark to another one to stop there.
    pub near: Kept<u32>,
    /// The colours of the two displays.
    pub spectrum_colours: Kept<Scheme>,
    pub waveform_colours: Kept<Scheme>,
    /// Scenes of the video begin with a mark, and marks of lines stop there.
    pub keyframes: Kept<bool>,
    /// The same while syllables are timed.
    pub karaoke_keyframes: Kept<bool>,
    pub zoom: Kept<i32>,
    /// Both from 1 to 100; 50 is as it is.
    pub tall: Kept<u32>,
    pub loud: Kept<u32>,
    pub lead_in: Kept<i32>,
    pub lead_out: Kept<i32>,
}

impl Options {
    fn load() -> Self {
        Options {
            commit: kept("audio_commit", false),
            next: kept("audio_next", true),
            scroll: kept("audio_scroll", true),
            spectrum: kept("audio_spectrum", true),
            link: kept("audio_link", true),
            focus: kept("audio_focus", false),
            wheel_zooms: kept("audio_wheel_zooms", false),
            snap: kept("audio_snap", true),
            others: kept("audio_others", 3),
            near: kept("audio_near", 8),
            spectrum_colours: kept("audio_spectrum_colours", Scheme::Blue),
            waveform_colours: kept("audio_waveform_colours", Scheme::Green),
            keyframes: kept("audio_keyframes", true),
            karaoke_keyframes: kept("audio_karaoke_keyframes", true),
            zoom: kept("audio_zoom", 0),
            tall: kept("audio_height", 50),
            loud: kept("audio_volume", 50),
            lead_in: kept("audio_lead_in", 100),
            lead_out: kept("audio_lead_out", 350),
        }
    }

    pub fn others(&self) -> Others {
        Others::EACH.get(self.others.get() as usize).copied().unwrap_or_default()
    }

    /// The colours of what shows.
    fn colours(&self) -> Scheme {
        if self.spectrum.get() { self.spectrum_colours.get() } else { self.waveform_colours.get() }
    }

    /// How much a slider's value makes of the sound.
    fn strength(value: u32) -> f32 {
        (value.clamp(1, 100) as f32 / 50.0).powi(3)
    }
}

/// What is played beside a line's ends, in milliseconds.
const BESIDE: i32 = 500;

/// An open sound and what works on it. All of it stops when it goes.
pub struct Loaded {
    pub place: Option<Place>,
    /// How it was made up, without a file.
    pub made: Option<Made>,
    pub sound: Arc<Sound>,
    /// What is drawn of all of it. A tab in the background keeps it: see
    /// [`PEAKS`].
    wave: RefCell<Option<Rc<Wave>>>,
    /// What draws and plays it. Not in a tab that nobody sees.
    works: RefCell<Option<Rc<Works>>>,
    /// All of it was read, and what follows from that is done.
    settled: Cell<bool>,
}

pub struct Works {
    pub spectrum: Spectrum,
    pub player: sound::Player,
}

/// So much of the peaks of sounds waits in tabs in the background, in bytes:
/// about a day's work of episodes. What was seen longest ago goes first, and
/// comes back from the disk.
const PEAKS: usize = 96 << 20;

/// The sounds that wait in the background, the last one last.
fn resting() -> &'static std::thread::LocalKey<RefCell<Vec<std::rc::Weak<Loaded>>>> {
    thread_local! {
        static RESTING: RefCell<Vec<std::rc::Weak<Loaded>>> = const { RefCell::new(Vec::new()) };
    }
    &RESTING
}

/// Lets go of the peaks of those that were not looked at for the longest
/// time, down to `most` bytes.
fn keep_peaks(most: usize) {
    resting().with_borrow_mut(|all| {
        all.retain(|one| one.upgrade().is_some_and(|loaded| !loaded.is_awake()));
        let mut sum = 0;
        for loaded in all.iter().rev().filter_map(std::rc::Weak::upgrade) {
            // One that is still being read is not on the disk either.
            let Some(size) = loaded.wave().filter(|wave| wave.whole()).map(|wave| wave.bytes()) else { continue };
            sum += size;
            if sum > most {
                loaded.wave.take();
            }
        }
    });
}

impl Loaded {
    pub fn wave(&self) -> Option<Rc<Wave>> {
        self.wave.borrow().clone()
    }

    pub fn works(&self) -> Option<Rc<Works>> {
        self.works.borrow().clone()
    }

    pub fn is_awake(&self) -> bool {
        self.works.borrow().is_some()
    }

    fn sample(&self, ms: i32) -> i64 {
        (i64::from(ms) * i64::from(self.sound.rate()) + 999) / 1000
    }

    fn ms(&self, sample: i64) -> i32 {
        (sample * 1000 / i64::from(self.sound.rate())) as i32
    }

    fn length(&self) -> i32 {
        self.sound.milliseconds().min(i32::MAX as u64) as i32
    }
}

/// How far a file is on its way to being heard.
#[derive(Debug, Clone, PartialEq)]
pub enum Stage {
    Empty,
    Opening(String),
    Open,
    /// The file, and what is missing of FFmpeg.
    NeedsFfmpeg(String, Missing),
    /// It has no sound.
    Silent(String),
    Failed(String, Why),
    /// The machine cannot play it now.
    NoOutput(String),
}

impl Stage {
    /// What to tell about it.
    pub fn text(&self) -> String {
        match self.clone() {
            Stage::Empty | Stage::Open => String::new(),
            Stage::Opening(name) => t!("status.loading", name = name),
            Stage::NeedsFfmpeg(name, missing) => {
                t!("audio.needs_ffmpeg", name = name, missing = crate::video::missing(missing))
            }
            Stage::Silent(name) => t!("audio.silent", name = name),
            Stage::Failed(name, why) => t!("audio.failed", name = name, error = why.text()),
            Stage::NoOutput(error) => t!("audio.no_output", error = error),
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub struct Audio {
    pub options: Options,
    pub loaded: Signal<Option<Rc<Loaded>>>,
    pub stage: Signal<Stage>,
    /// It goes into the open script when that is saved, or that there is none:
    /// not what was opened for another script.
    pub is_linked: Signal<bool>,
    /// Counts what was opened or closed: what still works for an earlier one
    /// ends.
    turn: Signal<u32>,
    pub timing: Signal<Timing>,
    /// The syllables of the active line, while they are timed.
    pub karaoke: Signal<Karaoke>,
    /// The user turned karaoke mode on. It works with a sound only.
    is_singing: Signal<bool>,
    pub syllables_view: ElementRef,
    /// Grows once `timing` has what changed in the script and the selection.
    followed: Signal<u32>,
    pub sight: Signal<Sight>,
    /// What is playing now, in milliseconds.
    pub played: Signal<Option<i32>>,
    /// The end of what is playing moves with the end of the line.
    follows: Signal<bool>,
    /// Grows when there is more of the sound to draw.
    fresh: Signal<u32>,
    pub percent: Signal<u32>,
    /// Pixels showing that could not be drawn yet.
    lacks: Signal<bool>,
    watching: Signal<bool>,
    /// The pixel under the pointer.
    pointer: Signal<Option<i64>>,
    /// The left or the right button moves marks now.
    dragging: Signal<Option<MouseButton>>,
    /// The display is about to follow what is dragged.
    scrolls: Signal<bool>,
    /// How far the wheel turned since the last step of the zoom.
    turned: Signal<f32>,
    pub view: ElementRef,
    /// When lines that begin with a scene start, if those are to show.
    keyframes: Signal<Arc<Vec<i32>>>,
    /// Which script `timing` is of. The panel is made anew whenever its tab
    /// comes into view, and what waits there stays.
    of: Signal<Option<u32>>,
    /// Where the display was when the tab was left, until it is there again.
    left: Signal<Option<i64>>,
}

/// Those of `times` that show.
fn within<'a>(times: &'a [i32], sight: &Sight) -> &'a [i32] {
    let (from, until) = sight.times();
    let first = times.partition_point(|time| *time < from);
    &times[first..first + times[first..].partition_point(|time| *time <= until)]
}

/// What a drawing of the sound had to go by.
#[derive(Clone, Copy)]
struct Seen {
    /// The sound, the times showing, and whether its places are the exact ones.
    what: (*const Loaded, i32, i32, bool),
    revisions: (u32, u32),
    /// Nothing was left to come.
    is_all: bool,
}

/// The first of the next frame and a moment: a display that sleeps has no
/// frames.
async fn frame_or(moment: Duration) {
    let (frame, timer) = (next_frame(), timer(moment));
    let (mut frame, mut timer) = (std::pin::pin!(frame), std::pin::pin!(timer));
    std::future::poll_fn(|cx| {
        let is_over = frame.as_mut().poll(cx).is_ready() || timer.as_mut().poll(cx).is_ready();
        if is_over { std::task::Poll::Ready(()) } else { std::task::Poll::Pending }
    })
    .await;
}

impl Audio {
    pub fn new() -> Self {
        let options = Options::load();
        let sight = Sight { level: options.zoom.get_untracked(), ..Sight::default() };
        Audio {
            options,
            loaded: signal_with(None, SignalEquals::Never),
            stage: signal(Stage::Empty),
            is_linked: signal(false),
            turn: signal(0),
            timing: signal(Timing::default()),
            karaoke: signal(Karaoke::default()),
            is_singing: signal(false),
            syllables_view: element_ref(),
            followed: signal(0),
            sight: signal(sight),
            played: signal(None),
            follows: signal(false),
            fresh: signal(0),
            percent: signal(0),
            lacks: signal(false),
            watching: signal(false),
            pointer: signal(None),
            dragging: signal(None),
            scrolls: signal(false),
            turned: signal(0.0),
            view: element_ref(),
            keyframes: signal(Arc::default()),
            of: signal(None),
            left: signal(None),
        }
    }

    pub fn is_open(&self) -> bool {
        self.loaded.with(Option::is_some)
    }

    fn sound(&self) -> Option<Rc<Loaded>> {
        self.loaded.get_untracked()
    }

    /// The sound with what plays it: not in the background.
    fn working(&self) -> Option<(Rc<Loaded>, Rc<Works>)> {
        let loaded = self.sound()?;
        let works = loaded.works()?;
        Some((loaded, works))
    }

    // --- Opening ---

    /// Opens the sound of a file. The one that is open stays until then.
    pub fn open(self, editor: Editor, place: Place, track: Option<usize>) {
        editor.make_room(false);
        self.open_as(editor, place, track, false);
    }

    /// Opens the sound of a video that was opened. One without a sound is as
    /// good.
    pub fn open_with_video(self, editor: Editor, place: Place) {
        self.open_as(editor, place, None, true);
    }

    fn open_as(self, editor: Editor, place: Place, track: Option<usize>, may_be_silent: bool) {
        let turn = self.next_turn();
        let name = place.name();
        self.stage.set(Stage::Opening(name.clone()));
        work::start(async move {
            let from = place.clone();
            let opened = work::run(move || sound::open(&from, track)).await;
            if self.turn.get_untracked() != turn {
                return;
            }
            let stage = match opened {
                Some(Ok(sound)) => return self.take(editor, Some(place), None, sound),
                Some(Err(Error::NeedsFfmpeg(missing))) => Stage::NeedsFfmpeg(name, missing),
                Some(Err(Error::Silent)) => Stage::Silent(name),
                Some(Err(error)) => Stage::Failed(name, error.to_string().into()),
                None => Stage::Failed(name, Why::Halfway),
            };
            log::warn!("{stage:?}");
            if !(may_be_silent && matches!(stage, Stage::Silent(_))) {
                editor.status.set(Status::Sound(stage.clone()));
            }
            self.stage.set(if self.is_open_now() { Stage::Open } else { stage });
        });
    }

    /// Two and a half hours to time against without a file.
    pub fn open_made(self, editor: Editor, made: Made) {
        editor.make_room(false);
        self.next_turn();
        self.take(editor, None, Some(made), Sound::made(made, 150 * 60));
    }

    fn next_turn(&self) -> u32 {
        self.turn.update(|turn| *turn += 1);
        self.turn.get_untracked()
    }

    fn is_open_now(&self) -> bool {
        self.loaded.with_untracked(Option::is_some)
    }

    fn take(self, editor: Editor, place: Option<Place>, made: Option<Made>, sound: Sound) {
        let sound = Arc::new(sound);
        let turn = self.turn.get_untracked();
        work::start(async move {
            let (cache, from) = (place.as_ref().and_then(|_| sound::cache()), sound.clone());
            // What was kept is read from the disk here.
            let Some(wave) = work::run(move || Wave::start(from, cache)).await else { return };
            if self.turn.get_untracked() != turn {
                return;
            }
            // The user may have gone to another tab before it was open.
            let works = editor.is_in_view_now().then(|| self.works(&sound));
            let loaded = Loaded {
                place,
                made,
                sound,
                wave: RefCell::new(Some(Rc::new(wave))),
                works: RefCell::new(works),
                settled: Cell::new(false),
            };
            batch(|| {
                self.played.set(None);
                self.percent.set(loaded.wave().map_or(0, |wave| wave.percent()));
                self.sight.update(|s| *s = Sight { length: loaded.length().into(), ..*s }.at(0));
                self.loaded.set(Some(Rc::new(loaded)));
                self.is_linked.set(true);
                self.stage.set(Stage::Open);
                self.show_line();
            });
            self.watch();
        });
    }

    fn works(self, sound: &Arc<Sound>) -> Rc<Works> {
        let player = sound::player(sound.clone());
        player.set_volume(Options::strength(self.volume()));
        Rc::new(Works { spectrum: Spectrum::new(sound.clone()), player })
    }

    /// Lets go of the output and of the threads that draw while nobody sees
    /// them. A sound that is being read is read on, so that it is there when
    /// the user comes back.
    pub(crate) fn rest(self) {
        let Some(loaded) = self.sound().filter(|loaded| loaded.is_awake()) else { return };
        self.left.set(Some(self.sight.with_untracked(|sight| sight.left)));
        loaded.works.take();
        self.lacks.set(false);
        resting().with_borrow_mut(|all| {
            all.retain(|one| !std::ptr::eq(one.as_ptr(), Rc::as_ptr(&loaded)));
            all.push(Rc::downgrade(&loaded));
        });
        keep_peaks(PEAKS);
    }

    /// Takes them up again.
    pub(crate) fn wake(self) {
        let Some(loaded) = self.sound().filter(|loaded| !loaded.is_awake()) else { return };
        *loaded.works.borrow_mut() = Some(self.works(&loaded.sound));
        if loaded.wave().is_none() {
            let loaded = loaded.clone();
            work::start(async move {
                let (cache, from) = (loaded.place.as_ref().and_then(|_| sound::cache()), loaded.sound.clone());
                let Some(wave) = work::run(move || Wave::start(from, cache)).await else { return };
                loaded.wave.borrow_mut().get_or_insert_with(|| Rc::new(wave));
                if self.sound().is_some_and(|now| Rc::ptr_eq(&now, &loaded)) {
                    self.loaded.set(Some(loaded));
                    self.watch();
                }
            });
        }
        self.loaded.set(Some(loaded));
        self.watch();
    }

    fn volume(self) -> u32 {
        let from = if self.options.link.get() { self.options.tall } else { self.options.loud };
        from.get()
    }

    pub fn close(self) {
        self.next_turn();
        batch(|| {
            self.loaded.set(None);
            self.is_linked.set(true);
            self.played.set(None);
            self.stage.set(Stage::Empty);
            self.sight.update(|s| *s = Sight { length: 0, ..*s }.at(0));
        });
    }

    /// The sounds in the open file, and which one it is.
    pub fn tracks(&self) -> (Vec<Track>, usize) {
        let of = |loaded: &Rc<Loaded>| (loaded.sound.tracks().to_vec(), loaded.sound.chosen());
        self.loaded.with(|loaded| loaded.as_ref().map(of)).unwrap_or_default()
    }

    /// Opens the file again with another of its sounds.
    pub fn choose(self, editor: Editor, track: usize) {
        if let Some(place) = self.sound().filter(|l| l.sound.chosen() != track).and_then(|l| l.place.clone()) {
            self.open(editor, place, Some(track));
        }
    }

    /// Draws what comes from the threads that read, until there is no more to
    /// come. They have no way to call the interface.
    fn watch(self) {
        if self.watching.get_untracked() {
            return;
        }
        self.watching.set(true);
        work::start(async move {
            // What the last drawing had to go by, and whether that is all.
            let mut seen: Option<Seen> = None;
            while let Some(loaded) = self.sound() {
                let Some(wave) = loaded.wave() else { break };
                let works = loaded.works();
                if wave.whole() && !loaded.settled.replace(true) {
                    if !loaded.sound.exact() {
                        // Its places are known only now.
                        if let Some(works) = &works {
                            works.spectrum.forget();
                        }
                    }
                    self.sight.update(|s| s.length = loaded.length().into());
                }
                let lacks = self.lacks.get_untracked();
                let (from, until) = self.sight.with_untracked(Sight::times);
                let is_all = match self.options.spectrum.get_untracked() {
                    true => !lacks,
                    false => wave.settled(loaded.sample(from)..loaded.sample(until)),
                };
                let revisions = (wave.revision(), works.as_ref().map_or(0, |works| works.spectrum.revision()));
                let what = (Rc::as_ptr(&loaded), from, until, loaded.settled.get());
                // Reading on elsewhere changes nothing that shows.
                let is_same = seen.is_some_and(|was| was.what == what && (was.is_all || was.revisions == revisions));
                batch(|| {
                    self.percent.set(wave.percent());
                    if !is_same {
                        self.fresh.update(|n| *n += 1);
                    }
                });
                if !is_same {
                    seen = Some(Seen { what, revisions, is_all });
                }
                if loaded.settled.get() && !lacks {
                    break;
                }
                drop((loaded, wave, works));
                timer(Duration::from_millis(if lacks { 8 } else { 40 })).await;
            }
            self.watching.set(false);
        });
    }

    // --- Showing ---

    /// Scrolls so that the active line shows, as far as the user wants that.
    fn show_line(&self) {
        if self.left.with_untracked(Option::is_some) {
            // The display is about to be where it was left.
            return;
        }
        let span = untracked(|| self.line());
        if let Some(span) = span.filter(|span| self.options.scroll.get_untracked() && span.end != 0) {
            self.sight.update(|s| *s = s.showing(span.start, span.end));
        }
    }

    pub fn zoom(&self, level: i32) {
        self.sight.update(|s| *s = s.zoomed(level, self.pointer.get_untracked().unwrap_or(s.width / 2)));
        self.options.zoom.set(self.sight.with_untracked(|s| s.level));
    }

    /// Follows what is chosen, and the script.
    fn follow(self, editor: Editor) {
        effect(move || {
            // Nothing of another script's lines stays.
            let opened = editor.opened.get();
            let is_same = self.of.get_untracked() == Some(opened);
            self.of.set(Some(opened));
            let mut timing = if is_same { self.timing.get_untracked() } else { Timing::default() };
            editor.with_document(|d| editor.selection.with(|s| timing.follow(d, s)));
            let sings = self.sings();
            // Together, so that the sound is drawn once.
            batch(|| {
                if !is_same {
                    self.karaoke.set(Karaoke::default());
                }
                let is_moved = timing.active() != self.timing.with_untracked(Timing::active);
                self.timing.set(timing);
                self.followed.update(|n| *n += 1);
                if sings {
                    self.follow_syllables(editor);
                }
                if is_moved && self.dragging.get_untracked().is_none() {
                    self.show_line();
                }
            });
        });
        self.follow_escape();
        let line = computed(move || (self.timing.with(Timing::active), self.line()));
        effect(move || {
            line.get();
            if self.dragging.get_untracked().is_none() {
                self.show_line();
            }
        });
        effect(move || {
            let loud = self.volume();
            self.loaded.with(|loaded| {
                if let Some(works) = loaded.as_ref().and_then(|loaded| loaded.works()) {
                    works.player.set_volume(Options::strength(loud));
                }
            });
        });
        effect(move || {
            let video = editor.video;
            // A frame without a video or a file of times is nowhere.
            let option = if self.sings() { self.options.karaoke_keyframes } else { self.options.keyframes };
            let shows = option.get() && video.has_rate();
            let times = if shows {
                let rate = video.rate();
                video.keyframes().iter().map(|frame| rate.time_at(*frame, Rounding::Start).max(0)).collect()
            } else {
                Vec::new()
            };
            self.keyframes.set(Arc::new(times));
        });
        effect(move || {
            if self.lacks.get() {
                self.watch();
            }
        });
        // What shows is read first.
        effect(move || {
            let middle = self.sight.with(|s| s.time(s.width / 2));
            self.loaded.with(|loaded| {
                if let Some((loaded, wave)) = loaded.as_ref().and_then(|loaded| Some((loaded, loaded.wave()?))) {
                    wave.show(loaded.sample(middle));
                }
            });
        });
    }

    // --- Timing ---

    /// Lets `change` move marks among what is there, and does what follows
    /// from it.
    fn mark(self, editor: Editor, snap: bool, change: impl FnOnce(&mut Timing, Around)) {
        let sight = self.sight.get_untracked();
        let near = (f64::from(self.options.near.get_untracked()) * sight.density * sight.per_pixel()) as i32;
        // The edges of the shown picture, and the keyframes in sight.
        let stops = untracked(|| {
            let mut stops = self.keyframes.with(|times| within(times, &sight).to_vec());
            if editor.video.is_open() {
                let span = editor.video.span_of(editor.video.frame_at(editor.time.get()));
                stops.extend([span.start, span.end]);
            }
            stops
        });
        batch(|| {
            editor.history.with_untracked(|history| {
                let others = untracked(|| self.options.others());
                let snap = if snap { near } else { 0 };
                let around = Around { document: history.document(), others, stops: &stops, grip: near, snap };
                self.timing.update(|timing| change(timing, around));
            });
            if self.options.commit.get_untracked() {
                self.put(editor, false);
            }
        });
        self.keep_until();
    }

    /// Moves the end of what is playing with that of what is timed.
    pub(crate) fn keep_until(&self) {
        if self.follows.get_untracked()
            && self.played.get_untracked().is_some()
            && let Some((loaded, span)) = self.sound().zip(untracked(|| self.part()))
            && let Some(works) = loaded.works()
        {
            works.player.play_until(loaded.sample(span.end));
        }
    }

    /// Puts what waits in the script. What the user puts there is a step to
    /// undo of its own; what goes by itself joins until then.
    fn put(self, editor: Editor, is_asked: bool) {
        let mut changes = Vec::new();
        if self.timing.with_untracked(Timing::waits) {
            self.timing.update(|timing| changes = timing.commit());
        }
        if is_asked {
            editor.seal();
        }
        if !changes.is_empty() {
            editor.time_lines(&changes);
        }
        if is_asked {
            editor.seal();
        }
    }

    /// What a press of the right button at this time does, for measuring.
    pub(crate) fn end_at(self, editor: Editor, ms: i32) {
        self.mark(editor, true, |timing, around| {
            timing.press_end(ms, around);
            timing.release();
        });
    }

    /// Whether what shows can be drawn, and whether all there is can be.
    pub(crate) fn has_sound(&self) -> (bool, bool) {
        let (from, until) = self.sight.with_untracked(Sight::times);
        self.sound().and_then(|loaded| Some((loaded.wave()?, loaded))).map_or((false, false), |(wave, loaded)| {
            let lacks = self.lacks.get_untracked();
            (wave.has(loaded.sample(from)..loaded.sample(until)) && !lacks, wave.whole())
        })
    }

    /// Moves one end of the active line, or of the current syllable, as the
    /// keys do. With `along` the syllables after it move too.
    fn nudge(self, editor: Editor, end: End, by: i32, along: bool) {
        if self.sings_now() {
            return self.retime(editor, |karaoke| match end {
                End::Start => karaoke.move_start(by),
                End::End => karaoke.lengthen(by, along),
            });
        }
        self.mark(editor, false, |timing, _| timing.nudge(end, by));
    }

    /// The line further out at one end, for the ear.
    fn lead(self, editor: Editor, end: End) {
        if self.sings_now() {
            return self.retime(editor, |karaoke| {
                let line = karaoke.line();
                karaoke.set_line(match end {
                    End::Start => Span { start: line.start - self.options.lead_in.get_untracked(), ..line },
                    End::End => Span { end: line.end + self.options.lead_out.get_untracked(), ..line },
                });
            });
        }
        self.mark(editor, false, |timing, _| {
            if let Some((_, span)) = timing.active() {
                match end {
                    End::Start => timing.set(End::Start, span.start - self.options.lead_in.get_untracked()),
                    End::End => timing.set(End::End, span.end + self.options.lead_out.get_untracked()),
                }
            }
        });
    }

    /// Commits, then goes on to the next line: a new one after the last, and
    /// with times after the one before if it has none, or if `anew`.
    fn commit(self, editor: Editor, to_next: bool, anew: bool) {
        if self.sings_now() {
            return self.commit_syllables(editor, to_next);
        }
        batch(|| {
            self.put(editor, true);
            let Some((row, span)) = self.timing.with_untracked(Timing::active).filter(|_| to_next) else { return };
            let has_next = row + 1 < editor.document().len();
            let after = Span { start: span.end, end: span.end + editor.settings.line_length.get_untracked() };
            let is_untimed = editor.document().span(row + 1).is_some_and(|next| next.end == 0);
            editor.commit(true);
            if has_next && (anew || is_untimed) {
                self.timing.update(|timing| {
                    editor.with_document_now(|d| editor.selection.with_untracked(|s| timing.follow(d, s)));
                    timing.give(after);
                });
                if self.options.commit.get_untracked() {
                    self.put(editor, false);
                }
            }
        });
    }

    // --- Playing ---

    /// Plays these milliseconds of the sound.
    pub fn play(self, editor: Editor, ms: Range<i32>, follows: bool) {
        let Some((loaded, works)) = self.working() else { return };
        editor.playing.set(false);
        let until = if ms.end == i32::MAX { i64::MAX } else { loaded.sample(ms.end) };
        works.player.play(loaded.sample(ms.start.max(0)), until);
        self.follows.set(follows);
        let is_new = self.played.get_untracked().is_none();
        self.played.set(Some(ms.start.max(0)));
        if is_new {
            work::start(self.run(editor));
        }
    }

    /// Moves the line that shows where it is until it has stopped.
    async fn run(self, editor: Editor) {
        while let Some((loaded, works)) = self.working() {
            let Some(at) = works.player.position() else {
                if let Some(error) = works.player.trouble() {
                    editor.status.set(Status::Sound(Stage::NoOutput(error)));
                }
                break;
            };
            self.played.set(Some(loaded.ms(at)));
            drop((loaded, works));
            frame_or(Duration::from_millis(30)).await;
        }
        self.played.set(None);
    }

    pub fn stop(&self) {
        if let Some((_, works)) = self.working() {
            works.player.stop();
        }
        self.played.set(None);
    }

    /// The time heard now while the video plays with this sound.
    pub fn clock(&self) -> Option<i32> {
        let (loaded, works) = self.working()?;
        works.player.position().map(|at| loaded.ms(at))
    }

    /// Plays along with the video from here, if there is a sound.
    pub fn play_with_video(&self, from: i32, until: Option<i32>) {
        if let Some((loaded, works)) = self.working() {
            self.played.set(None);
            works.player.play(loaded.sample(from), until.map_or(i64::MAX, |ms| loaded.sample(ms)));
        }
    }
}
