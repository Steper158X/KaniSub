//! Goes through a script beside the interface and finds the lines that are
//! wider than the picture. What the user looks at comes first, and an answer
//! holds for every line that is the same.

use std::collections::{HashMap, VecDeque};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::ops::Range;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, RwLock};
use std::time::{Duration, Instant};

use kanisub_core::attachment::Font;
use kanisub_core::document::{Document, Line};
use kanisub_core::spelling::Speller;
use kanisub_core::width;

use super::{Fitted, Reach, Ruler};
use crate::missing::Missing;
use crate::priority;

/// How long the thread goes on before it looks whether it is wanted for
/// something else.
const SLICE: Duration = Duration::from_millis(5);
/// How often it tells of lines found that nobody asked for.
const PAUSE: Duration = Duration::from_millis(250);
/// How long it lets the window draw what was typed before it measures it.
const FRAME: Duration = Duration::from_millis(16);
/// How long nothing was opened, typed or scrolled when it goes on through the
/// script.
const QUIET: Duration = Duration::from_millis(200);

/// How long libass stays after nobody sees the script: the user may only have
/// a look at another one.
const LINGER: Duration = Duration::from_secs(5);

/// What lines are measured with.
#[derive(Debug, Clone)]
pub struct Sheet {
    pub script: Document,
    /// Those that came with the script in a video.
    pub fonts: Arc<Vec<Font>>,
    /// Of the picture.
    pub size: (usize, usize),
    /// The file has no styles: each player shows it in its own.
    pub is_plain: bool,
}

/// Lines by their rows.
pub type Fits = Vec<(usize, Fitted)>;

/// Breaks lines so that they fit.
pub struct Fit {
    pub sheet: Sheet,
    /// The lines; without them, all that are told to be too wide.
    pub rows: Option<Vec<Range<usize>>>,
    pub speller: Arc<Speller>,
    /// No longer wanted.
    pub stop: Arc<AtomicBool>,
    /// The rows with what came of each that was too wide.
    pub done: Box<dyn FnOnce(Fits) + Send>,
}

/// What the interface hears of it.
#[derive(Debug, Clone)]
pub enum News {
    /// There are new answers.
    Found,
    /// Every line has one.
    Over,
    Missing(Missing),
}

#[derive(Default)]
struct Wanted {
    sheet: Option<Sheet>,
    /// The lines somebody sees.
    seen: Vec<Line>,
    fits: VecDeque<Fit>,
    /// Something is going on that has to be quick.
    rests: bool,
    /// Nobody sees the script now: libass is not kept for it.
    away: bool,
    /// Somebody came back to it. Until then they may only pass through on the
    /// way to another one.
    stays: Option<Instant>,
    /// When to look at what changed or is seen, and when to go on.
    soon: Option<Instant>,
    quiet: Option<Instant>,
    ends: bool,
}

impl Wanted {
    /// Nobody sees the script or asks about a line of it.
    fn is_idle(&self) -> bool {
        self.away && self.fits.is_empty() && self.seen.is_empty()
    }
}

#[derive(Default)]
struct Shared {
    wanted: Mutex<Wanted>,
    wakes: Condvar,
    /// By what a line's width depends on.
    answers: RwLock<HashMap<u64, bool>>,
    left: AtomicUsize,
}

impl Shared {
    fn wanted(&self) -> MutexGuard<'_, Wanted> {
        self.wanted.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Something is new for somebody who waits for the next frame.
    fn after_frame(&self, change: impl FnOnce(&mut Wanted)) {
        let now = Instant::now();
        let mut wanted = self.wanted();
        change(&mut wanted);
        wanted.quiet = Some(now + QUIET);
        if wanted.soon.is_none() {
            wanted.soon = Some(now + FRAME);
            self.wakes.notify_one();
        }
    }

    fn answer(&self, line: &Line) -> Option<bool> {
        if line.comment {
            return Some(false);
        }
        self.answers.read().unwrap_or_else(|e| e.into_inner()).get(&key(line)).copied()
    }

