//! AI programs that read the open script and propose translations, and what
//! the user does about those: docs/decisions/ai-programs.md.
//!
//! A program can do three things here: look at a copy of the script, put
//! proposals beside its lines and take its own back. Whatever it sends, no
//! other letter reaches the interface.

mod apps;
#[cfg(not(target_arch = "wasm32"))]
pub mod mcp;
#[cfg(not(target_arch = "wasm32"))]
mod serve;
#[cfg(not(target_arch = "wasm32"))]
mod tools;
mod view;

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    sync::atomic::{AtomicU64, Ordering::Relaxed},
    time::Duration,
};

use kanisub_core::{
    Edit, Proposals, Span,
    proposals::{Answer, Kept, Pace, Tally},
};
use nsh_core::{element::SignalEquals, prelude::*};
use serde_json::{Value, json};

pub use self::view::{badge, proposal_box, setup, sign};
use crate::{
    editor::{Editor, Place, Status},
    icons::Icon,
    layout::Layout,
    platform::{self, programs::Closer, work},
    settings::{Kept as Setting, kept},
    tabs::Window,
};

/// What the command line has to say for an AI program to reach this one.
fn mcp_word() -> &'static str {
    "mcp"
}

/// How long a change waits for others before it is written.
const LATER: Duration = Duration::from_secs(1);

/// The way in for programs. The window has one, and every tab is a script
/// there.
#[derive(Clone, Copy, PartialEq)]
pub struct Connection {
    /// The user lets them connect.
    pub may: Setting<bool>,
    /// Those that are here, by what they call themselves.
    pub here: Signal<Vec<(u64, String)>>,
    /// Ends the listening.
    closer: Signal<Option<Rc<RefCell<Option<Closer>>>>>,
}

/// What they do for the script of a tab.
#[derive(Clone, Copy, PartialEq)]
pub struct Programs {
    pub proposals: Signal<Proposals>,
    /// How many wait for the user.
    pub waiting: Signal<usize>,
    /// What programs call the open script.
    script: Signal<String>,
    /// Proposals were changed and not written yet; and whether there is a file
    /// with some of this script.
    is_due: Signal<bool>,
    was_written: Signal<bool>,
}

/// A name no other opened script has, here or in another KaniSub.
fn new_name() -> String {
    use std::hash::{BuildHasher, RandomState};
    let mut number = RandomState::new().hash_one(0_u8) % 36_u64.pow(6);
    let mut name = "s".to_owned();
    for _ in 0..6 {
        name.push(char::from_digit((number % 36) as u32, 36).unwrap_or('0'));
        number /= 36;
    }
    name
}

impl Connection {
    pub fn load() -> Self {
        Connection {
            may: kept("ai_programs", false),
            here: signal(Vec::new()),
            closer: signal_with(None, SignalEquals::Never),
        }
    }

    /// Listens while the user lets programs connect.
    pub fn follow(self, window: Window) {
        let is_here = platform::programs::are_possible();
        effect(move || {
            let may = self.may.get() && is_here;
            untracked(|| {
                self.close();
                if may {
                    self.listen(window);
                }
            });
        });
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn listen(self, window: Window) {
        match serve::listen(window) {
            Some(Ok(closer)) => self.closer.set(Some(Rc::new(RefCell::new(Some(closer))))),
            Some(Err(error)) => {
                log::warn!("AI programs cannot connect: {error}");
                window.tell(Status::ProgramsFailed(error.to_string()));
            }
            None => {}
        }
    }

    #[cfg(target_arch = "wasm32")]
    fn listen(self, _: Window) {}

    fn close(self) {
        let closer = self.closer.with_untracked(|closer| closer.as_ref().and_then(|closer| closer.borrow_mut().take()));
        self.closer.set(None);
        self.here.set(Vec::new());
        if let Some(close) = closer {
            close();
        }
    }

    /// Ends the connections, and lets nobody in until the user says so again.
    pub fn end(self, editor: Editor) {
        self.may.set(false);
        editor.status.set(Status::ProgramsEnded);
    }
}

impl Programs {
    pub fn new() -> Self {
        Programs {
            proposals: signal_with(Proposals::default(), SignalEquals::Never),
            waiting: signal(0),
            script: signal(new_name()),
            is_due: signal(false),
            was_written: signal(false),
        }
    }

    /// Keeps count of those that wait.
    pub fn follow(self, editor: Editor) {
        let tally = Rc::new(RefCell::new(Tally::default()));
        let is_due = Rc::new(Cell::new(false));
        effect(move || {
            editor.history.with(|_| ());
            // Without any this is all it costs.
            if self.proposals.with(Proposals::is_none) {
                return self.waiting.set(0);
            }
            if is_due.replace(true) {
                return;
            }
            let (tally, is_due) = (tally.clone(), is_due.clone());
            work::start(async move {
                timer(Duration::from_millis(40)).await;
                is_due.set(false);
                let count =
                    self.proposals.with_untracked(|all| editor.with_document_now(|d| tally.borrow_mut().count(all, d)));
                self.waiting.set(count);
            });
        });
    }

