//! The state all panels share, and what can be done to it.

use std::{
    iter,
    ops::{Deref, Range},
    rc::Rc,
    sync::Arc,
    time::Duration,
};

use kanisub_core::{
    Document, Edit, History, Line, Selection, Span, Style, ass,
    charset::{Charset, Detection},
    check::What,
    edit::{self, Field, Side, TimePart},
    format::Loss,
    glossary::Entry,
    matroska::Track,
    original::{Origin, Source},
    plain::Import,
    search::Choose,
    tags,
    timecodes::Rounding,
};
use nsh_base::{
    Editor as TextEditor,
    editor::{EditorApi, EditorSelection},
};
use nsh_core::{element::SignalEquals, prelude::*};

use crate::{
    ask::Answer,
    attachments::Attaching,
    audio::{Audio, Stage},
    carried::Carried,
    check::Checking,
    collector::Collecting,
    find::Finding,
    glossary::{Draft, Glossaries},
    hotkeys::Stroke,
    layout::Arrangement,
    linked::Linked,
    platform::{clipboard, export::Written, files, work},
    post::Posting,
    programs::Programs,
    recovery::{Copy, Keeper},
    scripts::{Discard, File, Lossy},
    select::Choosing,
    shift::Shifting,
    spelling::Spelling,
    styles::{Ask, Editing, Styling},
    tabs::{Aside, Leave, Window},
    tracks::Purpose,
    translation::Translation,
    updates::Shown,
    video::{self, TableKind, Video},
    wide::{Tally, Wide},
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
    /// Another program had changed the file: a copy of that is kept.
    SavedOver(String),
    /// The same, but there is no copy, so nothing was written.
    ChangedOutside(String),
    /// All tabs were, so many of them.
    AllSaved(usize),
    /// This file was open already.
    OpenAlready(String),
    /// This file is open in another tab: nothing was written.
    OpenInTab(String),
    /// Of the files that came together these were not opened.
    LeftOut(String),
    Failed(Why),
    /// None were found where styles were looked for.
    NoStyles,
    /// So many were read.
    StylesRead(usize),
    /// So many lines.
    Replaced(usize),
    /// So many places that were found.
    MatchesReplaced(usize),
    /// So many lines were selected, or added to the selection, or taken out.
    Chosen(Choose, usize),
    NotFound,
    BadPattern(String),
    /// Looking for something took too long.
    TooSlow,
    /// This line ends before it starts.
    Backwards(usize),
    KeyTaken(Stroke),
    /// It is not a text file at all, or not one of its format.
    NotText(String),
    Unreadable(String),
    /// There are no recovery copies, or none could be written.
    NoCopies,
    NoCopy,
    /// About a sound.
    Sound(Stage),
    /// About a video.
    Video(video::Stage),
    /// A file of times, with its frames a second; one of so many keyframes.
    Timecodes(String, String),
    Keyframes(String, usize),
    /// A file is none of this kind.
    NoTable(TableKind, String),
    /// Files a script names that are not there.
    LinksMissing(String),
    /// The original kept with a script: some of it could not be read.
    OriginalDamaged(String),
    /// So many lines were changed by another program since.
    OriginalMatched(String, usize),
    /// The subtitles were saved but not the original.
    OriginalNotKept(String),
    /// Another file is the original, for so many of the lines there are.
    OriginalTaken(usize, usize),
    /// No line waits for its translation, or the work on it is over.
    AllTranslated,
    /// AI programs were sent away, or could not be let in.
    ProgramsEnded,
    #[cfg_attr(target_arch = "wasm32", allow(dead_code, reason = "none come there"))]
    ProgramsFailed(String),
    /// So many proposals came from a program.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code, reason = "none come there"))]
    ProposalsCame(String, usize),
    /// So many were taken; for so many others the original changed.
    ProposalsTaken(usize, usize),
    ProposalsThrownAway(usize),
    NoProposals,
    /// At this one of so many findings.
    Finding(usize, usize, What),
    NoFindings,
    /// It is marked as fine now, or no longer.
    Fine(What, bool),
    /// Of a glossary so many entries could not be read, or nothing of it.
    GlossaryDamaged(String, usize),
    NoGlossary(String),
    /// It is in this file now.
    GlossaryMoved(String),
    GlossaryNotKept(String),
    GlossaryAdded(String),
    /// A program proposed so many entries.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code, reason = "none come there"))]
    EntriesCame(String, usize),
    /// The translation has every word of the glossary there is.
    NothingToInsert,
    /// So many marks were taken away, or there was none.
    MarksLeft(usize),
    NothingToLeave,
    NotMatroska(String),
    TrackPacked(String),
    NoTracks(String),
    /// So many of the fonts attached to a video are used, and so many cannot
    /// be.
    Carried {
        name: String,
        used: usize,
        left_out: usize,
    },
    /// Files were written into this folder.
    Exported(String, Written),
    /// Lines that were wider than the picture.
    Fitted(Tally),
    /// Not every line was looked at for that.
    Measuring,
    TracksNotHere,
    /// The file broke off; so many lines came before that.
    TakenInPart(String, usize),
    /// Kept settings could not be read, or are of a newer KaniSub.
    SettingsUnread,
    Finished,
}

