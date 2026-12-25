//! The threads of an open video.

use std::collections::VecDeque;
use std::path::Path;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use kanisub_core::{
    attachment::Font,
    document::Document,
    timecodes::{Framerate, Rounding},
};

use super::convert::{Colours, Turn, convert};
use super::index::{Clock, Index, Indexes, Key};
use super::{Blank, Error, Info, Shown, Want};
use crate::ffmpeg::{
    self, Ffmpeg,
    pictures::{Pictures, Still, scan},
};
use crate::missing::Missing;
use crate::priority::step_up;
use crate::subtitles::{Lacking, Libass, Stage};

/// How much memory decoded pictures may take, and how many there are at
/// least, for videos whose pictures are huge.
const MEMORY: usize = 64 * 1024 * 1024;
const FEWEST: usize = 6;
const MOST: usize = 64;

/// Whom an open video tells what happens, each from a thread of its own.
pub struct Tellers {
    /// The picture that was asked for, or one on the way there.
    pub picture: Box<dyn FnMut(Shown) + Send>,
    /// More is known about which pictures there are.
    pub index: Box<dyn FnMut(Arc<Index>) + Send>,
    /// What the subtitles ask for and is not here, or why there are none.
    pub lacking: Box<dyn FnMut(Result<Lacking, Missing>) + Send>,
}

/// An open video. Closes when dropped.
pub struct Video {
    info: Info,
    shared: Arc<Shared>,
}

struct Shared {
    info: Info,
    state: Mutex<State>,
    changed: Condvar,
}

struct State {
    closed: bool,
    want: Want,
    /// What was wanted before, in ticks.
    before: i64,
    colours: Colours,
    /// By time. A picture and the next belong together if the one is shown
    /// until the other.
    near: VecDeque<Arc<Still>>,
    /// The picture asked for some time ago, for when the one that is wanted
    /// by now is not there yet.
    reached: Option<Arc<Still>>,
    /// No picture could be decoded for this place.
    given_up: Option<i64>,
    index: Arc<Index>,
    /// The subtitles, if they changed since they were taken.
    script: Option<Document>,
    /// Fonts that came with them, if there are others than before.
    fonts: Option<Arc<Vec<Font>>>,
    /// There may be some: which are missing is not known until then.
    awaits_fonts: bool,
    /// When the pictures are shown, where that is not what the file says.
    rate: Option<Arc<Framerate>>,
    /// That changed since a picture was shown.
    retimed: bool,
}

impl State {
    /// The place that is wanted, as far as it is known.
    fn ticks(&self, info: &Info) -> Option<i64> {
        match self.want {
            Want::At(ms) => Some(info.ticks(ms)),
            Want::Number(number) => {
                let times = &self.index.times;
                let last = if self.index.whole { times.last() } else { None };
                times.get(number as usize).or(last).copied()
            }
        }
    }

    fn find(&self, ticks: i64) -> Option<usize> {
        let at = self.near.partition_point(|still| still.time <= ticks).checked_sub(1)?;
        (ticks < self.near[at].until).then_some(at)
    }

    /// How many pictures fit, and how many of them come after the current.
    fn room(&self) -> (usize, usize) {
        let bytes = self.near.front().map_or(1, |still| still.bytes().max(1));
        let all = (MEMORY / bytes).clamp(FEWEST, MOST);
        (all, (all / 3).min(12))
    }

    fn keep(&mut self, still: Arc<Still>, ticks: i64) {
        let at = self.near.partition_point(|other| other.time < still.time);
        match self.near.get_mut(at) {
            Some(same) if same.time == still.time => *same = still,
            _ => self.near.insert(at, still),
        }
        let (all, ahead) = self.room();
        while self.near.len() > all {
            let before = self.near.partition_point(|other| other.time <= ticks);
            if before > all - ahead {
                self.near.pop_front()
            } else {
                self.near.pop_back()
            };
        }
    }