    // --- Keeping them ---

    /// Another script is on screen: its proposals come back.
    pub fn opened(self, editor: Editor) {
        self.script.set(new_name());
        self.proposals.set(Proposals::default());
        self.waiting.set(0);
        self.is_due.set(false);
        self.was_written.set(false);
        let (script, opened) = (key(editor), editor.opened.get_untracked());
        let Some(folder) = platform::kept::folder("proposals", platform::kept::SCRIPTS) else { return };
        work::start(async move {
            let document = editor.document();
            let found = work::run(move || {
                let kept = from_text(&folder.read(&script)?)?;
                Some(Proposals::restore(kept, &document))
            });
            let Some(Some((found, lost))) = found.await else { return };
            // The user may have gone on.
            if editor.opened.get_untracked() != opened {
                return;
            }
            if lost > 0 {
                log::warn!("{lost} proposals found no line");
            }
            // A program may have been quicker.
            self.proposals.update(|now| *now = found.under(now));
            self.was_written.set(true);
        });
    }

    /// Something about them changed.
    fn keep_soon(self, editor: Editor) {
        if self.is_due.get_untracked() {
            return;
        }
        self.is_due.set(true);
        let opened = editor.opened.get_untracked();
        work::start(async move {
            timer(LATER).await;
            if self.is_due.get_untracked() && editor.opened.get_untracked() == opened {
                self.keep(editor).await;
            }
        });
    }

    /// Writes them now. The user's answers count for good once the script is
    /// saved with what came of them.
    pub fn keep(self, editor: Editor) -> impl Future<Output = ()> + use<> {
        self.is_due.set(false);
        let proposals = self.proposals.get_untracked();
        // Without any there is nothing to do, unless some were written before.
        let is_any = !proposals.is_none() || self.was_written.get_untracked();
        self.was_written.set(!proposals.is_none());
        let (document, script) = (editor.document(), key(editor));
        let is_saved = editor.saved.get_untracked() == Some(editor.revision());
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let number = NEXT.fetch_add(1, Relaxed);
        let folder = platform::kept::folder("proposals", platform::kept::SCRIPTS).filter(|_| is_any);
        async move {
            if let Some(folder) = folder {
                work::run(move || {
                    let kept = proposals.kept(&document, !is_saved);
                    let text = (!kept.is_empty()).then(|| to_text(&script, &kept));
                    folder.write(&script, number, text.as_deref());
                })
                .await;
            }
        }
    }
}

/// What the proposals of the open script are kept under. New scripts have no
/// place yet and share one: the lines say whether they belong together.
fn key(editor: Editor) -> String {
    editor.file.with_untracked(crate::layout::key).unwrap_or_default()
}

fn to_text(script: &str, kept: &[Kept]) -> String {
    let one = |one: &Kept| {
        json!({
            "row": one.row, "start": one.span.start, "end": one.span.end, "check": one.check,
            "text": one.text, "by": one.by, "settled": one.is_settled,
        })
    };
    let all: Vec<Value> = kept.iter().map(one).collect();
    json!({ "version": 1, "script": script, "proposals": all }).to_string()
}

fn from_text(text: &str) -> Option<Vec<Kept>> {
    let file: Value = serde_json::from_str(text).ok()?;
    let one = |one: &Value| {
        let number = |key: &str| i32::try_from(one[key].as_i64()?).ok();
        Some(Kept {
            row: usize::try_from(one["row"].as_u64()?).ok()?,
            span: Span { start: number("start")?, end: number("end")? },
            check: u32::try_from(one["check"].as_u64()?).ok()?,
            text: kanisub_core::proposals::tidy(one["text"].as_str()?),
            by: one["by"].as_str()?.to_owned(),
            is_settled: one["settled"].as_bool()?,
        })
    };
    (file["version"] == 1).then(|| file["proposals"].as_array().map(|all| all.iter().filter_map(one).collect()))?
}

impl Editor {
    pub(crate) fn pace(&self) -> Pace {
        let settings = self.settings;
        Pace { warning: settings.cps_warning.get(), error: settings.cps_error.get(), ignored: settings.ignored() }
    }

    /// Whether the line has a proposal that waits.
    fn has_proposal(&self) -> bool {
        let row = self.active();
        self.programs.proposals.with(|all| !all.is_none() && self.with_document(|d| all.at(d, row).is_some()))
    }

    /// Does this to the proposals for these lines, as one step.
    fn answer(&self, rows: Vec<usize>, answer: Answer) -> usize {
        let proposals = self.programs.proposals.get_untracked();
        let mut count = 0;
        batch(|| {
            self.seal();
            self.edit(Edit::Lines, |document| count = proposals.answer(document, rows, answer));
            self.seal();
        });
        if count > 0 {
            self.programs.keep_soon(*self);
        }
        count
    }