/// Why something did not work.
#[derive(Debug, Clone, PartialEq)]
pub enum Why {
    /// In the words of the system or of what was asked.
    Said(String),
    Command,
    /// Reading a file, or the original of a script.
    Reading,
    Original,
    /// It stopped halfway.
    Halfway,
}

impl From<String> for Why {
    fn from(said: String) -> Self {
        Why::Said(said)
    }
}

impl Why {
    pub fn text(self) -> String {
        match self {
            Why::Said(said) => said,
            Why::Command => t!("why.command"),
            Why::Reading => t!("why.reading"),
            Why::Original => t!("why.original"),
            Why::Halfway => t!("why.halfway"),
        }
    }
}

#[derive(Clone, PartialEq)]
pub enum Modal {
    Jump,
    PasteOver,
    Preferences,
    About,
    BlankVideo,
    /// About the open video.
    Details,
    /// How the tools on the picture work.
    VisualHelp,
    /// Of the script.
    Properties,
    /// The files in it.
    Attachments,
    /// Break every line that is wider than the picture.
    Fit,
    /// The glossary, at this entry.
    Glossary(Option<Entry>),
    /// A new entry of it.
    Term(Draft),
    Fonts,
    /// The Kanji Timer.
    Kanji,
    /// How karaoke is timed.
    KaraokeHelp,
    /// Whether there is a new version, and what it brings.
    Update(Shown),
    /// The data is not in the `folder` where it should be, but in another or
    /// nowhere.
    Missed {
        folder: String,
        instead: Option<String>,
        answer: Answer<()>,
    },
    /// Unsaved changes would be lost.
    Discard(Answer<Discard>),
    /// Those of several files.
    Leave {
        unsaved: Vec<Editor>,
        answer: Answer<Leave>,
    },
    /// A style, to change it or to make one.
    Style(Editing),
    NewStorage,
    AskStyles(Ask, Answer<bool>),
    /// Which styles of the script `name` to take.
    ImportStyles {
        name: String,
        styles: Rc<Vec<Style>>,
        answer: Answer<Vec<usize>>,
    },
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
        answer: Answer<Vec<Copy>>,
    },
    /// A script names files that could open with it, and some that are gone.
    Linked {
        linked: Linked,
        missing: Vec<String>,
        answer: Answer<()>,
    },
    /// The original would no longer be kept.
    Finish(Answer<()>),
    /// Which track of subtitles in the video `name`, and what for.
    Tracks {
        name: String,
        tracks: Arc<Vec<Track>>,
        purpose: Purpose,
        answer: Answer<(usize, Purpose)>,
    },
    /// Files in the folder that writing would replace, by their names, and
    /// whether to.
    Replace {
        folder: String,
        names: Vec<String>,
        answer: Answer<bool>,
    },
    /// How much of the video `name` was read, in percent.
    Taking {
        name: String,
        share: Signal<u32>,
        answer: Answer<()>,
    },
}

