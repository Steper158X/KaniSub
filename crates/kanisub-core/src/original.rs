// Copyright 2026 KaniSub contributors
// SPDX-License-Identifier: Apache-2.0

//! The original of a script that is being translated: all of it as it was, and
//! which of its lines each line of the script comes from.
//!
//! A line carries its [`Origin`], so whatever moves, copies, splits or joins
//! lines takes it along, and undo brings it back. What the origins point into
//! is a [`Source`], which no edit changes. [`write`] puts both in one text for
//! a file of its own beside the subtitles, and [`Stored::attach`] finds the
//! lines again, even those that another program changed in between.

use std::{collections::HashMap, fmt::Write as _, iter, ops::Range, sync::Arc};

use crate::{
    ass,
    document::{Document, Line, Span},
    format::Format,
    links::Links,
    tags::{Block, blocks},
    time,
};

/// Which lines of the original a line comes from: none for one that was
/// added, several for one that was joined.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Origin(Rows);

/// Almost all lines have one or lines that follow each other, so those take no
/// memory of their own.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Rows {
    Run {
        first: u32,
        count: u32,
    },
    /// Thin, so that a line is no larger for the few that have one.
    #[allow(clippy::redundant_allocation, reason = "it halves the size")]
    Many(Arc<Box<[u32]>>),
}

impl Default for Origin {
    fn default() -> Self {
        Origin(Rows::Run { first: 0, count: 0 })
    }
}

impl Origin {
    pub fn at(row: usize) -> Self {
        Origin(Rows::Run { first: row as u32, count: 1 })
    }

    /// In order, each row once.
    pub fn of(rows: impl IntoIterator<Item = usize>) -> Self {
        let mut rows: Vec<u32> = rows.into_iter().map(|row| row as u32).collect();
        rows.sort_unstable();
        rows.dedup();
        let Some(&first) = rows.first() else { return Origin::default() };
        if rows.windows(2).all(|two| two[1] == two[0] + 1) {
            return Origin(Rows::Run { first, count: rows.len() as u32 });
        }
        Origin(Rows::Many(Arc::new(rows.into())))
    }

    pub fn rows(&self) -> impl Iterator<Item = usize> + '_ {
        let (run, many): (Range<u32>, &[u32]) = match &self.0 {
            Rows::Run { first, count } => (*first..first.saturating_add(*count), &[]),
            Rows::Many(rows) => (0..0, rows),
        };
        run.chain(many.iter().copied()).map(|row| row as usize)
    }

    pub fn is_none(&self) -> bool {
        matches!(self.0, Rows::Run { count: 0, .. })
    }

    /// Of a line made from lines with these. The halves of a split line have
    /// the same one, and joined again they have it once.
    pub fn joined<'a>(all: impl IntoIterator<Item = &'a Origin>) -> Self {
        Origin::of(all.into_iter().flat_map(Origin::rows).collect::<Vec<_>>())
    }
}

/// All of a line is accepted, however many parts it has.
pub const ALL_ACCEPTED: u32 = u32::MAX;

/// The bit for part `part` in [`Line::accepted`]. Those past the thirtieth,
/// which only sung lines have, share one.
fn bit(part: usize) -> u32 {
    1 << part.min(30)
}

/// Says of a part whether the user wrote it, or took it as it is.
pub fn accept(line: &mut Line, part: usize, is_accepted: bool) {
    if is_accepted {
        line.accepted |= bit(part);
    } else {
        line.accepted &= !bit(part) & !(1 << 31);
    }
}

/// The original. Nothing changes one; another takes its place.
#[derive(Debug, Clone)]
pub struct Source {
    /// The file it was in.
    pub name: String,
    lines: Document,
}

impl Source {
    pub fn new(name: &str, mut lines: Document) -> Self {
        lines.source = None;
        Source { name: name.to_owned(), lines }
    }

