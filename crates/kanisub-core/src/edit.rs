// Copyright 2026 KaniSub contributors
// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//
// Ported from Aegisub src/command/edit.cpp, src/command/subtitle.cpp,
// src/command/grid.cpp, src/command/time.cpp and src/ass_karaoke.cpp (commit b8896988).
// Copyright (c) 2005-2010, Niels Martin Hansen
// Copyright (c) 2005-2010, Rodrigo Braz Monteiro
// Copyright (c) 2010, Amar Takhar
// Copyright (c) 2011, Thomas Goyne <plorkyeran@aegisub.org>
// All rights reserved.
//
// Redistribution and use in source and binary forms, with or without
// modification, are permitted provided that the following conditions are met:
//
//   * Redistributions of source code must retain the above copyright notice,
//     this list of conditions and the following disclaimer.
//   * Redistributions in binary form must reproduce the above copyright notice,
//     this list of conditions and the following disclaimer in the documentation
//     and/or other materials provided with the distribution.
//   * Neither the name of the Aegisub Group nor the names of its contributors
//     may be used to endorse or promote products derived from this software
//     without specific prior written permission.
//
// THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS"
// AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE
// IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE
// ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT OWNER OR CONTRIBUTORS BE
// LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR
// CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF
// SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS
// INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN
// CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE)
// ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE
// POSSIBILITY OF SUCH DAMAGE.
//
// Aegisub Project http://www.aegisub.org/

//! What can be done to whole lines, each to a document and its selection. The
//! commands do nothing where there is nothing to do it to, and leave at least
//! one line to type in.

use std::ops::Range;

use crate::{
    document::{Document, Line, Span},
    original::{ALL_ACCEPTED, Origin},
    selection::Selection,
    tags::{Block, blocks},
    timecodes::{Framerate, Rounding},
};

/// How long an added line shows unless the user chose otherwise, and the line
/// of an empty script. Both as in Aegisub.
pub const DURATION: i32 = 3000;
const EMPTY_SCRIPT: i32 = 5000;

/// The line an empty script gets.
pub fn first_line() -> (Span, Line) {
    (Span { start: 0, end: EMPTY_SCRIPT }, Line::default())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Before,
    After,
}

/// How a line split at the caret shares its time.
#[derive(Debug, Clone, Copy)]
pub enum Times<'a> {
    /// Both parts show as long as the whole did.
    Keep,
    /// By the length of the two texts.
    Estimate,
    /// The first part ends with this frame.
    Frame(&'a Framerate, i32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Join {
    /// The texts one after another, with a space between.
    Texts,
    /// The first text; the others go.
    First,
    /// Like `Texts`, each with a `\k` tag of its duration instead.
    Karaoke,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortBy {
    Start,
    End,
    Style,
    Actor,
    Effect,
    Layer,
}

/// The parts of a line: what its fields change, and pasting over it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Comment,
    Layer,
    Start,
    End,
    Style,
    Actor,
    MarginLeft,
    MarginRight,
    MarginVertical,
    Effect,
    Text,
}

/// Whether [`make_continuous`] can do anything: it takes one line, or several
/// without others between them.
pub fn can_be_continuous(selection: &Selection) -> bool {
    selection.ranges().len() == 1
}

/// Closes the gaps between the selected lines: each starts where the one
/// before it ends, or ends where the next one starts. A line alone is closed
/// up to its neighbour.
pub fn make_continuous(document: &mut Document, selection: &Selection, side: Side) {
    let [rows] = selection.ranges() else { return };
    let alone = rows.len() == 1;
    let old = document.clone();
    for row in rows.clone() {
        let Some(span) = old.span(row) else { continue };
        let span = match side {
            Side::Before if alone || row > rows.start => {
                let Some(before) = row.checked_sub(1).and_then(|row| old.span(row)) else { continue };
                Span { start: before.end, end: span.end.max(before.end) }
            }
            Side::After if alone || row + 1 < rows.end => {
                let Some(next) = old.span(row + 1) else { continue };
                Span { start: span.start.min(next.start), end: next.start }
            }
            _ => continue,
        };
        document.set_span(row, span);
    }
}

