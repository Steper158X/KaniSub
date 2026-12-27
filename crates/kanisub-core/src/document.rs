//! A script: its lines, and everything of the file around them
//! ([`script`](crate::script)).
//!
//! Lines sit in chunks behind `Arc`s, so a copy of the whole document is a
//! copy of a few hundred pointers and an edit rewrites one chunk. Each chunk
//! keeps its times apart from the rest: shifting every line of a file
//! rewrites eight bytes a line and never touches a text.

use std::{
    iter,
    ops::Range,
    sync::{
        Arc, LazyLock, OnceLock,
        atomic::{AtomicU32, Ordering::Relaxed},
    },
};

use crate::{
    original::{Origin, Source},
    script::Frame,
};

/// Lines in a full chunk. Small enough that rewriting one for a keystroke
/// costs microseconds, large enough that 100,000 lines are 400 pointers. An
/// undo step costs one chunk and all the pointers: this size makes the sum
/// about the least.
const CHUNK: usize = 256;

/// When a line shows, in milliseconds.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Span {
    pub start: i32,
    pub end: i32,
}

impl Span {
    pub fn duration(self) -> i32 {
        self.end.saturating_sub(self.start)
    }

    /// Moved by `by` milliseconds, never before zero.
    fn shifted(self, by: i32) -> Self {
        Span { start: self.start.saturating_add(by).max(0), end: self.end.saturating_add(by).max(0) }
    }
}

/// Everything of a line but its times.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub comment: bool,
    pub layer: i32,
    /// Left, right, vertical.
    pub margins: [i32; 3],
    pub style: Arc<str>,
    pub actor: Arc<str>,
    pub effect: Arc<str>,
    pub text: Arc<str>,
    pub kept: Option<Arc<Kept>>,
    /// What it is a translation of.
    pub origin: Origin,
    /// The parts of its text the user accepted as translated, a bit for each.
    /// See [`ALL_ACCEPTED`](crate::original::ALL_ACCEPTED).
    pub accepted: u32,
    /// The last [proposal](crate::proposals) for it that the user took or threw
    /// away. Here, so that undo brings that back too.
    pub settled: u32,
    pub name: Name,
}

/// What a line is called for as long as the program runs, whatever becomes of
/// it and wherever it goes. No two lines have ever had the same. A copy of a
/// line is another line, and gets its own when it comes into a document.
///
/// It says which line it is, not what is in it: lines are equal without it.
#[derive(Debug, Clone, Copy, Default)]
pub struct Name(u32);

impl PartialEq for Name {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Eq for Name {}

/// Gives new names to all of these.
fn christen(lines: &mut [Line]) {
    static NEXT: AtomicU32 = AtomicU32::new(1);
    let first = NEXT.fetch_add(lines.len() as u32, Relaxed);
    for (n, line) in lines.iter_mut().enumerate() {
        line.name = Name(first.wrapping_add(n as u32));
    }
}

/// What a file has about a line that KaniSub does not edit.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Kept {
    /// The line's data that scripts keep in the file, as `=1=2`.
    pub extradata: String,
    /// The values of columns KaniSub does not know, in the order of
    /// [`Frame::columns`](crate::script::Frame).
    pub fields: Vec<String>,
    /// Rows before the line that are neither dialogue nor comments. Each ends
    /// in `\n`.
    pub before: String,
}

impl Default for Line {
    fn default() -> Self {
        /// Shared: a reader makes one for every line it fills in.
        static NAMES: LazyLock<[Arc<str>; 2]> = LazyLock::new(|| ["".into(), "Default".into()]);
        let [none, style] = &*NAMES;
        Line {
            comment: false,
            layer: 0,
            margins: [0; 3],
            style: style.clone(),
            actor: none.clone(),
            effect: none.clone(),
            text: none.clone(),
            kept: None,
            origin: Origin::default(),
            accepted: 0,
            settled: 0,
            name: Name::default(),
        }
    }
}

impl Line {
    /// See [`Name`].
    pub(crate) fn number(&self) -> u32 {
        self.name.0
    }

