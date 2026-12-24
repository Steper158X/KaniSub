//! A script: its lines, and everything of the file around them
//! ([`script`](crate::script)).
//!
//! Lines sit in chunks behind `Arc`s, so a copy of the whole document is a
//! copy of a few hundred pointers and an edit rewrites one chunk. Each chunk
//! keeps its times apart from the rest: shifting every line of a file
//! rewrites eight bytes a line and never touches a text.

use std::{iter, ops::Range, sync::Arc};

use crate::script::Frame;

/// Lines in a full chunk. Small enough that rewriting one for a keystroke
/// costs microseconds, large enough that 100,000 lines are 400 pointers. An
/// undo step costs one chunk and all the pointers: this size makes the sum
/// about the least.
const CHUNK: usize = 256;

/// When a line shows, in milliseconds.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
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
}

/// What a file has about a line that KaniSub does not edit.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Kept {
    /// The line's data from Aegisub scripts, as `=1=2`.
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
        Line {
            comment: false,
            layer: 0,
            margins: [0; 3],
            style: "Default".into(),
            actor: "".into(),
            effect: "".into(),
            text: "".into(),
            kept: None,
        }
    }
}

impl Line {
    /// Changes what is kept about the line.
    pub(crate) fn keep(&mut self, change: impl FnOnce(&mut Kept)) {
        let mut kept = self.kept.as_deref().cloned().unwrap_or_default();
        change(&mut kept);
        self.kept = (kept != Kept::default()).then(|| Arc::new(kept));
    }
}