/// Starts (or ends) the selected lines with one frame, which shows from
/// `frame.start` to `frame.end`. A line that would end before it starts then
/// shows in that frame only.
pub fn snap(document: &mut Document, selection: &Selection, side: Side, frame: Span) {
    for row in selection.ranges().iter().cloned().flatten() {
        let Some(Span { start, end }) = document.span(row) else { continue };
        let span = match side {
            Side::Before => Span { start: frame.start, end: end.max(frame.end) },
            Side::After => Span { start: start.min(frame.start), end: frame.end },
        };
        document.set_span(row, span);
    }
}

/// Gives the selected lines these times.
pub fn set_times(document: &mut Document, selection: &Selection, span: Span) {
    for row in selection.ranges().iter().cloned().flatten() {
        document.set_span(row, span);
    }
}

/// The times of lines while they are typed. A start typed after the end takes
/// the end along; `before` has the end it goes back to once the start is
/// before it again. `value` is in milliseconds, or in frames of `rate`.
pub fn retime(
    document: &mut Document,
    before: &mut Document,
    rows: &[Range<usize>],
    part: TimePart,
    value: i32,
    rate: Option<&Framerate>,
) {
    let at = |rounding| rate.map_or(value, |rate| rate.time_at(value, rounding));
    let (start, end) = (at(Rounding::Start), at(Rounding::End));
    for row in rows.iter().cloned().flatten() {
        let (Some(now), Some(mut known)) = (document.span(row), before.span(row)) else { continue };
        let span = match part {
            TimePart::Start => {
                known.start = start;
                Span { start, end: known.end.max(start) }
            }
            TimePart::End => {
                known.end = end;
                Span { start: known.start.min(end), end }
            }
            TimePart::Duration => {
                known.end = match rate {
                    Some(rate) => {
                        let last = rate.frame_at(now.start, Rounding::Start).saturating_add(value - 1);
                        rate.time_at(last, Rounding::End).max(now.start)
                    }
                    None => now.start.saturating_add(value),
                };
                Span { start: now.start, end: known.end }
            }
        };
        document.set_span(row, span);
        before.set_span(row, known);
    }
}

/// Which time [`retime`] changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimePart {
    Start,
    End,
    Duration,
}

/// The lines of the selection, in the order of the file.
pub fn selected(document: &Document, selection: &Selection) -> Vec<(Span, Line)> {
    let rows = selection.ranges().iter().flat_map(|rows| document.rows(rows.clone()));
    rows.map(|(span, line)| (span, line.clone())).collect()
}

// --- New lines ---

/// Adds a line next to the active one, no longer than the gap there.
pub fn insert(document: &mut Document, selection: &mut Selection, side: Side, duration: i32) {
    let Some(active) = document.span(selection.active()) else { return };
    let spans = document.iter().map(|(span, _)| span);
    let span = match side {
        Side::After => {
            let start = active.end;
            let gap = spans.map(|span| span.start).filter(|&next| next >= start).min();
            let end = start.saturating_add(duration);
            Span { start, end: gap.map_or(end, |gap| gap.min(end)) }
        }
        Side::Before => {
            let end = active.start;
            let gap = spans.map(|span| span.end).filter(|&last| last <= end).max();
            Span { start: end.saturating_sub(duration).max(gap.unwrap_or(0)).max(0), end }
        }
    };
    put_new(document, selection, side, span);
}

/// Adds a line next to the active one that starts at `start`.
pub fn insert_at(document: &mut Document, selection: &mut Selection, side: Side, start: i32, duration: i32) {
    put_new(document, selection, side, Span { start, end: start.saturating_add(duration) });
}

fn put_new(document: &mut Document, selection: &mut Selection, side: Side, span: Span) {
    let row = selection.active();
    let style = document.line(row).map_or_else(|| Line::default().style, |line| line.style.clone());
    let row = (row + usize::from(side == Side::After)).min(document.len());
    document.insert(row, [(span, Line { style, ..Line::default() })]);
    *selection = Selection::at(row);
}

/// Copies each block of selected lines to after itself and selects the
/// copies.
pub fn duplicate(document: &mut Document, selection: &mut Selection) {
    copy_blocks(document, selection, |_, copy| copy);
}

