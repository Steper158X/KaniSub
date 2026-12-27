//! The glossary of the series that the open script is of: found with it, kept
//! in a file beside it, and shown while translating. What a glossary is and
//! which lines follow it is in `kanisub_core::glossary`; why all this is as it
//! is, in docs/decisions/glossary.md.

mod dialog;
mod entry;
mod here;
mod view;

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    sync::Arc,
    time::Duration,
};

use kanisub_core::glossary::{Checker, Entry, Glossary, merge::merge, naming};
use nsh_core::{element::SignalEquals, prelude::*};

pub use self::{
    dialog::glossary as look_after,
    entry::{Draft, add as add_entry},
    here::Here,
    view::{chips, marks, original_items, speech, waiting},
};
use crate::{
    editor::{Editor, Modal, Status},
    hotkeys::Where,
    icons::Icon,
    layout::Layout,
    platform::{
        files::{HAVE_PLACES, Place},
        glossary::{self as files, About, Home, Shelved, Stamp},
        settings, work,
    },
    scripts::File,
    settings::{Kept, kept, once},
};

/// How long a change waits for others before it is written.
const LATER: Duration = Duration::from_secs(1);
/// How often the file is looked at, for what another window wrote.
const LOOK: Duration = Duration::from_secs(2);
/// Files the user chose, by series.
const CHOICES: &str = "glossary_for";
const MOST_CHOICES: usize = 200;
const MOST_STEPS: usize = 200;

/// A glossary and its file, the same for all tabs that have it. One that was
/// left is still written to its end.
struct Shelf {
    home: Home,
    now: RefCell<Arc<Glossary>>,
    /// As the file had it when it was last read or written here.
    had: RefCell<Arc<Glossary>>,
    stamp: Cell<Stamp>,
    /// There is something to write.
    is_due: Cell<bool>,
    /// Something waits until it is written.
    is_waiting: Cell<bool>,
    /// The file is being read or written.
    is_busy: Cell<bool>,
    /// Somebody looks for what other windows write into it.
    is_watched: Cell<bool>,
}

impl Shelf {
    fn new(home: Home, glossary: Arc<Glossary>, stamp: Stamp) -> Rc<Self> {
        let (now, had) = (RefCell::new(glossary.clone()), RefCell::new(glossary));
        let no = || Cell::new(false);
        let stamp = Cell::new(stamp);
        Rc::new(Shelf { home, now, had, stamp, is_due: no(), is_waiting: no(), is_busy: no(), is_watched: no() })
    }

    fn of(shelved: Shelved) -> Rc<Self> {
        let shelf = Shelf::new(shelved.home, shelved.glossary, shelved.stamp);
        if let Some(mine) = shelved.mine {
            *shelf.now.borrow_mut() = mine;
            shelf.is_due.set(true);
        }
        shelf
    }

    fn now(&self) -> Arc<Glossary> {
        self.now.borrow().clone()
    }

    /// Something of it is not in the file yet, or on its way there.
    fn is_unwritten(&self) -> bool {
        self.is_due.get() || self.is_busy.get()
    }

    async fn wait(&self) {
        while self.is_busy.get() {
            timer(Duration::from_millis(5)).await;
        }
    }

    /// `theirs` is in the file by now: what was changed here since `base`
    /// goes on top. Whether that made something else of what is here.
    fn take(&self, base: &Glossary, theirs: Arc<Glossary>, stamp: Stamp) -> bool {
        let now = self.now();
        let merged = if *now == *base { theirs.clone() } else { Arc::new(merge(base, &now, &theirs)) };
        *self.had.borrow_mut() = theirs;
        self.stamp.set(stamp);
        let is_other = *merged != *now;
        *self.now.borrow_mut() = merged;
        is_other
    }

