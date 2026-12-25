//! The state all panels share, and what can be done to it.

use std::{ops::Range, rc::Rc, sync::Arc, time::Duration};

use kanisub_core::{
    Document, Edit, History, Line, Selection, Span, ass,
    charset::{Charset, Detection},
    edit::{self, Field, Side},
    format::Loss,
    plain::Import,
    search,
};
use nsh_base::{Editor as TextEditor, editor::EditorApi};
use nsh_core::{element::SignalEquals, prelude::*};

use crate::{
    ask::Answer,
    audio::{Audio, Stage},
    platform::{clipboard, media, work},
    recovery::{Copy, Keeper},
    scripts::{self, Discard, File, Lossy},
};

/// A command on more lines than this runs away from the interface, which
/// would stand still for longer than a few frames of the display.
const MANY: usize = 10_000;

/// The line under the panels: a key and its argument, so that it changes
/// language with everything else.
#[derive(Debug, Clone, PartialEq)]
pub enum Status {
    Ready,
    New,
    Loading(String),
    Opened(String, usize),
    /// In a charset other than UTF-8.
    OpenedIn(String, usize, &'static str),
    /// Out of a recovery copy.
    Restored(String, usize),
    /// Opened, but so many places in it are not as they should be.
    Damaged(String, usize),
    Saved(String),
    Failed(String),
    Replaced(usize),
    NotFound,
    KeyTaken,
    /// It is not a text file at all, or not one of its format.
    NotText(String),
    Unreadable(String),
    /// There are no recovery copies, or none could be written.
    NoCopies,
    NoCopy,
    /// About a sound.
    Sound(Stage),
}

#[derive(Clone, PartialEq)]
pub enum Modal {
    Shift,
    PasteOver,
    Preferences,
    About,
    /// Unsaved changes would be lost.
    Discard(Answer<Discard>),
    /// The charset of a file, its name and contents, is not certain.
    Charset {
        file: (String, Arc<Vec<u8>>),
        found: Detection,
        answer: Answer<Charset>,
    },
    /// How to make lines of a plain text.
    Import(Answer<Import>),
    /// The format of the file `name` cannot hold all of the script.
    Losses {
        name: String,
        losses: Vec<Loss>,
        answer: Answer<Lossy>,
    },
    /// Recovery copies to open.
    Copies {
        crashed: bool,
        copies: Vec<Copy>,
        answer: Answer<Copy>,
    },
}

/// What is looked for, kept while the panel is moved or closed.
#[derive(Clone, Copy, PartialEq)]
pub struct Needle {
    pub find: Signal<String>,
    pub with: Signal<String>,
    pub match_case: Signal<bool>,
}

/// Where the find panel sits while it is open.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Dock {
    Right,
    Bottom,
}

#[derive(Clone, Copy, PartialEq)]
pub struct Editor {
    pub(crate) history: Signal<History>,
    pub(crate) file: Signal<File>,
    /// Grows with every opened script: what is measured per file is
    /// measured again.
    pub opened: Signal<u32>,
    pub dirty: Signal<bool>,
    /// The state of the script that is in its file.
    pub(crate) saved: Signal<Option<u64>>,
    /// A save is on its way to the disk.
    pub(crate) saving: Signal<bool>,
    /// The files opened last, by where they are.
    pub recent: Signal<Vec<String>>,
    pub(crate) keeper: Keeper,
    pub selection: Signal<Selection>,
    pub styles: Signal<Vec<Arc<str>>>,
    pub status: Signal<Status>,
    /// A button of the open dialog has the keyboard.
    pub on_button: Signal<bool>,
    pub modal: Signal<Option<Modal>>,
    pub find: Signal<Option<Dock>>,
    pub needle: Needle,
    /// The time of the shown picture, in milliseconds.
    pub time: Signal<i32>,
    pub playing: Signal<bool>,
    pub audio: Audio,
    /// Playing stops here: the end of the line being played.
    until: Signal<Option<i32>>,
    /// What had the keyboard last, to give it back after a dialog.
    pub last_place: Signal<Place>,
    /// How many menus are open.
    pub menus: Signal<u32>,
    pub text_box: ComponentRef<TextEditor>,
    pub grid: ElementRef,
    /// The rows inside the grid, which scroll.
    pub rows_view: ElementRef,
}