/// Copies the selected lines like [`duplicate`] and lets the old ones show
/// until, and the copies from, the start (or the end) of `frame`. The copy of
/// a line that does not show then gets just that frame.
pub fn split_at_frame(document: &mut Document, selection: &mut Selection, side: Side, rate: &Framerate, frame: i32) {
    // The first frame of the copies.
    let next = frame.saturating_add(i32::from(side == Side::After));
    copy_blocks(document, selection, |old, copy| {
        let shown = rate.frame_at(old.start, Rounding::Start)..=rate.frame_at(old.end, Rounding::End);
        if !shown.contains(&frame) {
            return Span { start: rate.time_at(frame, Rounding::Start), end: rate.time_at(frame, Rounding::End) };
        }
        old.end = rate.time_at(next.saturating_sub(1), Rounding::End);
        Span { start: rate.time_at(next, Rounding::Start), ..copy }
    });
}

/// `times` may change the times of a line, and gives those of its copy.
fn copy_blocks(document: &mut Document, selection: &mut Selection, times: impl Fn(&mut Span, Span) -> Span) {
    let mut added = 0;
    let mut blocks = Vec::new();
    let mut new = Vec::new();
    for rows in selection.ranges() {
        let rows = rows.start..rows.end.min(document.len());
        let mut copies = Vec::with_capacity(rows.len());
        for row in rows.clone() {
            let Some((old, line)) = document.span(row).zip(document.line(row)) else { continue };
            let mut span = old;
            copies.push((times(&mut span, old), line.clone()));
            if span != old {
                document.set_span(row, span);
            }
        }
        let start = rows.end + added;
        added += copies.len();
        blocks.push(start..rows.end + added);
        new.push((rows.end, copies));
    }
    document.insert_each(new);
    if let Some(first) = blocks.first().map(|rows| rows.start) {
        *selection = Selection::of(blocks, first);
    }
}

/// Puts lines before the active one and selects them.
pub fn paste(document: &mut Document, selection: &mut Selection, lines: Vec<(Span, Line)>) {
    if !lines.is_empty() {
        let row = selection.active().min(document.len());
        let rows = row..row + lines.len();
        document.insert(row, lines);
        *selection = Selection::of([rows], row);
    }
}

/// Changes only the `fields` of lines to those of `lines`: of the selected
/// lines in turn or, when that is one, of the active line and those after it.
/// Gives how many there was a place for.
pub fn paste_over(document: &mut Document, selection: &Selection, lines: &[(Span, Line)], fields: &[Field]) -> usize {
    let below = [selection.active()..document.len()];
    let rows = if selection.len() < 2 { &below } else { selection.ranges() };
    let mut used = 0;
    for (row, (span, line)) in rows.iter().cloned().flatten().zip(lines) {
        let Some(mut new) = document.span(row) else { break };
        document.update(row, |old| {
            for field in fields {
                match field {
                    Field::Comment => old.comment = line.comment,
                    Field::Layer => old.layer = line.layer,
                    Field::Start => new.start = span.start,
                    Field::End => new.end = span.end,
                    Field::Style => old.style = line.style.clone(),
                    Field::Actor => old.actor = line.actor.clone(),
                    Field::MarginLeft => old.margins[0] = line.margins[0],
                    Field::MarginRight => old.margins[1] = line.margins[1],
                    Field::MarginVertical => old.margins[2] = line.margins[2],
                    Field::Effect => old.effect = line.effect.clone(),
                    Field::Text => old.text = line.text.clone(),
                }
            }
        });
        document.set_span(row, new);
        used += 1;
    }
    used
}

// --- Fewer lines ---

/// Removes the selected lines. The first line after them is the active one
/// then, or the last before them. An empty script gets a new line.
pub fn delete(document: &mut Document, selection: &mut Selection) {
    let Some(first) = selection.ranges().first().map(|rows| rows.start) else { return };
    remove(document, selection.ranges());
    *selection = Selection::at(first.min(document.len() - 1));
}

fn remove(document: &mut Document, rows: &[Range<usize>]) {
    document.remove_each(rows);
    if document.is_empty() {
        document.insert(0, [first_line()]);
    }
}