    fn change(&self, change: impl FnOnce(&mut HashMap<u64, bool>)) {
        change(&mut self.answers.write().unwrap_or_else(|e| e.into_inner()));
    }
}

fn key(line: &Line) -> u64 {
    let mut hasher = DefaultHasher::new();
    (&line.text, &line.style, &line.margins[..2], &line.effect).hash(&mut hasher);
    hasher.finish()
}

/// The thread that measures. It ends with this.
pub struct Widths(Arc<Shared>);

impl Widths {
    pub fn start(tell: impl Fn(News) + Send + 'static) -> Self {
        let shared = Arc::new(Shared::default());
        let own = shared.clone();
        let run = move || {
            priority::step_back();
            Worker { shared: own, tell: Box::new(tell), sheet: None, ruler: None, todo: Vec::new() }.run();
        };
        if let Err(error) = std::thread::Builder::new().name("widths".into()).spawn(run) {
            log::error!("no thread for the widths of lines: {error}");
        }
        Widths(shared)
    }

    fn want(&self, change: impl FnOnce(&mut Wanted)) {
        change(&mut self.0.wanted());
        self.0.wakes.notify_one();
    }

    /// Goes on with another version of the script, the fonts or the picture.
    pub fn set(&self, sheet: Sheet) {
        self.0.after_frame(|wanted| wanted.sheet = Some(sheet));
    }

    /// Leaves the machine to something else, as a file that is opened, or goes
    /// on.
    pub fn rest(&self, rests: bool) {
        self.want(|wanted| {
            wanted.rests = rests;
            wanted.quiet = Some(Instant::now() + QUIET);
        });
    }

    /// Nobody sees the script, or somebody does again. What was found stays.
    pub fn leave(&self, away: bool) {
        self.want(|wanted| {
            let is_back = wanted.away && !away;
            wanted.away = away;
            if away {
                // Who comes back asks again.
                wanted.seen.clear();
            }
            wanted.stays = is_back.then(|| Instant::now() + QUIET);
        });
    }

    /// Whether a line is wider than the picture. None until that is known.
    pub fn answer(&self, line: &Line) -> Option<bool> {
        self.0.answer(line)
    }

    /// The user sees this line and there is no answer yet.
    pub fn see(&self, line: &Line) {
        self.0.after_frame(|wanted| wanted.seen.push(line.clone()));
    }

    pub fn fit(&self, fit: Fit) {
        self.want(|wanted| wanted.fits.push_back(fit));
    }

    /// How many lines wait to be measured.
    pub fn left(&self) -> usize {
        self.0.left.load(Relaxed)
    }
}

impl Drop for Widths {
    fn drop(&mut self) {
        self.want(|wanted| wanted.ends = true);
    }
}

struct Worker {
    shared: Arc<Shared>,
    tell: Box<dyn Fn(News) + Send>,
    /// What the answers are for.
    sheet: Option<Sheet>,
    ruler: Option<Ruler>,
    /// The rows of its script that were not looked at, in order.
    todo: Vec<Range<usize>>,
}

/// The rows that are still to be done after `removed` rows at `row` became
/// `added` others.
fn follow(todo: &mut Vec<Range<usize>>, row: usize, removed: usize, added: usize) {
    let end = row + removed;
    let mut after = Vec::with_capacity(todo.len() + 2);
    let mut push = |rows: Range<usize>| {
        if rows.is_empty() {
            return;
        }
        match after.last_mut() {
            Some(Range { end, .. }) if *end >= rows.start => *end = rows.end.max(*end),
            _ => after.push(rows),
        }
    };
    for rows in todo.iter() {
        push(rows.start.min(row)..rows.end.min(row));
    }
    push(row..row + added);
    for rows in todo.iter() {
        push(rows.start.max(end) - removed + added..rows.end.max(end) - removed + added);
    }
    *todo = after;
}

