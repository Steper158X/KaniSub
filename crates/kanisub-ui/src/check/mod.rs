//! What is still wrong in the script of a tab, and the way to each line of it:
//! docs/decisions/check-before-handing-over.md. The rules are
//! [`kanisub_core::check`]'s; here is when they are asked, what the user does
//! about the answers, and what stays of that.

mod view;

use std::{
    cell::Cell,
    rc::Rc,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering::Relaxed},
    },
    time::Duration,
};

use kanisub_core::{
    Document, Proposals,
    check::{Check, Found, Gap, Kept as Mark, Kind, Kinds, Marks, Rules, What},
    glossary::Checker,
};
use nsh_core::{element::SignalEquals, prelude::*};
use serde_json::{Value, json};

pub use self::view::{describe, panel};
use crate::{
    editor::{Editor, Status},
    hotkeys::Where,
    icons::Icon,
    platform::{self, widths::Widths, work},
    settings::{Kept, kept},
    tool::Tool,
};

/// How long a change waits for others before the lines are looked at.
const SOON: Duration = Duration::from_millis(40);
/// And before marks are written.
const LATER: Duration = Duration::from_secs(1);

/// A finding with the name of its line, which stays when lines move.
#[derive(Debug, Clone, PartialEq)]
pub struct One {
    pub found: Found,
    pub name: u32,
    pub is_fine: bool,
}

impl One {
    fn is(&self, at: &At) -> bool {
        self.name == at.name && self.found.what.slot() == at.slot
    }

    fn at(&self) -> At {
        At { name: self.name, slot: self.found.what.slot(), kind: self.found.what.kind() }
    }
}

/// Which finding the user is at, by its line and what is wrong there.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct At {
    name: u32,
    slot: &'static str,
    kind: Kind,
}

/// What was found in one version of the script.
#[derive(Default)]
pub struct Report {
    document: Document,
    /// By their rows, with those that are fine.
    pub all: Vec<One>,
    /// Of each kind, without those that are fine.
    counts: [usize; Kind::ALL.len()],
    fine: usize,
    /// How many lines have any.
    lines: usize,
    gaps: Vec<(Kind, Gap)>,
}

impl Report {
    fn new(document: Document, found: Vec<Found>, marks: &Marks, gaps: Vec<(Kind, Gap)>) -> Self {
        let mut report = Report { gaps, ..Report::default() };
        let mut last = None;
        report.all = found
            .into_iter()
            .filter_map(|found| {
                let is_fine = marks.has(&document, &found);
                if is_fine {
                    report.fine += 1;
                } else {
                    report.counts[found.what.kind() as usize] += 1;
                    report.lines += usize::from(last.replace(found.row) != Some(found.row));
                }
                Some(One { name: document.name(found.row)?, found, is_fine })
            })
            .collect();
        report.document = document;
        report
    }

    /// How many are to be looked at.
    pub fn count(&self) -> usize {
        self.counts.iter().sum()
    }

    fn gap(&self, kind: Kind) -> Option<Gap> {
        self.gaps.iter().find(|(of, _)| *of == kind).map(|(_, gap)| *gap)
    }

    /// The one to go to from the line `active`, and its place among all. From
    /// the finding `at` it is the one after or before that, if the user is still
    /// in its line; the line may have others. From any other line those of the
    /// line itself are next.
    fn beside(&self, at: Option<At>, active: (usize, u32), is_next: bool) -> Option<(usize, &One)> {
        let open: Vec<&One> = self.all.iter().filter(|one| !one.is_fine).collect();
        let place = |one: &One| (one.found.row, one.found.what.kind());
        let (row, name) = active;
        let to = match at.filter(|at| at.name == name) {
            Some(at) => {
                let here = open.iter().position(|one| one.is(&at));
                // It may be put right, or fine now.
                let after = |here: Option<usize>| match here {
                    Some(here) => here + 1,
                    None => open.partition_point(|one| place(one) <= (row, at.kind)),
                };
                let before = |here: Option<usize>| match here {
                    Some(here) => here,
                    None => open.partition_point(|one| place(one) < (row, at.kind)),
                };
                if is_next { after(here) } else { before(here) }
            }
            None => open.partition_point(|one| one.found.row < row),
        };
        // Past the end from the start, and the other way.
        let to = if is_next { to % open.len().max(1) } else { to.checked_sub(1).unwrap_or(open.len().max(1) - 1) };
        open.get(to).map(|one| (to, *one))
    }
}