/// Makes one line of the selected ones, in the place of the first.
pub fn join(document: &mut Document, selection: &mut Selection, how: Join) {
    let Some(first) = selection.ranges().first().map(|rows| rows.start) else { return };
    if selection.len() < 2 {
        return;
    }
    let Some(mut span) = document.span(first) else { return };
    let mut joined = String::new();
    let mut origins = Vec::new();
    let mut accepted = ALL_ACCEPTED;
    let rows = selection.ranges().iter().flat_map(|rows| document.rows(rows.clone()));
    for (n, (part, line)) in rows.enumerate() {
        match how {
            Join::First if n > 0 => {}
            Join::Karaoke => {
                joined += &format!("{{\\k{}}}", (part.end / 10).saturating_sub(part.start / 10));
                joined += &line.text;
            }
            Join::Texts | Join::First => {
                if n > 0 {
                    joined.push(' ');
                }
                joined += &line.text;
            }
        }
        span.end = span.end.max(part.end);
        // The line shows for as long as all of them did, so it has the
        // originals of all.
        origins.push(line.origin.clone());
        accepted &= line.accepted;
    }
    document.set_span(first, span);
    document.update(first, |line| {
        line.text = joined.into();
        line.origin = Origin::joined(&origins);
        line.accepted = whole(accepted);
    });
    let mut rest = selection.ranges().to_vec();
    rest[0].start += 1;
    remove(document, &rest);
    *selection = Selection::at(first);
}

/// What is left of the parts the user accepted when a line gets others.
fn whole(accepted: u32) -> u32 {
    if accepted == ALL_ACCEPTED { ALL_ACCEPTED } else { 0 }
}

/// Without the spaces and line breaks around it.
fn trimmed(mut text: &str) -> &str {
    let blanks = [" ", "\t", "\\n", "\\N", "\\h"];
    while let Some(rest) = blanks.iter().find_map(|blank| text.strip_prefix(blank)) {
        text = rest;
    }
    while let Some(rest) = blanks.iter().find_map(|blank| text.strip_suffix(blank)) {
        text = rest;
    }
    text
}

/// Undoes what some programs do to lines that overlap: three lines `1`,
/// `1 2` and `2` become `1` and `2` with all of their times.
pub fn recombine(document: &mut Document, selection: &mut Selection) {
    struct Part {
        row: usize,
        span: Span,
        text: String,
        origin: Origin,
        gone: bool,
    }
    /// Takes the text of `b` out of `a`, and gives the time of `a` to `b`.
    fn take(parts: &mut [Part], a: usize, b: usize, at_start: bool) -> bool {
        let (from, part) = (&parts[a], &parts[b]);
        let rest = if at_start { from.text.strip_prefix(&part.text) } else { from.text.strip_suffix(&part.text) };
        let Some(rest) = rest.map(|rest| trimmed(rest).to_owned()) else { return false };
        parts[b].span = both(parts[a].span, parts[b].span);
        parts[a].text = rest;
        true
    }
    if selection.len() < 2 {
        return;
    }
    let rows = selection.ranges().iter().cloned().flatten();
    let mut parts: Vec<Part> = rows
        .filter_map(|row| {
            let line = document.line(row)?;
            let (text, origin) = (trimmed(&line.text).to_owned(), line.origin.clone());
            Some(Part { row, span: document.span(row)?, text, origin, gone: false })
        })
        .collect();
    parts.sort_by_key(|part| part.span.start);
    let last = parts.len().saturating_sub(1);
    for n in 0..last {
        if parts[n].text == parts[n + 1].text {
            parts[n + 1].span = both(parts[n].span, parts[n + 1].span);
            parts[n + 1].origin = Origin::joined([&parts[n].origin, &parts[n + 1].origin]);
            parts[n].gone = true;
        } else if parts[n].text.is_empty() {
            parts[n].gone = true;
        } else if n + 1 == last && parts[last].text.is_empty() {
            parts[last].gone = true;
        } else {
            let mut next = n + 1;
            // `1` and `1 2`, `1` and `2 1`, `1 2` and `2`, `2 1` and `2`.
            for (later, at_start) in [(true, true), (true, false), (false, false), (false, true)] {
                while next <= last {
                    let (from, part) = if later { (next, n) } else { (n, next) };
                    if !take(&mut parts, from, part, at_start) {
                        break;
                    }
                    next += 1;
                }
            }
        }
    }
    let active = selection.active();
    let mut gone = Vec::new();
    for part in parts {
        if part.gone {
            gone.push(part.row);
            continue;
        }
        if document.span(part.row) != Some(part.span) {
            document.set_span(part.row, part.span);
        }
        if document.line(part.row).is_some_and(|line| *line.text != part.text || line.origin != part.origin) {
            document.update(part.row, |line| {
                line.text = part.text.into();
                line.origin = part.origin;
            });
        }
    }
    gone.sort_unstable();
    let now = |row: usize| row - gone.partition_point(|&gone| gone < row);
    let left: Vec<usize> =
        selection.ranges().iter().cloned().flatten().filter(|row| gone.binary_search(row).is_err()).map(now).collect();
    let active = if gone.binary_search(&active).is_err() { now(active) } else { left.first().copied().unwrap_or(0) };
    let gone = Selection::of(gone.into_iter().map(|row| row..row + 1), 0);
    remove(document, gone.ranges());
    *selection = Selection::of(left.into_iter().map(|row| row..row + 1), active);
}

