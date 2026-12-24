// Copyright 2026 KaniSub contributors
// SPDX-License-Identifier: Apache-2.0 AND ISC
//
// Ported from Aegisub libaegisub/common/character_count.cpp and src/grid_column.cpp (commit b8896988).
// Copyright (c) 2014, Thomas Goyne <plorkyeran@aegisub.org>
//
// Permission to use, copy, modify, and distribute this software for any
// purpose with or without fee is hereby granted, provided that the above
// copyright notice and this permission notice appear in all copies.
//
// THE SOFTWARE IS PROVIDED "AS IS" AND THE AUTHOR DISCLAIMS ALL WARRANTIES
// WITH REGARD TO THIS SOFTWARE INCLUDING ALL IMPLIED WARRANTIES OF
// MERCHANTABILITY AND FITNESS. IN NO EVENT SHALL THE AUTHOR BE LIABLE FOR
// ANY SPECIAL, DIRECT, INDIRECT, OR CONSEQUENTIAL DAMAGES OR ANY DAMAGES
// WHATSOEVER RESULTING FROM LOSS OF USE, DATA OR PROFITS, WHETHER IN AN
// ACTION OF CONTRACT, NEGLIGENCE OR OTHER TORTIOUS ACTION, ARISING OUT OF
// OR IN CONNECTION WITH THE USE OR PERFORMANCE OF THIS SOFTWARE.

//! Characters as readers see them: a Thai consonant with its vowel and tone
//! mark is one.

use std::ops::BitOr;

use icu_properties::{
    CodePointMapData, CodePointMapDataBorrowed,
    props::{GeneralCategory, GeneralCategoryGroup},
};
use icu_segmenter::{GraphemeClusterSegmenter, GraphemeClusterSegmenterBorrowed};

use super::{TokenKind, mark_drawings, tokenize};

const CLUSTERS: GraphemeClusterSegmenterBorrowed<'static> = GraphemeClusterSegmenter::new();
const CATEGORIES: CodePointMapDataBorrowed<'static, GeneralCategory> = CodePointMapData::<GeneralCategory>::new();

/// What a count leaves out.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Ignore {
    pub whitespace: bool,
    pub punctuation: bool,
    /// `{...}`
    pub blocks: bool,
}

impl Ignore {
    pub const NOTHING: Ignore = Ignore { whitespace: false, punctuation: false, blocks: false };
    pub const WHITESPACE: Ignore = Ignore { whitespace: true, ..Ignore::NOTHING };
    pub const PUNCTUATION: Ignore = Ignore { punctuation: true, ..Ignore::NOTHING };
    pub const BLOCKS: Ignore = Ignore { blocks: true, ..Ignore::NOTHING };
    /// Aegisub's settings, unless the user changes them.
    pub const ALL: Ignore = Ignore { whitespace: true, punctuation: true, blocks: true };

    fn leaves_out(self, c: char) -> bool {
        if !self.whitespace && !self.punctuation {
            return false;
        }
        if c.is_ascii() {
            // Unicode calls these symbols, not punctuation.
            let symbol = matches!(c, '$' | '+' | '<' | '=' | '>' | '^' | '`' | '|' | '~');
            return self.whitespace && c == ' ' || self.punctuation && c.is_ascii_punctuation() && !symbol;
        }
        let category = CATEGORIES.get(c);
        self.whitespace && GeneralCategoryGroup::Separator.contains(category)
            || self.punctuation && GeneralCategoryGroup::Punctuation.contains(category)
    }
}

impl BitOr for Ignore {
    type Output = Ignore;

    fn bitor(self, other: Ignore) -> Ignore {
        Ignore {
            whitespace: self.whitespace || other.whitespace,
            punctuation: self.punctuation || other.punctuation,
            blocks: self.blocks || other.blocks,
        }
    }
}

/// Characters in text without blocks.
fn count(text: &str, ignore: Ignore) -> usize {
    let mut counter = Counter { count: 0, before: '\0', ignore };
    if text.is_ascii() && !text.contains('\r') {
        text.chars().for_each(|c| counter.add(c));
    } else {
        // The first character decides what kind a cluster is. Each boundary
        // but the last starts one.
        CLUSTERS.segment_str(text).filter_map(|at| text[at..].chars().next()).for_each(|c| counter.add(c));
    }
    counter.count
}

struct Counter {
    count: usize,
    before: char,
    ignore: Ignore,
}

impl Counter {
    fn add(&mut self, c: char) {
        let before = std::mem::replace(&mut self.before, c);
        if self.ignore.leaves_out(c) {
            return;
        }
        // `\N`, `\n` and `\h` are whitespace; the backslash is already in.
        if self.ignore.whitespace && before == '\\' && matches!(c, 'n' | 'N' | 'h') {
            if !self.ignore.punctuation {
                self.count -= 1;
            }
            return;
        }
        self.count += 1;
    }
}

/// How many characters a line has.
pub fn characters(text: &str, ignore: Ignore) -> usize {
    if !ignore.blocks {
        return count(text, ignore);
    }
    let mut total = 0;
    let mut rest = text;
    while let Some(start) = rest.find('{') {
        // A block that is never closed is text.
        let Some(length) = rest[start..].find('}') else { break };
        total += count(&rest[..start], ignore);
        rest = &rest[start + length + 1..];
    }
    total + count(rest, ignore)
}

/// The characters in the longest row a line shows. Drawings and blocks have
/// none.
pub fn longest_row(text: &str, ignore: Ignore) -> usize {
    let mut tokens = tokenize(text, false);
    mark_drawings(text, &mut tokens);
    let (mut longest, mut row) = (0, 0);
    for token in tokens {
        match token.kind {
            TokenKind::LineBreak => {
                for code in token.text(text).as_bytes().chunks(2) {
                    if code == b"\\h" {
                        row += usize::from(!ignore.whitespace);
                    } else {
                        longest = longest.max(row);
                        row = 0;
                    }
                }
            }
            TokenKind::Text => row += count(token.text(text), ignore),
            _ => {}
        }
    }
    longest.max(row)
}

/// Where the character number `n` (from 0) starts, in bytes; the end of the
/// text when there are fewer.
pub fn nth_character(text: &str, n: usize) -> usize {
    CLUSTERS.segment_str(text).nth(n).unwrap_or(text.len())
}

/// Characters to read a second; `None` for a line of a tenth of a second or
/// less, which has no reading speed.
pub fn cps(text: &str, milliseconds: i32, ignore: Ignore) -> Option<u32> {
    if milliseconds <= 100 {
        return None;
    }
    let count = characters(text, ignore | Ignore::BLOCKS) as u64;
    u32::try_from(count * 1000 / u64::from(milliseconds.unsigned_abs())).ok()
}
