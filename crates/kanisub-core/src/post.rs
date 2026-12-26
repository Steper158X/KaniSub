// Copyright 2026 KaniSub contributors
// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//
// Ported from Aegisub src/dialog_timing_processor.cpp (commit b8896988).
// Copyright (c) 2006, Rodrigo Braz Monteiro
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

//! The timing post-processor: once the lines are timed roughly, it gives them
//! room before and after, closes small gaps and ends them where scenes do.

use std::{cmp::Reverse, collections::BinaryHeap};

use crate::{
    document::{Document, Line, Span},
    timecodes::{Framerate, Rounding},
};

/// Lines that nearly touch.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Adjacent {
    /// In milliseconds, the widest gap and the longest overlap that close.
    pub gap: i32,
    pub overlap: i32,
    /// Where in the gap the two meet: 0 where the first one ended, 1 where
    /// the second one started.
    pub bias: f64,
}

/// How far, in milliseconds, a time goes to a scene that begins before or
/// after it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Snap {
    pub start_before: i32,
    pub start_after: i32,
    pub end_before: i32,
    pub end_after: i32,
}

/// What to do; `None` leaves that out.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Post {
    pub lead_in: Option<i32>,
    pub lead_out: Option<i32>,
    pub adjacent: Option<Adjacent>,
    pub snap: Option<Snap>,
}

impl Default for Post {
    /// Until the user chooses.
    fn default() -> Self {
        Post {
            lead_in: Some(100),
            lead_out: Some(350),
            adjacent: Some(Adjacent { gap: 300, overlap: 50, bias: 0.9 }),
            snap: Some(Snap { start_before: 200, start_after: 150, end_before: 200, end_after: 250 }),
        }
    }
}

/// Where scenes begin in a video, in order, and when its frames are.
#[derive(Clone, Copy)]
pub struct Scenes<'a> {
    pub keys: &'a [i32],
    pub rate: &'a Framerate,
    /// The last frame of the video that is open, where the last scene ends.
    pub last: Option<i32>,
}

/// This row ends before it starts: nothing was done.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Backwards(pub usize);

/// Times go into the file to a hundredth of a second, though those of frames
/// are known to the millisecond.
pub(crate) fn hundredths(ms: i32) -> i32 {
    ms.max(0).saturating_add(5) / 10 * 10
}

/// The rows whose times are to be others, with those. Comments stay as they
/// are, and so do the lines that `takes` refuses.
pub fn process(
    document: &Document,
    post: &Post,
    scenes: Option<Scenes>,
    takes: impl Fn(usize, &Line) -> bool,
) -> Result<Vec<(usize, Span)>, Backwards> {
    let mut rows = Vec::new();
    let mut spans = Vec::new();
    for (row, (span, line)) in document.iter().enumerate() {
        if !line.comment && takes(row, line) {
            let span = Span { start: hundredths(span.start), end: hundredths(span.end) };
            if span.start > span.end {
                return Err(Backwards(row));
            }
            rows.push((span.start, row));
            spans.push(span);
        }
    }
    let mut order: Vec<usize> = (0..rows.len()).collect();
    order.sort_by_key(|&at| rows[at].0);
    let mut sorted: Vec<Span> = order.iter().map(|&at| spans[at]).collect();

    if let Some(lead) = post.lead_in.filter(|lead| *lead > 0) {
        start_earlier(&mut sorted, lead);
    }
    if let Some(lead) = post.lead_out.filter(|lead| *lead > 0) {
        end_later(&mut sorted, lead);
    }
    if let Some(Adjacent { gap, overlap, bias }) = post.adjacent {
        for at in 1..sorted.len() {
            let before = sorted[at - 1].end;
            let apart = sorted[at].start - before;
            if (-overlap..0).contains(&apart) || (1..=gap).contains(&apart) {
                let place = hundredths(before + (f64::from(apart) * bias) as i32);
                sorted[at - 1].end = place;
                sorted[at].start = place;
            }
        }
    }
    let mut exact = sorted.clone();
    if let Some((snap, scenes)) = post.snap.zip(scenes) {
        let mut keys = scenes.keys.to_vec();
        keys.extend(scenes.last);
        if !keys.is_empty() {
            exact.iter_mut().for_each(|span| to_scenes(span, snap, &keys, scenes.rate));
        }
    }

    let mut changes: Vec<(usize, Span)> = Vec::new();
    for (&at, new) in order.iter().zip(exact) {
        let row = rows[at].1;
        let old = document.span(row).unwrap_or_default();
        // A time that stays keeps its milliseconds.
        let kept = |old: i32, new: i32| if hundredths(old) == hundredths(new) { old } else { new };
        let new = Span { start: kept(old.start, new.start), end: kept(old.end, new.end) };
        if new != old {
            changes.push((row, new));
        }
    }
    changes.sort_unstable_by_key(|change| change.0);
    Ok(changes)
}