    /// Writes what is due. `Ok(true)` when others had changed something.
    async fn keep(&self) -> Result<bool, String> {
        self.wait().await;
        if !self.is_due.replace(false) {
            return Ok(false);
        }
        self.is_busy.set(true);
        let (inside, home, base, mine) = (files::inside(), self.home.clone(), self.had.borrow().clone(), self.now());
        let sent = mine.clone();
        let done = work::run(move || inside.write(&home, &base, &sent)).await;
        self.is_busy.set(false);
        match done {
            Some(Ok((merged, stamp))) => Ok(self.take(&mine, merged, stamp)),
            failed => {
                self.is_due.set(true);
                let why = failed.and_then(Result::err).map(|error| error.to_string());
                Err(why.unwrap_or_else(|| "the file could not be written".to_owned()))
            }
        }
    }

    /// Whether it is one with that one: they have the same file.
    fn is_of(&self, home: &Home) -> bool {
        self.home == *home && home.key().is_some_and(|key| !key.is_empty())
    }

    /// The file was read once more for another tab, which may have something
    /// to put into it.
    fn join(&self, other: &Shelf) {
        if !self.is_busy.get() {
            let base = self.had.borrow().clone();
            self.take(&base, other.had.borrow().clone(), other.stamp.get());
        }
        if other.is_due.get() {
            let both = merge(&other.had.borrow(), &other.now(), &self.now());
            *self.now.borrow_mut() = Arc::new(both);
            self.is_due.set(true);
        }
    }

    /// Reads the file again if somebody wrote it.
    async fn look(&self) -> bool {
        if self.is_busy.get() || self.is_due.get() {
            return false;
        }
        self.is_busy.set(true);
        let (inside, home, was) = (files::inside(), self.home.clone(), self.stamp.get());
        let read = work::run(move || {
            let now = files::stamp(&home);
            // One that is gone stays here, and is written with the next change.
            (now != was && now.is_some()).then(|| inside.read(&home)).flatten()
        });
        let read = read.await.flatten();
        self.is_busy.set(false);
        let Some(read) = read else { return false };
        let base = self.had.borrow().clone();
        self.take(&base, read.glossary, read.stamp)
    }
}

/// Something done to the glossary, to take it back.
#[derive(Clone)]
struct Step {
    before: Arc<Glossary>,
    after: Arc<Glossary>,
}

type Steps = (Vec<Step>, Vec<Step>);

#[derive(Clone, Copy, PartialEq)]
pub struct Glossaries {
    /// Whether the user wants any of this. Nothing else asks for that: while
    /// it is off there is no checker, no offer and no file here, and whoever
    /// goes by those has nothing to say.
    pub is_on: Kept<bool>,
    /// Ready for looking at lines. `None` while there is not one entry.
    pub checker: Signal<Option<Arc<Checker>>>,
    /// What programs propose for it.
    pub offered: Signal<Arc<Glossary>>,
    /// What the file is called, and where it is, once there is one.
    pub file: Signal<Option<(String, String)>>,
    shelf: Signal<Option<Rc<Shelf>>>,
    offers: Signal<Option<Rc<Shelf>>>,
    /// Changes with both.
    now: Signal<Arc<Glossary>>,
    /// Those that were left with something still to be written.
    left: Signal<Vec<Rc<Shelf>>>,
    /// The two of the open script, while all of this is off.
    resting: Signal<Option<[Option<Rc<Shelf>>; 2]>>,
    /// Counts what makes an answer that is on its way one too late: another
    /// script, and turning this off.
    round: Signal<u64>,
    /// The script whose glossary this is.
    about: Signal<About>,
    /// Its glossary is being looked for.
    is_looking: Signal<bool>,
    /// To take back, and to do again.
    steps: Signal<Steps>,
    /// The words of the active line, while it is translated.
    pub here: Signal<Here>,
    /// Those of all tabs.
    all: Signal<Vec<Glossaries>>,
}

/// Tells of the glossary, in the status line.
fn is_of_glossary(status: &Status) -> bool {
    matches!(
        status,
        Status::GlossaryDamaged(..)
            | Status::NoGlossary(_)
            | Status::GlossaryMoved(_)
            | Status::GlossaryAdded(_)
            | Status::EntriesCame(..)
            | Status::NothingToInsert
            | Status::NothingToLeave
            | Status::MarksLeft(_)
    )
}