/// An open file and all the work on it: one for each tab, whether it is in
/// view or not. What the tabs share is the [`Window`]'s, which this gives way
/// to: `editor.settings` is the same in all of them. Whatever is added here is
/// of the file alone; what the user chooses is kept with `kept()` and with that
/// the window's.
#[derive(Clone, Copy, PartialEq)]
pub struct Editor {
    pub window: Window,
    /// Which tab this is. No other has or had this number.
    pub(crate) tab: u32,
    /// A file is on its way here, and is called this.
    pub(crate) coming: Signal<Option<String>>,
    /// And is this one, if it has a place.
    pub(crate) expected: Signal<Option<files::Place>>,
    /// What only the view knows, while it is away.
    pub(crate) aside: Signal<Aside>,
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
    pub(crate) keeper: Keeper,
    pub selection: Signal<Selection>,
    pub styles: Signal<Vec<Arc<str>>>,
    pub status: Signal<Status>,
    /// What opens now came with the script, unasked: the layout stays.
    pub keeps_layout: Signal<bool>,
    pub modal: Signal<Option<Modal>>,
    /// Which panels show and how large they are.
    pub panels: Arrangement,
    pub finding: Finding,
    pub choosing: Choosing,
    pub shifting: Shifting,
    pub posting: Posting,
    pub spelling: Spelling,
    pub styling: Styling,
    /// The time of the shown picture, in milliseconds.
    pub time: Signal<i32>,
    pub playing: Signal<bool>,
    pub audio: Audio,
    pub video: Video,
    pub carried: Carried,
    pub wide: Wide,
    pub attaching: Attaching,
    pub collecting: Collecting,
    /// Playing stops here: the end of the line being played.
    until: Signal<Option<i32>>,
    /// What had the keyboard last, to give it back after a dialog.
    pub last_place: Signal<Place>,
    /// The place that has the keyboard now, if one of them has.
    pub keyboard: Signal<Option<Place>>,
    /// Where the keyboard was before the video's slider took it.
    before_slider: Signal<Place>,
    /// The video's slider.
    pub slider: ElementRef,
    pub text_box: ComponentRef<TextEditor>,
    pub translation: Translation,
    pub programs: Programs,
    pub glossary: Glossaries,
    pub check: Checking,
    caret_to: Signal<Option<Caret>>,
    retiming: Signal<Option<Retiming>>,
    /// Times show as frames of the video.
    pub by_frame: Signal<bool>,
    /// The text of the active line when it became that.
    pub original: Signal<Arc<str>>,
    /// Grows when lines are added, removed or moved.
    moved: Signal<u32>,
    pub grid: ElementRef,
    /// The rows inside the grid, which scroll.
    pub rows_view: ElementRef,
}

/// Where the caret of the edit box goes when its text is another one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Caret {
    /// After as many characters as before.
    After(usize),
    /// These bytes selected.
    At(usize, usize),
}

/// Times being typed: the lines as they were, for as long as nothing else
/// changes. See [`edit::retime`].
#[derive(Clone)]
struct Retiming {
    revision: u64,
    selection: Selection,
    before: Document,
}

/// The clipboard has only what other programs know of a line. While it has
/// what was copied here, pasted lines keep their originals too.
#[derive(Clone, Default)]
pub(crate) struct Copied {
    text: String,
    source: Option<Arc<Source>>,
    origins: Vec<(Origin, u32)>,
}

/// The places the work goes on in.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Place {
    Grid,
    Text,
    /// Its slider.
    Video,
    /// Handles on the picture, moved with keys.
    Picture,
    Audio,
    /// The translation of a line, where it stands beside its original.
    Translation,
}

impl Deref for Editor {
    type Target = Window;

    fn deref(&self) -> &Window {
        &self.window
    }
}