    /// Changes what is kept about the line.
    pub(crate) fn keep(&mut self, change: impl FnOnce(&mut Kept)) {
        let mut kept = self.kept.as_deref().cloned().unwrap_or_default();
        change(&mut kept);
        self.kept = (kept != Kept::default()).then(|| Arc::new(kept));
    }
}

/// The times of a chunk, and from when until when they are, once that was
/// asked for: a key in a text changes no time, so it is known again at once.
#[derive(Debug, Default)]
pub(crate) struct Times {
    all: Vec<Span>,
    reach: OnceLock<Span>,
}

impl Times {
    fn change(&mut self) -> &mut Vec<Span> {
        self.reach.take();
        &mut self.all
    }

    fn reach(&self) -> Span {
        *self.reach.get_or_init(|| {
            let none = Span { start: i32::MAX, end: i32::MIN };
            self.all.iter().fold(none, |all, one| Span { start: all.start.min(one.start), end: all.end.max(one.end) })
        })
    }
}

impl Clone for Times {
    fn clone(&self) -> Self {
        // It is copied to be changed.
        Times { all: self.all.clone(), reach: OnceLock::new() }
    }
}

impl std::ops::Deref for Times {
    type Target = Vec<Span>;

    fn deref(&self) -> &Vec<Span> {
        &self.all
    }
}

impl FromIterator<Span> for Times {
    fn from_iter<I: IntoIterator<Item = Span>>(spans: I) -> Self {
        Vec::from_iter(spans).into()
    }
}

impl From<Vec<Span>> for Times {
    fn from(all: Vec<Span>) -> Self {
        Times { all, reach: OnceLock::new() }
    }
}

#[derive(Debug, Clone)]
struct Chunk {
    /// The index of its first line.
    first: usize,
    spans: Arc<Times>,
    lines: Arc<Vec<Line>>,
}

impl Chunk {
    fn same(&self, other: &Chunk) -> bool {
        Arc::ptr_eq(&self.lines, &other.lines) && Arc::ptr_eq(&self.spans, &other.spans)
    }
}

/// A script. Cloning one shares everything with the original.
#[derive(Debug, Clone, Default)]
pub struct Document {
    chunks: Vec<Chunk>,
    len: usize,
    pub(crate) frame: Arc<Frame>,
    /// What the lines are translated from; no file of subtitles has it.
    pub(crate) source: Option<Arc<Source>>,
}

/// What differs between two versions of a document: `removed` lines from
/// `row` on became `added` ones. Lines outside are the same.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChangeSet {
    pub row: usize,
    pub removed: usize,
    pub added: usize,
    /// Script info, styles or other sections changed.
    pub script: bool,
}

impl FromIterator<(Span, Line)> for Document {
    fn from_iter<I: IntoIterator<Item = (Span, Line)>>(lines: I) -> Self {
        let mut document = Document::default();
        let (mut spans, mut texts) = (Vec::with_capacity(CHUNK), Vec::with_capacity(CHUNK));
        for (span, line) in lines {
            spans.push(span);
            texts.push(line);
            if spans.len() == CHUNK {
                christen(&mut texts);
                document.push_chunk(std::mem::take(&mut spans), std::mem::take(&mut texts));
            }
        }
        if !spans.is_empty() {
            christen(&mut texts);
            document.push_chunk(spans, texts);
        }
        document
    }
}

impl Document {
    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn span(&self, index: usize) -> Option<Span> {
        let (chunk, at) = self.find(index)?;
        Some(self.chunks[chunk].spans[at])
    }

    pub fn line(&self, index: usize) -> Option<&Line> {
        let (chunk, at) = self.find(index)?;
        Some(&self.chunks[chunk].lines[at])
    }

    /// What the line at `index` is called; see [`proposals`](crate::proposals).
    pub fn name(&self, index: usize) -> Option<u32> {
        self.line(index).map(|line| line.name.0)
    }

    /// The names of all lines, in their order.
    pub fn names(&self) -> impl Iterator<Item = u32> {
        self.chunks.iter().flat_map(|chunk| chunk.lines.iter().map(|line| line.name.0))
    }