fn series_key(about: &About) -> String {
    let folder = about.place.as_ref().and_then(Place::folder).and_then(|folder| folder.key()).unwrap_or_default();
    let series = naming::series(&about.name).to_lowercase();
    // One that was never saved has no name that says anything.
    if about.place.is_none() { String::new() } else { format!("{folder}\n{series}") }
}

fn choices() -> Vec<(String, String)> {
    settings::read(CHOICES).and_then(|kept| serde_json::from_str(&kept).ok()).unwrap_or_default()
}

/// The next scripts of the series take this file, or none at all.
fn choose(about: &About, file: Option<String>) {
    if about.place.is_none() {
        return;
    }
    let key = series_key(about);
    let mut all = choices();
    all.retain(|(of, _)| *of != key);
    all.extend(file.map(|file| (key, file)));
    all.drain(..all.len().saturating_sub(MOST_CHOICES));
    settings::write(CHOICES, serde_json::json!(all).to_string());
}

fn about(file: &File) -> About {
    let place = file.place.clone().or_else(|| Place::of(&file.origin));
    let name = place.as_ref().map_or_else(|| file.name.clone(), Place::name);
    let about = About { is_restored: place.is_none() && !file.name.is_empty(), place, name, chosen: None };
    let key = series_key(&about);
    let chosen = if about.place.is_some() { choices().into_iter().find(|(of, _)| *of == key) } else { None };
    About { chosen: chosen.map(|(_, file)| file), ..about }
}

impl Glossaries {
    pub fn new() -> Self {
        let never = || SignalEquals::Never;
        let new = Glossaries {
            is_on: once("glossary_everywhere", || kept("glossary", true).in_all_windows()),
            checker: signal_with(None, never()),
            offered: signal_with(Arc::default(), never()),
            file: signal(None),
            shelf: signal_with(None, never()),
            offers: signal_with(None, never()),
            now: signal_with(Arc::default(), never()),
            left: signal_with(Vec::new(), never()),
            resting: signal_with(None, never()),
            round: signal(0),
            about: signal_with(About::default(), never()),
            is_looking: signal(false),
            steps: signal_with(Steps::default(), never()),
            here: signal(Here::default()),
            all: once("glossaries", || signal_with(Vec::new(), never())),
        };
        new.all.update(|all| all.push(new));
        new
    }

    /// The tab is closed.
    pub fn close(self) {
        self.leave();
        self.resting.set(None);
        self.all.update(|all| all.retain(|one| *one != self));
    }

    /// Those that have this shelf, for their glossary or for its offers.
    fn users(self, shelf: &Rc<Shelf>) -> Vec<Glossaries> {
        self.all.with_untracked(|all| {
            all.iter().copied().filter(|one| one.is_open(shelf) || one.has_offers(shelf)).collect()
        })
    }

    /// The shelf another tab has for this file already, with what this one
    /// brings; or this one.
    fn shared(self, shelf: Rc<Shelf>) -> Rc<Shelf> {
        let all = self.all.get_untracked();
        let shelves = all.iter().flat_map(|one| [one.shelf.get_untracked(), one.offers.get_untracked()]).flatten();
        let Some(theirs) = shelves.into_iter().find(|theirs| theirs.is_of(&shelf.home)) else { return shelf };
        if !Rc::ptr_eq(&theirs, &shelf) {
            theirs.join(&shelf);
            self.stir(&theirs);
        }
        theirs
    }

    /// Shows what became of a shelf, in all tabs that have it.
    fn stir(self, shelf: &Rc<Shelf>) {
        batch(|| {
            for one in self.users(shelf) {
                if one.is_open(shelf) {
                    one.show();
                } else {
                    one.show_offers();
                }
            }
        });
    }