    /// What to decode now, given what the decoder would give next.
    fn job(&self, info: &Info, next: Option<i64>) -> Option<Job> {
        let ticks = self.ticks(info)?;
        if self.given_up == Some(ticks) {
            return None;
        }
        let Some(at) = self.find(ticks) else { return Some(Job::Get(ticks)) };
        let mut end = at;
        while self.near.get(end + 1).is_some_and(|following| following.time == self.near[end].until) {
            end += 1;
        }
        let (until, ahead) = (self.near[end].until, end - at);
        if until == i64::MAX || ahead >= self.room().1 || self.given_up == Some(until) {
            return None;
        }
        if next == Some(until) {
            return Some(Job::Next);
        }
        // Beyond what is kept from before: soon it will be needed.
        (ahead < 4).then_some(Job::Get(until))
    }
}

#[derive(Debug, Clone, Copy)]
enum Job {
    /// The picture that is shown at this time.
    Get(i64),
    /// The one after the last, ahead of time.
    Next,
}

impl Shared {
    fn new(info: Info, index: Arc<Index>) -> Arc<Self> {
        let state = Mutex::new(State {
            closed: false,
            want: Want::At(0),
            before: info.first,
            colours: info.colours(),
            near: VecDeque::new(),
            reached: None,
            given_up: None,
            index,
            script: None,
            fonts: None,
            awaits_fonts: false,
            rate: None,
            retimed: false,
        });
        Arc::new(Shared { info, state, changed: Condvar::new() })
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn change(&self, change: impl FnOnce(&mut State)) {
        change(&mut self.lock());
        self.changed.notify_all();
    }

    /// Waits until `look` finds something to do. None once it is closed.
    fn wait<T>(&self, mut look: impl FnMut(&mut State) -> Option<T>) -> Option<T> {
        let mut state = self.lock();
        loop {
            if state.closed {
                return None;
            }
            if let Some(found) = look(&mut state) {
                return Some(found);
            }
            state = self.changed.wait(state).unwrap_or_else(|e| e.into_inner());
        }
    }
}

impl Video {
    /// Opens a file and decodes its first picture, which takes a while. The
    /// index comes later, unless one was kept from before.
    pub fn open(path: &Path, hardware: bool, kept: Option<Indexes>, tell: Tellers) -> Result<Self, Error> {
        std::fs::File::open(path).map_err(Error::File)?;
        let ffmpeg = ffmpeg::get().map_err(|missing| Error::NeedsFfmpeg(missing.clone()))?;
        let index = kept.as_ref().and_then(|kept| kept.load(path));
        let (pictures, first, info) = Pictures::open(ffmpeg, path, hardware)?;
        // One of another version of the file's reader does not fit.
        let index = index.filter(|index| index.clock == info.clock && index.times[0] == info.first);
        let known = index.is_some();
        let index = Arc::new(index.unwrap_or_else(|| Index::new(info.clock, &[], info.first, false)));
        let shared = Shared::new(info.clone(), index.clone());
        let next = first.until;
        shared.lock().keep(Arc::new(first), info.first);
        let Tellers { picture, index: mut tell_index, lacking } = tell;
        let video = Video { info, shared: shared.clone() };
        let of = shared.clone();
        thread("video-decode", move || {
            step_up();
            decode(&of, pictures, next);
        });
        let of = shared.clone();
        thread("video-show", move || {
            step_up();
            Show::new(&of, picture, lacking).run();
        });
        let path = path.to_owned();
        thread("video-index", move || {
            if known {
                return tell_index(index);
            }
            learn(ffmpeg, &path, &shared, kept, tell_index);
        });
        Ok(video)
    }

    /// A video that is made up. It has no thread but the one that shows it.
    pub fn blank(blank: Blank, tell: Tellers) -> Self {
        let (num, den) = blank.rate;
        // A picture is a tick.
        let clock = Clock { num: den.max(1), den: num.max(1) };
        let times: Vec<i64> = (0..blank.count.max(1) as i64).collect();
        let info = Info {
            width: blank.width.max(1),
            height: blank.height.max(1),
            shape: 1.0,
            turn: Turn::NONE,
            clock,
            first: 0,
            rate: Some(blank.rate),
            seconds: clock.seconds(times.len() as i64),
            codec: String::new(),
            hardware: false,
            matrix: None,
            full: None,
            wide: false,
        };
        let keys = vec![Key { number: 0, time: 0, decode: 0, byte: 0 }];
        let index = Arc::new(Index { clock, times, keys, whole: true });
        let shared = Shared::new(info.clone(), index.clone());
        let video = Video { info, shared: shared.clone() };
        let Tellers { picture, index: mut tell_index, lacking } = tell;
        thread("video-show", move || {
            step_up();
            tell_index(index);
            let mut show = Show::new(&shared, picture, lacking);
            show.blank = Some(Arc::new(blank.pixels()));
            show.run();
        });
        video
    }