impl Editor {
    /// An untouched empty script.
    pub(crate) fn new(window: Window, tab: u32) -> Self {
        let never = || SignalEquals::Never;
        let settings = window.settings;
        let editor = Editor {
            window,
            tab,
            coming: signal(None),
            expected: signal(None),
            aside: signal(Aside::default()),
            history: signal_with(History::default(), never()),
            file: signal_with(File::default(), never()),
            opened: signal(0),
            dirty: signal(false),
            saved: signal(None),
            saving: signal(false),
            keeper: Keeper::new(),
            selection: signal(Selection::at(0)),
            styles: signal(Vec::new()),
            status: signal(Status::Ready),
            keeps_layout: signal(false),
            modal: signal(None),
            panels: Arrangement::load(),
            finding: Finding::load(settings),
            choosing: Choosing::load(settings),
            shifting: Shifting::load(),
            posting: Posting::load(),
            spelling: Spelling::load(),
            styling: Styling::load(),
            time: signal(0),
            playing: signal(false),
            audio: Audio::new(),
            video: Video::new(),
            carried: Carried::new(),
            wide: Wide::load(),
            attaching: Attaching::new(),
            collecting: Collecting::load(),
            until: signal(None),
            last_place: signal(Place::Text),
            keyboard: signal(None),
            before_slider: signal(Place::Text),
            slider: element_ref(),
            text_box: component_ref::<TextEditor>(),
            translation: Translation::new(),
            programs: Programs::new(),
            glossary: Glossaries::new(),
            check: Checking::load(),
            caret_to: signal(None),
            retiming: signal_with(None, never()),
            by_frame: signal(false),
            original: signal("".into()),
            moved: signal(0),
            grid: element_ref(),
            rows_view: element_ref(),
        };
        editor.start_empty();
        editor
    }

    /// Lets go of what is kept here beside the script.
    pub(crate) fn forget(&self) {
        self.caret_to.set(None);
        self.retiming.set(None);
        self.original.set("".into());
        self.aside.set(Aside::default());
        self.dirty.set(false);
    }

    // --- Reading ---

    pub fn with_document<R>(&self, f: impl FnOnce(&Document) -> R) -> R {
        self.history.with(|h| f(h.document()))
    }

    /// The script as the video shows it: with the style that is being
    /// edited, and the lines that are being dragged.
    pub fn shown_script(&self) -> Document {
        let mut script = self.with_document(Clone::clone);
        self.styling.trying.with(|trying| {
            if let Some((at, style)) = trying {
                script.set_style(*at, style);
            }
        });
        self.video.visual.trying.with(|trying| {
            for (row, text) in trying {
                script.update(*row, |line| line.text = text.clone());
            }
        });
        script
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

    pub(crate) fn edit(&self, kind: Edit, change: impl FnOnce(&mut Document)) {
        batch(|| {
            if matches!(kind, Edit::Lines) {
                self.hold_caret();
            }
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
                self.moved.update(|n| *n += 1);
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
                None => self.status.set(Status::Failed(Why::Command)),
            }
        });
    }

    /// Puts a script made elsewhere from the open one in its place.
    pub(crate) fn replace(&self, script: Document) {
        self.seal();
        self.edit(Edit::Lines, |document| *document = script);
    }

    /// Changes what the script says besides its lines, as one step.
    pub(crate) fn describe(&self, change: impl FnOnce(&mut Document)) {
        self.seal();
        self.edit(Edit::Script, change);
    }

    /// Changes one line as one of the steps that typing in it makes.
    pub(crate) fn type_line(&self, row: usize, change: impl FnOnce(&mut Line)) {
        self.edit(Edit::Typing(row), |document| document.update(row, change));
    }

    pub(crate) fn revision(&self) -> u64 {
        self.history.with_untracked(History::revision)
    }

    pub(crate) fn chosen(&self) -> Selection {
        self.selection.with_untracked(Clone::clone)
    }

    fn changed(&self) {
        let revision = self.revision();
        self.dirty.set(self.saved.get_untracked() != Some(revision));
        self.keeper.edited(*self, revision);
    }

    /// The text typed for the selected lines: each gets it.
    pub fn type_text(&self, text: &str) {
        // The field tells of a text it was given too, and that is not for the
        // other lines.
        if untracked(|| self.active_line()).is_none_or(|(_, line)| *line.text == *text) {
            return;
        }
        let text: Arc<str> = text.into();
        self.change_lines(Edit::Typing(self.selection.with_untracked(Selection::active)), |line| {
            line.text = text.clone();
        });
    }

    /// Changes the selected lines the same way.
    pub fn change_lines(&self, kind: Edit, change: impl Fn(&mut Line)) {
        let rows = self.rows();
        self.edit(kind, |d| {
            for row in rows.into_iter().flatten() {
                d.update(row, &change);
            }
        });
    }