    pub fn iter(&self) -> impl Iterator<Item = (Span, &Line)> {
        self.chunks.iter().flat_map(|c| c.spans.iter().copied().zip(c.lines.iter()))
    }

    /// The times and the lines of each chunk.
    pub(crate) fn parts(&self) -> impl Iterator<Item = (&Arc<Times>, &Arc<Vec<Line>>)> {
        self.chunks.iter().map(|chunk| (&chunk.spans, &chunk.lines))
    }

    /// Changes a line in place. Nothing happens when there is no such line.
    pub fn update(&mut self, index: usize, change: impl FnOnce(&mut Line)) {
        if let Some((chunk, at)) = self.find(index) {
            let line = &mut Arc::make_mut(&mut self.chunks[chunk].lines)[at];
            let name = line.name;
            change(line);
            // Another content is still the same line.
            line.name = name;
        }
    }

    /// Changes every line in place, given its row.
    pub(crate) fn each_line(&mut self, mut change: impl FnMut(usize, &mut Line)) {
        for chunk in &mut self.chunks {
            for (at, line) in Arc::make_mut(&mut chunk.lines).iter_mut().enumerate() {
                change(chunk.first + at, line);
            }
        }
    }

    pub fn set_span(&mut self, index: usize, span: Span) {
        if let Some((chunk, at)) = self.find(index) {
            Arc::make_mut(&mut self.chunks[chunk].spans).change()[at] = span;
        }
    }

    /// Moves every line in `rows` by `by` milliseconds.
    pub fn shift(&mut self, rows: &[Range<usize>], by: i32) {
        self.each_span(rows, |span| span.shifted(by));
    }

    /// Changes the times of every line in `rows`.
    pub fn each_span(&mut self, rows: &[Range<usize>], change: impl Fn(Span) -> Span) {
        for rows in rows {
            for chunk in &mut self.chunks {
                let from = rows.start.max(chunk.first);
                let to = rows.end.min(chunk.first + chunk.spans.len());
                if from >= to {
                    continue;
                }
                let (from, to) = (from - chunk.first, to - chunk.first);
                if to - from == chunk.spans.len() {
                    // All of it: made new, not copied and then changed.
                    chunk.spans = Arc::new(chunk.spans.iter().map(|span| change(*span)).collect());
                } else {
                    for span in &mut Arc::make_mut(&mut chunk.spans).change()[from..to] {
                        *span = change(*span);
                    }
                }
            }
        }
    }

    /// Puts lines before `index` (at the end when it is past it). Rows kept
    /// before them in the file they are from stay there.
    pub fn insert(&mut self, index: usize, new: impl IntoIterator<Item = (Span, Line)>) {
        self.insert_each(vec![(index, new.into_iter().collect())]);
    }

    /// Like [`insert`](Self::insert) at several rows, counted as they are now
    /// and in order. Many at once cost no more than one for each chunk.
    pub(crate) fn insert_each(&mut self, mut new: Vec<(usize, Vec<(Span, Line)>)>) {
        new.retain(|(_, lines)| !lines.is_empty());
        for (_, line) in new.iter_mut().flat_map(|(_, lines)| lines) {
            line.settled = 0;
            if line.kept.as_ref().is_some_and(|kept| !kept.before.is_empty()) {
                line.keep(|kept| kept.before.clear());
            }
        }
        if new.is_empty() {
            return;
        }
        if self.chunks.is_empty() {
            self.push_chunk(Vec::new(), Vec::new());
        }
        let mut new = new.into_iter().peekable();
        let old = std::mem::take(&mut self.chunks);
        let last = old.len() - 1;
        for (at, chunk) in old.into_iter().enumerate() {
            // The end belongs to the last chunk.
            let end = if at == last { usize::MAX } else { chunk.first + chunk.spans.len() };
            if new.peek().is_none_or(|(row, _)| *row >= end) {
                self.chunks.push(chunk);
                continue;
            }
            let (mut spans, mut lines) = (Vec::new(), Vec::new());
            let mut done = 0;
            while let Some((row, more)) = new.next_if(|(row, _)| *row < end) {
                let to = (row - chunk.first).min(chunk.spans.len());
                spans.extend_from_slice(&chunk.spans[done..to]);
                lines.extend_from_slice(&chunk.lines[done..to]);
                done = to;
                let (more_spans, mut more_lines): (Vec<_>, Vec<_>) = more.into_iter().unzip();
                christen(&mut more_lines);
                spans.extend(more_spans);
                lines.extend(more_lines);
            }
            spans.extend_from_slice(&chunk.spans[done..]);
            lines.extend_from_slice(&chunk.lines[done..]);
            self.fill(spans, lines);
        }
        self.renumber();
    }

