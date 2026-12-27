//! Translations that somebody proposes for lines: an AI program does. They
//! stand beside the script until the user takes them or throws them away, and
//! no file of subtitles ever has them. Why it is so:
//! docs/decisions/ai-programs.md.
//!
//! A proposal belongs to a line by the line's name, which goes with the line
//! wherever it moves and which no other line ever had. What was done about a
//! proposal is in the script (`Line::settled`), so undo brings it back
//! together with the text.

use std::{
    collections::HashMap,
    fmt,
    str::FromStr,
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering::Relaxed},
    },
};

use crate::{
    document::{Document, Line, Span},
    original::{ALL_ACCEPTED, Progress, parts, progress},
    tags::{Block, Ignore, blocks, cps},
};

/// The longest text taken for one line, in characters. No line is that long;
/// without an end one could fill the memory.
pub const LONGEST: usize = 4000;

/// How many different [`check`]s there are.
const CHECKS: u32 = 36_u32.pow(5);

/// What tells one original from another: a line whose original has another
/// check than the one a translation was made from has changed since.
fn check(original: &str) -> u32 {
    let hash = original
        .bytes()
        .fold(0xCBF2_9CE4_8422_2325_u64, |hash, byte| (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01B3));
    (hash % u64::from(CHECKS)) as u32
}

/// How a program calls a line: its name, and the check of the original it was
/// given with it. Written as `boc-0k3f9`: a name of digits was taken for the
/// number of the line, and told to the user as that.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct LineId {
    name: u32,
    check: u32,
}

impl fmt::Display for LineId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut letters = Vec::new();
        let mut left = self.name;
        loop {
            letters.push(char::from(b'a' + (left % 26) as u8));
            left /= 26;
            if left == 0 {
                break;
            }
        }
        write!(f, "{}-", letters.iter().rev().collect::<String>())?;
        for place in (0..5).rev() {
            let digit = self.check / 36_u32.pow(place) % 36;
            write!(f, "{}", char::from_digit(digit, 36).unwrap_or('0'))?;
        }
        Ok(())
    }
}

impl FromStr for LineId {
    type Err = ();

    fn from_str(text: &str) -> Result<Self, ()> {
        let (name, check) = text.trim().split_once('-').ok_or(())?;
        let is_whole = check.len() == 5 && !name.is_empty();
        let check = u32::from_str_radix(check, 36).map_err(|_| ())?;
        let add = |all: u32, letter: u8| {
            let digit = letter.is_ascii_lowercase().then(|| u32::from(letter - b'a'))?;
            all.checked_mul(26)?.checked_add(digit)
        };
        let name = name.bytes().try_fold(0, add).filter(|_| is_whole).ok_or(())?;
        Ok(LineId { name, check })
    }
}

/// What a line is translated from. One that the user added has only its own
/// text.
pub fn original(document: &Document, line: &Line) -> Arc<str> {
    match document.source() {
        Some(source) if !line.origin.is_none() => source.text(&line.origin),
        _ => line.text.clone(),
    }
}

/// Whether there is a text in it that shows: not in a comment or a drawing.
pub fn has_text(original: &str, line: &Line) -> bool {
    !line.comment && parts(original).iter().any(|part| !part.is_empty())
}

/// The line at `row` as a program is to call it.
pub fn id(document: &Document, row: usize) -> Option<LineId> {
    let line = document.line(row)?;
    Some(LineId { name: document.name(row)?, check: check(&original(document, line)) })
}

/// Where the lines are now that a program calls by name.
pub struct Places(HashMap<u32, usize>);

impl Places {
    pub fn of(document: &Document) -> Self {
        Places(document.names().enumerate().map(|(row, name)| (name, row)).collect())
    }

    pub fn row(&self, id: LineId) -> Option<usize> {
        self.0.get(&id.name).copied()
    }
}

/// A text as it can be in a line, whatever a program sent: a break of the row
/// is `\N`, and nothing else is there that would end the line in a file.
pub fn tidy(text: &str) -> String {
    let text = text.trim().replace("\r\n", "\\N").replace(['\n', '\r', '\u{2028}', '\u{2029}'], "\\N");
    text.replace('\t', " ").chars().filter(|c| !c.is_control()).collect()
}