/// The places the work goes on in.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Place {
    Grid,
    Text,
    Audio,
}

impl Editor {
    pub fn new() -> Self {
        let never = || SignalEquals::Never;
        let editor = Editor {
            history: signal_with(History::default(), never()),
            file: signal_with(File::default(), never()),
            opened: signal(0),
            dirty: signal(false),
            saved: signal(None),
            saving: signal(false),
            recent: signal(scripts::recent()),
            keeper: Keeper::new(),
            selection: signal(Selection::at(0)),
            styles: signal(Vec::new()),
            status: signal(Status::Ready),
            on_button: signal(false),
            modal: signal(None),
            find: signal(None),
            needle: Needle { find: signal(String::new()), with: signal(String::new()), match_case: signal(false) },
            time: signal(0),
            playing: signal(false),
            audio: Audio::new(),
            until: signal(None),
            last_place: signal(Place::Text),
            menus: signal(0),
            text_box: component_ref::<TextEditor>(),
            grid: element_ref(),
            rows_view: element_ref(),
        };
        editor.start_empty();
        editor
    }

    // --- Reading ---

    pub fn with_document<R>(&self, f: impl FnOnce(&Document) -> R) -> R {
        self.history.with(|h| f(h.document()))
    }

    /// The document without following its changes.
    pub fn with_document_now<R>(&self, f: impl FnOnce(&Document) -> R) -> R {
        self.history.with_untracked(|h| f(h.document()))
    }

    pub fn document(&self) -> Document {
        self.history.with_untracked(|h| h.document().clone())
    }

    pub fn count(&self) -> usize {
        self.with_document(Document::len)
    }

    pub fn can_undo(&self) -> bool {
        self.history.with(History::can_undo)
    }

    pub fn can_redo(&self) -> bool {
        self.history.with(History::can_redo)
    }

    pub fn active(&self) -> usize {
        self.selection.with(Selection::active)
    }

    pub fn active_line(&self) -> Option<(Span, Line)> {
        let row = self.active();
        self.with_document(|d| Some((d.span(row)?, d.line(row)?.clone())))
    }

    pub fn file_name(&self) -> String {
        self.file.with(|file| file.name.clone())
    }

    fn rows(&self) -> Vec<Range<usize>> {
        self.selection.with_untracked(|s| s.ranges().to_vec())
    }

    // --- Editing ---

    fn edit(&self, kind: Edit, change: impl FnOnce(&mut Document)) {
        batch(|| {
            let mut changed = false;
            self.history.update(|h| changed = h.edit(kind, change));
            if changed {
                self.changed();
            }
        });
    }

    /// Does one of [`edit`]'s commands to the selected lines.
    pub fn run(self, command: impl Fn(&mut Document, &mut Selection) + Send + 'static) {
        let now = move |command: &dyn Fn(&mut Document, &mut Selection)| {
            batch(|| {
                self.seal();
                let mut selection = self.chosen();
                self.edit(Edit::Lines, |document| command(document, &mut selection));
                self.selection.set(selection);
            });
        };
        if self.chosen().len() <= MANY {
            return now(&command);
        }
        work::start(async move {
            let before = (self.revision(), self.chosen());
            let (mut document, mut selection) = (self.document(), before.1.clone());
            let done = work::run(move || {
                command(&mut document, &mut selection);
                (command, document, selection)
            });
            match done.await {
                Some((_, document, selection)) if before == (self.revision(), self.chosen()) => {
                    now(&move |old, chosen| {
                        *old = document.clone();
                        *chosen = selection.clone();
                    });
                }
                // The user went on meanwhile: it is done to what is there now.
                Some((command, ..)) => now(&command),
                None => self.status.set(Status::Failed("the command failed".to_owned())),
            }
        });
    }

    pub(crate) fn revision(&self) -> u64 {
        self.history.with_untracked(History::revision)
    }

    fn chosen(&self) -> Selection {
        self.selection.with_untracked(Clone::clone)
    }

    fn changed(&self) {
        let revision = self.revision();
        self.dirty.set(self.saved.get_untracked() != Some(revision));
        self.keeper.edited(*self, revision);
    }