    /// Tabs of the same series that have no glossary yet get this one, which
    /// was only just begun.
    fn begin(self, shelf: Rc<Shelf>) {
        let key = self.about.with_untracked(series_key);
        self.put(shelf.clone());
        for one in self.all.get_untracked() {
            let is_same = shelf.home.is_for_all() || !key.is_empty() && one.about.with_untracked(series_key) == key;
            if is_same && one.is_on.get_untracked() && one.shelf.with_untracked(Option::is_none) {
                one.is_looking.set(false);
                one.put(shelf.clone());
            }
        }
    }

    fn has_offers(self, shelf: &Rc<Shelf>) -> bool {
        self.offers.with_untracked(|open| open.as_ref().is_some_and(|open| Rc::ptr_eq(open, shelf)))
    }

    fn is_open(self, shelf: &Rc<Shelf>) -> bool {
        self.shelf.with_untracked(|open| open.as_ref().is_some_and(|open| Rc::ptr_eq(open, shelf)))
    }

    /// Shows what is on the shelf.
    fn show(self) {
        batch(|| {
            let shelf = self.shelf.get_untracked();
            let now = shelf.as_ref().map(|shelf| shelf.now()).unwrap_or_default();
            self.file.set(shelf.map(|shelf| (shelf.home.name(), shelf.home.shown())));
            // Making one takes a moment: tabs of a series have the same.
            let theirs = self.all.with_untracked(|all| {
                let is_it = |checker: &Arc<Checker>| Arc::ptr_eq(checker.glossary(), &now);
                all.iter().find_map(|one| one.checker.get_untracked().filter(is_it))
            });
            let checker = || theirs.unwrap_or_else(|| Arc::new(Checker::new(now.clone())));
            self.checker.set((!now.is_empty()).then(checker));
            self.now.set(now);
        });
    }

    fn show_offers(self) {
        self.offered
            .set(self.offers.with_untracked(|shelf| shelf.as_ref().map(|shelf| shelf.now())).unwrap_or_default());
    }

    // --- Finding it ---

    /// Another script is on screen.
    pub fn opened(self, editor: Editor) {
        self.leave();
        self.about.set(editor.file.with_untracked(about));
        self.resting.set(None);
        if self.is_on.get_untracked() {
            self.find(editor);
        }
    }

    /// Nothing is open any more. What is due is written to its end.
    fn leave(self) {
        let shelves = [self.shelf.get_untracked(), self.offers.get_untracked()];
        batch(|| {
            self.round.update(|round| *round += 1);
            self.is_looking.set(false);
            self.left.update(|left| left.extend(shelves.into_iter().flatten().filter(|shelf| shelf.is_unwritten())));
            self.shelf.set(None);
            self.offers.set(None);
            self.steps.set(Steps::default());
            self.show();
            self.show_offers();
        });
        work::start(self.keep());
    }

    /// Follows the switch.
    fn turned(self, editor: Editor, is_on: bool) {
        if !is_on {
            if editor.modal.with_untracked(|modal| matches!(modal, Some(Modal::Glossary(_) | Modal::Term(_)))) {
                editor.modal.set(None);
            }
            if editor.status.with_untracked(is_of_glossary) {
                editor.status.set(Status::Ready);
            }
            self.resting.set(Some([self.shelf.get_untracked(), self.offers.get_untracked()]));
            return self.leave();
        }
        match self.resting.get_untracked() {
            Some([Some(shelf), offers]) => {
                self.put(shelf.clone());
                self.offers.set(offers.clone());
                self.show_offers();
                offers.iter().for_each(|shelf| self.watch(shelf.clone()));
                // Others may have gone on with them.
                work::start(async move {
                    for shelf in std::iter::once(shelf).chain(offers) {
                        shelf.wait().await;
                        shelf.look().await;
                        self.stir(&shelf);
                    }
                });
            }
            _ => self.find(editor),
        }
        self.resting.set(None);
        // The script may have been saved at another place meanwhile.
        self.saved(editor);
    }