/// Each starts up to `lead` earlier, but not in a line it did not overlap.
fn start_earlier(sorted: &mut [Span], lead: i32) {
    // The ends of the lines before that still show when the next one starts,
    // and the last one of the others. A line that ended before one starts
    // ended before all that follow.
    let mut showing = BinaryHeap::new();
    let mut ended = 0;
    for span in sorted {
        while let Some(&Reverse(end)) = showing.peek()
            && end <= span.start
        {
            ended = ended.max(end);
            showing.pop();
        }
        showing.push(Reverse(span.end));
        span.start = hundredths((span.start - lead).max(ended));
    }
}

/// Each ends up to `lead` later, but not in a line it did not overlap.
fn end_later(sorted: &mut [Span], lead: i32) {
    // Whether a line after it starts when it does and is over at once.
    let mut is_cut = vec![false; sorted.len()];
    for at in (0..sorted.len().saturating_sub(1)).rev() {
        let (this, next) = (sorted[at], sorted[at + 1]);
        is_cut[at] = next.start == this.start && (next.end <= next.start || is_cut[at + 1]);
    }
    for at in 0..sorted.len() {
        let span = sorted[at];
        let free = span.end.max(span.start + 1);
        let next = at + 1 + sorted[at + 1..].partition_point(|other| other.start < free);
        let mut end = span.end + lead;
        if let Some(next) = sorted.get(next) {
            end = end.min(next.start);
        }
        if is_cut[at] {
            end = end.min(span.start);
        }
        sorted[at].end = hundredths(end);
    }
}

/// The keyframe nearest to `frame`; of two as near, the one before.
fn nearest(keys: &[i32], frame: i32) -> i32 {
    let after = keys.partition_point(|key| *key <= frame);
    match (after.checked_sub(1).map(|before| keys[before]), keys.get(after)) {
        (Some(before), Some(&after)) if after - frame < frame - before => after,
        (Some(before), _) => before,
        (None, after) => after.copied().unwrap_or(frame),
    }
}

fn to_scenes(span: &mut Span, snap: Snap, keys: &[i32], rate: &Framerate) {
    let place = |ms: i32, of: Rounding, past: i32, before: i32, after: i32| {
        let frame = rate.frame_at(ms, of);
        let key = nearest(keys, frame) - past;
        let time = rate.time_at(key, of);
        let is_near = (key > frame && time - ms <= before) || (key < frame && ms - time <= after);
        is_near.then_some(time.max(0))
    };
    let start = place(span.start, Rounding::Start, 0, snap.start_before, snap.start_after);
    // A line ends with the last frame of the scene.
    let end = place(span.end, Rounding::End, 1, snap.end_before, snap.end_after);
    span.start = start.unwrap_or(span.start);
    span.end = end.unwrap_or(span.end);
}

/// Gives the rows of [`process`] their times.
pub fn apply(document: &mut Document, changes: &[(usize, Span)]) {
    for (row, span) in changes {
        document.set_span(*row, *span);
    }
}