/// All that the findings depend on, for another thread.
struct Asked {
    document: Document,
    rules: Rules,
    proposals: Proposals,
    checker: Option<Arc<Checker>>,
    widths: Option<Arc<Widths>>,
    marks: Marks,
}

impl Asked {
    /// `check` is what was found before.
    fn answer(self, check: &mut Option<Check>) -> Report {
        let Asked { document, rules, proposals, checker, widths, marks } = self;
        let check = match check {
            Some(check) => {
                check.go_on(&document, rules, &proposals, checker.as_ref());
                check
            }
            None => check.insert(Check::new(&document, rules, &proposals, checker.as_ref())),
        };
        let (found, unknown) = check.list(|line| widths.as_ref().map_or(Some(false), |widths| widths.answer(line)));
        let gaps = check.gaps(widths.is_some(), unknown);
        Report::new(document, found, &marks, gaps)
    }
}

/// What is found last, to go on from.
type Engine = Arc<Mutex<Option<Check>>>;

#[derive(Clone, Copy, PartialEq)]
pub struct Checking {
    // What the user chose, for the window.
    /// The kinds that are not wanted, a bit for each. Whether lines that are too
    /// wide and words of the glossary are looked for has a switch already.
    off: Kept<u32>,
    overlap: Kept<i32>,
    rows: Kept<u32>,
    short: Kept<i32>,

    // Of the script.
    engine: Signal<Engine>,
    pub report: Signal<Option<Rc<Report>>>,
    pub marks: Signal<Marks>,
    at: Signal<Option<At>>,
    /// The user wants to go on or back, and there is no report yet.
    goes: Signal<Option<bool>>,
    shows_fine: Signal<bool>,
    /// Marks were changed and not written yet; and whether there is a file
    /// with some of this script.
    is_due: Signal<bool>,
    was_written: Signal<bool>,
}

impl Checking {
    pub fn load() -> Self {
        let never = || SignalEquals::Never;
        Checking {
            off: kept("check_off", 0),
            overlap: kept("check_overlap", 20),
            rows: kept("check_rows", 2),
            short: kept("check_short", 500),
            engine: signal_with(Engine::default(), never()),
            report: signal_with(None, never()),
            marks: signal(Marks::default()),
            at: signal(None),
            goes: signal(None),
            shows_fine: signal(false),
            is_due: signal(false),
            was_written: signal(false),
        }
    }

    /// For how long lines may overlap, which the grid asks too.
    pub fn may_overlap(self) -> i32 {
        self.overlap.get()
    }

    fn is_wanted(self, editor: Editor, kind: Kind) -> bool {
        match kind {
            Kind::Wide => editor.wide.warns.get(),
            Kind::Glossary => editor.glossary.is_on.get(),
            _ => self.off.get() & (1 << kind as u32) == 0,
        }
    }

    fn want(self, editor: Editor, kind: Kind, is_wanted: bool) {
        match kind {
            Kind::Wide => editor.wide.warns.set(is_wanted),
            Kind::Glossary => editor.glossary.is_on.set(is_wanted),
            _ => self.off.update(|off| {
                let bit = 1 << kind as u32;
                *off = if is_wanted { *off & !bit } else { *off | bit };
            }),
        }
    }

    pub fn rules(self, editor: Editor) -> Rules {
        let kinds =
            Kind::ALL.into_iter().fold(Kinds::NONE, |kinds, kind| kinds.with(kind, self.is_wanted(editor, kind)));
        Rules {
            kinds,
            translates: editor.file.with(|file| file.is_translation),
            pace: editor.pace(),
            overlap: self.overlap.get(),
            rows: self.rows.get() as usize,
            short: self.short.get(),
        }
    }

    fn asked(self, editor: Editor) -> Asked {
        Asked {
            document: editor.with_document(Clone::clone),
            rules: self.rules(editor),
            proposals: editor.programs.proposals.with(Clone::clone),
            checker: editor.glossary.checker.with(Clone::clone),
            widths: editor.wide.judge(),
            marks: self.marks.with(Clone::clone),
        }
    }