    pub fn len(&self) -> usize {
        self.lines.len()
    }

    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }

    /// The original as a script of its own.
    pub fn document(&self) -> &Document {
        &self.lines
    }

    /// The texts that `origin` is about.
    pub fn texts<'a>(&'a self, origin: &'a Origin) -> impl Iterator<Item = &'a Arc<str>> {
        origin.rows().filter_map(|row| self.lines.line(row)).map(|line| &line.text)
    }

    /// The same as one text.
    pub fn text(&self, origin: &Origin) -> Arc<str> {
        let mut texts = self.texts(origin);
        match (texts.next(), texts.next()) {
            (None, _) => "".into(),
            (Some(one), None) => one.clone(),
            (Some(one), Some(two)) => {
                let rest = texts.map(|text| &**text);
                [&**one, &**two].into_iter().chain(rest).collect::<Vec<_>>().join(" ").into()
            }
        }
    }
}

// --- The parts of a line ---

/// The parts of a line to translate, in bytes: the text between the tags. A
/// line with nothing but tags has one at its end; one with a drawing has none
/// there.
pub fn parts(text: &str) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    let mut is_drawing = false;
    for block in blocks(text) {
        match block {
            Block::Text(part) if !is_blank(part) => {
                let start = part.as_ptr() as usize - text.as_ptr() as usize;
                found.push(start..start + part.len());
            }
            Block::Drawing(_) => is_drawing = true,
            _ => {}
        }
    }
    if found.is_empty() && !is_drawing {
        found.push(text.len()..text.len());
    }
    found
}

/// Whether there is nothing in it but spaces and line breaks.
pub fn is_blank(part: &str) -> bool {
    unspaced(part).next().is_none()
}

/// The characters that are not spaces or line breaks.
fn unspaced(text: &str) -> impl Iterator<Item = char> + Clone + '_ {
    let mut rest = text;
    iter::from_fn(move || {
        loop {
            if let Some(after) = ["\\N", "\\n", "\\h"].iter().find_map(|space| rest.strip_prefix(space)) {
                rest = after;
                continue;
            }
            let next = rest.chars().next()?;
            rest = &rest[next.len_utf8()..];
            if !next.is_whitespace() {
                return Some(next);
            }
        }
    })
}

fn has_letters(part: &str) -> bool {
    unspaced(part).any(char::is_alphabetic)
}

/// The words of a line without tags and spaces.
fn words(text: &str) -> String {
    parts(text).into_iter().flat_map(|part| unspaced(&text[part])).collect()
}

/// `text` with `new` for part `part`. Tags stay as they are: `new` cannot
/// have any, nor hide the one after it.
pub fn with_part(text: &str, part: usize, new: &str) -> String {
    let Some(place) = parts(text).get(part).cloned() else { return text.to_owned() };
    format!("{}{}{}", &text[..place.start], typed(new), &text[place.end..])
}

/// What was typed, as it can stand between tags: in one row and without
/// braces.
pub fn typed(text: &str) -> String {
    text.replace("\r\n", "\\N").replace(['\n', '\r'], "\\N").replace(['{', '}'], "")
}

/// The text of part `part` of the original, when the line still has the parts
/// the original has.
pub fn original_part(line: &Line, source: &Source, part: usize) -> Option<Range<usize>> {
    let mut texts = source.texts(&line.origin);
    let original = texts.next()?;
    if texts.next().is_some() {
        return None;
    }
    let of_original = parts(original);
    (of_original.len() == parts(&line.text).len()).then(|| of_original.get(part).cloned()).flatten()
}

/// How far the translation of a line is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Progress {
    /// There is nothing in it to translate.
    Nothing,
    Waiting,
    Done,
}

/// Which parts of a line are still to be translated: those that are as in the
/// original, unless the user accepted them so.
pub fn waiting(line: &Line, source: &Source) -> Vec<bool> {
    let places = parts(&line.text);
    let accepted = |part: usize| line.accepted & bit(part) != 0;
    if (0..places.len()).all(accepted) {
        return vec![false; places.len()];
    }
    let original = source.text(&line.origin);
    let of_original = parts(&original);
    if line.origin.rows().count() == 1 && of_original.len() == places.len() {
        let same = iter::zip(&places, &of_original).enumerate().map(|(n, (now, was))| {
            let (now, was) = (&line.text[now.clone()], &original[was.clone()]);
            !accepted(n) && has_letters(was) && (is_blank(now) || now.trim() == was.trim())
        });
        return same.collect();
    }
    // Split or joined: what is left of the original is somewhere in it. A line
    // without one was written by the user.
    let was = words(&original);
    let waits = places.iter().enumerate().map(|(n, part)| {
        let now: String = unspaced(&line.text[part.clone()]).collect();
        !accepted(n) && has_letters(&was) && if now.is_empty() { true } else { has_letters(&now) && was.contains(&now) }
    });
    waits.collect()
}