    pub fn type_text(&self, text: &str) {
        let row = self.active();
        self.edit(Edit::Typing(row), |d| d.update(row, |l| l.text = text.into()));
    }

    /// Changes the selected lines the same way.
    pub fn change_lines(&self, change: impl Fn(&mut Line)) {
        let rows = self.rows();
        self.edit(Edit::Lines, |d| {
            for row in rows.into_iter().flatten() {
                d.update(row, &change);
            }
        });
    }

    pub fn set_span(&self, span: Span) {
        let row = self.active();
        self.edit(Edit::Times, |d| d.set_span(row, span));
    }

    pub fn drag_span(&self, span: Span) {
        let row = self.active();
        self.edit(Edit::Dragging(row), |d| d.set_span(row, span));
    }

    /// Gives lines the times set on the sound. More of the same join until
    /// [`seal`](Self::seal).
    pub fn time_lines(&self, changes: &[(usize, Span)]) {
        let row = self.selection.with_untracked(Selection::active);
        self.edit(Edit::Dragging(row), |d| {
            for (row, span) in changes {
                d.set_span(*row, *span);
            }
        });
    }

    /// What is typed or dragged next is a step of its own.
    pub fn seal(&self) {
        self.history.update(History::seal);
    }

    pub fn shift(&self, by: i32, all: bool) {
        let rows = if all { vec![0..self.document().len()] } else { self.rows() };
        self.edit(Edit::Times, |d| d.shift(&rows, by));
    }

    pub fn undo(&self) {
        self.travel(History::undo);
    }

    pub fn redo(&self) {
        self.travel(History::redo);
    }

    fn travel(&self, go: impl FnOnce(&mut History) -> Option<Edit>) {
        batch(|| {
            let mut went = None;
            self.history.update(|h| went = go(h));
            let count = self.document().len();
            self.selection.update(|s| s.clamp(count));
            // Shows what changed, when it was one line.
            if let Some(Edit::Typing(row) | Edit::Dragging(row)) = went {
                self.go_to(row);
            }
            self.changed();
        });
    }

    pub fn copy(&self) {
        let lines = self.selection.with_untracked(|s| edit::selected(&self.document(), s));
        clipboard::write(ass::lines_to_text(lines.iter().map(|(span, line)| (*span, line))));
    }

    pub fn paste(self) {
        work::start(async move {
            let lines = ass::lines_from_text(&clipboard::read().await);
            self.run(move |document, selection| edit::paste(document, selection, lines.clone()));
        });
    }

    /// Changes only `fields` of the lines there to those of the copied ones.
    pub fn paste_over(self, fields: Vec<Field>) {
        work::start(async move {
            let lines = ass::lines_from_text(&clipboard::read().await);
            let mut changed = 0;
            self.seal();
            let selection = self.chosen();
            self.edit(Edit::Lines, |document| changed = edit::paste_over(document, &selection, &lines, &fields));
            self.status.set(Status::Replaced(changed));
        });
    }

    // --- Moving ---

    pub fn go_to(&self, row: usize) {
        self.select(|s| *s = Selection::at(row));
    }

    pub fn select(&self, change: impl FnOnce(&mut Selection)) {
        batch(|| {
            self.seal();
            self.selection.update(change);
        });
    }

    /// Enter in the edit box: on to the next line, a new one after the last.
    pub fn commit(&self, to_next: bool) {
        self.seal();
        if to_next {
            if self.active() + 1 < self.document().len() {
                self.go_to(self.active() + 1);
            } else {
                // However long the lines before it last.
                let start = self.active_line().map_or(0, |(span, _)| span.end);
                self.run(move |document, selection| {
                    edit::insert_at(document, selection, Side::After, start, edit::DURATION);
                });
            }
        }
    }

    pub fn text_api(&self) -> Option<Rc<EditorApi>> {
        self.text_box.api::<EditorApi>()
    }

    /// Where the caret is in the active line's text, in bytes.
    pub fn caret(&self) -> usize {
        let text = untracked(|| self.active_line()).map_or_else(|| "".into(), |(_, line)| line.text);
        let units = self.text_api().and_then(|field| Some(field.position_to_offset(field.selections().last()?.head)));
        let Some(units) = units else { return text.len() };
        let mut left = units as usize;
        let before = text.chars().take_while(|c| {
            let fits = left >= c.len_utf16();
            left = left.saturating_sub(c.len_utf16());
            fits
        });
        before.map(char::len_utf8).sum()
    }

