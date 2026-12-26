// Copyright 2026 KaniSub contributors
// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//
// Ported from Aegisub src/audio_timing_dialogue.cpp (commit b8896988).
// Copyright (c) 2010, Niels Martin Hansen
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

//! Setting when lines start and end by their marks on a sound: which
//! marks a press takes hold of, what they stop at, and what waits to be put in
//! the script.

use crate::{Document, Selection, Span};

/// Two marks, either of which may be the start: dragging one past the other
/// swaps what they are, not which one is held.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Timed {
    row: usize,
    marks: [i32; 2],
    /// Which of the two is the start.
    start: usize,
    /// The times in the script.
    base: Span,
    changed: bool,
}

impl Timed {
    fn new(row: usize, base: Span) -> Self {
        let mut line = Timed { row, marks: [base.start, base.end], start: 0, base, changed: false };
        line.order();
        line
    }

    fn span(&self) -> Span {
        Span { start: self.marks[self.start], end: self.marks[1 - self.start] }
    }

    fn order(&mut self) {
        if self.marks[1 - self.start] < self.marks[self.start] {
            self.start = 1 - self.start;
        }
    }
}

/// A mark: of which of [`Timing::lines`], and which of its two.
type Mark = (usize, usize);

/// Which end of a line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    Start,
    End,
}

/// Which lines other than the selected ones can be seen, and stopped at.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Others {
    None,
    Previous,
    Neighbours,
    #[default]
    All,
}

impl Others {
    pub const EACH: [Others; 4] = [Others::None, Others::Previous, Others::Neighbours, Others::All];

    /// Those of `document` with any part in `from..=until`, but comments.
    pub fn within(self, document: &Document, active: usize, from: i32, until: i32) -> Vec<(usize, Span)> {
        let is_line = |row: &usize| document.line(*row).is_some_and(|line| !line.comment);
        let rows = match self {
            Others::None => Vec::new(),
            Others::Previous => (0..active).rev().find(is_line).into_iter().collect(),
            Others::Neighbours => {
                let next = (active + 1..document.len()).find(is_line);
                (0..active).rev().find(is_line).into_iter().chain(next).collect()
            }
            Others::All => {
                let mut rows = document.rows_within(from, until);
                rows.retain(|row| *row != active && is_line(row));
                rows
            }
        };
        rows.into_iter().filter_map(|row| Some((row, document.span(row)?))).collect()
    }
}

/// What a press or a drag happens among.
#[derive(Clone, Copy)]
pub struct Around<'a> {
    pub document: &'a Document,
    pub others: Others,
    /// Times that marks also stop at: the edges of the shown picture,
    /// keyframes.
    pub stops: &'a [i32],
    /// How near a mark a press takes hold of it, in milliseconds.
    pub grip: i32,
    /// How near another mark one stops at it; 0 lets it pass.
    pub snap: i32,
}

/// The marks of the active line and the other selected ones. They follow the
/// pointer and the keys at once; the script has them after a commit.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Timing {
    /// The active line, the other selected ones, then what a press with Ctrl
    /// took along.
    lines: Vec<Timed>,
    selected: usize,
    held: Vec<Mark>,
    /// Where the pointer was when everything is moved by as much as it does.
    from: Option<i32>,
}

impl Timing {
    /// Follows what became active, selected or changed. What waits is kept
    /// while the script says the same about its lines as before.
    pub fn follow(&mut self, document: &Document, selection: &Selection) {
        let row = selection.active();
        let Some(base) = document.span(row) else {
            *self = Timing::default();
            return;
        };
        let active = match self.lines.first() {
            Some(line) if line.row == row && line.base == base => *line,
            // A line nobody timed yet is given the times of the one before.
            Some(line) if line.row != row && base.end == 0 => Timed { row, base, changed: true, ..*line },
            _ => Timed::new(row, base),
        };
        let is_same = self.lines.first() == Some(&active);
        let was = std::mem::take(&mut self.lines);
        self.lines.push(active);
        let mut before = was.get(1..=self.selected).unwrap_or_default().iter().peekable();
        for row in selection.ranges().iter().cloned().flatten().filter(|r| *r != row) {
            let Some(base) = document.span(row) else { continue };
            while before.next_if(|line| line.row < row).is_some() {}
            let kept = before.next_if(|line| is_same && line.row == row && line.base == base);
            self.lines.push(kept.copied().unwrap_or_else(|| Timed::new(row, base)));
        }
        let selected = self.lines.len() - 1;
        if is_same {
            // Those taken along wait too, unless they are selected now.
            let taken = was.iter().skip(self.selected + 1);
            let still = |line: &&Timed| document.span(line.row) == Some(line.base) && !selection.contains(line.row);
            self.lines.extend(taken.filter(still));
        }
        if was != self.lines {
            self.held.clear();
        }
        self.selected = selected;
    }