    /// A time typed for the selected lines, in milliseconds or in frames.
    pub fn retime(&self, part: TimePart, value: i32) {
        let field = if part == TimePart::Start { Field::Start } else { Field::End };
        let rate = self.by_frame.get_untracked().then(|| untracked(|| self.video.rate()));
        let (selection, revision) = (self.chosen(), self.revision());
        let known = self.retiming.with_untracked(Clone::clone);
        let known = known.filter(|known| known.revision == revision && known.selection == selection);
        let mut before = known.map_or_else(|| self.document(), |known| known.before);
        self.edit(Edit::Filling(field), |d| {
            edit::retime(d, &mut before, selection.ranges(), part, value, rate.as_deref());
        });
        self.retiming.set(Some(Retiming { revision: self.revision(), selection, before }));
    }

    /// Changes the text of the active line only.
    fn change_active(&self, change: impl FnOnce(&str) -> (String, Option<Caret>)) {
        let Some((_, line)) = untracked(|| self.active_line()) else { return };
        let (text, caret) = change(&line.text);
        batch(|| {
            self.seal();
            let row = self.selection.with_untracked(Selection::active);
            self.edit(Edit::Lines, |d| d.update(row, |line| line.text = text.into()));
            if caret.is_some() {
                self.caret_to.set(caret);
            }
        });
        self.focus(Place::Text);
    }

    /// The active line's text as it was before it was edited.
    pub fn revert(&self) {
        let original = self.original.get_untracked();
        self.change_active(|_| (original.to_string(), None));
    }

    pub fn clear(&self) {
        self.change_active(|_| (String::new(), None));
    }

    /// Clears the words and leaves the tags.
    pub fn clear_words(&self) {
        self.change_active(|text| (tags::without_words(text), None));
    }

    pub fn insert_original(&self) {
        let (original, selected) = (self.original.get_untracked(), self.selected_text());
        self.change_active(|text| {
            let end = selected.start + original.len();
            (format!("{}{original}{}", &text[..selected.start], &text[selected.end..]), Some(Caret::At(end, end)))
        });
    }