    /// Takes `rows` out. Rows kept before them go before the next line.
    pub fn remove(&mut self, rows: Range<usize>) {
        self.remove_each(&[rows]);
    }

    /// Like [`remove`](Self::remove) for several ranges, in order and with
    /// lines between them.
    pub(crate) fn remove_each(&mut self, ranges: &[Range<usize>]) {
        let len = self.len;
        let ranges = ranges.iter().map(|rows| rows.start.min(len)..rows.end.min(len));
        let ranges: Vec<Range<usize>> = ranges.filter(|rows| !rows.is_empty()).collect();
        for rows in ranges.iter().rev() {
            let kept: String =
                self.rows(rows.clone()).filter_map(|(_, l)| Some(l.kept.as_ref()?.before.as_str())).collect();
            if kept.is_empty() {
                continue;
            }
            if rows.end < self.len {
                self.update(rows.end, |line| line.keep(|k| k.before.insert_str(0, &kept)));
            } else {
                Arc::make_mut(&mut self.frame).tail.insert_str(0, &kept);
            }
        }
        let mut left = &ranges[..];
        self.chunks.retain_mut(|chunk| {
            let end = chunk.first + chunk.spans.len();
            left = &left[left.partition_point(|rows| rows.end <= chunk.first)..];
            let here = &left[..left.partition_point(|rows| rows.start < end)];
            if here.is_empty() {
                return true;
            }
            // The rows that stay lie between the ranges.
            let starts = iter::once(chunk.first).chain(here.iter().map(|rows| rows.end));
            let ends = here.iter().map(|rows| rows.start).chain([end]);
            let stay = iter::zip(starts, ends).filter(|(from, to)| from < to);
            let stay: Vec<_> = stay.map(|(from, to)| from - chunk.first..to - chunk.first).collect();
            chunk.spans = Arc::new(stay.iter().flat_map(|part| &chunk.spans[part.clone()]).copied().collect());
            chunk.lines = Arc::new(stay.iter().flat_map(|part| &chunk.lines[part.clone()]).cloned().collect());
            !stay.is_empty()
        });
        self.renumber();
    }

    /// Puts the lines from `first` on in another order: line `first + i`
    /// becomes what line `first + order[i]` was.
    pub fn rearrange(&mut self, first: usize, order: &[usize]) {
        let old = self.clone();
        for chunk in &mut self.chunks {
            let from = first.max(chunk.first);
            let to = (first + order.len()).min(chunk.first + chunk.spans.len());
            if (from..to).all(|row| order[row - first] == row - first) {
                continue;
            }
            let (spans, lines) = (Arc::make_mut(&mut chunk.spans).change(), Arc::make_mut(&mut chunk.lines));
            for row in from..to {
                let was = first + order[row - first];
                if let Some((span, line)) = old.span(was).zip(old.line(was)) {
                    spans[row - chunk.first] = span;
                    lines[row - chunk.first] = line.clone();
                }
            }
        }
    }

    /// The lines in `rows`. There are none in one that ends before it begins.
    pub fn rows(&self, rows: Range<usize>) -> impl Iterator<Item = (Span, &Line)> {
        let rows = rows.start..rows.end.max(rows.start);
        let from = self.chunks.partition_point(|c| c.first + c.spans.len() <= rows.start);
        self.chunks[from..].iter().take_while(move |c| c.first < rows.end).flat_map(move |c| {
            let part = rows.start.saturating_sub(c.first)..(rows.end - c.first).min(c.spans.len());
            c.spans[part.clone()].iter().copied().zip(&c.lines[part])
        })
    }