pub fn progress(line: &Line, source: &Source) -> Progress {
    if line.comment {
        return Progress::Nothing;
    }
    let mut texts = source.texts(&line.origin);
    let is_as_it_was = texts.next().is_some_and(|text| Arc::ptr_eq(text, &line.text)) && texts.next().is_none();
    let letters = |text: &str| parts(text).into_iter().any(|part| has_letters(&text[part]));
    if !letters(&line.text) && (is_as_it_was || !source.texts(&line.origin).any(|text| letters(text))) {
        return Progress::Nothing;
    }
    let is_waiting = line.accepted != ALL_ACCEPTED && waiting(line, source).contains(&true);
    if is_waiting { Progress::Waiting } else { Progress::Done }
}

/// Whether going from line to line stops at this one.
pub fn is_visited(line: &Line, source: Option<&Source>) -> bool {
    let has_text = |text: &str| parts(text).into_iter().any(|part| !is_blank(&text[part]));
    !line.comment
        && (has_text(&line.text)
            || source.is_some_and(|source| {
                !parts(&line.text).is_empty() && source.texts(&line.origin).any(|text| has_text(text))
            }))
}

/// The lines of a chunk, and of them the translated ones and all to translate.
type Counted = (Arc<Vec<Line>>, (usize, usize));

/// Counts the lines that are translated, and those there are to translate, in
/// one version of a script after another. Only what changed is counted again.
#[derive(Debug, Default)]
pub struct Tally {
    source: Option<Arc<Source>>,
    /// By where the lines of a chunk are, which this keeps there.
    known: HashMap<usize, Counted>,
}

impl Tally {
    pub fn of(&mut self, document: &Document) -> (usize, usize) {
        let Some(source) = &document.source else { return (0, 0) };
        let mut old = std::mem::take(&mut self.known);
        if self.source.as_ref().is_none_or(|known| !Arc::ptr_eq(known, source)) {
            old.clear();
            self.source = Some(source.clone());
        }
        let mut all = (0, 0);
        for (_, lines) in document.parts() {
            let key = Arc::as_ptr(lines) as usize;
            let known = old.remove(&key).unwrap_or_else(|| {
                let mut count = (0, 0);
                for line in lines.iter() {
                    match progress(line, source) {
                        Progress::Nothing => {}
                        Progress::Waiting => count.1 += 1,
                        Progress::Done => count = (count.0 + 1, count.1 + 1),
                    }
                }
                (lines.clone(), count)
            });
            all = (all.0 + known.1.0, all.1 + known.1.1);
            self.known.insert(key, known);
        }
        all
    }
}

/// The next line after `row` that waits for its translation, from the top
/// again past the end.
pub fn next_waiting(document: &Document, row: usize) -> Option<usize> {
    let source = document.source.as_deref()?;
    let waits = |line: &Line| progress(line, source) == Progress::Waiting;
    let after = document.rows(row + 1..document.len().max(row + 1)).position(|(_, line)| waits(line));
    after.map(|at| row + 1 + at).or_else(|| document.rows(0..row + 1).position(|(_, line)| waits(line)))
}

// --- The original of a script ---

impl Document {
    /// What the lines are a translation of, if that is known.
    pub fn source(&self) -> Option<&Arc<Source>> {
        self.source.as_ref()
    }

    /// Takes the script as it is now for the original. It shares all lines
    /// with it, so this costs next to nothing.
    pub fn keep_original(&mut self, name: &str) {
        let mut row = 0;
        self.each_line(|_, line| {
            line.origin = Origin::at(row);
            line.accepted = 0;
            row += 1;
        });
        self.source = Some(Arc::new(Source::new(name, self.clone())));
    }

    /// Takes the lines of another script for the original: those that show at
    /// the same time. Gives how many lines found one.
    pub fn take_original(&mut self, name: &str, original: Document) -> usize {
        let origins = by_time(self, &original, |_| true);
        let mut found = 0;
        self.each_line(|row, line| {
            line.origin = Origin::of(origins[row].iter().copied());
            line.accepted = 0;
            found += usize::from(!line.origin.is_none());
        });
        self.source = Some(Arc::new(Source::new(name, original)));
        found
    }
}

