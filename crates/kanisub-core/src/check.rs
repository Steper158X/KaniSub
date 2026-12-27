//! What is still wrong in a script before it is handed over. One place has the
//! rules: the grid, the list in the interface and the answers for programs all
//! ask here. What counts and what does not, and why:
//! docs/decisions/check-before-handing-over.md.

use std::{
    collections::{BTreeSet, HashMap},
    sync::Arc,
};

use crate::{
    document::{Document, Line, Span},
    glossary::Checker,
    original::{Progress, Source, is_blank, parts, progress},
    proposals::{Pace, Proposals},
    style::Style,
    tags::{Block, ProblemKind, blocks, cps, problems},
    width::{is_judged, resets, style_of},
};

/// The kinds of findings, the gravest first: this is the order they are shown
/// in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind {
    Broken,
    Overlap,
    Untranslated,
    Glossary,
    Wide,
    Rows,
    Fast,
    Short,
}

impl Kind {
    pub const ALL: [Kind; 8] = [
        Kind::Broken,
        Kind::Overlap,
        Kind::Untranslated,
        Kind::Glossary,
        Kind::Wide,
        Kind::Rows,
        Kind::Fast,
        Kind::Short,
    ];

    /// What a program calls it.
    pub fn id(self) -> &'static str {
        match self {
            Kind::Broken => "broken_line",
            Kind::Overlap => "overlap",
            Kind::Untranslated => "not_translated",
            Kind::Glossary => "glossary",
            Kind::Wide => "too_wide",
            Kind::Rows => "too_many_rows",
            Kind::Fast => "too_fast",
            Kind::Short => "too_short",
        }
    }
}

/// Some of the kinds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Kinds(u8);

impl Kinds {
    pub const NONE: Kinds = Kinds(0);
    pub const ALL: Kinds = Kinds(u8::MAX);

    pub fn has(self, kind: Kind) -> bool {
        self.0 & (1 << kind as u8) != 0
    }

    #[must_use]
    pub fn with(self, kind: Kind, is_in: bool) -> Self {
        let bit = 1 << kind as u8;
        Kinds(if is_in { self.0 | bit } else { self.0 & !bit })
    }
}

/// What the user wants to be told of.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rules {
    pub kinds: Kinds,
    /// The script is a translation. Every script has what it was at first as its
    /// original; for one that was translated elsewhere that says nothing, and
    /// all of it would be "still the original".
    pub translates: bool,
    pub pace: Pace,
    /// Lines may overlap for this long, in milliseconds.
    pub overlap: i32,
    pub rows: usize,
    /// Speech shows for at least this long, in milliseconds.
    pub short: i32,
}

/// What is wrong, with the figure that says how much.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum What {
    /// How long it shows, in milliseconds: nothing, or less.
    Backwards(i32),
    /// This style is not in the script.
    NoStyle(Arc<str>),
    OpenBrace,
    /// For so many milliseconds with the line in this row.
    Overlap {
        by: i32,
        with: usize,
    },
    Empty,
    /// It says what the original does.
    Same,
    /// This one waits.
    Proposal(Arc<str>),
    /// Words, and how the glossary translates them.
    Glossary(Vec<(String, String)>),
    Wide,
    Rows(usize),
    /// Characters a second.
    Fast(u32),
    /// Milliseconds.
    Short(i32),
}

impl What {
    pub fn kind(&self) -> Kind {
        match self {
            What::Backwards(_) | What::NoStyle(_) | What::OpenBrace => Kind::Broken,
            What::Overlap { .. } => Kind::Overlap,
            What::Empty | What::Same | What::Proposal(_) => Kind::Untranslated,
            What::Glossary(_) => Kind::Glossary,
            What::Wide => Kind::Wide,
            What::Rows(_) => Kind::Rows,
            What::Fast(_) => Kind::Fast,
            What::Short(_) => Kind::Short,
        }
    }