    /// Switches a style of the selected text, or from the caret on, in every
    /// selected line.
    pub fn toggle_tag(&self, tag: &'static str) {
        let Some((_, active)) = untracked(|| self.active_line()) else { return };
        let selected = self.selected_text();
        let styles = self.history.with_untracked(|h| h.document().styles());
        let by_style = |line: &Line| {
            styles.iter().find(|style| *style.name == *line.style).is_some_and(|style| match tag {
                "b" => style.bold,
                "i" => style.italic,
                "u" => style.underline,
                _ => style.strikeout,
            })
        };
        let (_, by) = tags::toggle(&active.text, tag, selected.clone(), by_style(&active));
        batch(|| {
            self.seal();
            self.change_lines(Edit::Lines, |line| {
                let place =
                    |at| if line.text == active.text { at } else { tags::same_place(&active.text, at, &line.text) };
                let (start, end) = (place(selected.start), place(selected.end));
                line.text = tags::toggle(&line.text, tag, start..end.max(start), by_style(line)).0.into();
            });
            let to = |at: usize| at.saturating_add_signed(by);
            self.caret_to.set(Some(Caret::At(to(selected.start), to(selected.end))));
        });
        self.focus(Place::Text);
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

    /// Gives a line the syllables set on the sound, and the times they are in.
    /// More of the same join until [`seal`](Self::seal).
    pub(crate) fn sing(&self, row: usize, span: Span, text: Arc<str>) {
        batch(|| {
            self.hold_caret();
            self.edit(Edit::Dragging(row), |document| {
                document.set_span(row, span);
                document.update(row, |line| line.text = text);
            });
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

    /// Does one of [`edit`]'s commands to the times of the selected lines.
    pub fn run_times(&self, command: impl FnOnce(&mut Document, &Selection)) {
        let selection = self.chosen();
        self.edit(Edit::Times, |document| command(document, &selection));
    }

    pub fn undo(&self) {
        self.travel(History::undo);
    }

    pub fn redo(&self) {
        self.travel(History::redo);
    }

    fn travel(&self, go: impl FnOnce(&mut History) -> Option<Edit>) {
        batch(|| {
            self.hold_caret();
            let mut went = None;
            self.history.update(|h| went = go(h));
            let count = self.document().len();
            self.selection.update(|s| s.clamp(count));
            // Shows what changed, when it was one line.
            match went {
                Some(Edit::Typing(row) | Edit::Dragging(row)) if self.active() != row => self.go_to(row),
                Some(Edit::Lines) => self.moved.update(|n| *n += 1),
                _ => {}
            }
            self.changed();
        });
    }

    pub fn copy(&self) {
        let lines = self.selection.with_untracked(|s| edit::selected(&self.document(), s));
        let text = ass::lines_to_text(lines.iter().map(|(span, line)| (*span, line)));
        self.copied.set(Copied {
            text: text.clone(),
            source: self.document().source().cloned(),
            origins: lines.into_iter().map(|(_, line)| (line.origin, line.accepted)).collect(),
        });
        clipboard::write(text);
    }

    pub fn paste(self) {
        work::start(async move {
            let text = clipboard::read().await;
            let mut lines = ass::lines_from_text(&text);
            let source = self.document().source().map(Arc::as_ptr);
            self.copied.with_untracked(|copied| {
                let is_it = iter::zip(copied.text.lines(), text.lines()).all(|(a, b)| a == b)
                    && copied.origins.len() == lines.len()
                    && copied.source.as_ref().map(Arc::as_ptr) == source;
                if is_it {
                    for ((_, line), (origin, accepted)) in iter::zip(&mut lines, &copied.origins) {
                        (line.origin, line.accepted) = (origin.clone(), *accepted);
                    }
                }
            });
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
            self.hold_caret();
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
                let length = self.settings.line_length.get_untracked();
                self.run(move |document, selection| {
                    edit::insert_at(document, selection, Side::After, start, length);
                });
            }
        }
    }

    /// The field the active line's text is typed into: all of it, or the part
    /// that is being translated.
    pub fn text_api(&self) -> Option<Rc<EditorApi>> {
        if self.is_translating() {
            return self.translation.field.api::<EditorApi>();
        }
        self.text_box.api::<EditorApi>()
    }

    /// What is selected in the active line's text, in bytes. Without a
    /// selection it is empty and where the caret is.
    pub fn selected_text(&self) -> Range<usize> {
        if self.is_translating() {
            let caret = self.caret();
            return caret..caret;
        }
        let text = untracked(|| self.active_line()).map_or_else(|| "".into(), |(_, line)| line.text);
        let place = self.text_api().and_then(|field| {
            let one = *field.selections().last()?;
            let place = |at| to_bytes(&text, field.position_to_offset(at));
            Some((place(one.anchor), place(one.head)))
        });
        let (anchor, head) = place.unwrap_or((text.len(), text.len()));
        anchor.min(head)..anchor.max(head)
    }

    /// Where the caret is in the active line's text, in bytes.
    pub fn caret(&self) -> usize {
        if self.is_translating() {
            return self.caret_in_translation();
        }
        let text = untracked(|| self.active_line()).map_or_else(|| "".into(), |(_, line)| line.text);
        let units = self.text_api().and_then(|field| Some(field.position_to_offset(field.selections().last()?.head)));
        units.map_or(text.len(), |units| to_bytes(&text, units))
    }

    /// Before the text of the edit box becomes another one: the caret stays
    /// after as many characters.
    fn hold_caret(&self) {
        if self.caret_to.get_untracked().is_none()
            && let Some((_, line)) = untracked(|| self.active_line())
        {
            let before = &line.text[..self.caret()];
            self.caret_to.set(Some(Caret::After(tags::characters(before, tags::Ignore::NOTHING))));
        }
    }

    /// Puts the caret, or what is selected, once the active line shows.
    pub(crate) fn set_caret(&self, to: Caret) {
        self.caret_to.set(Some(to));
    }

    /// Keeps the caret and the original text in step with the active line.
    pub fn follow_line(self) {
        let line = computed(move || {
            let row = self.active();
            let text = self.with_document(|d| d.line(row).map(|line| line.text.clone()));
            (row, self.moved.get(), self.opened.get(), text.unwrap_or_else(|| "".into()))
        });
        let last = std::cell::RefCell::new((usize::MAX, 0, 0, Arc::<str>::from("")));
        effect(move || {
            let now = line.get();
            let last = last.replace(now.clone());
            let is_other = (last.0, last.1, last.2) != (now.0, now.1, now.2);
            // The same line at another place has the same text, not one alike.
            let is_same = last.2 == now.2 && Arc::ptr_eq(&last.3, &now.3);
            if is_other && !is_same {
                self.original.set(now.3);
            }
            if last.2 != now.2 {
                self.caret_to.set(Some(Caret::At(0, 0)));
            }
        });
        effect(move || {
            let Some(to) = self.caret_to.get() else { return };
            self.caret_to.set(None);
            // The field for a translation has a caret of its own.
            if self.is_translating() {
                return;
            }
            let (Some(field), text) = (self.text_api(), line.with_untracked(|line| line.3.clone())) else { return };
            if field.value() != *text {
                field.set_value(text.to_string());
            }
            let (start, end) = match to {
                Caret::After(count) => {
                    let at = tags::nth_character(&text, count);
                    (at, at)
                }
                Caret::At(start, end) => (start.min(text.len()), end.min(text.len())),
            };
            let place = |at: usize| field.offset_to_position(to_units(&text[..at]));
            field.set_selections(vec![EditorSelection::new(place(start), place(end))]);
        });
    }

    /// Gives the keyboard back to where the work was, unless a command that
    /// was chosen opened a dialog or a tool, of which `asked` were opened
    /// before: they take the keyboard themselves.
    pub fn back_to_work(self, asked: u32) {
        self.back_to(move || self.last_place.get_untracked(), asked);
    }

    fn back_to(self, place: impl Fn() -> Place + 'static, asked: u32) {
        spawn(async move {
            // Not the next frame: a display that sleeps has none.
            timer(Duration::from_millis(20)).await;
            let is_taken = self.modal.with_untracked(Option::is_some) || self.tools.asked.get_untracked() != asked;
            if !is_taken && self.menus.get_untracked() == 0 {
                self.focus(place());
            }
        });
    }

    /// The same after a dialog, which a tool may have opened.
    pub fn back_from_dialog(self, of_tool: bool) {
        match self.tools.back.get_untracked().filter(|_| of_tool && self.tools.open.with_untracked(Option::is_some)) {
            Some(place) => {
                spawn(async move {
                    timer(Duration::from_millis(20)).await;
                    if self.modal.with_untracked(Option::is_none) {
                        place.focus();
                    }
                });
            }
            // nsh gives the keyboard back too, to what had it when it drew the
            // dialog: not always where the press that opened it had brought it.
            None => {
                let (place, asked) = (self.last_place.get_untracked(), self.tools.asked.get_untracked());
                self.back_to(move || place, asked);
            }
        };
    }

    /// To the video's slider, or from there back to where the keyboard was.
    pub fn toggle_slider(&self) {
        if self.keyboard.get_untracked() == Some(Place::Video) {
            self.focus(self.before_slider.get_untracked());
        } else {
            // From a field beside the text it was not told of.
            let last = Some(self.last_place.get_untracked()).filter(|place| *place != Place::Video);
            self.before_slider.set(last.unwrap_or(Place::Text));
            self.focus(Place::Video);
        }
    }

    /// `place` got the keyboard, or lost it.
    pub fn has_keyboard(&self, place: Place, has: bool) {
        if has {
            self.last_place.set(place);
            self.keyboard.set(Some(place));
        } else if self.keyboard.get_untracked() == Some(place) {
            self.keyboard.set(None);
        }
    }

    pub fn focus(&self, place: Place) {
        match place {
            Place::Video => self.slider.focus(),
            Place::Picture => self.video.visual.view.focus(),
            Place::Grid => self.grid.focus(),
            Place::Audio => self.audio.view.focus(),
            Place::Text | Place::Translation => {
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

    // --- Playing ---

    /// Goes to the picture at `ms`. What plays goes on from there.
    pub fn seek(&self, ms: i32) {
        self.show_time(ms);
        if self.playing.get_untracked() {
            self.until.set(None);
            self.audio.stop();
            self.audio.play_with_video(self.time.get_untracked(), None);
        }
    }

    fn show_time(&self, ms: i32) {
        let video = self.video;
        self.time.set(untracked(|| ms.clamp(0, video.time_of(video.last_frame()))));
    }

    /// Shows `frame`, or the one nearest to it that there is.
    pub fn seek_frame(&self, frame: i32) {
        let video = self.video;
        self.seek(untracked(|| video.time_of(frame.clamp(0, video.last_frame()))));
    }

    /// The first and the last frame the active line shows in.
    pub fn active_frames(&self) -> Option<(i32, i32)> {
        let rate = untracked(|| self.video.rate());
        let (span, _) = untracked(|| self.active_line())?;
        Some((rate.frame_at(span.start, Rounding::Start), rate.frame_at(span.end, Rounding::End)))
    }

    /// To the next start or end of the active line on `side` of the shown
    /// frame; past both, to the line on that side.
    pub fn seek_edge(&self, side: Side) {
        let Some((first, last)) = self.active_frames() else { return };
        let now = untracked(|| self.video.frame_at(self.time.get()));
        let edge = match side {
            Side::After => [first, last].into_iter().find(|edge| *edge > now),
            Side::Before => [last, first].into_iter().find(|edge| *edge < now),
        };
        if let Some(edge) = edge {
            return self.seek_frame(edge);
        }
        let row = self.selection.with_untracked(Selection::active);
        let to = if side == Side::After { row + 1 } else { row.wrapping_sub(1) };
        if to < self.document().len() {
            self.video.stays.set(true);
            self.go_to(to);
            if let Some((first, last)) = self.active_frames() {
                self.seek_frame(if side == Side::After { first } else { last });
            }
        }
    }

    pub fn play_line(&self) {
        if let Some((span, _)) = self.active_line().filter(|_| untracked(|| self.video.is_open())) {
            self.seek(span.start);
            self.until.set(Some(span.end));
            self.start_playing(span.start < span.end);
        }
    }

    pub fn play_pause(&self) {
        let video = self.video;
        if !untracked(|| video.is_open()) {
            return;
        }
        self.until.set(None);
        if untracked(|| video.frame_at(self.time.get()) >= video.last_frame()) && !self.playing.get_untracked() {
            self.time.set(0);
        }
        self.start_playing(!self.playing.get_untracked());
    }

    pub fn stop_playing(&self) {
        self.audio.stop();
        self.playing.set(false);
    }

    /// The sound, if there is one, plays along and says the time.
    fn start_playing(&self, plays: bool) {
        self.audio.stop();
        if plays {
            self.audio.play_with_video(self.time.get_untracked(), self.until.get_untracked());
        }
        self.playing.set(plays);
    }

    /// Moves the time while playing, whenever the next picture is due. Not
    /// with the display's frames: nsh gives none while the display is off,
    /// also when somebody watches from elsewhere (Remote Desktop).
    pub fn run_clock(self) {
        effect(move || {
            if !self.playing.get() {
                return;
            }
            spawn(async move {
                let mut alarm = work::Alarm::start();
                let mut last = nsh_core::time::now();
                while self.playing.get_untracked() {
                    let passed = (nsh_core::time::now() - last).as_millis();
                    last += Duration::from_millis(passed as u64);
                    let time = self.audio.clock().unwrap_or(self.time.get_untracked() + passed as i32);
                    self.show_time(time);
                    let (length, next) = untracked(|| {
                        let video = self.video;
                        (video.length(), video.time_of(video.frame_at(time) + 1))
                    });
                    let until = self.until.get_untracked().unwrap_or(length).min(length);
                    if time < until {
                        // Now and then also in a long picture: the sound can stop.
                        let wait = (next.min(until) - time).clamp(1, 100);
                        alarm.after(Duration::from_millis(wait as u64)).await;
                    } else {
                        self.show_time(until);
                        self.audio.stop();
                        self.playing.set(false);
                        break;
                    }
                }
            });
        });
    }
}

/// Where `units` of UTF-16 into `text` is, in bytes.
pub fn to_bytes(text: &str, units: u32) -> usize {
    let mut left = units as usize;
    let before = text.chars().take_while(|c| {
        let fits = left >= c.len_utf16();
        left = left.saturating_sub(c.len_utf16());
        fits
    });
    before.map(char::len_utf8).sum()
}

pub fn to_units(text: &str) -> u32 {
    text.encode_utf16().count() as u32
}

#[cfg(test)]
mod tests {
    use super::to_bytes;

    #[test]
    fn places_are_counted_in_both_ways() {
        let text = "ก😀b";
        assert_eq!([0, 1, 3, 4, 9].map(|units| to_bytes(text, units)), [0, 3, 7, 8, 8]);
    }
}