/// For each line that `wants` one the rows of `original` showing with it:
/// those with the same times if there are any, else those that share most of
/// their time with it, else the one that shares any.
fn by_time(document: &Document, original: &Document, wants: impl Fn(usize) -> bool) -> Vec<Vec<usize>> {
    /// Files round their times, and programs round them differently.
    const NEAR: i32 = 50;
    struct Shown {
        row: usize,
        span: Span,
    }
    let shown = |document: &Document| {
        let mut shown: Vec<Shown> = document
            .iter()
            .enumerate()
            .filter(|(_, (span, line))| !line.comment && span.end > span.start)
            .map(|(row, (span, _))| Shown { row, span })
            .collect();
        shown.sort_by_key(|line| (line.span.start, line.row));
        shown
    };
    let mut found = vec![Vec::new(); document.len()];
    let lines = shown(document);
    let sources: Vec<Shown> = shown(original)
        .into_iter()
        .filter(|source| original.line(source.row).is_some_and(|line| is_visited(line, None)))
        .collect();
    // Goes through both by their starts, with those of the original at hand
    // that have not ended.
    let mut next = 0;
    let mut open: Vec<&Shown> = Vec::new();
    // How many lines before had the same times: several at once are paired in
    // their order.
    let mut twins: HashMap<(i32, i32), usize> = HashMap::new();
    for line in &lines {
        while let Some(source) = sources.get(next).filter(|source| source.span.start < line.span.end) {
            open.push(source);
            next += 1;
        }
        open.retain(|source| source.span.end > line.span.start);
        let nth = twins.entry((line.span.start, line.span.end)).or_default();
        let at = std::mem::replace(nth, *nth + 1);
        if !wants(line.row) {
            continue;
        }
        let shared = |source: &Shown| source.span.end.min(line.span.end) - source.span.start.max(line.span.start);
        let is_same = |source: &&&Shown| {
            source.span.start.abs_diff(line.span.start) <= NEAR as u32
                && source.span.end.abs_diff(line.span.end) <= NEAR as u32
        };
        let mut same: Vec<usize> = open.iter().filter(is_same).map(|source| source.row).collect();
        if !same.is_empty() {
            same.sort_unstable();
            found[line.row] = vec![same[at.min(same.len() - 1)]];
            continue;
        }
        let shares_most = |source: &&&Shown| {
            shared(source) * 2 >= source.span.duration().min(line.span.duration()) && shared(source) > 0
        };
        let most: Vec<usize> = open.iter().filter(shares_most).map(|source| source.row).collect();
        found[line.row] = if most.is_empty() {
            let best = open.iter().filter(|source| shared(source) > 0).max_by_key(|source| shared(source));
            best.map(|source| source.row).into_iter().collect()
        } else {
            most
        };
    }
    found
}

// --- The file beside the subtitles ---

/// What the name of the subtitles' file gets for that of the original.
pub const EXTENSION: &str = "kanisub";

const HEADING: &str = "[KaniSub Translation]";
const VERSION: &str = "1";
/// What someone who opens the file has to know.
const NOTE: &str = "\
; ไฟล์นี้คือต้นฉบับที่ KaniSub เก็บไว้ระหว่างแปล ลบได้เมื่อแปลเสร็จ ซับไตเติลไม่ต้องใช้ไฟล์นี้
; This is the original, kept by KaniSub while its translation is not finished.
; The subtitles do not need it. Renamed to .ass, it opens as the original script.
";

/// FNV-1a: tells a text from the others of a script.
fn hash(text: &str) -> u32 {
    text.bytes().fold(0x811C_9DC5, |hash, byte| (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193))
}