#[derive(Debug, Clone)]
struct Chunk {
    /// The index of its first line.
    first: usize,
    spans: Arc<Vec<Span>>,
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
                document.push_chunk(std::mem::take(&mut spans), std::mem::take(&mut texts));
            }
        }
        document.push_chunk(spans, texts);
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

    pub fn iter(&self) -> impl Iterator<Item = (Span, &Line)> {
        self.chunks.iter().flat_map(|c| c.spans.iter().copied().zip(c.lines.iter()))
    }

    /// Changes a line in place. Nothing happens when there is no such line.
    pub fn update(&mut self, index: usize, change: impl FnOnce(&mut Line)) {
        if let Some((chunk, at)) = self.find(index) {
            change(&mut Arc::make_mut(&mut self.chunks[chunk].lines)[at]);
        }
    }

    pub fn set_span(&mut self, index: usize, span: Span) {
        if let Some((chunk, at)) = self.find(index) {
            Arc::make_mut(&mut self.chunks[chunk].spans)[at] = span;
        }
    }

    /// Moves every line in `rows` by `by` milliseconds.
    pub fn shift(&mut self, rows: &[Range<usize>], by: i32) {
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
                    chunk.spans = Arc::new(chunk.spans.iter().map(|s| s.shifted(by)).collect());
                } else {
                    for span in &mut Arc::make_mut(&mut chunk.spans)[from..to] {
                        *span = span.shifted(by);
                    }
                }
            }
        }
    }

    /// Puts lines before `index` (at the end when it is past it). Rows kept
    /// before them in the file they are from stay there.
    pub fn insert(&mut self, index: usize, new: impl IntoIterator<Item = (Span, Line)>) {
        let (new_spans, mut new_lines): (Vec<_>, Vec<_>) = new.into_iter().unzip();
        for line in &mut new_lines {
            if line.kept.as_ref().is_some_and(|kept| !kept.before.is_empty()) {
                line.keep(|kept| kept.before.clear());
            }
        }
        if new_spans.is_empty() {
            return;
        }
        let index = index.min(self.len);
        // The end belongs to the last chunk.
        let (at, offset) = match self.find(index) {
            Some(found) => found,
            None if self.chunks.is_empty() => {
                self.fill(0, new_spans, new_lines);
                return;
            }
            None => (self.chunks.len() - 1, index - self.chunks[self.chunks.len() - 1].first),
        };
        let old = self.chunks.remove(at);
        let mut spans = old.spans.to_vec();
        let mut lines = old.lines.to_vec();
        spans.splice(offset..offset, new_spans);
        lines.splice(offset..offset, new_lines);
        self.fill(at, spans, lines);
    }

    /// Takes `rows` out. Rows kept before them go before the next line.
    pub fn remove(&mut self, rows: Range<usize>) {
        let rows = rows.start.min(self.len)..rows.end.min(self.len);
        if rows.is_empty() {
            return;
        }
        let kept: String =
            self.rows(rows.clone()).filter_map(|(_, l)| Some(l.kept.as_ref()?.before.as_str())).collect();
        if !kept.is_empty() {
            if rows.end < self.len {
                self.update(rows.end, |line| line.keep(|k| k.before.insert_str(0, &kept)));
            } else {
                Arc::make_mut(&mut self.frame).tail.insert_str(0, &kept);
            }
        }
        self.chunks.retain_mut(|chunk| {
            let from = rows.start.max(chunk.first);
            let to = rows.end.min(chunk.first + chunk.spans.len());
            if from >= to {
                return true;
            }
            if to - from == chunk.spans.len() {
                return false;
            }
            Arc::make_mut(&mut chunk.spans).drain(from - chunk.first..to - chunk.first);
            Arc::make_mut(&mut chunk.lines).drain(from - chunk.first..to - chunk.first);
            true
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
            let (spans, lines) = (Arc::make_mut(&mut chunk.spans), Arc::make_mut(&mut chunk.lines));
            for row in from..to {
                let was = first + order[row - first];
                if let Some((span, line)) = old.span(was).zip(old.line(was)) {
                    spans[row - chunk.first] = span;
                    lines[row - chunk.first] = line.clone();
                }
            }
        }
    }

    /// The lines in `rows`.
    pub fn rows(&self, rows: Range<usize>) -> impl Iterator<Item = (Span, &Line)> {
        let from = self.chunks.partition_point(|c| c.first + c.spans.len() <= rows.start);
        self.chunks[from..].iter().take_while(move |c| c.first < rows.end).flat_map(move |c| {
            let part = rows.start.saturating_sub(c.first)..(rows.end - c.first).min(c.spans.len());
            c.spans[part.clone()].iter().copied().zip(&c.lines[part])
        })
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
        let (front, back) = self.common(before);
        let first = |document: &Document, chunk: usize| document.chunks.get(chunk).map_or(document.len, |c| c.first);
        let mut row = first(self, front);
        let mut end = first(self, self.chunks.len() - back);
        let mut old_end = first(before, before.chunks.len() - back);
        let same = |new: usize, old: usize| self.span(new) == before.span(old) && self.line(new) == before.line(old);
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
        changes.removed + changes.added == 0 && !changes.script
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

    fn push_chunk(&mut self, spans: Vec<Span>, lines: Vec<Line>) {
        if spans.is_empty() {
            return;
        }
        let first = self.len;
        self.len += spans.len();
        self.chunks.push(Chunk { first, spans: Arc::new(spans), lines: Arc::new(lines) });
    }

    /// Puts lines at chunk `at`, in as many chunks as they need.
    fn fill(&mut self, at: usize, spans: Vec<Span>, lines: Vec<Line>) {
        let mut spans = spans.into_iter();
        let mut lines = lines.into_iter();
        // A chunk that just grew past its size splits in two halves, not in a
        // full one and a scrap that the next line would split again.
        let size = if spans.len() <= CHUNK { CHUNK } else { spans.len().div_ceil(spans.len().div_ceil(CHUNK)) };
        let mut made = Vec::new();
        while spans.len() > 0 {
            made.push(Chunk {
                first: 0,
                spans: Arc::new(spans.by_ref().take(size).collect()),
                lines: Arc::new(lines.by_ref().take(size).collect()),
            });
        }
        self.chunks.splice(at..at, made);
        self.renumber();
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

    fn numbered_line(i: i32) -> (Span, Line) {
        let span = Span { start: i * 1000, end: i * 1000 + 500 };
        (span, Line { text: i.to_string().into(), ..Line::default() })
    }

    fn texts(document: &Document) -> Vec<String> {
        document.iter().map(|(_, l)| l.text.to_string()).collect()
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
        assert!(document.weight(&before) < 40_000);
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