/// What is wrong with a proposal, as far as the script tells.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fault {
    /// Tags of the original that are not in it, and others that are.
    TagsLost(Vec<String>),
    TagsAdded(Vec<String>),
    /// Characters a second, and as many as should be the most.
    TooFast {
        cps: u32,
        most: u32,
    },
}

/// From when on a line is read too fast.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pace {
    pub warning: u32,
    pub error: u32,
    pub ignored: Ignore,
}

impl Pace {
    /// Whether so many characters a second are too many.
    pub fn is_fast(self, cps: u32) -> bool {
        cps > self.warning
    }
}

/// Every tag in the order it has, and comments, which hold no text either.
fn tags(text: &str) -> Vec<&str> {
    let mut found = Vec::new();
    for block in blocks(text) {
        match block {
            Block::Tags(tags) => found.extend(tags.iter().map(|tag| tag.raw)),
            Block::Comment(comment) => found.push(comment),
            _ => {}
        }
    }
    found
}

/// Those of `all` that are not in `others`, each as often as it is missing.
fn without(all: &[&str], others: &[&str]) -> Vec<String> {
    let mut left = others.to_vec();
    let is_missing = |tag: &&&str| match left.iter().position(|other| other == *tag) {
        Some(at) => {
            left.swap_remove(at);
            false
        }
        None => true,
    };
    all.iter().filter(is_missing).map(|tag| (*tag).to_owned()).collect()
}

pub fn faults(original: &str, text: &str, span: Span, pace: Pace) -> Vec<Fault> {
    let mut faults = Vec::new();
    let (were, are) = (tags(original), tags(text));
    let (lost, added) = (without(&were, &are), without(&are, &were));
    if !lost.is_empty() {
        faults.push(Fault::TagsLost(lost));
    }
    if !added.is_empty() {
        faults.push(Fault::TagsAdded(added));
    }
    let speed = |text| cps(text, span.duration(), pace.ignored).unwrap_or(0);
    let now = speed(text);
    // A line that was fast before cannot always be translated into a slow one.
    if pace.is_fast(now) && (now > pace.error || now > speed(original)) {
        faults.push(Fault::TooFast { cps: now, most: pace.warning });
    }
    faults
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Proposal {
    pub text: Arc<str>,
    /// The program it is from.
    pub by: Arc<str>,
    /// Of the original it translates.
    check: u32,
    /// No other proposal has the same.
    serial: u32,
}

/// All there are for a script. Cloning them costs nothing.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Proposals(Arc<HashMap<u32, Proposal>>);

/// What the user does about a proposal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Take,
    ThrowAway,
}

/// A proposal as it is kept in a file. The next time the lines have other
/// names, so it says how to find its own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Kept {
    pub row: usize,
    pub span: Span,
    pub check: u32,
    pub text: String,
    pub by: String,
    /// The user has dealt with it, but the script may not be saved since.
    pub is_settled: bool,
}

impl Proposals {
    fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Whether there are none at all, dealt with or not.
    pub fn is_none(&self) -> bool {
        self.is_empty()
    }

    /// Whether they are the very same, which costs nothing to ask.
    pub(crate) fn are(&self, others: &Self) -> bool {
        Arc::ptr_eq(&self.0, &others.0) || self.is_empty() && others.is_empty()
    }

    /// Puts one beside its line, in place of the one that was there.
    pub fn put(&mut self, id: LineId, text: &str, by: Arc<str>) {
        static NEXT: AtomicU32 = AtomicU32::new(1);
        let serial = NEXT.fetch_add(1, Relaxed);
        Arc::make_mut(&mut self.0).insert(id.name, Proposal { text: text.into(), by, check: id.check, serial });
    }

    /// These, but where a line has a newer one, that.
    #[must_use]
    pub fn under(mut self, newer: &Self) -> Self {
        if !newer.is_empty() {
            Arc::make_mut(&mut self.0).extend(newer.0.iter().map(|(name, proposal)| (*name, proposal.clone())));
        }
        self
    }

    /// Takes back what a program called `by` proposed for a line, if that
    /// still waits for the user.
    pub fn withdraw(&mut self, document: &Document, row: usize, by: &str) -> bool {
        let is_own = self.at(document, row).is_some_and(|proposal| *proposal.by == *by);
        if let Some(name) = document.name(row).filter(|_| is_own) {
            Arc::make_mut(&mut self.0).remove(&name);
        }
        is_own
    }