/// The original and which line has which of its lines, as a text: an ASS
/// script of the original with a section more. `format` is that of the
/// subtitles' file. `None` when the script has no original.
pub fn write(document: &Document, format: Format) -> Option<String> {
    let source = document.source.as_deref()?;
    // The paths of its video and the like may say who uses this computer, and
    // nobody opens them from here.
    let mut lines = source.lines.clone();
    Links::default().write(&mut lines);
    let mut out = ass::write(&lines);
    if !out.ends_with('\n') {
        out.push('\n');
    }
    let name: String = source.name.chars().filter(|c| !c.is_control()).collect();
    let _ = write!(
        out,
        "\n{HEADING}\n{NOTE}Version: {VERSION}\nName: {name}\nOriginals: {}\nLines: {}\n",
        source.len(),
        document.len()
    );
    // As the times will be read again.
    let kept = |ms: i32| match format {
        Format::Ass | Format::Ssa => time::parse(&time::format(ms)).unwrap_or(ms),
        _ => ms,
    };
    for (span, line) in document.iter() {
        let _ =
            write!(out, "Line: {},{},{:08x},{:x},", kept(span.start), kept(span.end), hash(&line.text), line.accepted);
        match &line.origin.0 {
            Rows::Run { count: 0, .. } => {}
            Rows::Run { first, count: 1 } => {
                let _ = write!(out, "{first}");
            }
            Rows::Run { first, count } => {
                let _ = write!(out, "{first}-{}", first + count - 1);
            }
            Rows::Many(rows) => {
                for (n, row) in rows.iter().enumerate() {
                    let _ = write!(out, "{}{row}", if n > 0 { " " } else { "" });
                }
            }
        }
        out.push('\n');
    }
    Some(out)
}

/// What a line is looked for by.
type Key = (Option<Span>, Option<u32>);

#[derive(Debug, Clone, PartialEq)]
struct Row {
    span: Span,
    hash: u32,
    accepted: u32,
    origin: Origin,
}

fn row(text: &str, most: usize) -> Option<Row> {
    let mut parts = text.trim_end().splitn(5, ',');
    let mut next = || parts.next().map(str::trim);
    let span = Span { start: next()?.parse().ok()?, end: next()?.parse().ok()? };
    let hash = u32::from_str_radix(next()?, 16).ok()?;
    let accepted = u32::from_str_radix(next()?, 16).ok()?;
    let mut rows: Vec<usize> = Vec::new();
    for part in next()?.split_whitespace() {
        let (first, last) = part.split_once('-').unwrap_or((part, part));
        let (first, last): (usize, usize) = (first.parse().ok()?, last.parse().ok()?);
        // Not more than there are, whatever a damaged file says.
        if first > last || last >= most {
            return None;
        }
        rows.extend(first..=last);
    }
    Some(Row { span, hash, accepted, origin: Origin::of(rows) })
}

/// What a file of an original has in it.
#[derive(Debug, Clone)]
pub struct Stored {
    source: Source,
    rows: Vec<Row>,
    /// Some of it could not be read, or is missing.
    pub is_damaged: bool,
}

impl Stored {
    /// `None` when there is no original in the text.
    pub fn read(text: &str) -> Option<Self> {
        // The original may have a line that looks like the heading.
        let at = text.rmatch_indices(HEADING).map(|(at, _)| at).find(|&at| at > 0 && text[..at].ends_with('\n'));
        let (original, links) = at.map_or((text, ""), |at| text.split_at(at));
        let lines = ass::read(original).ok()?.document;
        if lines.is_empty() {
            return None;
        }
        let value = |key: &str| {
            links.lines().take(12).find_map(|row| row.strip_prefix(key)?.strip_prefix(':')).map_or("", str::trim)
        };
        let is = |key: &str, count: usize| value(key).parse() == Ok(count);
        let told = links.lines().filter_map(|row| row.strip_prefix("Line:"));
        let rows: Vec<Row> = told.filter_map(|text| row(text, lines.len())).collect();
        let is_damaged = !is("Lines", rows.len()) || !is("Originals", lines.len()) || value("Version") != VERSION;
        Some(Stored { source: Source::new(value("Name"), lines), rows, is_damaged })
    }

