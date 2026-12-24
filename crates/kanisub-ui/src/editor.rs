//! The state all panels share, and what can be done to it.

use std::{ops::Range, rc::Rc, sync::Arc};

use kanisub_core::{
    Document, Edit, History, Line, Selection, Span,
    ass::{self, Loaded},
    charset,
    edit::{self, Field, Side},
    peaks::Peaks,
    search,
};
use nsh_base::{Editor as TextEditor, editor::EditorApi};
use nsh_core::{element::SignalEquals, prelude::*};

use crate::platform::{clipboard, files, media, work};

/// A command on more lines than this runs away from the interface, which
/// would stand still for longer than a few frames of the display.
const MANY: usize = 10_000;

/// The line under the panels: a key and its argument, so that it changes
/// language with everything else.
#[derive(Debug, Clone, PartialEq)]
pub enum Status {
    Ready,
    Loading(String),
    Opened(String, usize),
    /// Opened, but so many places in it are not as they should be.
    Damaged(String, usize),
    Saved(String),
    Failed(String),
    Replaced(usize),
    NotFound,
    KeyTaken,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Modal {
    Shift,
    PasteOver,
    Preferences,
    About,
    /// Unsaved changes would be lost by this.
    Discard(Losing),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Losing {
    New,
    Open,
    Quit,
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

/// The file the open script is in.
#[derive(Clone, Default)]
struct Around {
    name: String,
    place: Option<files::Place>,
}

#[derive(Clone, Copy, PartialEq)]
pub struct Editor {
    history: Signal<History>,
    around: Signal<Around>,
    /// Grows with every opened script: what is measured per file is
    /// measured again.
    pub opened: Signal<u32>,
    pub dirty: Signal<bool>,
    /// Grows with every edit: tells whether a save has the latest.
    edits: Signal<u64>,
    /// A save is on its way to the disk.
    saving: Signal<bool>,
    pub selection: Signal<Selection>,
    pub styles: Signal<Vec<Arc<str>>>,
    pub status: Signal<Status>,
    pub modal: Signal<Option<Modal>>,
    pub find: Signal<Option<Dock>>,
    pub needle: Needle,
    /// The time of the shown picture, in milliseconds.
    pub time: Signal<i32>,
    pub playing: Signal<bool>,
    pub peaks: Signal<Option<Rc<Peaks>>>,
    /// Playing stops here: the end of the line being played.
    until: Signal<Option<i32>>,
    /// What had the keyboard last, to give it back after a dialog.
    pub last_place: Signal<Place>,
    pub text_box: ComponentRef<TextEditor>,
    pub grid: ElementRef,
    /// The rows inside the grid, which scroll.
    pub rows_view: ElementRef,
}

/// The two places the work goes on in.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Place {
    Grid,
    Text,
}

impl Editor {
    pub fn new() -> Self {
        let never = || SignalEquals::Never;
        let editor = Editor {
            history: signal_with(History::default(), never()),
            around: signal_with(Around::default(), never()),
            opened: signal(0),
            dirty: signal(false),
            edits: signal(0),
            saving: signal(false),
            selection: signal(Selection::at(0)),
            styles: signal(Vec::new()),
            status: signal(Status::Ready),
            modal: signal(None),
            find: signal(None),
            needle: Needle { find: signal(String::new()), with: signal(String::new()), match_case: signal(false) },
            time: signal(0),
            playing: signal(false),
            peaks: signal_with(None, never()),
            until: signal(None),
            last_place: signal(Place::Text),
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
        self.around.with(|a| a.name.clone())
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

    fn revision(&self) -> u64 {
        self.history.with_untracked(History::revision)
    }

    fn chosen(&self) -> Selection {
        self.selection.with_untracked(Clone::clone)
    }

    fn changed(&self) {
        self.edits.update(|n| *n += 1);
        self.dirty.set(true);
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

    pub fn focus(&self, place: Place) {
        match place {
            Place::Grid => self.grid.focus(),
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

    // --- Files ---

    pub fn start_empty(&self) {
        self.show(ass::template(), String::new(), None);
        self.status.set(Status::Ready);
    }

    pub fn show(&self, mut script: Document, name: String, place: Option<files::Place>) {
        batch(|| {
            self.styles.set(script.styles().into_iter().map(|style| style.name.into()).collect());
            if script.is_empty() {
                script.insert(0, [edit::first_line()]);
            }
            self.status.set(Status::Opened(name.clone(), script.len()));
            self.around.set(Around { name, place });
            self.history.set(History::new(script));
            self.selection.set(Selection::at(0));
            self.dirty.set(false);
            self.opened.update(|n| *n += 1);
        });
    }

    /// Shows what the user opened, read and parsed away from the interface.
    pub async fn load(self, opened: Result<files::Opened, String>) {
        let read = match opened {
            Ok(file) => {
                self.status.set(Status::Loading(file.name.clone()));
                let bytes = file.bytes;
                let parsed = work::run(move || {
                    let found = charset::detect(&bytes).ok_or(ass::NotAss)?;
                    let text = charset::decode(&bytes, found.charset);
                    ass::read(&text.text).map(|script| (script, text.damaged))
                });
                match parsed.await {
                    Some(Ok((script, damaged))) => Ok((script, damaged, file.name, file.place)),
                    Some(Err(error)) => Err(error.to_string()),
                    None => Err("the parser failed".to_owned()),
                }
            }
            Err(error) => Err(error),
        };
        match read {
            Ok((Loaded { document, warnings }, damaged, name, place)) => {
                self.show(document, name.clone(), place);
                if damaged + warnings.len() > 0 {
                    self.status.set(Status::Damaged(name, damaged + warnings.len()));
                }
            }
            Err(error) => self.status.set(Status::Failed(error)),
        }
    }

    pub fn open(self) {
        let filter = t!("file.filter");
        work::start(async move {
            match files::open(filter).await {
                Ok(Some(file)) => self.load(Ok(file)).await,
                Ok(None) => {}
                Err(error) => self.status.set(Status::Failed(error)),
            }
        });
    }

    pub fn save(self, ask: bool) {
        work::start(async move {
            self.write(ask).await;
        });
    }

    /// Saves, asking where when there is no place yet or `ask`. Whether the
    /// script is now in a file as it was when this began.
    async fn write(self, ask: bool) -> bool {
        // One at a time: they would write the same file.
        if self.saving.get_untracked() {
            return false;
        }
        self.saving.set(true);
        let around = self.around.with_untracked(Clone::clone);
        let filter = t!("file.filter");
        let name = if around.name.is_empty() { t!("file.untitled") + ".ass" } else { around.name.clone() };
        let place = around.place.clone().filter(|_| !ask);
        let script = self.document();
        let (opened, edits) = (self.opened.get_untracked(), self.edits.get_untracked());
        let saved = match work::run(move || ass::write(&script)).await {
            Some(text) => files::save(place, name, filter, text).await,
            None => Err("the script could not be written".to_owned()),
        };
        self.saving.set(false);
        match saved {
            Ok(Some((name, place))) => {
                // Another script may be open by now, or this one edited on.
                if self.opened.get_untracked() == opened {
                    self.around.update(|a| {
                        a.name.clone_from(&name);
                        a.place = place;
                    });
                    if self.edits.get_untracked() == edits {
                        self.dirty.set(false);
                    }
                }
                self.status.set(Status::Saved(name));
                true
            }
            Ok(None) => false,
            Err(error) => {
                self.status.set(Status::Failed(error));
                false
            }
        }
    }

    /// Does what would lose unsaved changes, after asking when there are any.
    pub fn leave(self, losing: Losing) {
        if self.dirty.get_untracked() {
            self.modal.set(Some(Modal::Discard(losing)));
        } else {
            self.lose(losing);
        }
    }

    pub fn save_and_leave(self, losing: Losing) {
        work::start(async move {
            // Nothing is left behind unless all of it was saved.
            if self.write(false).await && !self.dirty.get_untracked() {
                self.lose(losing);
            }
        });
    }

    /// The changes stay marked as unsaved until another script takes their
    /// place: the user may still cancel choosing one.
    pub fn lose(self, losing: Losing) {
        match losing {
            Losing::New => self.start_empty(),
            Losing::Open => self.open(),
            Losing::Quit => {
                self.dirty.set(false);
                nsh_core::element::desktop::quit();
            }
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
            self.playing.set(span.start < span.end);
        }
    }

    pub fn play_pause(&self) {
        self.until.set(None);
        if self.time.get_untracked() >= media::LENGTH {
            self.time.set(0);
        }
        self.playing.update(|p| *p = !*p);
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
                    let time = self.time.get_untracked() + (now - last).as_millis() as i32;
                    last = now;
                    self.seek(time);
                    let until = self.until.get_untracked().unwrap_or(media::LENGTH);
                    if time >= until.min(media::LENGTH) || !self.playing.get_untracked() {
                        self.seek(time.min(until));
                        self.playing.set(false);
                        break;
                    }
                }
            });
        });
    }
}