    /// The lines with any part in `from..=until`. The first time it looks at
    /// the times of all lines, which are apart from the rest: 100,000 take a
    /// tenth of a millisecond or less. After that only at those near.
    pub fn rows_within(&self, from: i32, until: i32) -> Vec<usize> {
        let mut rows = Vec::new();
        for chunk in &self.chunks {
            let there = |span: &Span| (span.start <= until) & (span.end >= from);
            if there(&chunk.spans.reach()) {
                let found = chunk.spans.iter().enumerate().filter(|(_, span)| there(span));
                rows.extend(found.map(|(at, _)| chunk.first + at));
            }
        }
        rows
    }

    /// How many chunks two documents have at the same end in common.
    fn common(&self, other: &Document) -> (usize, usize) {
        let front = iter::zip(&self.chunks, &other.chunks).take_while(|(a, b)| a.same(b)).count();
        let (mine, theirs) = (&self.chunks[front..], &other.chunks[front..]);
        (front, iter::zip(mine.iter().rev(), theirs.iter().rev()).take_while(|(a, b)| a.same(b)).count())
    }

    /// What changed since `before`. Its cost grows with the change, not with
    /// the file.
    pub fn changes(&self, before: &Document) -> ChangeSet {
        self.changed(before, |_, _| true)
    }

    /// The same, where a line that only looks like the one that was there is
    /// another one: for what belongs to a line and not to what it says.
    pub fn changes_of_lines(&self, before: &Document) -> ChangeSet {
        self.changed(before, |new, old| self.name(new) == before.name(old))
    }

    fn changed(&self, before: &Document, is_it: impl Fn(usize, usize) -> bool) -> ChangeSet {
        let (front, back) = self.common(before);
        let first = |document: &Document, chunk: usize| document.chunks.get(chunk).map_or(document.len, |c| c.first);
        let mut row = first(self, front);
        let mut end = first(self, self.chunks.len() - back);
        let mut old_end = first(before, before.chunks.len() - back);
        let same = |new: usize, old: usize| {
            self.span(new) == before.span(old) && self.line(new) == before.line(old) && is_it(new, old)
        };
        while row < end && row < old_end && same(row, row) {
            row += 1;
        }
        while row < end && row < old_end && same(end - 1, old_end - 1) {
            end -= 1;
            old_end -= 1;
        }
        let script = !Arc::ptr_eq(&self.frame, &before.frame) && self.frame != before.frame;
        ChangeSet { row, removed: old_end - row, added: end - row, script }
    }

    pub(crate) fn same(&self, other: &Document) -> bool {
        let changes = self.changes(other);
        let source = |document: &Document| document.source.as_ref().map(Arc::as_ptr);
        changes.removed + changes.added == 0 && !changes.script && source(self) == source(other)
    }

    /// About how many bytes this document holds that `other` does not.
    pub(crate) fn weight(&self, other: &Document) -> usize {
        let (front, back) = self.common(other);
        let mine = &self.chunks[front..self.chunks.len() - back];
        let theirs = other.chunks[front..other.chunks.len() - back].iter().map(Some).chain(iter::repeat(None));
        let own = |(chunk, other): (&Chunk, Option<&Chunk>)| {
            let spans = !other.is_some_and(|o| Arc::ptr_eq(&chunk.spans, &o.spans));
            let lines = !other.is_some_and(|o| Arc::ptr_eq(&chunk.lines, &o.lines));
            // A text is some 100 bytes, but only those that changed are new.
            let text = if mine.len() > 4 { 100 } else { 0 };
            let line = usize::from(spans) * size_of::<Span>() + usize::from(lines) * (size_of::<Line>() + text);
            chunk.spans.len() * line
        };
        let frame = if Arc::ptr_eq(&self.frame, &other.frame) { 0 } else { self.frame.weight(&other.frame) };
        self.chunks.len() * size_of::<Chunk>() + iter::zip(mine, theirs).map(own).sum::<usize>() + frame
    }

    fn find(&self, index: usize) -> Option<(usize, usize)> {
        if index >= self.len {
            return None;
        }
        let chunk = self.chunks.partition_point(|c| c.first <= index) - 1;
        Some((chunk, index - self.chunks[chunk].first))
    }