    /// Keeps the report up to date for as long as there is somebody to read it.
    /// The lines are looked at beside the interface, and one version after the
    /// other: what is typed meanwhile is in the next.
    fn follow(self, editor: Editor) {
        let (is_running, is_due, is_first) = (Rc::new(Cell::new(false)), Rc::new(Cell::new(false)), Cell::new(true));
        let is_read = Rc::new(Cell::new(true));
        let is_still_read = is_read.clone();
        cleanup(move || is_read.set(false));
        effect(move || {
            drop(self.asked(editor));
            is_due.set(true);
            if is_running.replace(true) {
                return;
            }
            let (is_running, is_due, is_read) = (is_running.clone(), is_due.clone(), is_still_read.clone());
            let mut is_first = is_first.replace(false);
            // Not of the effect, which ends what it started when it runs again.
            work::start(async move {
                while is_due.get() && is_read.get() {
                    if !std::mem::take(&mut is_first) {
                        timer(SOON).await;
                    }
                    is_due.set(false);
                    let (asked, opened) = (untracked(|| self.asked(editor)), editor.opened.get_untracked());
                    let engine = self.engine.get_untracked();
                    let report = work::run(move || asked.answer(&mut engine.lock().unwrap_or_else(|e| e.into_inner())));
                    let report = report.await;
                    if editor.opened.get_untracked() == opened
                        && let Some(report) = report
                    {
                        self.report.set(Some(Rc::new(report)));
                        if let Some(is_next) = self.goes.get_untracked() {
                            self.goes.set(None);
                            editor.go_beside(is_next);
                        }
                    }
                }
                is_running.set(false);
            });
        });
    }

    /// Whether every line was looked at, for the measurements.
    pub fn is_up_to_date(self, editor: Editor) -> bool {
        self.report.with_untracked(|report| {
            let Some(report) = report else { return false };
            let changes = editor.document().changes(&report.document);
            changes.removed + changes.added == 0
        })
    }

    /// Forgets what was found, for the measurements.
    pub fn check_anew(self) {
        self.engine.set(Engine::default());
        self.report.set(None);
        self.marks.update(|_| ());
    }

    // --- Keeping the marks ---

    /// Another script is on screen: the marks it had come back.
    pub fn opened(self, editor: Editor) {
        self.check_anew();
        self.marks.set(Marks::default());
        self.at.set(None);
        self.is_due.set(false);
        self.was_written.set(false);
        let (script, opened) = (key(editor), editor.opened.get_untracked());
        let Some(folder) = platform::kept::folder("checked", platform::kept::SCRIPTS) else { return };
        work::start(async move {
            let document = editor.document();
            let found = work::run(move || Some(Marks::restore(from_text(&folder.read(&script)?)?, &document)));
            let Some(Some(found)) = found.await else { return };
            // The user may have gone on.
            if editor.opened.get_untracked() == opened && self.marks.with_untracked(Marks::is_empty) {
                self.marks.set(found);
                self.was_written.set(true);
            }
        });
    }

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

    /// Writes them now.
    pub fn keep(self, editor: Editor) -> impl Future<Output = ()> + use<> {
        self.is_due.set(false);
        let marks = self.marks.get_untracked();
        // Without any there is nothing to do, unless some were written before.
        let is_any = !marks.is_empty() || self.was_written.get_untracked();
        self.was_written.set(!marks.is_empty());
        let (document, script) = (editor.document(), key(editor));
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let number = NEXT.fetch_add(1, Relaxed);
        let folder = platform::kept::folder("checked", platform::kept::SCRIPTS).filter(|_| is_any);
        async move {
            if let Some(folder) = folder {
                work::run(move || {
                    let kept = marks.kept(&document);
                    folder.write(&script, number, (!kept.is_empty()).then(|| to_text(&kept)).as_deref());
                })
                .await;
            }
        }
    }
}

/// New scripts have no place yet and share one: the lines say whether marks
/// belong to them.
fn key(editor: Editor) -> String {
    editor.file.with_untracked(crate::layout::key).unwrap_or_default()
}