    pub fn info(&self) -> &Info {
        &self.info
    }

    /// Draws these subtitles on the picture from now on.
    pub fn set_script(&self, script: Document) {
        let old = {
            let mut state = self.shared.lock();
            state.script.replace(script)
        };
        self.shared.changed.notify_all();
        // Outside of the lock.
        drop(old);
    }

    /// Fonts for the subtitles are being read: until they are given nobody
    /// is told that any are missing.
    pub fn await_fonts(&self) {
        self.shared.change(|state| state.awaits_fonts = true);
    }

    /// Draws the subtitles with these fonts besides those of the computer and
    /// of the script.
    pub fn set_fonts(&self, fonts: Arc<Vec<Font>>) {
        self.shared.change(|state| (state.fonts, state.awaits_fonts) = (Some(fonts), false));
    }

    /// Subtitles are drawn as if the pictures were shown at these times, or
    /// at those of the file.
    pub fn set_rate(&self, rate: Option<Arc<Framerate>>) {
        self.shared.change(|state| (state.rate, state.retimed) = (rate, true));
    }

    /// Asks for a picture. It goes to the teller unless another one is asked
    /// for before it is ready.
    pub fn want(&self, want: Want) {
        let info = &self.info;
        self.shared.change(|state| {
            if state.want != want {
                state.before = state.ticks(info).unwrap_or(info.first);
                (state.want, state.given_up) = (want, None);
            }
        });
    }

    /// Shows the video with these colours from now on.
    pub fn set_colours(&self, colours: Colours) {
        self.shared.change(|state| state.colours = colours);
    }