    /// Gives the lines of `document` their originals again. The file may have
    /// been changed since by a program that knows nothing of them, so a line
    /// is looked for by its times and text, by either, and at last the
    /// original by time. Gives how many lines are not as they were.
    pub fn attach(self, document: &mut Document) -> usize {
        let Stored { source, rows, .. } = self;
        let lines: Vec<(Span, u32)> = document.iter().map(|(span, line)| (span, hash(&line.text))).collect();
        let is_same = |line: &(Span, u32), row: &Row| *line == (row.span, row.hash);
        let mut found: Vec<Option<usize>> = vec![None; lines.len()];
        // The same as saved from both ends on: almost always all of them.
        let front = iter::zip(&lines, &rows).take_while(|(line, row)| is_same(line, row)).count();
        let rest = iter::zip(lines[front..].iter().rev(), rows[front..].iter().rev());
        let back = rest.take_while(|(line, row)| is_same(line, row)).count();
        found[..front].iter_mut().enumerate().for_each(|(at, found)| *found = Some(at));
        for n in 0..back {
            found[lines.len() - 1 - n] = Some(rows.len() - 1 - n);
        }
        let middle = front..lines.len() - back;
        let mut left: Vec<bool> = (0..rows.len()).map(|row| (front..rows.len() - back).contains(&row)).collect();
        let keys: [fn(Span, u32) -> Key; 3] =
            [|span, hash| (Some(span), Some(hash)), |span, _| (Some(span), None), |_, hash| (None, Some(hash))];
        for key in keys {
            let mut waiting: HashMap<_, Vec<usize>> = HashMap::new();
            for at in (0..rows.len()).rev().filter(|&at| left[at]) {
                waiting.entry(key(rows[at].span, rows[at].hash)).or_default().push(at);
            }
            for line in middle.clone() {
                if found[line].is_none()
                    && let Some(at) = waiting.get_mut(&key(lines[line].0, lines[line].1)).and_then(Vec::pop)
                {
                    found[line] = Some(at);
                    left[at] = false;
                }
            }
        }
        let lost = found.iter().filter(|found| found.is_none()).count();
        let near = if lost == 0 { Vec::new() } else { by_time(document, &source.lines, |line| found[line].is_none()) };
        document.each_line(|at, line| {
            match found[at] {
                Some(row) => {
                    line.origin = rows[row].origin.clone();
                    line.accepted = if rows[row].hash == lines[at].1 { rows[row].accepted } else { 0 };
                }
                None => line.origin = Origin::of(near[at].iter().copied()),
            }
            // One copy of a text that has not changed.
            if let Some(text) = source.texts(&line.origin).next().filter(|text| **text == line.text) {
                line.text = text.clone();
            }
        });
        document.source = Some(Arc::new(source));
        lost
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        edit::{self, Join, Times},
        history::{Edit, History},
        selection::Selection,
    };

    fn lines(texts: &[&str]) -> Document {
        let line = |(n, text): (usize, &&str)| {
            let start = n as i32 * 1000;
            (Span { start, end: start + 900 }, Line { text: (*text).into(), ..Line::default() })
        };
        texts.iter().enumerate().map(line).collect()
    }

    fn opened(texts: &[&str]) -> Document {
        let mut document = lines(texts);
        document.keep_original("a.ass");
        document
    }

    fn put(document: &mut Document, row: usize, text: &str) {
        document.update(row, |line| line.text = text.into());
    }

    fn originals(document: &Document) -> Vec<String> {
        let source = document.source().expect("an original");
        document.iter().map(|(_, line)| source.text(&line.origin).to_string()).collect()
    }

    fn part_texts(text: &str) -> Vec<&str> {
        parts(text).into_iter().map(|part| &text[part]).collect()
    }

    /// Written, read and attached to a script read from its own file.
    fn reopened(document: &Document, format: Format) -> (Document, usize) {
        let stored = Stored::read(&write(document, format).unwrap()).unwrap();
        assert!(!stored.is_damaged);
        let mut again = format.read(&format.write(document)).unwrap().document;
        let lost = stored.attach(&mut again);
        (again, lost)
    }

    #[test]
    fn lines_are_little_larger_for_it() {
        assert_eq!((size_of::<Origin>(), size_of::<Line>()), (16, 120));
    }

    #[test]
    fn origins_are_in_order_and_once() {
        let joined = Origin::joined(&[Origin::at(3), Origin::at(2), Origin::at(3)]);
        assert_eq!(joined, Origin(Rows::Run { first: 2, count: 2 }));
        assert_eq!(Origin::of([5, 1]).rows().collect::<Vec<_>>(), [1, 5]);
        assert!(Origin::default().is_none() && !Origin::at(0).is_none());
    }