    fn next_proposal(&self) {
        let row = self.selection.with_untracked(kanisub_core::Selection::active);
        let proposals = self.programs.proposals.get_untracked();
        match self.with_document_now(|d| proposals.next(d, row)) {
            Some(row) => self.go_to(row),
            None => self.status.set(Status::NoProposals),
        }
    }

    /// Those of the selected lines, or all; without the ones whose original
    /// changed, which want a look each.
    fn answer_many(&self, only_chosen: bool, answer: Answer) {
        let proposals = self.programs.proposals.get_untracked();
        let chosen = self.chosen();
        let (rows, old) = self.with_document_now(|d| {
            let rows = proposals.rows(d).into_iter().filter(|row| !only_chosen || chosen.contains(*row));
            let is_old = |row: &usize| {
                answer == Answer::Take && proposals.at(d, *row).is_some_and(|one| Proposals::is_old(one, d, *row))
            };
            rows.partition::<Vec<_>, _>(|row| !is_old(row))
        });
        let count = self.answer(rows, answer);
        self.status.set(match (count, answer) {
            (0, _) if old.is_empty() => Status::NoProposals,
            (_, Answer::Take) => Status::ProposalsTaken(count, old.len()),
            (_, Answer::ThrowAway) => Status::ProposalsThrownAway(count),
        });
    }
}

/// What the user can do about proposals.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Review {
    TakeNext,
    Take,
    /// Into the field, to go on writing there.
    Change,
    ThrowAway,
    Next,
    TakeChosen,
    TakeAll,
    ThrowAwayChosen,
    ThrowAwayAll,
}

impl Review {
    pub fn label(self) -> String {
        match self {
            Review::TakeNext => t!("proposal.take_next"),
            Review::Take => t!("proposal.take"),
            Review::Change => t!("proposal.change"),
            Review::ThrowAway => t!("proposal.throw_away"),
            Review::Next => t!("proposal.next"),
            Review::TakeChosen => t!("proposal.take_chosen"),
            Review::TakeAll => t!("proposal.take_all"),
            Review::ThrowAwayChosen => t!("proposal.throw_away_chosen"),
            Review::ThrowAwayAll => t!("proposal.throw_away_all"),
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            Review::TakeNext => Icon::CommitNext,
            Review::Take => Icon::Check,
            Review::Change => Icon::Edit,
            Review::ThrowAway | Review::ThrowAwayChosen | Review::ThrowAwayAll => Icon::Delete,
            Review::Next => Icon::ArrowDown,
            Review::TakeChosen => Icon::CommitStay,
            Review::TakeAll => Icon::CommitDefault,
        }
    }

    pub fn shortcuts(self) -> &'static [(&'static str, crate::hotkeys::Where)] {
        use crate::hotkeys::Where::Translation;
        match self {
            Review::TakeNext => &[("mod+enter", Translation), ("mod+numenter", Translation)],
            Review::Take => &[("alt+enter", Translation)],
            Review::Change => &[("alt+insert", Translation)],
            Review::ThrowAway => &[("alt+delete", Translation)],
            Review::Next => &[("alt+pagedown", Translation)],
            _ => &[],
        }
    }

    pub fn enabled(self, editor: Editor) -> bool {
        if editor.panels.layout.get() != Layout::Translation {
            return false;
        }
        match self {
            Review::TakeNext | Review::Take | Review::Change | Review::ThrowAway => editor.has_proposal(),
            _ => editor.programs.waiting.get() > 0,
        }
    }

    pub fn run(self, editor: Editor) {
        let row = editor.selection.with_untracked(kanisub_core::Selection::active);
        match self {
            Review::Take | Review::TakeNext | Review::ThrowAway if !untracked(|| editor.has_proposal()) => {
                editor.status.set(Status::NoProposals);
            }
            Review::Take => drop(editor.answer(vec![row], Answer::Take)),
            Review::TakeNext => batch(|| {
                editor.answer(vec![row], Answer::Take);
                editor.next_proposal();
            }),
            Review::Change => {
                // More that is typed belongs to the same step.
                let proposals = editor.programs.proposals.get_untracked();
                editor.seal();
                editor.edit(Edit::Typing(row), |document| {
                    proposals.answer(document, [row], Answer::Take);
                });
                editor.programs.keep_soon(editor);
                editor.focus(Place::Text);
                editor.show_all_of_part();
            }
            Review::ThrowAway => drop(editor.answer(vec![row], Answer::ThrowAway)),
            Review::Next => editor.next_proposal(),
            Review::TakeChosen => editor.answer_many(true, Answer::Take),
            Review::TakeAll => editor.answer_many(false, Answer::Take),
            Review::ThrowAwayChosen => editor.answer_many(true, Answer::ThrowAway),
            Review::ThrowAwayAll => editor.answer_many(false, Answer::ThrowAway),
        }
    }
}