    /// What is known by now about the pictures there are.
    pub fn index(&self) -> Arc<Index> {
        self.shared.lock().index.clone()
    }
}

impl Drop for Video {
    fn drop(&mut self) {
        self.shared.change(|state| {
            state.closed = true;
            state.near.clear();
            state.reached = None;
        });
    }
}

fn thread(name: &str, run: impl FnOnce() + Send + 'static) {
    if let Err(error) = std::thread::Builder::new().name(name.into()).spawn(run) {
        log::error!("{name}: {error}");
    }
}

fn learn(
    ffmpeg: &'static Ffmpeg,
    path: &Path,
    shared: &Shared,
    kept: Option<Indexes>,
    mut tell: Box<dyn FnMut(Arc<Index>) + Send>,
) {
    let result = scan(ffmpeg, path, shared.info.first, |index| {
        let index = Arc::new(index);
        shared.change(|state| {
            state.index = index.clone();
            // By now it is known which picture has which number.
            state.retimed |= index.whole && state.rate.is_some();
        });
        if index.whole
            && let Some(kept) = &kept
            && let Err(error) = kept.save(path, &index)
        {
            log::warn!("the index of a video is not kept: {error}");
        }
        let closed = shared.lock().closed;
        if !closed {
            tell(index);
        }
        !closed
    });
    if let Err(error) = result {
        log::warn!("{} has no index: {error}", path.display());
    }
}

/// Decodes what is wanted, and then what comes after it.
fn decode(shared: &Shared, mut pictures: Pictures, next: i64) {
    let info = &shared.info;
    let mut next = Some(next);
    while let Some(job) = shared.wait(|state| state.job(info, next)) {
        let result = match job {
            Job::Next => pictures.next(i64::MIN).map(|still| {
                next = still.as_ref().map(|still| still.until);
                let ended = still.is_none();
                shared.change(|state| {
                    let ticks = state.ticks(info).unwrap_or(info.first);
                    if let Some(still) = still {
                        state.keep(Arc::new(still), ticks);
                    } else if let (true, Some(last)) = (ended, state.near.back()) {
                        state.given_up = Some(last.until);
                    }
                });
            }),
            Job::Get(ticks) => get(shared, &mut pictures, ticks, &mut next),
        };
        let Err(error) = result else { continue };
        next = None;
        if pictures.is_hardware() {
            log::warn!("decoding goes on without the graphics card: {error}");
            if pictures.give_up_hardware().is_ok() {
                continue;
            }
        }
        log::warn!("a picture cannot be decoded: {error}");
        shared.change(|state| state.given_up = state.ticks(info));
    }
}

/// Decodes up to the picture shown at `ticks`.
fn get(shared: &Shared, pictures: &mut Pictures, ticks: i64, next: &mut Option<i64>) -> Result<(), Error> {
    let info = &shared.info;
    let started = Instant::now();
    let (index, from) = {
        let state = shared.lock();
        // Whoever goes back will go back further.
        let back = state.before > ticks && info.clock.seconds(state.before - ticks) < 2.0;
        let (all, ahead) = state.room();
        let count = if back { all - ahead - 1 } else { 1 };
        let index = state.index.clone();
        let from = match index.number(ticks) {
            Some(number) => index.times[(number as usize).saturating_sub(count)],
            None => {
                let (num, den) = info.rate.unwrap_or((25, 1));
                ticks - info.clock.ticks(count as f64 * den as f64 / num as f64)
            }
        };
        (index, from)
    };
    // Going on is quicker than to start again at a key on the way.
    let on_the_way = next.is_some_and(|next| {
        next <= ticks
            && match index.key(ticks, 0) {
                Some(key) => key.time <= next,
                None => info.clock.seconds(ticks - next) < 1.0,
            }
    });
    let mut tries = 0;
    if !on_the_way {
        pictures.seek(ticks, &index, tries)?;
    }
    *next = None;
    loop {
        let still = pictures.next(from)?;
        // The file does not start where its index says, or the place was
        // only a guess.
        let nothing = still.is_none() && pictures.last.is_none();
        if tries < 8 && !on_the_way && (nothing || pictures.is_too_far(ticks) && ticks > info.first) {
            tries += 1;
            pictures.seek(ticks, &index, tries)?;
            continue;
        }
        let Some(still) = still else {
            shared.change(|state| state.given_up = Some(ticks));
            return Ok(());
        };
        let still = Arc::new(still);
        *next = Some(still.until);
        let (reached, missed) = (ticks < still.until, still.time > ticks);
        let mut leave = false;
        shared.change(|state| {
            let wanted = state.ticks(info).unwrap_or(ticks);
            state.keep(still.clone(), ticks);
            if reached {
                state.reached = Some(still);
            }
            if missed {
                state.given_up = Some(ticks);
            }
            // Something else is wanted by now, and this takes long.
            leave = state.closed || wanted < from && started.elapsed() > Duration::from_millis(250);
        });
        if reached || leave {
            return Ok(());
        }
    }
}

/// What there is to do for the thread that shows pictures.
enum Task {
    Picture(Arc<Still>, Colours),
    /// The blank picture, at this time.
    Blank(i64),
    /// The same picture with other subtitles.
    Edit(Document),
    /// The same with other fonts.
    Fonts(Arc<Vec<Font>>),
    /// The same picture at another time.
    Retime,
    /// Nothing is waiting: time to look for fonts.
    Rest,
}

/// Turns decoded pictures into colours, one for each that is wanted, and
/// draws the subtitles that go with them.
struct Show<'a> {
    shared: &'a Shared,
    tell: Box<dyn FnMut(Shown) + Send>,
    tell_lacking: Box<dyn FnMut(Result<Lacking, Missing>) + Send>,
    blank: Option<Arc<Vec<u8>>>,
    /// The picture taken last, also when there was something wrong with it.
    last: Option<(i64, Colours)>,
    /// What is on the screen.
    shown: Option<Shown>,
    buffers: Buffers,
    upright: Vec<u8>,
    /// None before there is a script, and when libass is not there.
    stage: Option<Stage>,
    failed: bool,
    /// The fonts are to be looked for, and what was said about them.
    unsure: bool,
    lacking: Option<Lacking>,
}