    /// Which of the things that can be wrong it is, whatever the figure. A
    /// line has each at most once. Also how it is called in files.
    pub fn slot(&self) -> &'static str {
        match self {
            What::Backwards(_) => "times",
            What::NoStyle(_) => "style",
            What::OpenBrace => "brace",
            What::Overlap { .. } => "overlap",
            What::Empty => "empty",
            What::Same => "same",
            What::Proposal(_) => "proposal",
            What::Glossary(_) => "glossary",
            What::Wide => "wide",
            What::Rows(_) => "rows",
            What::Fast(_) => "fast",
            What::Short(_) => "short",
        }
    }
}

/// One thing that is wrong in one line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub row: usize,
    pub what: What,
}

// --- The rules ---

/// Where on the picture a line of speech is, among others: its layer, its
/// alignment and its vertical margin.
type Place = (i32, i32, i32);

/// The place of a line. `None` for all that is no speech, as
/// signs, karaoke and effects, which may lie over others on purpose.
fn place(line: &Line, styles: &[Style]) -> Option<Place> {
    if !line.effect.trim().is_empty() || !is_judged(line, styles) {
        return None;
    }
    let style = style_of(styles, &line.style)?;
    let mut alignment = None;
    if line.text.contains('{') {
        for block in blocks(&line.text) {
            let Block::Tags(tags) = block else { continue };
            for tag in tags {
                let number = tag.number();
                match tag.name {
                    "k" | "K" | "kf" | "ko" | "kt" => return None,
                    // Of several the first one counts.
                    "an" if (1..=9).contains(&number) => alignment = alignment.or(Some(number)),
                    // As SSA had it: 5 to 7 are above, 9 to 11 in the middle.
                    "a" => {
                        let from_ssa = match number {
                            1..=3 => Some(number),
                            5..=7 => Some(number + 2),
                            9..=11 => Some(number - 5),
                            _ => None,
                        };
                        alignment = alignment.or(from_ssa);
                    }
                    _ => {}
                }
            }
        }
    }
    let vertical = if line.margins[2] == 0 { style.margins[2] } else { line.margins[2] };
    Some((line.layer, alignment.unwrap_or(style.alignment), vertical))
}

/// For how long two lines are in each other's way, in milliseconds. `None` when
/// they are not, or are meant to be there together.
pub fn overlap(styles: &[Style], a: (Span, &Line), b: (Span, &Line)) -> Option<i32> {
    Spot::of(styles, a).overlap(styles, b)
}

/// When and where a line shows: all that overlapping depends on, so that who
/// compares many lines with one asks for that only once.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Spot {
    span: Span,
    place: Option<Place>,
}

impl Spot {
    pub fn of(styles: &[Style], (span, line): (Span, &Line)) -> Self {
        Spot { span, place: place(line, styles) }
    }

    /// As [`overlap`]. Lines at another time cost next to nothing.
    pub fn overlap(&self, styles: &[Style], (span, line): (Span, &Line)) -> Option<i32> {
        let by = self.span.end.min(span.end).saturating_sub(self.span.start.max(span.start));
        let is_there = || self.place.is_some_and(|own| place(line, styles) == Some(own));
        (by > 0 && self.span != span && is_there()).then_some(by)
    }
}

/// The rows a line is written in.
fn rows(text: &str) -> usize {
    if !text.contains("\\N") {
        return 1;
    }
    let of = |block: Block| if let Block::Text(text) = block { text.matches("\\N").count() } else { 0 };
    1 + blocks(text).into_iter().map(of).sum::<usize>()
}

/// Whether nothing of it shows, not even a drawing.
fn is_empty(line: &Line) -> bool {
    let parts = parts(&line.text);
    !parts.is_empty() && parts.into_iter().all(|part| is_blank(&line.text[part]))
}

/// What a line's style and those it changes to are called that the script does
/// not have.
fn missing_style<'a>(line: &'a Line, styles: &[Style]) -> Option<&'a str> {
    // A file that has none shows all lines in that of the player.
    if styles.is_empty() {
        return None;
    }
    let is_there = |name: &str| {
        let bare = name.trim_start_matches('*');
        styles.iter().any(|style| style.name.trim_start_matches('*') == bare)
            || bare.eq_ignore_ascii_case("Default") && styles.iter().any(|style| style.name == "Default")
    };
    std::iter::once(&*line.style).chain(resets(&line.text)).find(|name| !is_there(name))
}

/// An earlier line that a line runs into, and for how long.
type Into = Option<(i32, usize)>;