fn both(a: Span, b: Span) -> Span {
    Span { start: a.start.min(b.start), end: a.end.max(b.end) }
}

// --- One line into several ---

/// Splits the active line before byte `at` of its text. The first part stays
/// active.
pub fn split(document: &mut Document, selection: &mut Selection, at: usize, times: Times<'_>) {
    let row = selection.active();
    let Some((mut span, mut line)) = document.span(row).zip(document.line(row).cloned()) else { return };
    line.accepted = whole(line.accepted);
    let (first, second) = line.text.split_at(line.text.floor_char_boundary(at));
    let (first, second) = (first.trim_end(), second.trim_start());
    let mut rest = span;
    let cut = match times {
        Times::Keep => None,
        Times::Estimate if first.len() + second.len() == 0 => None,
        Times::Estimate => {
            let share = first.len() as f64 / (first.len() + second.len()) as f64;
            // Files have no finer times.
            Some((f64::from(span.duration()) * share) as i32 / 10 * 10 + span.start)
        }
        Times::Frame(rate, frame) => {
            let shown = [rate.frame_at(span.start, Rounding::Start), rate.frame_at(span.end, Rounding::End)];
            Some(rate.time_at(frame.min(shown[1]).max(shown[0]), Rounding::End))
        }
    };
    if let Some(cut) = cut {
        span.end = cut;
        rest.start = cut;
    }
    document.insert(row + 1, [(rest, Line { text: second.into(), ..line.clone() })]);
    document.set_span(row, span);
    document.update(row, |old| *old = Line { text: first.into(), kept: old.kept.take(), ..line });
    *selection = Selection::at(row);
}

/// Makes a line of every syllable of the selected lines that have `\k` tags,
/// and selects those.
pub fn split_karaoke(document: &mut Document, selection: &mut Selection) {
    let mut added = 0;
    let mut made = Vec::new();
    let mut parts = Vec::new();
    for row in selection.ranges().iter().cloned().flatten() {
        let Some((span, line)) = document.span(row).zip(document.line(row).cloned()) else { break };
        let syllables = syllables(span, &line.text);
        if syllables.len() < 2 {
            continue;
        }
        let accepted = whole(line.accepted);
        let mut new =
            syllables.into_iter().map(|(span, text)| (span, Line { text: text.into(), accepted, ..line.clone() }));
        if let Some((span, line)) = new.next() {
            document.set_span(row, span);
            document.update(row, |old| *old = line);
        }
        let new: Vec<_> = new.collect();
        let first = row + added;
        added += new.len();
        made.push(first..row + 1 + added);
        parts.push((row + 1, new));
    }
    document.insert_each(parts);
    if let Some(first) = made.first().map(|rows| rows.start) {
        *selection = Selection::of(made, first);
    }
}