impl<'a> Show<'a> {
    fn new(
        shared: &'a Shared,
        tell: Box<dyn FnMut(Shown) + Send>,
        tell_lacking: Box<dyn FnMut(Result<Lacking, Missing>) + Send>,
    ) -> Self {
        Show {
            shared,
            tell,
            tell_lacking,
            blank: None,
            last: None,
            shown: None,
            buffers: Buffers::default(),
            upright: Vec::new(),
            stage: None,
            failed: false,
            unsure: false,
            lacking: None,
        }
    }

    fn run(&mut self) {
        while let Some(task) = self.shared.wait(|state| self.task(state)) {
            match task {
                Task::Picture(still, colours) => self.picture(&still, colours),
                Task::Blank(ticks) => {
                    let info = &self.shared.info;
                    let pixels = self.blank.clone().unwrap_or_default();
                    self.last = Some((ticks, info.colours()));
                    self.show(pixels, (info.width, info.height), ticks);
                }
                Task::Edit(script) => self.edit(script),
                Task::Fonts(fonts) => self.set_fonts(fonts),
                Task::Retime => self.retime(),
                Task::Rest => self.look_for_fonts(),
            }
        }
    }

    /// First the picture: the subtitles that are drawn on it are those of the
    /// moment, whatever was edited in between.
    fn task(&self, state: &mut State) -> Option<Task> {
        let info = &self.shared.info;
        // The first picture does not wait for the fonts.
        if (self.shown.is_some() || self.stage.is_some())
            && let Some(script) = state.script.take()
        {
            return Some(Task::Edit(script));
        }
        if self.stage.is_some()
            && let Some(fonts) = state.fonts.take()
        {
            return Some(Task::Fonts(fonts));
        }
        if std::mem::take(&mut state.retimed) && self.shown.is_some() {
            return Some(Task::Retime);
        }
        let ticks = state.ticks(info)?;
        if self.blank.is_some() {
            let time = state.index.times[state.index.number(ticks).unwrap_or(0) as usize];
            if self.last.is_none_or(|last| last.0 != time) {
                return Some(Task::Blank(time));
            }
        } else {
            let still = match state.find(ticks) {
                Some(at) => Some(state.near[at].clone()),
                None => state.reached.take(),
            };
            state.reached = None;
            if let Some(still) = still.filter(|still| self.last != Some((still.time, state.colours))) {
                return Some(Task::Picture(still, state.colours));
            }
        }
        (self.unsure && self.stage.is_some() && !state.awaits_fonts).then_some(Task::Rest)
    }

    fn picture(&mut self, still: &Still, colours: Colours) {
        let info = &self.shared.info;
        self.last = Some((still.time, colours));
        let Some((image, fixed)) = still.image() else { return };
        // The size can change on the way; then the picture is as large as it
        // is, and the window fits it into the same place.
        let bytes = image.width * image.height * 4;
        let mut pixels = self.buffers.take(bytes);
        let Some(out) = Arc::get_mut(&mut pixels) else { return };
        let colours = fixed.unwrap_or(colours);
        let mut size = (image.width, image.height);
        // SAFETY: the still keeps the planes, and `image` describes them.
        unsafe {
            if info.turn == Turn::NONE {
                convert(&image, colours, out);
            } else {
                self.upright.resize(bytes, 0);
                convert(&image, colours, &mut self.upright);
                info.turn.apply(&self.upright, image.width, out);
            }
        }
        if info.turn.swaps_sides() {
            size = (size.1, size.0);
        }
        self.buffers.0.push(pixels.clone());
        self.show(pixels, size, still.time);
    }

    fn show(&mut self, pixels: Arc<Vec<u8>>, size: (usize, usize), ticks: i64) {
        let milliseconds = self.milliseconds(ticks);
        let subtitles = self.stage.as_mut().map(|stage| stage.draw(milliseconds, size)).unwrap_or_default();
        let shown = Shown { width: size.0, height: size.1, pixels, milliseconds, ticks, subtitles };
        self.shown = Some(shown.clone());
        (self.tell)(shown);
    }