    /// The proposal for a line that the user has not dealt with yet.
    pub fn at(&self, document: &Document, row: usize) -> Option<&Proposal> {
        if self.is_empty() {
            return None;
        }
        self.0
            .get(&document.name(row)?)
            .filter(|proposal| document.line(row).is_some_and(|line| is_open(proposal, line)))
    }

    /// Whether the original is another one than it was made from.
    pub fn is_old(proposal: &Proposal, document: &Document, row: usize) -> bool {
        document.line(row).is_some_and(|line| check(&original(document, line)) != proposal.check)
    }

    /// The rows that have one, in order.
    pub fn rows(&self, document: &Document) -> Vec<usize> {
        if self.is_empty() {
            return Vec::new();
        }
        let has_one = |(name, (_, line)): (u32, (Span, &Line))| self.0.get(&name).is_some_and(|p| is_open(p, line));
        let all = document.names().zip(document.iter()).enumerate();
        all.filter(|(_, line)| has_one(*line)).map(|(row, _)| row).collect()
    }

    /// The next line after `row` that has one; after the last comes the first.
    pub fn next(&self, document: &Document, row: usize) -> Option<usize> {
        let count = document.len();
        (row + 1..count).chain(0..(row + 1).min(count)).find(|row| self.at(document, *row).is_some())
    }

    /// Does this to the proposals for these lines. Gives how many had one.
    pub fn answer(&self, document: &mut Document, rows: impl IntoIterator<Item = usize>, answer: Answer) -> usize {
        let mut count = 0;
        for row in rows {
            let Some(proposal) = self.at(document, row).cloned() else { continue };
            document.update(row, |line| {
                line.settled = proposal.serial;
                if answer == Answer::Take {
                    line.text = proposal.text;
                    line.accepted = ALL_ACCEPTED;
                }
            });
            count += 1;
        }
        count
    }

    /// What to write into a file: those the user has not dealt with, and
    /// `with_settled` the others too.
    pub fn kept(&self, document: &Document, with_settled: bool) -> Vec<Kept> {
        let all = document.names().zip(document.iter()).enumerate();
        let kept = all.filter_map(|(row, (name, (span, line)))| {
            let proposal = self.0.get(&name)?;
            let is_settled = !is_open(proposal, line);
            let Proposal { text, by, check, .. } = proposal;
            let kept = Kept { row, span, check: *check, text: text.to_string(), by: by.to_string(), is_settled };
            (with_settled || !is_settled).then_some(kept)
        });
        kept.collect()
    }

    /// Puts what was kept beside the lines of a script that was opened again.
    /// It may have been changed since. A proposal the user dealt with comes
    /// back where the script does not have what came of it. Gives also how many
    /// found no line.
    pub fn restore(kept: Vec<Kept>, document: &Document) -> (Self, usize) {
        type Key = (Option<Span>, Option<u32>);
        let lines: Vec<(Span, u32)> =
            document.iter().map(|(span, line)| (span, check(&original(document, line)))).collect();
        let mut found: Vec<Option<usize>> = vec![None; kept.len()];
        let mut taken = vec![false; lines.len()];
        for (n, one) in kept.iter().enumerate() {
            if lines.get(one.row) == Some(&(one.span, one.check)) && !taken[one.row] {
                (found[n], taken[one.row]) = (Some(one.row), true);
            }
        }
        let keys: [fn(Span, u32) -> Key; 3] =
            [|span, check| (Some(span), Some(check)), |_, check| (None, Some(check)), |span, _| (Some(span), None)];
        for key in keys {
            if found.iter().all(Option::is_some) {
                break;
            }
            let mut rows: HashMap<Key, Vec<usize>> = HashMap::new();
            for (row, (span, check)) in lines.iter().enumerate().filter(|(row, _)| !taken[*row]) {
                rows.entry(key(*span, *check)).or_default().push(row);
            }
            for (one, found) in kept.iter().zip(&mut found).filter(|(_, found)| found.is_none()) {
                let Some(rows) = rows.get_mut(&key(one.span, one.check)) else { continue };
                let nearest = rows.iter().enumerate().min_by_key(|(_, row)| row.abs_diff(one.row)).map(|(at, _)| at);
                if let Some(at) = nearest {
                    let row = rows.remove(at);
                    (*found, taken[row]) = (Some(row), true);
                }
            }
        }
        let mut proposals = Proposals::default();
        let mut lost = 0;
        for (one, row) in kept.into_iter().zip(found) {
            let Some((name, line)) = row.and_then(|row| Some((document.name(row)?, document.line(row)?))) else {
                lost += usize::from(!one.is_settled);
                continue;
            };
            let waits = document.source().is_none_or(|source| progress(line, source) == Progress::Waiting);
            if !one.is_settled || waits {
                proposals.put(LineId { name, check: one.check }, &one.text, one.by.into());
            }
        }
        (proposals, lost)
    }
}