/// The findings of one version of a script, and of the next ones with little
/// work. How wide lines are is asked for apart, in [`list`](Check::list).
pub struct Check {
    document: Document,
    styles: Vec<Style>,
    rules: Rules,
    proposals: Proposals,
    checker: Option<Arc<Checker>>,
    /// By their rows, and in one line in the order of [`What`].
    found: Vec<Found>,
}

impl Rules {
    fn source(self, document: &Document) -> Option<&Arc<Source>> {
        document.source().filter(|_| self.translates)
    }
}

impl Check {
    /// When more lines than this change, all are looked at anew.
    const MANY: usize = 500;

    pub fn new(document: &Document, rules: Rules, proposals: &Proposals, checker: Option<&Arc<Checker>>) -> Self {
        let mut check = Check {
            document: document.clone(),
            styles: document.styles(),
            rules,
            proposals: proposals.clone(),
            checker: checker.cloned(),
            found: Vec::new(),
        };
        let mut into = if rules.kinds.has(Kind::Overlap) { check.sweep() } else { Vec::new() }.into_iter();
        let mut found = Vec::new();
        for (row, line) in document.iter().enumerate() {
            check.look(row, line, into.next().flatten(), &mut found);
        }
        check.found = found;
        check
    }

    /// Goes on with what is there now. Only lines that a change can touch are
    /// looked at: itself, and those it overlapped before or does now.
    pub fn go_on(&mut self, document: &Document, rules: Rules, proposals: &Proposals, checker: Option<&Arc<Checker>>) {
        let changes = document.changes_of_lines(&self.document);
        let source = |document: &Document| document.source().map(Arc::as_ptr);
        let is_same = !changes.script
            && source(document) == source(&self.document)
            && rules == self.rules
            && proposals.are(&self.proposals)
            && checker.map(Arc::as_ptr) == self.checker.as_ref().map(Arc::as_ptr);
        let (row, removed, added) = (changes.row, changes.removed, changes.added);
        if !is_same || removed.max(added) > Self::MANY {
            *self = Check::new(document, rules, proposals, checker);
            return;
        }
        if removed + added == 0 {
            self.document = document.clone();
            return;
        }
        let mut touched: BTreeSet<usize> = (row..row + added).collect();
        if rules.kinds.has(Kind::Overlap) {
            let spans = |document: &Document, count| document.rows(row..row + count).map(|(span, _)| span).collect();
            let (old, new): (Vec<Span>, Vec<Span>) = (spans(&self.document, removed), spans(document, added));
            for span in old.into_iter().chain(new).filter(|span| span.duration() > 0) {
                touched.extend(document.rows_within(span.start, span.end));
            }
        }
        self.document = document.clone();
        let moved = |at: usize| if at < row { at } else { at + added - removed };
        let mut found = std::mem::take(&mut self.found);
        found.retain_mut(|one| {
            if (row..row + removed).contains(&one.row) {
                return false;
            }
            one.row = moved(one.row);
            if let What::Overlap { with, .. } = &mut one.what {
                // Of one that is gone this line is looked at again.
                *with = if (row..row + removed).contains(with) { usize::MAX } else { moved(*with) };
            }
            !touched.contains(&one.row)
        });
        for row in touched {
            if let Some(line) = document.span(row).zip(document.line(row)) {
                let into = if rules.kinds.has(Kind::Overlap) { self.runs_into(row, line) } else { None };
                self.look(row, line, into, &mut found);
            }
        }
        // Stable, so what is wrong in one line stays in its order.
        found.sort_by_key(|one| one.row);
        self.found = found;
    }