fn to_text(kept: &[Mark]) -> String {
    // Numbers in JSON are not exact beyond 53 bits everywhere.
    let one = |one: &Mark| {
        let [line, rest] = one.sums.map(|sum| format!("{sum:016x}"));
        json!({ "row": one.row, "start": one.start, "what": one.slot, "line": line, "rest": rest })
    };
    json!({ "version": 1, "fine": kept.iter().map(one).collect::<Vec<Value>>() }).to_string()
}

fn from_text(text: &str) -> Option<Vec<Mark>> {
    let file: Value = serde_json::from_str(text).ok()?;
    let one = |one: &Value| {
        let sum = |key: &str| u64::from_str_radix(one[key].as_str()?, 16).ok();
        Some(Mark {
            row: usize::try_from(one["row"].as_u64()?).ok()?,
            start: i32::try_from(one["start"].as_i64()?).ok()?,
            slot: one["what"].as_str()?.to_owned(),
            sums: [sum("line")?, sum("rest")?],
        })
    };
    (file["version"] == 1).then(|| file["fine"].as_array().map(|all| all.iter().filter_map(one).collect()))?
}

impl Editor {
    /// Goes to the line of a finding, wherever it is by now.
    fn go_to_finding(&self, one: &One) {
        let row = self.with_document_now(|document| {
            let is_there = document.name(one.found.row) == Some(one.name);
            if is_there { Some(one.found.row) } else { document.names().position(|name| name == one.name) }
        });
        self.check.at.set(Some(one.at()));
        if let Some(row) = row {
            self.go_to(row);
        }
    }

    /// Goes to the finding after or before where the user is.
    fn go_beside(&self, is_next: bool) {
        let row = self.selection.with_untracked(kanisub_core::Selection::active);
        let name = self.with_document_now(|document| document.name(row)).unwrap_or_default();
        let Some(report) = self.check.report.get_untracked() else { return };
        match report.beside(self.check.at.get_untracked(), (row, name), is_next) {
            Some((at, one)) => {
                self.go_to_finding(one);
                self.status.set(Status::Finding(at + 1, report.count(), one.found.what.clone()));
            }
            None => self.status.set(Status::NoFindings),
        }
    }

    /// The finding the user is at, while in its line, or else the first of the
    /// line.
    fn finding_here(&self) -> Option<One> {
        let report = self.check.report.get()?;
        let row = self.active();
        let name = self.with_document(|document| document.name(row))?;
        let at = self.check.at.get().filter(|at| at.name == name);
        // They are by their rows, but these may have moved since.
        let own = || report.all.iter().filter(|one| one.name == name);
        let chosen = at.and_then(|at| own().find(|one| one.is(&at)));
        chosen.or_else(|| own().find(|one| !one.is_fine)).cloned()
    }

    /// Marks a finding as fine as it is, or takes that back.
    fn mark_fine(&self, one: &One, is_fine: bool) {
        let Some(report) = self.check.report.get_untracked() else { return };
        self.check.marks.update(|marks| marks.put(&report.document, &one.found, is_fine));
        self.check.keep_soon(*self);
        self.status.set(Status::Fine(one.found.what.clone(), is_fine));
    }
}

/// What the user can do about findings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Checks {
    Open,
    Next,
    Previous,
    Fine,
}

impl Checks {
    pub fn label(self) -> String {
        match self {
            Checks::Open => t!("command.check"),
            Checks::Next => t!("command.next_finding"),
            Checks::Previous => t!("command.previous_finding"),
            Checks::Fine => t!("command.mark_fine"),
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            Checks::Open => Icon::ToCheck,
            Checks::Next => Icon::ArrowDown,
            Checks::Previous => Icon::ArrowUp,
            Checks::Fine => Icon::Check,
        }
    }

    pub fn shortcuts(self) -> &'static [(&'static str, Where)] {
        match self {
            Checks::Open => &[("mod+f7", Where::Everywhere)],
            Checks::Next => &[("f7", Where::Everywhere)],
            Checks::Previous => &[("shift+f7", Where::Everywhere)],
            Checks::Fine => &[("mod+shift+f7", Where::Everywhere)],
        }
    }

    pub fn enabled(self, editor: Editor) -> bool {
        let is_open = || editor.tools.open.get() == Some(Tool::Check);
        self != Checks::Fine || is_open() && editor.finding_here().is_some()
    }

    pub fn run(self, editor: Editor) {
        match self {
            Checks::Open => editor.open_tool(Tool::Check),
            Checks::Next | Checks::Previous => {
                let is_next = self == Checks::Next;
                if editor.tools.open.get_untracked() == Some(Tool::Check)
                    && editor.check.report.with_untracked(Option::is_some)
                {
                    return editor.go_beside(is_next);
                }
                // What is there may be of long ago.
                editor.check.report.set(None);
                editor.check.goes.set(Some(is_next));
                editor.open_quietly(Tool::Check);
            }
            Checks::Fine => {
                if let Some(one) = untracked(|| editor.finding_here()) {
                    editor.mark_fine(&one, !one.is_fine);
                }
            }
        }
    }
}