    /// Adds a chunk at the end.
    fn push_chunk(&mut self, spans: Vec<Span>, lines: Vec<Line>) {
        let first = self.len;
        self.len += spans.len();
        self.chunks.push(Chunk { first, spans: Arc::new(spans.into()), lines: Arc::new(lines) });
    }

    /// Adds lines at the end, in as many chunks as they need. The chunks are
    /// not numbered then.
    fn fill(&mut self, spans: Vec<Span>, lines: Vec<Line>) {
        if spans.len() <= CHUNK {
            self.push_chunk(spans, lines);
            return;
        }
        // A chunk that just grew past its size splits in two halves, not in a
        // full one and a scrap that the next line would split again.
        let size = spans.len().div_ceil(spans.len().div_ceil(CHUNK));
        let mut spans = spans.into_iter();
        let mut lines = lines.into_iter();
        while spans.len() > 0 {
            self.push_chunk(spans.by_ref().take(size).collect(), lines.by_ref().take(size).collect());
        }
    }

    fn renumber(&mut self) {
        let mut first = 0;
        for chunk in &mut self.chunks {
            chunk.first = first;
            first += chunk.spans.len();
        }
        self.len = first;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn numbered(count: usize) -> Document {
        (0..count).map(|i| numbered_line(i as i32)).collect()
    }

    #[test]
    fn finds_lines_by_time_after_every_change() {
        let mut document = numbered(1000);
        let slow = |document: &Document, from, until| -> Vec<usize> {
            let shows = |(_, (span, _)): &(usize, (Span, &Line))| span.start <= until && span.end >= from;
            document.iter().enumerate().filter(shows).map(|(row, _)| row).collect()
        };
        let check = |document: &Document| {
            for (from, until) in [(0, 0), (255_000, 257_500), (990_000, 2_000_000), (5_000_000, 5_000_000)] {
                assert_eq!(document.rows_within(from, until), slow(document, from, until));
            }
        };
        check(&document);
        let before = document.clone();
        document.set_span(10, Span { start: 5_000_000, end: 5_000_001 });
        check(&document);
        document.shift(&[300..310, 512..768], 700_000);
        check(&document);
        document.rearrange(0, &(0..1000).rev().collect::<Vec<_>>());
        check(&document);
        document.remove(200..900);
        check(&document);
        document.insert(3, vec![numbered_line(256)]);
        check(&document);
        check(&before);
    }

    fn numbered_line(i: i32) -> (Span, Line) {
        let span = Span { start: i * 1000, end: i * 1000 + 500 };
        (span, Line { text: i.to_string().into(), ..Line::default() })
    }

    fn texts(document: &Document) -> Vec<String> {
        document.iter().map(|(_, l)| l.text.to_string()).collect()
    }

    /// Many places at once must give what one after another does.
    #[test]
    fn edits_at_many_places_match_single_ones() {
        let mut seed = 11_usize;
        let mut next = |most: usize| {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345) % (1 << 31);
            seed / 7 % most
        };
        for count in [0, 1, CHUNK, 3 * CHUNK + 5] {
            for every in [1, 2, 40, 700] {
                let mut together = numbered(count);
                let mut single = numbered(count);
                let mut rows: Vec<usize> =
                    (0..=count).step_by(every).map(|row| (row + next(every)).min(count)).collect();
                rows.dedup();
                let new: Vec<_> = rows
                    .iter()
                    .map(|&row| (row, (0..next(4)).map(|i| numbered_line(i as i32)).collect::<Vec<_>>()))
                    .collect();
                for (row, lines) in new.iter().rev() {
                    single.insert(*row, lines.clone());
                }
                together.insert_each(new);
                assert_eq!(texts(&together), texts(&single));
                let mut gone: Vec<Range<usize>> = Vec::new();
                while let from = gone.last().map_or(0, |rows| rows.end + 1) + next(every)
                    && from < single.len()
                {
                    gone.push(from..(from + 1 + next(every)).min(single.len()));
                }
                for rows in gone.iter().rev() {
                    single.remove(rows.clone());
                }
                together.remove_each(&gone);
                assert_eq!(texts(&together), texts(&single));
                assert!((0..together.len()).all(|row| together.line(row) == single.line(row)));
            }
        }
    }