    /// The active line.
    pub fn active(&self) -> Option<(usize, Span)> {
        self.lines.first().map(|line| (line.row, line.span()))
    }

    /// The other selected lines.
    pub fn selected(&self) -> impl Iterator<Item = (usize, Span)> {
        self.lines.iter().skip(1).take(self.selected).map(|line| (line.row, line.span()))
    }

    /// Lines that are not selected but were moved together with one that is.
    pub fn taken(&self) -> impl Iterator<Item = (usize, Span)> {
        self.lines.iter().skip(1 + self.selected).map(|line| (line.row, line.span()))
    }

    /// Whether anything waits to be put in the script.
    pub fn waits(&self) -> bool {
        self.lines.iter().any(|line| line.changed)
    }

    /// What waits, which then is in the script.
    pub fn commit(&mut self) -> Vec<(usize, Span)> {
        let mut changes = Vec::new();
        for line in self.lines.iter_mut().filter(|line| line.changed) {
            // Not made anew: a mark being dragged past the other stays held.
            line.changed = false;
            line.base = line.span();
            changes.push((line.row, line.base));
        }
        changes
    }

    /// Whether a press at `ms` takes hold of a mark rather than setting one.
    pub fn is_near(&self, ms: i32, grip: i32) -> bool {
        self.lines.first().is_some_and(|line| line.marks.iter().any(|mark| mark.abs_diff(ms) <= grip.unsigned_abs()))
    }

    /// Where what is being dragged is.
    pub fn held(&self) -> Option<i32> {
        self.held.first().map(|(line, mark)| self.lines[*line].marks[*mark])
    }

    /// One end of the active line and of all other selected ones.
    fn all(&self, end: End) -> Vec<Mark> {
        let mark = |line: &Timed| if end == End::Start { line.start } else { 1 - line.start };
        self.lines.iter().take(1 + self.selected).enumerate().map(|(at, line)| (at, mark(line))).collect()
    }

    /// The left button: sets the start there, and the end where it is let go;
    /// on a mark, takes hold of that one. With `along` it takes every mark at
    /// the same time, of any line; with `whole` the selected lines as they are.
    pub fn press(&mut self, ms: i32, along: bool, whole: bool, around: Around) {
        self.release();
        let Some(active) = self.lines.first().copied() else { return };
        if whole {
            self.from = Some(ms);
            self.held = [self.all(End::Start), self.all(End::End)].concat();
            return;
        }
        let Span { start, end } = active.span();
        let (to_start, to_end) = (start.abs_diff(ms), end.abs_diff(ms));
        if to_start.min(to_end) > around.grip.unsigned_abs() {
            let starts = self.all(End::Start);
            self.held = self.all(End::End);
            self.place(&starts, ms, around);
            return;
        }
        let is_start = to_start <= to_end;
        self.held = vec![(0, if is_start { active.start } else { 1 - active.start })];
        if along {
            self.take_along(if is_start { start } else { end }, around);
        }
        if is_start {
            self.drag(ms, around);
        }
    }

