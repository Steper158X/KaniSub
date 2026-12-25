//! Shifting lines in time, by milliseconds or by frames of the video.

use std::ops::Range;

use crate::{
    document::{Document, Span},
    post::hundredths,
    timecodes::{Framerate, Rounding},
};

/// Which lines are shifted, in the order of Aegisub's dialog.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Which {
    #[default]
    All,
    Selected,
    /// The first selected line and all after it.
    Onward,
}

impl Which {
    pub const EACH: [Which; 3] = [Which::All, Which::Selected, Which::Onward];

    pub fn rows(self, selected: &[Range<usize>], count: usize) -> Vec<Range<usize>> {
        match self {
            Which::All => vec![0..count],
            Which::Selected => selected.to_vec(),
            Which::Onward => selected.first().map(|first| first.start..count).into_iter().collect(),
        }
    }
}

/// Which of their times.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Ends {
    #[default]
    Both,
    Start,
    End,
}

impl Ends {
    pub const EACH: [Ends; 3] = [Ends::Both, Ends::Start, Ends::End];
}

/// How far; less than zero is backward.
#[derive(Clone, Copy)]
pub enum By<'a> {
    Time(i32),
    /// Lines start and end with frames then, also when it is by none.
    Frames(i32, &'a Framerate),
}

/// Moves the times of `rows`, none before zero. An end can come before its
/// start when only one of them moves, as in Aegisub.
pub fn shift(document: &mut Document, rows: &[Range<usize>], ends: Ends, by: By) {
    if let (By::Time(by), Ends::Both) = (by, ends) {
        return document.shift(rows, by);
    }
    let moved = |ms: i32, of: Rounding| match by {
        By::Time(by) => ms.saturating_add(by).max(0),
        By::Frames(by, rate) => rate.time_at(rate.frame_at(hundredths(ms), of).saturating_add(by), of).max(0),
    };
    document.each_span(rows, |span| Span {
        start: if ends == Ends::End { span.start } else { moved(span.start, Rounding::Start) },
        end: if ends == Ends::Start { span.end } else { moved(span.end, Rounding::End) },
    });
}