    /// Gives the keyboard back to where the work was, unless a command that
    /// was chosen opened a dialog or the find panel, which was as `find`
    /// before: they take the keyboard themselves.
    pub fn back_to_work(self, find: Option<Dock>) {
        spawn(async move {
            // Not the next frame: a display that sleeps has none.
            timer(Duration::from_millis(20)).await;
            let is_taken = self.modal.with_untracked(Option::is_some) || self.find.get_untracked() != find;
            if !is_taken && self.menus.get_untracked() == 0 {
                self.focus(self.last_place.get_untracked());
            }
        });
    }

    pub fn focus(&self, place: Place) {
        match place {
            Place::Grid => self.grid.focus(),
            Place::Audio => self.audio.view.focus(),
            Place::Text => {
                if let Some(text) = self.text_api() {
                    text.focus();
                }
            }
        }
    }

    /// Types into the edit box as the keyboard would.
    pub fn insert_text(&self, text: &str) {
        if let Some(field) = self.text_api() {
            field.insert(text.to_owned());
        }
    }

    /// Scrolls the grid to `top`, at once.
    pub fn scroll_grid(&self, top: Points) {
        self.rows_view.scroll_to_offset(top, false);
    }

    // --- Finding ---

    pub fn find_next(&self) {
        let (find, match_case) = (self.needle.find.get_untracked(), self.needle.match_case.get_untracked());
        match search::next(&self.document(), self.selection.with_untracked(Selection::active), &find, match_case) {
            Some(row) => {
                self.go_to(row);
                self.status.set(Status::Ready);
            }
            None => self.status.set(Status::NotFound),
        }
    }

    pub fn replace_all(&self) {
        let (find, with) = (self.needle.find.get_untracked(), self.needle.with.get_untracked());
        let match_case = self.needle.match_case.get_untracked();
        let rows = search::rows(&self.document(), &find, match_case);
        self.status.set(if rows.is_empty() { Status::NotFound } else { Status::Replaced(rows.len()) });
        if !rows.is_empty() {
            self.edit(Edit::Lines, |d| {
                for row in rows {
                    d.update(row, |l| {
                        if let Some(text) = search::replaced(&l.text, &find, &with, match_case) {
                            l.text = text.into();
                        }
                    });
                }
            });
        }
    }

    // --- Playing ---

    pub fn seek(&self, ms: i32) {
        self.time.set(ms.clamp(0, media::LENGTH));
    }

    pub fn play_line(&self) {
        if let Some((span, _)) = self.active_line() {
            self.seek(span.start);
            self.until.set(Some(span.end));
            self.start_playing(span.start < span.end);
        }
    }

    pub fn play_pause(&self) {
        self.until.set(None);
        if self.time.get_untracked() >= media::LENGTH {
            self.time.set(0);
        }
        self.start_playing(!self.playing.get_untracked());
    }

    /// The sound, if there is one, plays along and says the time.
    fn start_playing(&self, plays: bool) {
        self.audio.stop();
        if plays {
            self.audio.play_with_video(self.time.get_untracked(), self.until.get_untracked());
        }
        self.playing.set(plays);
    }

    /// Moves the time with the display's frames while playing.
    pub fn run_clock(self) {
        effect(move || {
            if !self.playing.get() {
                return;
            }
            spawn(async move {
                let mut last = next_frame().await;
                loop {
                    let now = next_frame().await;
                    if !self.playing.get_untracked() {
                        break;
                    }
                    let passed = self.time.get_untracked() + (now - last).as_millis() as i32;
                    let time = self.audio.clock().unwrap_or(passed);
                    last = now;
                    self.seek(time);
                    let until = self.until.get_untracked().unwrap_or(media::LENGTH);
                    if time >= until.min(media::LENGTH) {
                        self.seek(time.min(until));
                        self.audio.stop();
                        self.playing.set(false);
                        break;
                    }
                }
            });
        });
    }
}