    /// Holds every mark at `ms`.
    fn take_along(&mut self, ms: i32, around: Around) {
        let known: Vec<usize> = self.lines.iter().map(|line| line.row).collect();
        let more = around.others.within(around.document, known[0], ms, ms);
        self.lines.extend(more.into_iter().filter(|(row, _)| !known.contains(row)).map(|(r, s)| Timed::new(r, s)));
        for (at, line) in self.lines.iter().enumerate() {
            for (mark, _) in line.marks.iter().enumerate().filter(|(_, at)| **at == ms) {
                if !self.held.contains(&(at, mark)) {
                    self.held.push((at, mark));
                }
            }
        }
    }

    /// The right button: sets the end there and keeps hold of it.
    pub fn press_end(&mut self, ms: i32, around: Around) {
        self.release();
        self.held = self.all(End::End);
        self.drag(ms, around);
    }

    /// Moves what is held to `ms`.
    pub fn drag(&mut self, ms: i32, around: Around) {
        let held = std::mem::take(&mut self.held);
        self.place(&held, ms, around);
        self.held = held;
    }

    pub fn release(&mut self) {
        self.held.clear();
        self.from = None;
    }

    fn place(&mut self, marks: &[Mark], ms: i32, around: Around) {
        let first = marks.iter().map(|(line, mark)| self.lines[*line].marks[*mark]).min().unwrap_or(0);
        // Moved whole, lines stop at zero together and keep their lengths.
        let by = self.from.map(|from| (ms - from).max(-first));
        for (line, mark) in marks {
            let line = &mut self.lines[*line];
            line.marks[*mark] = by.map_or(ms.max(0), |by| line.marks[*mark] + by);
            line.changed = true;
        }
        let snapped = self.snap(marks, around).max(by.map_or(i32::MIN, |by| -first - by));
        for (line, mark) in marks {
            let line = &mut self.lines[*line];
            line.marks[*mark] += snapped;
            line.order();
        }
        if let Some(from) = &mut self.from {
            *from += by.unwrap_or(0) + snapped;
        }
    }

    /// How far `marks` go to stop at the nearest one that is not moving.
    fn snap(&self, marks: &[Mark], around: Around) -> i32 {
        if around.snap <= 0 || marks.is_empty() {
            return 0;
        }
        let mut places: Vec<i32> = marks.iter().map(|(line, mark)| self.lines[*line].marks[*mark]).collect();
        places.sort_unstable();
        places.dedup();
        let (from, until) = (places[0] - around.snap, places[places.len() - 1] + around.snap);
        let is_moving = |row: usize| self.lines.iter().any(|line| line.row == row);
        let others = around.others.within(around.document, self.lines[0].row, from, until);
        let mut stops: Vec<i32> = others
            .into_iter()
            .filter(|(row, _)| !is_moving(*row))
            .flat_map(|(_, span)| [span.start, span.end])
            .chain(around.stops.iter().copied())
            .collect();
        for (at, line) in self.lines.iter().enumerate() {
            stops.extend((0..2).filter(|mark| !marks.contains(&(at, *mark))).map(|mark| line.marks[mark]));
        }
        stops.sort_unstable();
        let nearest = |place: &i32| {
            let after = stops.partition_point(|stop| stop < place);
            let beside = [after.checked_sub(1), Some(after)];
            beside
                .into_iter()
                .flatten()
                .filter_map(|at| stops.get(at))
                .map(|stop| stop - place)
                .min_by_key(|by| by.abs())
        };
        let by = places.iter().filter_map(nearest).min_by_key(|by| by.abs()).unwrap_or(0);
        if by.abs() > around.snap { 0 } else { by }
    }

    /// Puts one end of the active line at `ms`, as the keys do.
    pub fn set(&mut self, end: End, ms: i32) {
        self.release();
        if let Some(line) = self.lines.first_mut() {
            let mark = if end == End::Start { line.start } else { 1 - line.start };
            line.marks[mark] = ms.max(0);
            line.changed = true;
            line.order();
        }
    }

    /// Moves one end of the active line, no further than to the other one.
    pub fn nudge(&mut self, end: End, by: i32) {
        if let Some((_, span)) = self.active() {
            match end {
                End::Start => self.set(End::Start, (span.start + by).min(span.end)),
                End::End => self.set(End::End, (span.end + by).max(span.start)),
            }
        }
    }