    /// Everything but how wide the line is.
    fn look(&self, row: usize, (span, line): (Span, &Line), into: Into, found: &mut Vec<Found>) {
        if line.comment {
            return;
        }
        let Rules { kinds, pace, overlap, rows: most_rows, short, .. } = self.rules;
        let mut add = |what| found.push(Found { row, what });
        if kinds.has(Kind::Broken) {
            if span.end <= span.start {
                add(What::Backwards(span.duration()));
            }
            if let Some(name) = missing_style(line, &self.styles) {
                add(What::NoStyle(name.into()));
            }
            let is_open = || problems(&line.text).iter().any(|problem| problem.kind == ProblemKind::UnclosedBlock);
            if line.text.contains('{') && is_open() {
                add(What::OpenBrace);
            }
        }
        if let Some((by, with)) = into.filter(|(by, _)| *by > overlap) {
            add(What::Overlap { by, with });
        }
        if kinds.has(Kind::Untranslated) {
            let source = self.rules.source(&self.document);
            let waits = source.is_some_and(|source| progress(line, source) == Progress::Waiting);
            let is_own = source.is_none() || line.origin.is_none();
            if let Some(proposal) = self.proposals.at(&self.document, row) {
                add(What::Proposal(proposal.text.clone()));
            } else if (waits || is_own) && is_empty(line) {
                add(What::Empty);
            } else if waits {
                add(What::Same);
            }
        }
        let is_asked = kinds.has(Kind::Glossary) && self.rules.source(&self.document).is_some();
        if let Some(checker) = self.checker.as_ref().filter(|_| is_asked) {
            let glossary = checker.glossary();
            let mut words: Vec<(String, String)> = Vec::new();
            for miss in checker.line_misses(&self.document, line) {
                let word = (glossary.name(miss.entry).to_owned(), glossary.translation(miss.entry).to_owned());
                if !words.contains(&word) {
                    words.push(word);
                }
            }
            if !words.is_empty() {
                add(What::Glossary(words));
            }
        }
        let is_speech = || place(line, &self.styles).is_some();
        if kinds.has(Kind::Rows) {
            let count = rows(&line.text);
            if count > most_rows && is_speech() {
                add(What::Rows(count));
            }
        }
        if kinds.has(Kind::Fast) {
            let speed = cps(&line.text, span.duration(), pace.ignored);
            if let Some(cps) = speed.filter(|cps| pace.is_fast(*cps)) {
                add(What::Fast(cps));
            }
        }
        if kinds.has(Kind::Short) && (1..short).contains(&span.duration()) && is_speech() {
            add(What::Short(span.duration()));
        }
    }

    /// Of the earlier lines in its way the one that lasts longest, and of those
    /// the first. A line that starts at the same time is earlier by its row.
    fn runs_into(&self, row: usize, (span, line): (Span, &Line)) -> Into {
        if span.duration() <= 0 {
            return None;
        }
        let own = place(line, &self.styles)?;
        let near = self.document.rows_within(span.start, span.end).into_iter();
        let near = near.filter_map(|other| Some((other, self.document.span(other)?)));
        let earlier = near.filter(|(other, theirs)| {
            (theirs.start, *other) < (span.start, row) && theirs.end > span.start && *theirs != span
        });
        let mut earlier: Vec<(usize, Span)> = earlier.collect();
        earlier.sort_by_key(|(other, theirs)| (-i64::from(theirs.end), theirs.start, *other));
        let is_there =
            |other: usize| self.document.line(other).is_some_and(|line| place(line, &self.styles) == Some(own));
        let (other, theirs) = earlier.into_iter().find(|(other, _)| is_there(*other))?;
        Some((theirs.end.min(span.end) - span.start, other))
    }

    /// The same for all lines, going through them once by their times.
    fn sweep(&self) -> Vec<Into> {
        let mut into = vec![None; self.document.len()];
        let all = self.document.iter().enumerate().filter(|(_, (span, _))| span.duration() > 0);
        let mut all: Vec<_> =
            all.filter_map(|(row, (span, line))| Some((span, row, place(line, &self.styles)?))).collect();
        all.sort_unstable_by_key(|(span, row, _)| (span.start, *row));
        // In each place the two that last longest, with other times: a line
        // has nothing against one with its own.
        let mut last: HashMap<Place, [Option<(Span, usize)>; 2]> = HashMap::new();
        for (span, row, place) in all {
            let [first, second] = last.entry(place).or_default();
            let theirs = if first.is_some_and(|(theirs, _)| theirs == span) { &*second } else { &*first };
            into[row] = theirs
                .filter(|(theirs, _)| theirs.end > span.start)
                .map(|(theirs, other)| (theirs.end.min(span.end) - span.start, other));
            // Those that came first stay before others that end when they do.
            if first.is_none_or(|(theirs, _)| span.end > theirs.end) {
                *second = first.replace((span, row));
            } else if first.is_some_and(|(theirs, _)| theirs != span)
                && second.is_none_or(|(theirs, _)| span.end > theirs.end)
            {
                *second = Some((span, row));
            }
        }
        into
    }

