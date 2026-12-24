//! The state all panels share, and what can be done to it.

use std::{ops::Range, rc::Rc, sync::Arc};

use kanisub_core::{
    Document, Edit, History, Line, Selection, Span,
    ass::{self, Loaded},
    charset,
    peaks::Peaks,
    search,
};
use nsh_base::{Editor as TextEditor, editor::EditorApi};
use nsh_core::{element::SignalEquals, prelude::*};

use crate::platform::{clipboard, files, media, work};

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

const EMPTY: &str = "[Script Info]\nScriptType: v4.00+\nWrapStyle: 0\nPlayResX: 1920\nPlayResY: 1080\n\n[V4+ Styles]\nFormat: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding\nStyle: Default,Tahoma,72,&H00FFFFFF,&H000000FF,&H00000000,&H00000000,0,0,0,0,100,100,0,0,1,3,2,2,20,20,40,1\n\n[Events]\nDialogue: 0,0:00:00.00,0:00:02.00,Default,,0,0,0,,\n";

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
            self.history.update(|h| h.edit(kind, change));
            self.changed();
        });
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

    pub fn insert_after(&self) {
        let row = self.active();
        let (span, line) = self.active_line().unwrap_or_default();
        let new = Line { style: line.style, ..Line::default() };
        let span = Span { start: span.end, end: span.end.saturating_add(2000) };
        batch(|| {
            self.edit(Edit::Lines, |d| d.insert(row + 1, [(span, new)]));
            self.go_to((row + 1).min(self.document().len() - 1));
        });
    }

    fn selected_lines(&self) -> Vec<(Span, Line)> {
        let document = self.document();
        let rows = self.rows().into_iter().flatten();
        rows.filter_map(|r| Some((document.span(r)?, document.line(r)?.clone()))).collect()
    }

    pub fn copy(&self) {
        let lines = self.selected_lines();
        clipboard::write(ass::lines_to_text(lines.iter().map(|(span, line)| (*span, line))));
    }

    pub fn paste(self) {
        work::start(async move {
            let lines = ass::lines_from_text(&clipboard::read().await);
            self.insert_lines(lines);
        });
    }

    pub fn duplicate(&self) {
        self.insert_lines(self.selected_lines());
    }

    /// Puts lines after the selected ones and selects them.
    fn insert_lines(&self, copies: Vec<(Span, Line)>) {
        let Some(end) = self.rows().last().map(|r| r.end) else { return };
        let count = copies.len();
        if count == 0 {
            return;
        }
        batch(|| {
            self.edit(Edit::Lines, |d| d.insert(end, copies));
            self.selection.update(|s| {
                *s = Selection::at(end);
                s.extend_to(end + count - 1);
            });
        });
    }

    /// Removes the selected lines. A script always has one to type in.
    pub fn delete(&self) {
        let rows = self.rows();
        let Some(first) = rows.first().map(|r| r.start) else { return };
        batch(|| {
            self.edit(Edit::Lines, |d| {
                for rows in rows.into_iter().rev() {
                    d.remove(rows);
                }
                if d.is_empty() {
                    d.insert(0, [(Span { start: 0, end: 2000 }, Line::default())]);
                }
            });
            let last = self.document().len() - 1;
            self.go_to(first.min(last));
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
                self.insert_after();
            }
        }
    }

    pub fn text_api(&self) -> Option<Rc<EditorApi>> {
        self.text_box.api::<EditorApi>()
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

    pub fn find_next(&self, needle: &str, match_case: bool) {
        let document = self.document();
        match search::next(&document, self.active(), needle, match_case) {
            Some(row) => {
                self.go_to(row);
                self.status.set(Status::Ready);
            }
            None => self.status.set(Status::NotFound),
        }
    }

    pub fn replace_all(&self, needle: &str, with: &str, match_case: bool) {
        let rows = search::rows(&self.document(), needle, match_case);
        self.status.set(if rows.is_empty() { Status::NotFound } else { Status::Replaced(rows.len()) });
        if !rows.is_empty() {
            self.edit(Edit::Lines, |d| {
                for row in rows {
                    d.update(row, |l| {
                        if let Some(text) = search::replaced(&l.text, needle, with, match_case) {
                            l.text = text.into();
                        }
                    });
                }
            });
        }
    }

    // --- Files ---

    pub fn start_empty(&self) {
        if let Ok(script) = ass::read(EMPTY) {
            self.show(script.document, String::new(), None);
            self.status.set(Status::Ready);
        }
    }

    pub fn show(&self, mut script: Document, name: String, place: Option<files::Place>) {
        batch(|| {
            self.styles.set(script.styles().into_iter().map(|style| style.name.into()).collect());
            if script.is_empty() {
                script.insert(0, [(Span { start: 0, end: 2000 }, Line::default())]);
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