    fn milliseconds(&self, ticks: i64) -> i32 {
        let state = self.shared.lock();
        let other = state.rate.as_ref().zip(state.index.number(ticks));
        other.map_or_else(
            || self.shared.info.milliseconds(ticks),
            |(rate, number)| rate.time_at(number as i32, Rounding::Exact).max(0),
        )
    }

    fn retime(&mut self) {
        let Some(ticks) = self.shown.as_ref().map(|shown| shown.ticks) else { return };
        let milliseconds = self.milliseconds(ticks);
        if let Some(shown) = &mut self.shown {
            shown.milliseconds = milliseconds;
            if let Some(stage) = &mut self.stage {
                shown.subtitles = stage.draw(milliseconds, (shown.width, shown.height));
            }
            (self.tell)(shown.clone());
        }
    }

    fn edit(&mut self, script: Document) {
        if self.stage.is_none() && !self.failed {
            match Libass::new() {
                Ok(libass) => self.stage = Some(Stage::new(Box::new(libass))),
                Err(missing) => {
                    self.failed = true;
                    (self.tell_lacking)(Err(missing));
                }
            }
        }
        let Some(stage) = &mut self.stage else { return };
        stage.set_script(script);
        self.draw_again();
    }

    fn set_fonts(&mut self, fonts: Arc<Vec<Font>>) {
        let Some(stage) = &mut self.stage else { return };
        stage.set_fonts(fonts);
        self.draw_again();
    }

    /// The same picture with what the subtitles are now.
    fn draw_again(&mut self) {
        self.unsure = true;
        let Some(stage) = &mut self.stage else { return };
        let Some(shown) = &mut self.shown else { return };
        let layer = stage.draw(shown.milliseconds, (shown.width, shown.height));
        if !Arc::ptr_eq(&layer, &shown.subtitles) && layer != shown.subtitles {
            shown.subtitles = layer;
            (self.tell)(shown.clone());
        }
    }

    fn look_for_fonts(&mut self) {
        let Some(stage) = &mut self.stage else { return };
        let shared = self.shared;
        let started = Instant::now();
        // A little at a time, so that a video that plays goes on.
        let fonts =
            stage.missing_fonts(|| started.elapsed() < Duration::from_millis(5) && shared.lock().script.is_none());
        let Some(fonts) = fonts else { return };
        self.unsure = false;
        let lacking = Lacking { fonts, characters: stage.without_glyph() };
        if self.lacking.as_ref() != Some(&lacking) {
            self.lacking = Some(lacking.clone());
            (self.tell_lacking)(Ok(lacking));
        }
    }
}

impl Blank {
    fn pixels(&self) -> Vec<u8> {
        let [red, green, blue] = self.colour;
        let plain = [red, green, blue, 255];
        // As much lighter as Aegisub's squares are, or darker where that is
        // no longer to be seen.
        let light = self.colour.iter().map(|&part| u32::from(part)).sum::<u32>() > 600;
        let other = self.colour.map(|part| if light { part.saturating_sub(24) } else { part.saturating_add(24) });
        let other = [other[0], other[1], other[2], 255];
        let (width, height) = (self.width.max(1), self.height.max(1));
        let mut pixels = Vec::with_capacity(width * height * 4);
        for y in 0..height {
            for x in 0..width {
                let odd = self.squares && (x / 8 + y / 8) % 2 == 1;
                pixels.extend_from_slice(if odd { &other } else { &plain });
            }
        }
        pixels
    }
}

/// Memory for pictures that is used again once nobody looks at them:
/// getting new memory takes as long as filling it.
#[derive(Default)]
struct Buffers(Vec<Arc<Vec<u8>>>);

impl Buffers {
    fn take(&mut self, bytes: usize) -> Arc<Vec<u8>> {
        self.0.retain(|buffer| buffer.len() == bytes);
        let free = self.0.iter().position(|buffer| Arc::strong_count(buffer) == 1);
        match free {
            Some(at) => self.0.swap_remove(at),
            None => {
                // Whoever holds on to these has them for good.
                self.0.truncate(3);
                Arc::new(vec![0; bytes])
            }
        }
    }
}