    fn find(self, editor: Editor) {
        self.is_looking.set(true);
        let (round, about) = (self.round.get_untracked(), self.about.get_untracked());
        work::start(async move {
            // It may be the file that was left just now.
            self.keep().await;
            let (inside, key) = (files::inside(), series_key(&about));
            let found = work::run(move || {
                let offers = inside.offers(&key);
                let waiting = offers.as_ref().and_then(|home| inside.read(home));
                (inside.find(&about), offers, waiting)
            });
            let found = found.await;
            if self.round.get_untracked() != round {
                return;
            }
            self.is_looking.set(false);
            let Some((search, offers, waiting)) = found else { return };
            if let Some(found) = search.found {
                if found.lost > 0 {
                    editor.status.set(Status::GlossaryDamaged(found.home.name(), found.lost));
                }
                self.put_and_keep(editor, Shelf::of(found));
            } else if let Some(name) = search.damaged {
                editor.status.set(Status::NoGlossary(name));
            }
            if let Some(home) = offers {
                let shelf = waiting.map_or_else(|| Shelf::new(home, Arc::default(), None), Shelf::of);
                // A program may have been quicker.
                if let Some(early) = self.offers.get_untracked() {
                    let both = merge(&Glossary::default(), &early.now(), &shelf.now());
                    *shelf.now.borrow_mut() = Arc::new(both);
                    shelf.is_due.set(true);
                }
                let shelf = self.shared(shelf);
                self.offers.set(Some(shelf.clone()));
                self.show_offers();
                self.watch(shelf);
            }
        });
    }

    /// Has this one, or the one another tab has of the same file. Which it is.
    fn put(self, shelf: Rc<Shelf>) -> Rc<Shelf> {
        let shelf = self.shared(shelf);
        self.shelf.set(Some(shelf.clone()));
        self.steps.set(Steps::default());
        self.show();
        self.watch(shelf.clone());
        shelf
    }

    /// The same for one from a file. What could not be written into it the last
    /// time is tried again.
    fn put_and_keep(self, editor: Editor, shelf: Rc<Shelf>) {
        let shelf = self.put(shelf);
        if shelf.is_due.get() {
            self.keep_soon(editor, shelf);
        }
    }

    /// Looks for what other windows write, as long as a tab has it.
    fn watch(self, shelf: Rc<Shelf>) {
        if !HAVE_PLACES || shelf.is_watched.replace(true) {
            return;
        }
        work::start(async move {
            loop {
                timer(LOOK).await;
                if self.users(&shelf).is_empty() {
                    return shelf.is_watched.set(false);
                }
                if shelf.look().await {
                    self.stir(&shelf);
                }
            }
        });
    }

    /// Until it is known whether there is one.
    async fn found(self) {
        while self.is_looking.get_untracked() {
            timer(Duration::from_millis(5)).await;
        }
    }

    /// The script was saved, maybe at another place than before.
    pub fn saved(self, editor: Editor) {
        if !self.is_on.get_untracked() {
            return;
        }
        let now = editor.file.with_untracked(about);
        let before = self.about.get_untracked();
        if now.place == before.place {
            return;
        }
        self.about.set(now.clone());
        let round = self.round.get_untracked();
        work::start(async move {
            self.found().await;
            if self.round.get_untracked() != round {
                return;
            }
            let Some(shelf) = self.shelf.get_untracked() else { return self.find(editor) };
            let _ = shelf.keep().await;
            let (inside, of) = (files::inside(), now.clone());
            let both = work::run(move || (inside.find(&of).found, inside.found(&of))).await;
            let Some((found, new)) = both else { return };
            if self.round.get_untracked() != round || !self.is_open(&shelf) {
                return;
            }
            // It was only waiting for the script to have a place.
            let waited = before.place.is_none() && shelf.home.is_inside;
            let next = match (found, new) {
                (Some(found), _) if found.home == shelf.home => return,
                (Some(found), _) if waited => {
                    let next = Shelf::of(found);
                    let both = merge(&Glossary::default(), &shelf.now(), &next.now());
                    *next.now.borrow_mut() = Arc::new(both);
                    next
                }
                (None, Some(home)) if waited => {
                    if home.is_inside {
                        choose(&now, home.key());
                    }
                    let next = Shelf::new(home, Arc::default(), None);
                    *next.now.borrow_mut() = shelf.now();
                    next
                }
                // The new file is of the same series to the user.
                _ => return choose(&now, shelf.home.key()),
            };
            next.is_due.set(true);
            let next = self.put(next);
            match next.keep().await {
                Ok(_) => {
                    let (inside, home) = (files::inside(), shelf.home.clone());
                    if self.users(&shelf).is_empty() {
                        work::run(move || inside.remove(&home)).await;
                    }
                    editor.status.set(Status::GlossaryMoved(next.home.shown()));
                }
                Err(error) => editor.status.set(Status::GlossaryNotKept(error)),
            }
            self.move_offers(&now).await;
        });
    }