    pub fn document(&self) -> &Document {
        &self.document
    }

    /// All findings by their rows, with the lines that `wide` knows to be wider
    /// than the picture; and how many lines it does not know yet.
    pub fn list(&self, wide: impl Fn(&Line) -> Option<bool>) -> (Vec<Found>, usize) {
        if !self.rules.kinds.has(Kind::Wide) {
            return (self.found.clone(), 0);
        }
        let mut all = Vec::with_capacity(self.found.len());
        let mut others = self.found.iter().peekable();
        let mut unknown = 0;
        for (row, (_, line)) in self.document.iter().enumerate() {
            let is_wide = if line.comment { Some(false) } else { wide(line) };
            unknown += usize::from(is_wide.is_none());
            while let Some(one) = others.next_if(|one| one.row == row && one.what.kind() < Kind::Wide) {
                all.push(one.clone());
            }
            if is_wide == Some(true) {
                all.push(Found { row, what: What::Wide });
            }
            while let Some(one) = others.next_if(|one| one.row == row) {
                all.push(one.clone());
            }
        }
        (all, unknown)
    }

    /// The kinds that were not looked for, or not everywhere, and why.
    /// `measures` is whether anybody can tell how wide lines are, and `unknown`
    /// of how many that is not known yet.
    pub fn gaps(&self, measures: bool, unknown: usize) -> Vec<(Kind, Gap)> {
        let mut gaps = Vec::new();
        for kind in Kind::ALL {
            let gap = match kind {
                _ if !self.rules.kinds.has(kind) => Gap::Off,
                Kind::Untranslated | Kind::Glossary if self.rules.source(&self.document).is_none() => Gap::NoOriginal,
                Kind::Glossary if self.checker.is_none() => Gap::NoGlossary,
                Kind::Wide if !measures => Gap::NoMeasure,
                Kind::Wide if unknown > 0 => Gap::Measuring(unknown),
                _ => continue,
            };
            gaps.push((kind, gap));
        }
        gaps
    }
}

/// Why a kind was not looked for everywhere.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gap {
    /// The user does not want it.
    Off,
    /// Of lines without a text it can still be told.
    NoOriginal,
    NoGlossary,
    NoMeasure,
    /// So many lines are still to be measured.
    Measuring(usize),
}

// --- Fine as it is ---

/// Adds up what a mark depends on (FNV-1a): the same at every start.
struct Sum(u64);

impl Sum {
    fn new() -> Self {
        Sum(0xCBF2_9CE4_8422_2325)
    }

    fn bytes(mut self, bytes: &[u8]) -> Self {
        for byte in bytes {
            self.0 = (self.0 ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01B3);
        }
        self
    }

    /// With its length, so that what follows is not taken for a part of it.
    fn text(self, text: &str) -> Self {
        self.bytes(&(text.len() as u64).to_le_bytes()).bytes(text.as_bytes())
    }

    fn number(self, number: i32) -> Self {
        self.bytes(&number.to_le_bytes())
    }
}

/// Of a line without when it starts: shifting a whole script changes nothing
/// about it.
fn line_sum((span, line): (Span, &Line)) -> u64 {
    let mut sum = Sum::new().text(&line.text).text(&line.style).text(&line.actor).text(&line.effect);
    for number in line.margins.into_iter().chain([line.layer, span.duration()]) {
        sum = sum.number(number);
    }
    sum.0
}

/// Of what else a finding is about.
fn rest_sum(document: &Document, found: &Found) -> u64 {
    match &found.what {
        What::Overlap { with, .. } => {
            let start = document.span(found.row).unwrap_or_default().start;
            let other = document.span(*with).unwrap_or_default();
            Sum::new().number(other.start - start).number(other.end - start).0
        }
        What::Glossary(words) => {
            words.iter().fold(Sum::new(), |sum, (word, translation)| sum.text(word).text(translation)).0
        }
        What::Proposal(text) => Sum::new().text(text).0,
        _ => 0,
    }
}