    /// Gives the active line these times, to be committed.
    pub fn give(&mut self, span: Span) {
        self.release();
        if let Some(line) = self.lines.first_mut() {
            *line = Timed { base: line.base, changed: true, ..Timed::new(line.row, span) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Line;

    fn document(spans: &[(i32, i32)]) -> Document {
        spans.iter().map(|&(start, end)| (Span { start, end }, Line::default())).collect()
    }

    fn timing(document: &Document, selection: &Selection) -> Timing {
        let mut timing = Timing::default();
        timing.follow(document, selection);
        timing
    }

    fn around(document: &Document) -> Around<'_> {
        Around { document, others: Others::All, stops: &[], grip: 100, snap: 50 }
    }

    fn span(timing: &Timing) -> (i32, i32) {
        let (_, span) = timing.active().unwrap();
        (span.start, span.end)
    }

    #[test]
    fn the_left_button_sets_the_start_and_then_drags_the_end() {
        let document = document(&[(1000, 2000)]);
        let mut timing = timing(&document, &Selection::at(0));
        timing.press(5000, false, false, around(&document));
        // Past the end, which now is the start.
        assert_eq!(span(&timing), (2000, 5000));
        timing.drag(7000, around(&document));
        assert_eq!(span(&timing), (5000, 7000));
        timing.drag(4000, around(&document));
        assert_eq!(span(&timing), (4000, 5000));
        timing.release();
        assert_eq!(timing.commit(), [(0, Span { start: 4000, end: 5000 })]);
        assert!(!timing.waits());
    }

    #[test]
    fn near_a_mark_that_mark_is_held() {
        let document = document(&[(1000, 2000)]);
        let mut timing = timing(&document, &Selection::at(0));
        timing.press(1980, false, false, around(&document));
        // The end waits for the drag, the start goes to the pointer.
        assert_eq!(span(&timing), (1000, 2000));
        timing.drag(2500, around(&document));
        assert_eq!(span(&timing), (1000, 2500));
        timing.press(1060, false, false, around(&document));
        assert_eq!(span(&timing), (1060, 2500));
        assert!(timing.is_near(2400, 100) && !timing.is_near(2300, 100));
    }

    #[test]
    fn the_right_button_sets_the_end() {
        let document = document(&[(1000, 2000)]);
        let mut timing = timing(&document, &Selection::at(0));
        timing.press_end(3000, around(&document));
        assert_eq!(span(&timing), (1000, 3000));
        timing.drag(500, around(&document));
        assert_eq!(span(&timing), (500, 1000));
        timing.drag(-20, around(&document));
        assert_eq!(span(&timing), (0, 1000));
    }

    #[test]
    fn marks_stop_at_other_lines_and_at_the_picture() {
        let document = document(&[(1000, 2000), (3000, 4000)]);
        let mut timing = timing(&document, &Selection::at(0));
        timing.press_end(3040, around(&document));
        assert_eq!(span(&timing), (1000, 3000));
        timing.drag(3051, around(&document));
        assert_eq!(span(&timing), (1000, 3051));
        timing.drag(3040, Around { snap: 0, ..around(&document) });
        assert_eq!(span(&timing), (1000, 3040));
        timing.drag(5020, Around { stops: &[5000], ..around(&document) });
        assert_eq!(span(&timing), (1000, 5000));
        timing.drag(3040, Around { others: Others::None, ..around(&document) });
        assert_eq!(span(&timing), (1000, 3040));
        // A line cannot be made empty by the pull of its own start.
        timing.drag(1049, around(&document));
        assert_eq!(span(&timing), (1000, 1000));
    }

    #[test]
    fn selected_lines_are_set_together_and_moved_whole() {
        let document = document(&[(100, 200), (300, 500), (9000, 9500)]);
        let mut selection = Selection::at(0);
        selection.extend_to(1);
        let mut timing = timing(&document, &selection);
        let active = timing.active().unwrap().0;
        assert_eq!(timing.selected().count(), 1);
        timing.press(1000, false, true, around(&document));
        timing.drag(900, around(&document));
        let mut spans = timing.commit();
        spans.sort_by_key(|(row, _)| *row);
        assert_eq!(spans, [(0, Span { start: 0, end: 100 }), (1, Span { start: 200, end: 400 })]);
        // Not past the beginning, and the lines keep their lengths.
        timing.drag(700, around(&document));
        assert_eq!(timing.active().unwrap().1.start.min(timing.selected().next().unwrap().1.start), 0);
        timing.drag(1000, around(&document));
        let mut spans = timing.commit();
        spans.sort_by_key(|(row, _)| *row);
        assert_eq!(spans, [(0, Span { start: 100, end: 200 }), (1, Span { start: 300, end: 500 })]);
        timing.press(6000, false, false, around(&document));
        timing.drag(7000, around(&document));
        assert_eq!(timing.active().unwrap(), (active, Span { start: 6000, end: 7000 }));
        assert_eq!(timing.selected().next().unwrap().1, Span { start: 6000, end: 7000 });
    }

    #[test]
    fn ctrl_takes_marks_at_the_same_time_along() {
        let mut document = document(&[(1000, 2000), (2000, 3000), (2000, 2500)]);
        let mut timing = timing(&document, &Selection::at(0));
        timing.press(2010, true, false, around(&document));
        timing.drag(2200, around(&document));
        let changes = timing.commit();
        let want = [(0, (1000, 2200)), (1, (2200, 3000)), (2, (2200, 2500))];
        assert_eq!(changes, want.map(|(row, (start, end))| (row, Span { start, end })));
        for (row, span) in changes {
            document.set_span(row, span);
        }
        timing.follow(&document, &Selection::at(0));
        assert_eq!(timing.held(), Some(2200));
    }

    #[test]
    fn what_waits_goes_with_the_line_but_not_with_other_edits() {
        let mut document = document(&[(1000, 2000), (3000, 4000), (0, 0)]);
        let mut timing = timing(&document, &Selection::at(0));
        timing.nudge(End::End, 10);
        document.update(0, |line| line.text = "typed".into());
        timing.follow(&document, &Selection::at(0));
        assert_eq!(span(&timing), (1000, 2010));
        assert!(timing.waits());
        document.set_span(0, Span { start: 1500, end: 2000 });
        timing.follow(&document, &Selection::at(0));
        assert_eq!(span(&timing), (1500, 2000));
        timing.nudge(End::Start, -100);
        timing.follow(&document, &Selection::at(1));
        assert_eq!(span(&timing), (3000, 4000));
        assert!(!timing.waits());
        // One without times takes those showing.
        timing.follow(&document, &Selection::at(2));
        assert_eq!(span(&timing), (3000, 4000));
        assert!(timing.waits());
    }

    #[test]
    fn keys_do_not_turn_a_line_around() {
        let document = document(&[(1000, 1020)]);
        let mut timing = timing(&document, &Selection::at(0));
        timing.nudge(End::End, -50);
        assert_eq!(span(&timing), (1000, 1000));
        timing.nudge(End::Start, 50);
        assert_eq!(span(&timing), (1000, 1000));
        timing.set(End::Start, -100);
        assert_eq!(span(&timing), (0, 1000));
        timing.give(Span { start: 5000, end: 8000 });
        assert_eq!(span(&timing), (5000, 8000));
    }

    #[test]
    fn only_the_wanted_lines_are_around() {
        let mut document = document(&[(0, 100), (100, 200), (200, 300), (300, 400)]);
        document.update(1, |line| line.comment = true);
        let rows = |others: Others, from, until| {
            others.within(&document, 2, from, until).into_iter().map(|(row, _)| row).collect::<Vec<_>>()
        };
        assert_eq!(rows(Others::All, 0, 1000), [0, 3]);
        assert_eq!(rows(Others::All, 350, 1000), [3]);
        assert_eq!(rows(Others::Previous, 0, 1000), [0]);
        assert_eq!(rows(Others::Neighbours, 0, 1000), [0, 3]);
        assert!(rows(Others::None, 0, 1000).is_empty());
    }
}
