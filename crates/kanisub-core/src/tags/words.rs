// Copyright 2026 KaniSub contributors
// SPDX-License-Identifier: Apache-2.0

//! Words, also in scripts that write them without spaces: Thai by our own
//! dictionary, the others by ICU's.

use std::ops::Range;

use icu_segmenter::{
    GraphemeClusterSegmenter, WordSegmenter,
    options::{WordBreakInvariantOptions, WordType},
};

use crate::thai::{self, UserWords, is_mark, is_thai, may_split_at};

/// A word, or what stands between two.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Piece {
    pub start: usize,
    pub end: usize,
    /// Letters, as opposed to spaces, punctuation and numbers.
    pub is_word: bool,
    /// Not a word of Thai that no dictionary has.
    pub is_known: bool,
}

/// Splits text into words and what is between them, without a gap.
pub fn split(text: &str) -> Vec<Piece> {
    split_with(text, &UserWords::default())
}

/// The same, with Thai words of the user's own.
pub(crate) fn split_with(text: &str, user: &UserWords) -> Vec<Piece> {
    let segmenter = WordSegmenter::new_dictionary(WordBreakInvariantOptions::default());
    let mut out: Vec<Piece> = Vec::new();
    let mut run_start = 0;
    while run_start < text.len() {
        let rest = &text[run_start..];
        let in_thai = rest.starts_with(is_thai);
        let run_end = rest.find(|c| is_thai(c) != in_thai).map_or(text.len(), |length| run_start + length);
        let run = &text[run_start..run_end];
        if in_thai {
            // Each letter is three bytes.
            let key: Vec<u8> = run.chars().map(|c| (u32::from(c) & 0x7F) as u8).collect();
            // A mark belongs to whatever it is written on.
            let marked = run.starts_with(is_mark) && !out.is_empty();
            for (at, word) in thai::split(&key, user).into_iter().enumerate() {
                let (start, end) = (run_start + word.start * 3, run_start + word.end * 3);
                let last = out.len().wrapping_sub(1);
                if at == 0 && marked {
                    out[last].end = end;
                } else {
                    out.push(Piece { start, end, is_word: key[word.start] != 0x46, is_known: word.known });
                }
            }
        } else {
            let mut start = run_start;
            for (end, kind) in segmenter.segment_str(run).iter_with_word_type().skip(1) {
                out.push(Piece { start, end: run_start + end, is_word: kind == WordType::Letter, is_known: true });
                start = run_start + end;
            }
        }
        run_start = run_end;
    }
    out
}

/// Where the caret goes from `at` with Ctrl+Right: to the next word, past the
/// spaces before it.
pub fn next(text: &str, at: usize) -> usize {
    let start = |piece: &Piece| piece.start > at && !text[piece.start..].starts_with(char::is_whitespace);
    split(text).iter().find(|piece| start(piece)).map_or(text.len(), |piece| piece.start)
}

/// Where the caret goes from `at` with Ctrl+Left: to the start of the word it
/// is in, or of the one before.
pub fn previous(text: &str, at: usize) -> usize {
    let start = |piece: &&Piece| piece.start < at && !text[piece.start..].starts_with(char::is_whitespace);
    split(text).iter().rfind(start).map_or(0, |piece| piece.start)
}

/// Whether a row may end between two letters: between words, but never before
/// a sign that belongs to the word before it.
pub(super) fn row_may_end(before: &str, after: &str) -> bool {
    let (Some(last), Some(first)) = (before.chars().next_back(), after.chars().next()) else { return false };
    if first.is_whitespace() || matches!(first, 'ๆ' | 'ฯ') || is_mark(first) {
        return false;
    }
    let letter = |c: char| is_thai(c) || c.is_ascii_alphabetic();
    last.is_whitespace()
        || (letter(last) && letter(first) && (is_thai(last) || is_thai(first)))
        // The rows the line itself is broken into.
        || ["\\N", "\\n", "\\h"].iter().any(|sign| before.ends_with(sign))
}

/// Where the rows of a field may end in a text with Thai in it, by words.
pub fn row_ends(text: &str) -> Vec<usize> {
    let starts = split(text).into_iter().map(|piece| piece.start);
    starts.filter(|&at| row_may_end(&text[..at], &text[at..])).collect()
}

/// Where a row that is full at `row.end` ends, given `ends`, [`row_ends`] of
/// the text, and the place the field `found` by Unicode's rules, which know
/// no Thai words.
pub fn row_end(text: &str, ends: &[usize], row: Range<usize>, found: Option<usize>) -> Option<usize> {
    let between_words = ends[..ends.partition_point(|&end| end <= row.end)].last().filter(|&&end| end > row.start);
    let found = found.filter(|&at| !text[at..].starts_with(['ๆ', 'ฯ']));
    between_words.copied().max(found).or_else(|| {
        // A word longer than the row: at least between its syllables.
        let inside = text.get(row.start..row.end)?;
        let split = |(at, after): (usize, char)| {
            let before = inside[..at].chars().next_back()?;
            may_split_at(before, after).then_some(row.start + at)
        };
        let full = text[row.end..].chars().next().map(|after| (inside.len(), after));
        full.into_iter().chain(inside.char_indices().rev()).find_map(split)
    })
}

/// The word at `at` of a run of letters: the one before it at the run's end.
pub fn word_at(run: &str, at: usize) -> Range<usize> {
    let pieces = split(run);
    let piece = pieces.iter().find(|piece| at < piece.end).or(pieces.last());
    piece.map_or(0..run.len(), |piece| piece.start..piece.end)
}

/// The text with a zero width space wherever a row may break between two Thai
/// words, for a view that breaks rows at spaces only. For showing, never for
/// a file, the clipboard or an editor.
pub fn with_break_hints(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + text.len() / 4);
    for piece in split(text) {
        let after = text[piece.start..].chars().next();
        let before = text[..piece.start].chars().next_back();
        // Neither ๆ nor ฯ starts a row.
        if after.is_some_and(|c| is_thai(c) && !matches!(c, 'ๆ' | 'ฯ')) && before.is_some_and(is_thai) {
            out.push('\u{200B}');
        }
        out.push_str(&text[piece.start..piece.end]);
    }
    out
}

/// The boundary at or before `at` between characters as readers see them.
pub fn character_start(text: &str, at: usize) -> usize {
    GraphemeClusterSegmenter::new().segment_str(text).take_while(|&start| start <= at).last().unwrap_or(0)
}