/// The parts of a line between its `\k` tags, with their other tags.
fn syllables(line: Span, text: &str) -> Vec<(Span, String)> {
    let mut done: Vec<(Span, String)> = Vec::new();
    let mut now = (Span { start: line.start, end: line.start }, String::new());
    // Whether the syllable has text and not only tags.
    let mut heard = false;
    for block in blocks(text) {
        match block {
            Block::Text(text) => {
                now.1 += text;
                heard = true;
            }
            Block::Comment(text) | Block::Drawing(text) => now.1 += text,
            Block::Tags(tags) => {
                let mut open = false;
                for tag in tags {
                    if tag.name.starts_with(['k', 'K']) {
                        if std::mem::take(&mut open) {
                            now.1.push('}');
                        }
                        let start = now.0.end;
                        if now.0.duration() > 0 || heard {
                            done.push(std::mem::take(&mut now));
                            heard = false;
                        }
                        now.0 = Span { start, end: start.saturating_add(tag.number().max(0).saturating_mul(10)) };
                    } else {
                        if !std::mem::replace(&mut open, true) {
                            now.1.push('{');
                        }
                        now.1 += tag.raw;
                    }
                }
                if open {
                    now.1.push('}');
                }
            }
        }
    }
    // The last one lasts as long as the line, and none longer.
    now.0.end = now.0.end.max(line.end);
    done.push(now);
    for (span, _) in &mut done {
        *span = Span { start: span.start.min(line.end), end: span.end.min(line.end) };
    }
    done
}

// --- Other places ---

/// Sorts all lines or, with `only_selected`, each block of selected ones.
/// Lines that are alike in this keep their order. The selection goes with
/// its lines.
pub fn sort(document: &mut Document, selection: &mut Selection, by: SortBy, only_selected: bool) {
    let all = [0..document.len()];
    let blocks = if only_selected { selection.ranges() } else { &all };
    let Some((first, last)) = blocks.first().zip(blocks.last()) else { return };
    let first = first.start;
    let lines: Vec<(Span, &Line)> = document.rows(first..last.end).collect();
    let mut order: Vec<usize> = (0..lines.len()).collect();
    for rows in blocks {
        let order = &mut order[rows.start - first..rows.end - first];
        match by {
            SortBy::Start => order.sort_by_key(|&row| lines[row].0.start),
            SortBy::End => order.sort_by_key(|&row| lines[row].0.end),
            SortBy::Style => order.sort_by_key(|&row| &*lines[row].1.style),
            SortBy::Actor => order.sort_by_key(|&row| &*lines[row].1.actor),
            SortBy::Effect => order.sort_by_key(|&row| &*lines[row].1.effect),
            SortBy::Layer => order.sort_by_key(|&row| lines[row].1.layer),
        }
    }
    rearrange(document, selection, first, &order);
}

/// Moves the selected lines past the line above or below them. Those already
/// at the end stay.
pub fn shift_rows(document: &mut Document, selection: &mut Selection, side: Side) {
    let ranges = selection.ranges();
    let Some((first, last)) = ranges.first().zip(ranges.last()) else { return };
    let from = first.start.saturating_sub(1);
    let to = (last.end + 1).min(document.len());
    let mut order: Vec<usize> = (0..to.saturating_sub(from)).collect();
    let chosen = |row: usize| selection.contains(from + row);
    match side {
        Side::Before => {
            for at in 1..order.len() {
                if chosen(order[at]) && !chosen(order[at - 1]) {
                    order.swap(at, at - 1);
                }
            }
        }
        Side::After => {
            for at in (1..order.len()).rev() {
                if chosen(order[at - 1]) && !chosen(order[at]) {
                    order.swap(at, at - 1);
                }
            }
        }
    }
    rearrange(document, selection, from, &order);
}

/// Two selected lines change places.
pub fn swap(document: &mut Document, selection: &mut Selection) {
    let rows: Vec<usize> = selection.ranges().iter().cloned().flatten().take(3).collect();
    let [a, b] = rows[..] else { return };
    let mut order: Vec<usize> = (0..=b - a).collect();
    order.swap(0, b - a);
    rearrange(document, selection, a, &order);
}

fn rearrange(document: &mut Document, selection: &mut Selection, first: usize, order: &[usize]) {
    document.rearrange(first, order);
    let changed = first..first + order.len();
    let mut active = selection.active();
    if let Some(place) = order.iter().position(|&was| first + was == active) {
        active = first + place;
    }
    let outside = selection
        .ranges()
        .iter()
        .flat_map(|rows| [rows.start..rows.end.min(changed.start), rows.start.max(changed.end)..rows.end]);
    let inside = order.iter().enumerate().filter(|(_, was)| selection.contains(first + **was));
    let rows: Vec<_> = outside.chain(inside.map(|(row, _)| first + row..first + row + 1)).collect();
    *selection = Selection::of(rows, active);
}