impl Worker {
    fn run(mut self) {
        let mut told = Instant::now();
        let mut has_news = false;
        // When libass goes, while nobody needs it.
        let mut goes_at = None;
        loop {
            let (sheet, seen, fit, goes_on, away) = {
                let mut wanted = self.shared.wanted();
                let goes_on = loop {
                    if wanted.ends {
                        return;
                    }
                    let now = Instant::now();
                    if wanted.is_idle() {
                        let at = *goes_at.get_or_insert(now + LINGER);
                        if self.ruler.is_some() && at <= now {
                            break false;
                        }
                        let still = if self.ruler.is_some() { at - now } else { Duration::MAX };
                        wanted = self.shared.wakes.wait_timeout(wanted, still).unwrap_or_else(|e| e.into_inner()).0;
                        continue;
                    }
                    if let Some(stays) = wanted.stays.filter(|at| *at > now && wanted.fits.is_empty()) {
                        wanted =
                            self.shared.wakes.wait_timeout(wanted, stays - now).unwrap_or_else(|e| e.into_inner()).0;
                        continue;
                    }
                    goes_at = None;
                    let may = !self.todo.is_empty() && !wanted.rests && !wanted.away;
                    let on = may.then(|| wanted.quiet.unwrap_or(now));
                    let goes_on = on.is_some_and(|on| on <= now);
                    if goes_on || !wanted.fits.is_empty() || wanted.soon.is_some_and(|soon| soon <= now) {
                        break goes_on;
                    }
                    let next = [on, wanted.soon].into_iter().flatten().min();
                    let still = next.map_or(Duration::MAX, |next| next - now);
                    wanted = self.shared.wakes.wait_timeout(wanted, still).unwrap_or_else(|e| e.into_inner()).0;
                };
                if wanted.is_idle() {
                    (None, Vec::new(), None, false, true)
                } else {
                    wanted.soon = None;
                    let seen = std::mem::take(&mut wanted.seen);
                    (wanted.sheet.take(), seen, wanted.fits.pop_front(), goes_on, false)
                }
            };
            if away {
                self.ruler = None;
                continue;
            }
            if self.ruler.is_none() {
                match Ruler::new() {
                    Ok(ruler) => {
                        self.ruler = Some(ruler);
                        self.take_up();
                    }
                    Err(missing) => return (self.tell)(News::Missing(missing)),
                }
            }
            if let Some(sheet) = sheet {
                self.set(sheet);
            }
            if let Some(fit) = fit {
                self.fit(fit);
            }
            if !seen.is_empty() && self.sheet.is_some() {
                for line in seen {
                    self.measure(&line);
                }
                (self.tell)(News::Found);
                has_news = false;
            }
            if goes_on {
                has_news |= self.go_on();
            }
            if self.todo.is_empty() {
                if self.shared.left.swap(0, Relaxed) > 0 || has_news {
                    (self.tell)(News::Over);
                    self.forget();
                }
                has_news = false;
            } else if has_news && told.elapsed() > PAUSE {
                (self.tell)(News::Found);
                (told, has_news) = (Instant::now(), false);
            }
        }
    }

    fn set(&mut self, sheet: Sheet) {
        let is_same = self.sheet.as_ref().is_some_and(|old| {
            old.size == sheet.size
                && old.is_plain == sheet.is_plain
                && old.fonts == sheet.fonts
                && old.script.same_script(&sheet.script)
        });
        if let (true, Some(old)) = (is_same, &self.sheet) {
            let changes = sheet.script.changes(&old.script);
            follow(&mut self.todo, changes.row, changes.removed, changes.added);
        } else {
            self.shared.change(HashMap::clear);
            self.todo = vec![0..sheet.script.len()];
            self.todo.retain(|rows| !rows.is_empty());
        }
        self.sheet = Some(sheet);
        self.take_up();
        self.count();
    }