    async fn move_offers(self, now: &About) {
        let Some(old) = self.offers.get_untracked().filter(|old| !old.now().is_empty()) else { return };
        let Some(home) = files::inside().offers(&series_key(now)) else { return };
        let (inside, of) = (files::inside(), home.clone());
        let there = work::run(move || inside.read(&of)).await.flatten();
        if self.offers.with_untracked(|open| open.as_ref().is_none_or(|open| !Rc::ptr_eq(open, &old))) {
            return;
        }
        let next = there.map_or_else(|| Shelf::new(home, Arc::default(), None), Shelf::of);
        let both = merge(&Glossary::default(), &old.now(), &next.now());
        *next.now.borrow_mut() = Arc::new(both);
        next.is_due.set(true);
        let next = self.shared(next);
        self.offers.set(Some(next.clone()));
        self.show_offers();
        self.watch(next.clone());
        if next.keep().await.is_ok() && self.users(&old).is_empty() {
            let (inside, home) = (files::inside(), old.home.clone());
            work::run(move || inside.remove(&home)).await;
        }
    }

    /// Takes the file at `place` for the series from now on; without one, the
    /// series has none until the user says so.
    pub async fn choose_file(self, editor: Editor, place: Option<Place>) {
        let Some(place) = place else { return };
        let (key, round) = (place.key(), self.round.get_untracked());
        #[cfg(not(target_arch = "wasm32"))]
        let read = {
            let inside = files::inside();
            work::run(move || inside.open(place.path())).await
        };
        #[cfg(target_arch = "wasm32")]
        let read: Option<Result<Shelved, String>> = {
            let _ = place;
            None
        };
        match read {
            _ if self.round.get_untracked() != round => {}
            Some(Ok(found)) => {
                if found.lost > 0 {
                    editor.status.set(Status::GlossaryDamaged(found.home.name(), found.lost));
                }
                self.about.with_untracked(|about| choose(about, key));
                let old = self.keep();
                self.put_and_keep(editor, Shelf::of(found));
                old.await;
            }
            Some(Err(name)) => editor.status.set(Status::NoGlossary(name)),
            None => {}
        }
    }

    /// The series gets another glossary, empty and in a file of its own. The
    /// one there was stays where it is.
    pub fn begin_new(self) {
        let round = self.round.get_untracked();
        work::start(async move {
            self.keep().await;
            let (inside, of) = (files::inside(), self.about.get_untracked());
            let home = work::run(move || inside.found(&of)).await.flatten();
            let Some(home) = home.filter(|_| self.round.get_untracked() == round) else { return };
            self.about.with_untracked(|about| choose(about, home.key()));
            self.put(Shelf::new(home, Arc::default(), None));
        });
    }

    // --- Changing it ---