    #[test]
    fn the_parts_of_a_line_are_the_text_between_its_tags() {
        assert_eq!(part_texts(r"{\i1}one{\i0} {\b1}two"), ["one", "two"]);
        assert_eq!(part_texts("plain"), ["plain"]);
        assert_eq!(part_texts(r"{\pos(1,2)}"), [""]);
        assert_eq!(part_texts(r"{\p1}m 0 0 l 1 1{\p0}"), [] as [&str; 0]);
    }

    #[test]
    fn no_tag_is_lost_or_added() {
        let text = r"{\i1}one{\i0} {\b1}two";
        assert_eq!(with_part(text, 0, "หนึ่ง"), r"{\i1}หนึ่ง{\i0} {\b1}two");
        assert_eq!(with_part(text, 1, "{\\c&HFF&}a\nb}"), r"{\i1}one{\i0} {\b1}\c&HFF&a\Nb");
        assert_eq!(with_part(text, 9, "x"), text);
    }

    #[test]
    fn a_line_is_translated_when_all_its_parts_are() {
        let mut document = opened(&[r"{\i1}one{\i0} two", "12:30", "three"]);
        let source = document.source().unwrap().clone();
        let state = |document: &Document, row| progress(document.line(row).unwrap(), &source);
        assert_eq!(
            [0, 1, 2].map(|row| state(&document, row)),
            [Progress::Waiting, Progress::Nothing, Progress::Waiting]
        );
        put(&mut document, 0, r"{\i1}หนึ่ง{\i0} two");
        assert_eq!(state(&document, 0), Progress::Waiting);
        put(&mut document, 0, r"{\i1}หนึ่ง{\i0} สอง");
        assert_eq!(state(&document, 0), Progress::Done);
        document.update(2, |line| line.accepted = 1);
        assert_eq!(state(&document, 2), Progress::Done);
        put(&mut document, 0, r"{\i1}{\i0}");
        assert_eq!(state(&document, 0), Progress::Waiting);
    }

    #[test]
    fn the_tally_follows_edits_and_finds_what_waits() {
        let texts = vec!["word"; 1000];
        let mut document = opened(&texts);
        let mut tally = Tally::default();
        assert_eq!(tally.of(&document), (0, 1000));
        put(&mut document, 0, "คำ");
        put(&mut document, 700, "คำ");
        assert_eq!(tally.of(&document), (2, 1000));
        assert_eq!(next_waiting(&document, 699), Some(701));
        put(&mut document, 999, "คำ");
        assert_eq!(next_waiting(&document, 998), Some(1));
        document.remove(0..1);
        assert_eq!(tally.of(&document), (2, 999));
    }

    #[test]
    fn it_stays_with_split_joined_sorted_and_deleted_lines() {
        let mut document = opened(&["one two", "three", "four"]);
        let mut selection = Selection::at(0);
        edit::split(&mut document, &mut selection, 3, Times::Keep);
        assert_eq!(originals(&document), ["one two", "one two", "three", "four"]);

        let mut selection = Selection::of(std::iter::once(0..3), 0);
        edit::join(&mut document, &mut selection, Join::Texts);
        assert_eq!(originals(&document), ["one two three", "four"]);

        document.rearrange(0, &[1, 0]);
        assert_eq!(originals(&document), ["four", "one two three"]);
        document.insert(1, [(Span::default(), Line::default())]);
        assert_eq!(originals(&document), ["four", "", "one two three"]);

        document.remove(0..1);
        assert_eq!(originals(&document), ["", "one two three"]);
        assert_eq!(document.source().unwrap().len(), 3);
    }

    #[test]
    fn undo_brings_it_back() {
        let mut history = History::new(opened(&["one", "two"]));
        history.edit(Edit::Lines, |document| document.remove(0..1));
        assert_eq!(originals(history.document()), ["two"]);
        history.edit(Edit::Lines, |document| {
            document.take_original("b.ass", lines(&["uno", "dos"]));
        });
        assert_eq!(originals(history.document()), ["dos"]);
        history.undo();
        assert_eq!(originals(history.document()), ["two"]);
        history.undo();
        assert_eq!(originals(history.document()), ["one", "two"]);
    }