/// How a kind is called.
pub fn name(kind: Kind) -> String {
    match kind {
        Kind::Broken => t!("check.broken"),
        Kind::Overlap => t!("check.overlap"),
        Kind::Untranslated => t!("check.untranslated"),
        Kind::Glossary => t!("check.glossary"),
        Kind::Wide => t!("check.wide"),
        Kind::Rows => t!("check.rows"),
        Kind::Fast => t!("check.fast"),
        Kind::Short => t!("check.short"),
    }
}

/// The kind and the figure, for where no list stands around it.
pub fn full(what: &What) -> String {
    let figure = describe(what);
    if figure.is_empty() { name(what.kind()) } else { format!("{}: {figure}", name(what.kind())) }
}

#[cfg(test)]
mod tests {
    use kanisub_core::{Line, Span};

    use super::*;

    fn report(found: &[(usize, What)], fine: &[usize]) -> Report {
        let mut document = Document::default();
        document.insert(0, (0..6).map(|_| (Span { start: 0, end: 1000 }, Line::default())));
        let all: Vec<Found> = found.iter().map(|(row, what)| Found { row: *row, what: what.clone() }).collect();
        let mut marks = Marks::default();
        fine.iter().for_each(|at| marks.put(&document, &all[*at], true));
        Report::new(document, all, &marks, Vec::new())
    }

    #[test]
    fn the_next_one_is_after_where_the_user_is() {
        let report = report(
            &[(1, What::Empty), (1, What::Short(9)), (3, What::Fast(40)), (4, What::Empty), (5, What::Wide)],
            &[3],
        );
        assert_eq!((report.count(), report.lines, report.fine), (4, 3, 1));
        let name = |row: usize| report.document.name(row).unwrap();
        let go = |at: Option<&What>, row: usize, is_next| {
            let at = at.map(|what| At { name: name(row), slot: what.slot(), kind: what.kind() });
            report.beside(at, (row, name(row)), is_next).map(|(at, one)| (at, one.found.row))
        };
        // From a line the user came to: its own first.
        assert_eq!(
            [go(None, 0, true), go(None, 1, true), go(None, 2, true)],
            [Some((0, 1)), Some((0, 1)), Some((2, 3))]
        );
        assert_eq!([go(None, 0, false), go(None, 3, false)], [Some((3, 5)), Some((1, 1))]);
        // From a finding, also when it is gone by now.
        assert_eq!(go(Some(&What::Empty), 1, true), Some((1, 1)));
        assert_eq!(go(Some(&What::Short(9)), 1, true), Some((2, 3)));
        assert_eq!(go(Some(&What::Fast(1)), 1, true), Some((1, 1)));
        assert_eq!(go(Some(&What::Wide), 1, false), Some((0, 1)));
        // What is fine is passed over, and after the last comes the first.
        assert_eq!(go(Some(&What::Fast(40)), 3, true), Some((3, 5)));
        assert_eq!(go(Some(&What::Wide), 5, true), Some((0, 1)));
        assert!(self::report(&[], &[]).beside(None, (0, 0), true).is_none());
    }

    #[test]
    fn marks_are_kept_as_text() {
        let mark = Mark { row: 3, start: -5, slot: "fast".into(), sums: [u64::MAX, 7] };
        assert_eq!(from_text(&to_text(std::slice::from_ref(&mark))), Some(vec![mark]));
        assert_eq!(from_text("{\"version\":2,\"fine\":[]}"), None);
        assert_eq!(from_text("{\"version\":1,\"fine\":[{\"row\":1}]}"), Some(Vec::new()));
    }
}