    /// Does `change` to the glossary, as a step to take back. The first one
    /// begins the glossary.
    pub fn change(self, editor: Editor, change: impl FnOnce(&mut Glossary) + 'static) {
        if !self.is_on.get_untracked() {
            return;
        }
        if self.shelf.with_untracked(Option::is_some) {
            return self.change_now(editor, change);
        }
        let round = self.round.get_untracked();
        work::start(async move {
            self.found().await;
            if self.shelf.with_untracked(Option::is_none) {
                let about = self.about.get_untracked();
                let (inside, of) = (files::inside(), about.clone());
                let home = work::run(move || inside.found(&of)).await.flatten();
                if self.round.get_untracked() != round {
                    return;
                }
                let home = home.unwrap_or_else(Home::nowhere);
                if self.shelf.with_untracked(Option::is_none) {
                    if home.is_inside && about.place.is_some() {
                        choose(&about, home.key());
                        editor.status.set(Status::GlossaryMoved(home.shown()));
                    }
                    self.begin(Shelf::new(home, Arc::default(), None));
                }
            }
            if self.round.get_untracked() == round {
                self.change_now(editor, change);
            }
        });
    }

    fn change_now(self, editor: Editor, change: impl FnOnce(&mut Glossary)) {
        let Some(shelf) = self.shelf.get_untracked() else { return };
        let before = shelf.now();
        let mut after = Glossary::clone(&before);
        change(&mut after);
        if after == *before {
            return;
        }
        let after = Arc::new(after);
        self.steps.update(|(undo, redo)| {
            undo.push(Step { before, after: after.clone() });
            let extra = undo.len().saturating_sub(MOST_STEPS);
            undo.drain(..extra);
            redo.clear();
        });
        self.lay(editor, &shelf, after);
    }

    fn lay(self, editor: Editor, shelf: &Rc<Shelf>, glossary: Arc<Glossary>) {
        *shelf.now.borrow_mut() = glossary;
        self.stir(shelf);
        self.keep_soon(editor, shelf.clone());
    }

    pub fn can_undo(self) -> bool {
        self.steps.with(|(undo, _)| !undo.is_empty())
    }

    pub fn can_redo(self) -> bool {
        self.steps.with(|(_, redo)| !redo.is_empty())
    }

    /// Takes the last step back, or does it `again`. What another window did
    /// since stays.
    pub fn undo(self, editor: Editor, again: bool) {
        let Some(shelf) = self.shelf.get_untracked() else { return };
        let mut step = None;
        self.steps.update(|(undo, redo)| {
            let (from, to) = if again { (redo, undo) } else { (undo, redo) };
            step = from.pop();
            to.extend(step.clone());
        });
        let Some(Step { before, after }) = step else { return };
        let (from, to) = if again { (before, after) } else { (after, before) };
        let next = Arc::new(merge(&from, &to, &shelf.now()));
        self.lay(editor, &shelf, next);
    }

    fn keep_soon(self, editor: Editor, shelf: Rc<Shelf>) {
        shelf.is_due.set(true);
        if shelf.is_waiting.replace(true) {
            return;
        }
        work::start(async move {
            timer(LATER).await;
            shelf.is_waiting.set(false);
            match shelf.keep().await {
                Ok(true) => self.stir(&shelf),
                Ok(_) => {}
                // The next change tries again.
                Err(error) => editor.status.set(Status::GlossaryNotKept(error)),
            }
        });
    }

    /// Whether something is not in its file yet.
    pub fn is_due(self) -> bool {
        let is_due = |shelf: &Option<Rc<Shelf>>| shelf.as_ref().is_some_and(|shelf| shelf.is_unwritten());
        self.shelf.with_untracked(is_due)
            || self.offers.with_untracked(is_due)
            || self.left.with_untracked(|left| left.iter().any(|shelf| shelf.is_unwritten()))
    }

    /// Writes what is due now, of the glossary that is open at this moment and
    /// of those that were left.
    pub fn keep(self) -> impl Future<Output = ()> + use<> {
        let open = [self.shelf.get_untracked(), self.offers.get_untracked()];
        let shelves: Vec<_> = open.into_iter().flatten().chain(self.left.get_untracked()).collect();
        async move {
            for shelf in shelves {
                match shelf.keep().await {
                    Ok(true) => self.stir(&shelf),
                    Ok(_) => {}
                    Err(error) => log::warn!("a glossary could not be written: {error}"),
                }
            }
            self.left.update(|left| left.retain(|shelf| shelf.is_unwritten()));
        }
    }

