// Copyright 2026 KaniSub contributors
// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//
// Ported from Aegisub src/command/time.cpp, src/command/subtitle.cpp and
// src/command/video.cpp (commit b8896988).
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

//! Frames that decoding can start at, which are where scenes begin, and what
//! shows in a frame.

use std::ops::Range;

use crate::{
    document::{Document, Span},
    selection::Selection,
    timecodes::{Framerate, Rounding},
};

/// The first keyframe after `frame`, else the last frame of the video.
pub fn next_key(keys: &[i32], frame: i32, last: i32) -> i32 {
    keys.get(keys.partition_point(|key| *key <= frame)).map_or(last, |key| (*key).min(last))
}

/// The last keyframe before `frame`, else the first there is.
pub fn previous_key(keys: &[i32], frame: i32) -> i32 {
    let before = keys.partition_point(|key| *key < frame);
    keys.get(before.saturating_sub(1)).copied().unwrap_or(0)
}

/// The frames between the keyframes around `frame`, in a video of `count`.
pub fn scene(keys: &[i32], frame: i32, count: i32) -> Range<i32> {
    let next = keys.partition_point(|key| *key <= frame);
    let from = next.checked_sub(1).map_or(0, |before| keys[before]);
    let until = keys.get(next).copied().unwrap_or(count);
    // A file of keyframes can go on after the video ends.
    from..until.max(from + 1)
}

/// The times of a line that shows in exactly these frames.
pub fn span_of(rate: &Framerate, frames: Range<i32>) -> Span {
    let start = rate.time_at(frames.start, Rounding::Start).max(0);
    Span { start, end: rate.time_at(frames.end - 1, Rounding::End).max(start) }
}

/// The lines that show in `frame`, comments too as in Aegisub. The first of
/// them becomes the active one.
pub fn visible(document: &Document, rate: &Framerate, frame: i32) -> Option<Selection> {
    let time = rate.time_at(frame, Rounding::Exact);
    let shows = |row: &usize| {
        document.span(*row).is_some_and(|span| {
            rate.frame_at(span.start, Rounding::Start) <= frame && frame <= rate.frame_at(span.end, Rounding::End)
        })
    };
    let rows: Vec<usize> = document.rows_within(time, time).into_iter().filter(shows).collect();
    let first = *rows.first()?;
    Some(Selection::of(rows.into_iter().map(|row| row..row + 1), first))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Line;

    #[test]
    fn keys_are_found_on_both_sides() {
        let keys = [0, 10, 25];
        assert_eq!([0, 9, 10, 25, 40].map(|frame| next_key(&keys, frame, 40)), [10, 10, 25, 40, 40]);
        assert_eq!([0, 1, 10, 11, 40].map(|frame| previous_key(&keys, frame)), [0, 0, 0, 10, 25]);
        assert_eq!((next_key(&[], 5, 40), previous_key(&[], 5)), (40, 0));
        // Without one at the start Aegisub stays at the first.
        assert_eq!(previous_key(&[10], 5), 10);
    }

    #[test]
    fn a_scene_goes_from_one_key_to_the_next() {
        let keys = [5, 10, 25];
        let scenes = [0, 5, 9, 10, 25, 39].map(|frame| scene(&keys, frame, 40));
        assert_eq!(scenes, [0..5, 5..10, 5..10, 10..25, 25..40, 25..40]);
        assert_eq!(scene(&[0, 90], 95, 40), 90..91);
    }

    #[test]
    fn what_shows_in_a_frame_is_chosen() {
        // Frames at 0, 40, 100, 200 and 300 ms.
        let rate = Framerate::from_times(vec![0, 40, 100, 200, 300]).unwrap();
        for frame in 0..5 {
            let mut document = Document::default();
            let line = |frames| (span_of(&rate, frames), Line::default());
            document.insert(0, [line(0..frame.max(1)), line(frame..frame + 1), line(frame + 1..frame + 2)]);
            document.insert(3, [line(0..frame + 1)]);
            let chosen = visible(&document, &rate, frame).unwrap();
            let expected = if frame == 0 { vec![0..2, 3..4] } else { vec![1..2, 3..4] };
            assert_eq!((chosen.ranges(), chosen.active()), (&expected[..], expected[0].start), "{frame}");
        }
        assert_eq!(visible(&Document::default(), &rate, 0), None);
    }
}