    #[test]
    fn it_is_still_there_after_the_file_is_opened_again() {
        for format in [Format::Ass, Format::Srt] {
            let mut document = opened(&["one", "two", "three", "two", "five"]);
            put(&mut document, 0, "หนึ่ง");
            document.update(1, |line| line.accepted = 1);
            document.rearrange(0, &[2, 0, 1, 3, 4]);
            document.remove(4..5);
            edit::join(&mut document, &mut Selection::of(std::iter::once(0..2), 0), Join::Texts);
            document.set_span(1, Span { start: 1234, end: 5678 });
            let (again, lost) = reopened(&document, format);
            assert_eq!(lost, 0);
            // SRT files are in the order of their times.
            let pairs = |document: &Document| {
                let lines = document.iter().map(|(_, line)| (line.text.to_string(), line.accepted));
                let mut pairs: Vec<_> = std::iter::zip(lines, originals(document)).collect();
                pairs.sort();
                pairs
            };
            assert_eq!(pairs(&again), pairs(&document));
            assert_eq!(again.source().unwrap().len(), 5);
            assert_eq!(again.source().unwrap().name, "a.ass");
        }
    }

    #[test]
    fn it_finds_lines_another_program_changed() {
        let document = opened(&["one", "two", "three", "four"]);
        let stored = Stored::read(&write(&document, Format::Ass).unwrap()).unwrap();
        let mut changed = lines(&["one", "TWO", "three", "four"]);
        changed.set_span(2, Span { start: 90_000, end: 91_000 });
        changed.insert(3, [(Span { start: 3100, end: 3800 }, Line { text: "new".into(), ..Line::default() })]);
        assert_eq!(stored.attach(&mut changed), 1);
        assert_eq!(originals(&changed), ["one", "two", "three", "four", "four"]);
    }

    #[test]
    fn a_damaged_file_gives_what_is_left_of_it() {
        let whole = write(&opened(&["one", "two", "three"]), Format::Ass).unwrap();
        let at = whole.rfind("Line:").unwrap();
        let cut = Stored::read(&whole[..at]).unwrap();
        assert!(cut.is_damaged);
        let mut document = lines(&["one", "two", "three"]);
        cut.attach(&mut document);
        assert_eq!(originals(&document), ["one", "two", "three"]);

        let wild = whole.replace(",0,2\n", ",0,2-4000000000\n");
        assert!(Stored::read(&wild).unwrap().is_damaged);
        for text in ["", "nothing", "\0\u{fffd}", "[KaniSub Translation]\nLine: 1"] {
            assert!(Stored::read(text).is_none(), "{text:?}");
        }
        for at in (0..whole.len()).filter(|&at| whole.is_char_boundary(at)) {
            if let Some(stored) = Stored::read(&whole[..at]) {
                stored.attach(&mut lines(&["one", "two"]));
            }
        }
    }

    #[test]
    fn the_file_opens_as_the_original() {
        let mut document = opened(&["one", r"{\i1}two"]);
        put(&mut document, 0, "หนึ่ง");
        let text = write(&document, Format::Ass).unwrap();
        let read = Format::Ass.read(&text).unwrap().document;
        assert_eq!(read.iter().map(|(_, line)| &*line.text).collect::<Vec<_>>(), ["one", r"{\i1}two"]);
    }

    #[test]
    fn what_is_saved_has_nothing_of_it() {
        let plain = lines(&["one", "two"]);
        let mut document = opened(&["one", "two"]);
        document.update(0, |line| line.accepted = ALL_ACCEPTED);
        for format in [Format::Ass, Format::Srt, Format::Ssa] {
            assert_eq!(format.write(&document), format.write(&plain));
        }
    }

    #[test]
    fn a_second_file_is_matched_by_time() {
        let at = |start, end, text: &str| (Span { start, end }, Line { text: text.into(), ..Line::default() });
        let mut document: Document =
            [at(0, 1000, "a"), at(2000, 4000, "b"), at(5000, 6000, "c"), at(5000, 6000, "d"), at(9000, 9500, "e")]
                .into_iter()
                .collect();
        let original: Document =
            [at(5010, 6010, "C"), at(20, 990, "A"), at(2100, 2900, "B1"), at(3000, 3900, "B2"), at(5010, 6010, "D")]
                .into_iter()
                .collect();
        assert_eq!(document.take_original("b.srt", original), 4);
        assert_eq!(originals(&document), ["A", "B1 B2", "C", "D", ""]);
    }
}