    /// The same edits on a plain `Vec` must give the same lines, and every
    /// index must lead to its line.
    #[test]
    fn edits_match_a_plain_list() {
        let mut document = numbered(2000);
        let mut plain: Vec<String> = (0..2000).map(|i| i.to_string()).collect();
        let mut seed = 7_usize;
        for step in 0..600 {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345) % (1 << 31);
            let at = seed % (plain.len() + 1);
            if step % 3 == 0 {
                let to = (at + seed % 40).min(plain.len());
                document.remove(at..to);
                plain.drain(at..to);
            } else {
                let count = seed % 30;
                document.insert(at, (0..count).map(|i| numbered_line(i as i32 + step)));
                plain.splice(at..at, (0..count).map(|i| (i + step as usize).to_string()));
            }
            assert_eq!(document.len(), plain.len());
        }
        assert_eq!(texts(&document), plain);
        for (i, text) in plain.iter().enumerate() {
            assert_eq!(&*document.line(i).unwrap().text, text);
        }
        assert!(document.line(plain.len()).is_none());
    }

    #[test]
    fn a_copy_keeps_its_lines_and_shares_the_rest() {
        let mut document = numbered(100_000);
        let before = document.clone();
        document.update(50_000, |l| l.text = "changed".into());
        assert_eq!(&*before.line(50_000).unwrap().text, "50000");
        assert_eq!(&*document.line(50_000).unwrap().text, "changed");
        let changes = document.changes(&before);
        assert_eq!(changes, ChangeSet { row: 50_000, removed: 1, added: 1, script: false });
        assert!(document.weight(&before) < 45_000);
    }

    #[test]
    fn changes_are_told_to_the_line() {
        let before = numbered(3000);
        let mut document = before.clone();
        assert_eq!(document.changes(&before), ChangeSet { row: 3000, removed: 0, added: 0, script: false });
        document.insert(700, (0..600).map(|i| numbered_line(-i - 1)));
        assert_eq!(document.changes(&before), ChangeSet { row: 700, removed: 0, added: 600, script: false });
        document.remove(1299..1302);
        assert_eq!(document.changes(&before), ChangeSet { row: 700, removed: 2, added: 599, script: false });
        document.set_value("Script Info", "Title", Some("x"));
        assert!(document.changes(&before).script);
        assert_eq!(Document::default().changes(&before).removed, 3000);
    }

    #[test]
    fn lines_change_places() {
        let before = numbered(1000);
        let mut document = before.clone();
        document.rearrange(200, &(0..400).rev().collect::<Vec<_>>());
        assert_eq!(&*document.line(200).unwrap().text, "599");
        assert_eq!(&*document.line(599).unwrap().text, "200");
        assert_eq!(document.changes(&before), ChangeSet { row: 200, removed: 400, added: 400, script: false });
        assert_eq!(document.rows(598..601).map(|(_, l)| &*l.text).collect::<Vec<_>>(), ["201", "200", "600"]);
        assert_eq!(document.rows(990..5000).count(), 10);
    }

    #[test]
    fn a_shift_moves_only_its_rows_and_stops_at_zero() {
        let mut document = numbered(1500);
        document.shift(&[0..2, 600..1400], -1500);
        assert_eq!(document.span(0).unwrap(), Span { start: 0, end: 0 });
        assert_eq!(document.span(2).unwrap().start, 2000);
        assert_eq!(document.span(599).unwrap().start, 599_000);
        assert_eq!(document.span(600).unwrap().start, 598_500);
        assert_eq!(document.span(1399).unwrap().start, 1_397_500);
        assert_eq!(document.span(1400).unwrap().start, 1_400_000);
    }

    #[test]
    fn an_empty_document_takes_lines() {
        let mut document = Document::default();
        document.insert(5, [numbered_line(1)]);
        assert_eq!(texts(&document), ["1"]);
        document.remove(0..9);
        assert!(document.is_empty());
    }
}