/// The findings that the user marked as fine, each for a line as it was then:
/// when the line is another one, the finding is back. Cloning them costs
/// nothing.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Marks(Arc<HashMap<(u32, &'static str), [u64; 2]>>);

/// A mark as it is kept in a file, with no word of the line in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Kept {
    pub row: usize,
    /// When its line started, which tells it from others that are the same.
    pub start: i32,
    pub slot: String,
    /// Of the line, and of what else the finding was about.
    pub sums: [u64; 2],
}

impl Marks {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    fn of(document: &Document, found: &Found) -> Option<((u32, &'static str), [u64; 2])> {
        let line = document.span(found.row).zip(document.line(found.row))?;
        Some(((document.name(found.row)?, found.what.slot()), [line_sum(line), rest_sum(document, found)]))
    }

    pub fn has(&self, document: &Document, found: &Found) -> bool {
        let Some(name) = document.name(found.row).filter(|_| !self.is_empty()) else { return false };
        let sums = self.0.get(&(name, found.what.slot()));
        sums.is_some_and(|sums| Marks::of(document, found).is_some_and(|(_, now)| now == *sums))
    }

    /// Marks it as fine, or takes that back.
    pub fn put(&mut self, document: &Document, found: &Found, is_fine: bool) {
        let Some((key, sums)) = Marks::of(document, found) else { return };
        let all = Arc::make_mut(&mut self.0);
        if is_fine {
            all.insert(key, sums);
        } else {
            all.remove(&key);
        }
    }

    /// What to write into a file.
    pub fn kept(&self, document: &Document) -> Vec<Kept> {
        if self.is_empty() {
            return Vec::new();
        }
        let rows: HashMap<u32, usize> = document.names().enumerate().map(|(row, name)| (name, row)).collect();
        let one = |((name, slot), sums): (&(u32, &'static str), &[u64; 2])| {
            let row = *rows.get(name)?;
            Some(Kept { row, start: document.span(row)?.start, slot: (*slot).to_owned(), sums: *sums })
        };
        let mut all: Vec<Kept> = self.0.iter().filter_map(one).collect();
        all.sort_by(|a, b| (a.row, &a.slot).cmp(&(b.row, &b.slot)));
        all
    }

    /// Puts what was kept at the lines of a script that was opened again. It
    /// may have been changed since: a mark goes to a line that is what its own
    /// was, if there is one. Of several to that with its time, or the nearest.
    pub fn restore(kept: Vec<Kept>, document: &Document) -> Self {
        const SLOTS: [&str; 12] = [
            "times", "style", "brace", "overlap", "empty", "same", "proposal", "glossary", "wide", "rows", "fast",
            "short",
        ];
        if kept.is_empty() {
            return Marks::default();
        }
        let lines: Vec<(i32, u64)> = document.iter().map(|line| (line.0.start, line_sum(line))).collect();
        let mut rows: HashMap<u64, Vec<usize>> = HashMap::new();
        for (row, (_, sum)) in lines.iter().enumerate() {
            rows.entry(*sum).or_default().push(row);
        }
        let mut all = HashMap::new();
        // Those that are where they were first, so that none takes their line.
        let (there, away): (Vec<Kept>, Vec<Kept>) =
            kept.into_iter().partition(|one| lines.get(one.row) == Some(&(one.start, one.sums[0])));
        for one in there.into_iter().chain(away) {
            let Some(slot) = SLOTS.into_iter().find(|slot| *slot == one.slot) else { continue };
            let is_free = |row: &&usize| document.name(**row).is_some_and(|name| !all.contains_key(&(name, slot)));
            let same = rows.get(&one.sums[0]).into_iter().flatten();
            let away = |row: &&usize| (lines[**row].0 != one.start, row.abs_diff(one.row));
            let nearest = same.filter(is_free).min_by_key(away);
            if let Some(name) = nearest.and_then(|row| document.name(*row)) {
                all.insert((name, slot), one.sums);
            }
        }
        Marks(Arc::new(all))
    }
}

#[cfg(test)]
mod tests;