    // --- What programs propose ---

    /// Changes what waits for the user.
    pub fn change_offers(self, editor: Editor, change: impl FnOnce(&mut Glossary)) {
        if !self.is_on.get_untracked() {
            return;
        }
        let shelf = self.offers.get_untracked().unwrap_or_else(|| {
            let shelf = Shelf::new(Home::nowhere(), Arc::default(), None);
            self.offers.set(Some(shelf.clone()));
            shelf
        });
        let mut now = Glossary::clone(&shelf.now());
        change(&mut now);
        *shelf.now.borrow_mut() = Arc::new(now);
        self.stir(&shelf);
        self.keep_soon(editor, shelf);
    }
}

/// What can be done with the glossary from the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Term {
    /// The next word of the line's original that is not translated yet goes
    /// into the translation.
    Insert,
    /// What is selected becomes an entry.
    Add,
    Open,
    /// The selected lines are not marked for what they have now.
    Leave,
}

impl Term {
    pub fn label(self) -> String {
        match self {
            Term::Insert => t!("glossary.insert"),
            Term::Add => t!("glossary.add_to"),
            Term::Open => t!("glossary.open"),
            Term::Leave => t!("glossary.leave_lines"),
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            Term::Insert => Icon::CommitNext,
            Term::Add => Icon::AddWord,
            Term::Open => Icon::Glossary,
            Term::Leave => Icon::EyeOff,
        }
    }

    pub fn shortcuts(self) -> &'static [(&'static str, Where)] {
        match self {
            Term::Insert => &[("alt+g", Where::Translation)],
            Term::Add => &[("mod+shift+g", Where::Everywhere)],
            Term::Open => &[("f6", Where::Everywhere)],
            Term::Leave => &[],
        }
    }

    pub fn enabled(self, editor: Editor) -> bool {
        if !editor.glossary.is_on.get() {
            return false;
        }
        let is_shown = || editor.panels.layout.get() == Layout::Translation;
        match self {
            Term::Insert | Term::Leave => is_shown() && editor.glossary.checker.with(Option::is_some),
            Term::Add | Term::Open => true,
        }
    }

    pub fn run(self, editor: Editor) {
        match self {
            Term::Insert => editor.insert_term(),
            Term::Add => {
                let modal = editor.draft().modal(&editor.glossary.now.get_untracked());
                editor.modal.set(Some(modal));
            }
            Term::Open => editor.modal.set(Some(Modal::Glossary(None))),
            Term::Leave => editor.leave_lines(),
        }
    }
}

impl Editor {
    /// Lines with this original are not marked for the entry any more; with
    /// `None`, no line is.
    pub(crate) fn leave(self, entry: Entry, name: String, original: Option<Arc<str>>) {
        self.glossary.change(self, move |glossary| {
            if glossary.name(entry) != name {
                return;
            }
            if let Some(unmarked) = glossary.unmarked_mut(entry) {
                match original {
                    Some(original) => unmarked.leave(&original),
                    None => unmarked.everywhere = true,
                }
            }
        });
    }

    fn leave_lines(self) {
        let Some(checker) = self.glossary.checker.get_untracked() else { return };
        let chosen = self.chosen();
        let document = self.document();
        let mut left = Vec::new();
        for row in (0..document.len()).filter(|row| chosen.contains(*row)) {
            let Some(line) = document.line(row) else { continue };
            let original = kanisub_core::proposals::original(&document, line);
            left.extend(checker.line_misses(&document, line).into_iter().map(|miss| (miss.entry, original.clone())));
        }
        if left.is_empty() {
            return self.status.set(Status::NothingToLeave);
        }
        let rows = left.len();
        self.glossary.change(self, move |glossary| {
            for (entry, original) in left {
                if let Some(unmarked) = glossary.unmarked_mut(entry) {
                    unmarked.leave(&original);
                }
            }
        });
        self.status.set(Status::MarksLeft(rows));
    }
}