fn is_open(proposal: &Proposal, line: &Line) -> bool {
    line.settled != proposal.serial
}

/// How many wait for the user, counted anew only where the script changed.
#[derive(Debug, Default)]
pub struct Tally {
    of: Proposals,
    /// By where the lines of a chunk are, which this keeps there.
    known: HashMap<usize, (Arc<Vec<Line>>, usize)>,
}

impl Tally {
    pub fn count(&mut self, proposals: &Proposals, document: &Document) -> usize {
        let mut old = std::mem::take(&mut self.known);
        if !Arc::ptr_eq(&self.of.0, &proposals.0) {
            old.clear();
            self.of = proposals.clone();
        }
        if proposals.is_empty() {
            return 0;
        }
        let mut all = 0;
        for (_, lines) in document.parts() {
            let key = Arc::as_ptr(lines) as usize;
            let known = old.remove(&key).unwrap_or_else(|| {
                let has_one = |line: &&Line| proposals.0.get(&line.number()).is_some_and(|p| is_open(p, line));
                (lines.clone(), lines.iter().filter(has_one).count())
            });
            all += known.1;
            self.known.insert(key, known);
        }
        all
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;
    use crate::{edit, history::Edit, history::History, selection::Selection};

    fn script(texts: &[&str]) -> Document {
        let line = |(n, text): (usize, &&str)| {
            let start = n as i32 * 2000;
            (Span { start, end: start + 1500 }, Line { text: (*text).into(), ..Line::default() })
        };
        let mut document: Document = texts.iter().enumerate().map(line).collect();
        document.keep_original("show.ass");
        document
    }

    fn numbered(count: usize) -> Document {
        let texts: Vec<String> = (0..count).map(|n| format!("Line {n}")).collect();
        script(&texts.iter().map(String::as_str).collect::<Vec<_>>())
    }

    fn propose(proposals: &mut Proposals, document: &Document, row: usize, text: &str) {
        proposals.put(id(document, row).unwrap(), text, "claude".into());
    }

    fn text(document: &Document, row: usize) -> &str {
        &document.line(row).unwrap().text
    }

    const PACE: Pace = Pace { warning: 15, error: 30, ignored: Ignore::NOTHING };

    #[test]
    fn an_id_is_read_as_it_was_written() {
        let document = numbered(3);
        let one = id(&document, 1).unwrap();
        assert_eq!(one.to_string().parse(), Ok(one));
        for (name, text) in [(0, "a-0000z"), (25, "z-0000z"), (1042, "boc-0000z"), (u32::MAX, "nxmrlxv-0000z")] {
            let one = LineId { name, check: 35 };
            assert_eq!((one.to_string().as_str(), text.parse()), (text, Ok(one)));
        }
        for bad in ["", "ab", "ab-", "-abcde", "ab-abcd", "ab-abcdef", "12-abcde", "+b-abcde", "zzzzzzzzz-abcde"] {
            assert_eq!(bad.parse::<LineId>(), Err(()), "{bad}");
        }
    }

    #[test]
    fn a_text_cannot_end_the_line_it_is_in() {
        assert_eq!(tidy(" a\r\nb\nc\rd\u{2028}e\u{0}\u{7} "), "a\\Nb\\Nc\\Nd\\Ne");
        assert_eq!(tidy("{\\i1}ก\tข{\\i0}"), "{\\i1}ก ข{\\i0}");
    }

    #[test]
    fn lost_and_added_tags_are_told_apart() {
        let of = |original: &str, text: &str| faults(original, text, Span { start: 0, end: 60_000 }, PACE);
        let own = |tags: &[&str]| tags.iter().map(|tag| (*tag).to_owned()).collect::<Vec<_>>();
        assert_eq!(of("{\\an8}{\\i1}Hey{\\i0} you", "{\\an8\\i1}เฮ้{\\i0} นาย"), []);
        assert_eq!(of("{\\i1}Hey{\\i0}", "{\\i1}เฮ้"), [Fault::TagsLost(own(&["\\i0"]))]);
        assert_eq!(
            of("{\\i1}a{\\i1}", "{\\i1}ก{\\b1}"),
            [Fault::TagsLost(own(&["\\i1"])), Fault::TagsAdded(own(&["\\b1"]))]
        );
        assert_eq!(of("a", "ก{note}"), [Fault::TagsAdded(own(&["{note}"]))]);
    }

    #[test]
    fn a_line_that_was_fast_may_stay_so() {
        let of = |original: &str, text: &str| faults(original, text, Span { start: 0, end: 1000 }, PACE).len();
        assert_eq!(of("abc", &"x".repeat(15)), 0);
        assert_eq!(of("abc", &"x".repeat(16)), 1);
        assert_eq!(of(&"a".repeat(20), &"x".repeat(20)), 0);
        assert_eq!(of(&"a".repeat(40), &"x".repeat(31)), 1);
    }

    #[test]
    fn taking_is_one_step_that_brings_the_proposal_back() {
        let mut history = History::new(numbered(600));
        let mut proposals = Proposals::default();
        for row in 0..600 {
            propose(&mut proposals, history.document(), row, &format!("คำแปล {row}"));
        }
        assert!(history.edit(Edit::Lines, |d| assert_eq!(proposals.answer(d, 0..600, Answer::Take), 600)));
        assert_eq!(text(history.document(), 599), "คำแปล 599");
        assert!(proposals.rows(history.document()).is_empty());
        history.undo();
        assert_eq!(text(history.document(), 599), "Line 599");
        assert_eq!(proposals.rows(history.document()).len(), 600);
        // Thrown away, it can be brought back too.
        assert!(history.edit(Edit::Lines, |d| assert_eq!(proposals.answer(d, [3, 3], Answer::ThrowAway), 1)));
        assert_eq!(text(history.document(), 3), "Line 3");
        assert!(proposals.at(history.document(), 3).is_none());
        // Another one for the same line is a new one.
        propose(&mut proposals, history.document(), 3, "อื่น");
        assert!(proposals.at(history.document(), 3).is_some());
    }

    #[test]
    fn one_for_another_original_is_marked_and_stays() {
        let mut document = numbered(4);
        let mut proposals = Proposals::default();
        propose(&mut proposals, &document, 1, "หนึ่ง");
        let is_old = |d: &Document| Proposals::is_old(proposals.at(d, 1).unwrap(), d, 1);
        document.update(1, |line| line.text = "typed".into());
        assert!(!is_old(&document));
        edit::join(&mut document, &mut Selection::of([1..3], 1), edit::Join::Texts);
        assert!(is_old(&document));
    }

    #[test]
    fn a_copy_of_a_line_is_another_line() {
        let mut document = numbered(3);
        let mut proposals = Proposals::default();
        propose(&mut proposals, &document, 1, "หนึ่ง");
        edit::duplicate(&mut document, &mut Selection::at(1));
        assert_eq!(proposals.rows(&document), [1]);
        // Undone and written again, the name of the copy is not used again.
        let gone = document.name(2);
        edit::delete(&mut document, &mut Selection::at(2));
        edit::duplicate(&mut document, &mut Selection::at(1));
        assert_ne!(document.name(2), gone);
    }

    #[test]
    fn only_what_waits_is_withdrawn_and_only_by_its_program() {
        let mut document = numbered(3);
        let mut proposals = Proposals::default();
        propose(&mut proposals, &document, 0, "ก");
        propose(&mut proposals, &document, 1, "ข");
        assert!(!proposals.withdraw(&document, 0, "another"));
        assert!(proposals.withdraw(&document, 0, "claude"));
        proposals.answer(&mut document, [1], Answer::Take);
        assert!(!proposals.withdraw(&document, 1, "claude"));
    }

    #[test]
    fn they_find_their_lines_in_a_file_that_changed() {
        let document = numbered(10);
        let mut proposals = Proposals::default();
        for row in [1, 4, 6, 8] {
            propose(&mut proposals, &document, row, &format!("คำแปล {row}"));
        }
        let kept = proposals.kept(&document, true);
        // Opened again: a line more before, one with other times, one with
        // another text, one gone.
        let mut texts: Vec<String> = (0..10).map(|n| format!("Line {n}")).collect();
        texts[6] = "Changed".to_owned();
        let mut again = script(&texts.iter().map(String::as_str).collect::<Vec<_>>());
        again.set_span(4, Span { start: 77, end: 99 });
        again.remove(8..9);
        again.insert(0, [(Span::default(), Line::default())]);
        let (found, lost) = Proposals::restore(kept, &again);
        assert_eq!((found.rows(&again), lost), (vec![2, 5, 7], 1));
        assert_eq!(&*found.at(&again, 5).unwrap().text, "คำแปล 4");
        let is_old = |row| Proposals::is_old(found.at(&again, row).unwrap(), &again, row);
        assert_eq!([2, 5, 7].map(is_old), [false, false, true]);
    }

    #[test]
    fn what_was_taken_and_not_saved_comes_back() {
        let mut document = numbered(3);
        let mut proposals = Proposals::default();
        propose(&mut proposals, &document, 1, "หนึ่ง");
        proposals.answer(&mut document, [1], Answer::Take);
        assert_eq!(proposals.kept(&document, false), []);
        let kept = proposals.kept(&document, true);
        assert!(Proposals::restore(kept.clone(), &numbered(3)).0.rows(&numbered(3)).is_empty());
        let before = numbered(3);
        assert_eq!(Proposals::restore(kept.clone(), &before).0.rows(&before), [1]);
        // With what came of it, there is nothing to bring back.
        assert!(Proposals::restore(kept, &document).0.rows(&document).is_empty());
    }

    proptest! {
        /// Whatever is done to the lines, a proposal is beside the line it was
        /// made for, or that line is gone.
        #[test]
        fn a_proposal_never_changes_its_line(
            steps in prop::collection::vec((0..11_u8, 0..80_usize, 1..9_usize), 1..60),
        ) {
            let mut history = History::new(numbered(40));
            let mut proposals = Proposals::default();
            for row in (0..40).step_by(2) {
                // What it says is what its line's original is.
                propose(&mut proposals, history.document(), row, &format!("Line {row}"));
            }
            let mut tally = Tally::default();
            for (what, at, count) in steps {
                let at = at % history.document().len();
                let end = (at + count).min(history.document().len());
                let mut selection = Selection::of([at..end], at);
                match what {
                    0 => drop(history.undo()),
                    1 => drop(history.redo()),
                    _ => drop(history.edit(Edit::Lines, |d| match what {
                        2 => edit::insert(d, &mut selection, edit::Side::After, 1000),
                        3 => edit::delete(d, &mut selection),
                        4 => edit::duplicate(d, &mut selection),
                        5 => edit::split(d, &mut selection, 3, edit::Times::Keep),
                        6 => edit::shift_rows(d, &mut selection, edit::Side::Before),
                        7 => edit::sort(d, &mut selection, edit::SortBy::End, count % 2 == 0),
                        8 => d.shift(&[at..end], 5000 * count as i32),
                        9 => { proposals.answer(d, at..end, Answer::Take); }
                        _ => edit::paste(d, &mut selection, vec![(Span::default(), Line::default()); count]),
                    })),
                }
                let document = history.document();
                let names: std::collections::HashSet<u32> = document.names().collect();
                prop_assert_eq!(names.len(), document.len());
                prop_assert!(!names.contains(&0));
                let places = Places::of(document);
                for row in 0..document.len() {
                    prop_assert_eq!(places.row(id(document, row).unwrap()), Some(row));
                    if let Some(proposal) = proposals.at(document, row) {
                        let line = document.line(row).unwrap();
                        prop_assert_eq!(&*original(document, line), &*proposal.text);
                    }
                }
                prop_assert_eq!(tally.count(&proposals, document), proposals.rows(document).len());
            }
        }
    }
}