    /// Has the ruler measure with what the answers are for.
    fn take_up(&mut self) {
        if let (Some(ruler), Some(sheet)) = (&mut self.ruler, &self.sheet) {
            if sheet.is_plain {
                ruler.set(&width::smallest(&sheet.script), &sheet.fonts, sheet.size);
            } else {
                ruler.set(&sheet.script, &sheet.fonts, sheet.size);
            }
        }
    }

    fn count(&self) {
        self.shared.left.store(self.todo.iter().map(Range::len).sum(), Relaxed);
    }

    /// Finds the answer for a line, if there was none. True when it is one to
    /// show.
    fn measure(&mut self, line: &Line) -> bool {
        let Some(ruler) = &mut self.ruler else { return false };
        if self.shared.answer(line).is_some() {
            return false;
        }
        let is_wide = ruler.reach(line).is_some_and(Reach::is_outside);
        self.shared.change(|answers| {
            answers.insert(key(line), is_wide);
        });
        is_wide
    }

    /// Goes through the rows that are left for a moment.
    fn go_on(&mut self) -> bool {
        let start = Instant::now();
        let mut found = false;
        while let Some(rows) = self.todo.first_mut() {
            let row = rows.start;
            rows.start += 1;
            if rows.start >= rows.end {
                self.todo.remove(0);
            }
            let line = self.sheet.as_ref().and_then(|sheet| sheet.script.line(row)).cloned();
            found |= line.is_some_and(|line| self.measure(&line));
            if start.elapsed() > SLICE {
                break;
            }
        }
        if !self.todo.is_empty() {
            self.count();
        }
        found
    }

    /// Answers for lines that are no longer there, once they are the most.
    fn forget(&self) {
        const SPARE: usize = 10_000;
        let Some(sheet) = &self.sheet else { return };
        let count = self.shared.answers.read().unwrap_or_else(|e| e.into_inner()).len();
        if count > sheet.script.len() * 2 + SPARE {
            let keys: std::collections::HashSet<u64> = sheet.script.iter().map(|(_, line)| key(line)).collect();
            self.shared.change(|answers| answers.retain(|key, _| keys.contains(key)));
        }
    }

    fn fit(&mut self, fit: Fit) {
        let Fit { sheet, rows, speller, stop, done } = fit;
        let only_told = rows.is_none();
        let mut found = Vec::new();
        for row in rows.unwrap_or_else(|| vec![0..sheet.script.len()]).into_iter().flatten() {
            if stop.load(Relaxed) || self.shared.wanted().ends {
                break;
            }
            let Some(line) = sheet.script.line(row).filter(|line| !line.comment) else { continue };
            if only_told {
                if self.shared.answer(line).is_none() {
                    self.take_up();
                    self.measure(line);
                }
                if self.shared.answer(line) != Some(true) {
                    continue;
                }
            }
            let Some(ruler) = &mut self.ruler else { break };
            // As the picture here shows it, also where players have their own.
            ruler.set(&sheet.script, &sheet.fonts, sheet.size);
            match ruler.fit(line, &speller) {
                Fitted::AsItWas => {}
                fitted => found.push((row, fitted)),
            }
        }
        self.take_up();
        done(found);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rows_left_follow_an_edit() {
        let after = |todo: &[Range<usize>], row, removed, added| {
            let mut todo = todo.to_vec();
            follow(&mut todo, row, removed, added);
            todo
        };
        assert_eq!(after(&[], 3, 1, 1), [3..4]);
        assert_eq!(after(&[5..10], 3, 1, 1), [3..4, 5..10]);
        assert_eq!(after(&[5..10], 4, 0, 2), [4..6, 7..12]);
        assert_eq!(after(&[5..10], 5, 0, 2), [5..12]);
        assert_eq!(after(&[5..10], 6, 2, 0), [5..8]);
        assert_eq!(after(&[0..2, 5..10], 1, 6, 1), [0..5]);
        assert_eq!(after(&[0..2], 1, 1, 0), [0..1]);
        assert_eq!(after(&[0..2], 5, 0, 0), [0..2]);
    }
}
