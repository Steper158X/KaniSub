// Copyright 2026 KaniSub contributors
// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//
// Ported from Aegisub src/command/edit.cpp (commit b8896988).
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

//! Bold, italic and the like, switched at the caret or around selected text.

use std::ops::Range;

use super::{Token, TokenKind, mark_drawings, tokenize};

fn parts(text: &str) -> Vec<Token> {
    let mut tokens = tokenize(text, false);
    mark_drawings(text, &mut tokens);
    tokens
}

/// Where the blocks are, with their braces, and whether each holds tags.
/// One without is a comment.
fn blocks(tokens: &[Token]) -> Vec<(Range<usize>, bool)> {
    let mut blocks: Vec<(Range<usize>, bool)> = Vec::new();
    for token in tokens {
        match (token.kind, blocks.last_mut()) {
            (TokenKind::BlockStart, _) => blocks.push((token.start..token.end, false)),
            (TokenKind::BlockEnd, Some((place, _))) => place.end = token.end,
            (TokenKind::TagStart, Some((_, has_tags))) => *has_tags = true,
            _ => {}
        }
    }
    blocks
}

/// Where the values of `tag` are, but for those another tag has in brackets.
fn values(text: &str, tokens: &[Token], tag: &str) -> Vec<Range<usize>> {
    let mut depth = 0;
    let mut found = Vec::new();
    for (at, token) in tokens.iter().enumerate() {
        match token.kind {
            TokenKind::BlockStart => depth = 0,
            TokenKind::OpenParen => depth += 1,
            TokenKind::CloseParen => depth -= 1,
            TokenKind::TagName if depth <= 0 && token.text(text) == tag => {
                let value = tokens[at + 1..].iter().take_while(|t| t.kind == TokenKind::Arg).last();
                found.push(token.end..value.map_or(token.end, |t| t.end));
            }
            _ => {}
        }
    }
    found
}

/// The block of tags at byte `at`, which may be right before or after it. Of
/// blocks side by side the last one counts.
fn touching(tokens: &[Token], at: usize) -> Option<Range<usize>> {
    blocks(tokens)
        .into_iter()
        .rfind(|(place, has_tags)| *has_tags && place.start <= at && at <= place.end)
        .map(|(place, _)| place)
}

/// Whether `tag` is on for what comes after byte `at`.
fn is_on(text: &str, tag: &str, at: usize, by_style: bool) -> bool {
    let tokens = parts(text);
    let end = touching(&tokens, at).map_or(at, |block| block.end);
    let last = values(text, &tokens, tag).into_iter().rfind(|value| value.start <= end);
    match last.map(|value| text[value].trim()) {
        None | Some("") => by_style,
        Some(value) => value.trim_start_matches(['0', '+', '-']).starts_with(|c: char| c.is_ascii_digit()),
    }
}

/// Sets `tag` for what comes after byte `at`: in the block that is there,
/// else in a new one. Returns by how much what follows moved.
fn set(text: &mut String, tag: &str, at: usize, on: bool) -> isize {
    let before = text.len();
    let value = if on { "1" } else { "0" };
    let tokens = parts(text);
    // No block can stand in a drawing or a comment.
    let drawing = tokens.iter().find(|t| t.kind == TokenKind::Drawing && t.start < at && at < t.end);
    let comment = || blocks(&tokens).into_iter().find(|(place, _)| place.start < at && at < place.end);
    let at = drawing.map(|t| t.start).unwrap_or_else(|| match (touching(&tokens, at), comment()) {
        (None, Some((place, _))) => place.start,
        _ => at,
    });
    match touching(&tokens, at) {
        Some(block) => {
            let mut old = values(text, &tokens, tag);
            old.retain(|value| block.contains(&value.start));
            match old.first().cloned() {
                None => text.insert_str(block.end - 1, &format!("\\{tag}{value}")),
                Some(first) => {
                    for more in old.drain(1..).rev() {
                        text.replace_range(more.start - tag.len() - 1..more.end, "");
                    }
                    text.replace_range(first, value);
                }
            }
        }
        None => text.insert_str(at, &format!("{{\\{tag}{value}}}")),
    }
    text.len() as isize - before as isize
}

/// The characters outside of blocks.
fn shown(text: &str) -> impl Iterator<Item = (usize, char)> {
    let blocks = blocks(&parts(text));
    text.char_indices().filter(move |(at, _)| !blocks.iter().any(|(place, _)| place.contains(at)))
}

/// Switches a tag that is on or off (`b`, `i`, `u`, `s`) for the `selected`
/// bytes, or from the caret on when none of them is
/// shown. `by_style` is what the line's style says of it. Returns the text and
/// how far the selection moved.
pub fn toggle(text: &str, tag: &str, selected: Range<usize>, by_style: bool) -> (String, isize) {
    let has_words = shown(text).any(|(at, _)| selected.contains(&at));
    let mut text = text.to_owned();
    let on = is_on(&text, tag, selected.start, by_style);
    let moved = set(&mut text, tag, selected.start, !on);
    if has_words {
        set(&mut text, tag, selected.end.saturating_add_signed(moved), on);
    }
    (text, moved)
}

/// The place in `other` with as many shown characters before it as byte `at`
/// of `text` has.
pub fn same_place(text: &str, at: usize, other: &str) -> usize {
    let count = shown(text).take_while(|(place, _)| *place < at).count();
    if count == 0 {
        return 0;
    }
    shown(other).nth(count - 1).map_or(other.len(), |(place, c)| place + c.len_utf8())
}

/// The override tags, comments and drawings of a line, without its words.
pub fn without_words(text: &str) -> String {
    let mut inside = false;
    let mut kept = String::new();
    for token in parts(text) {
        inside |= token.kind == TokenKind::BlockStart;
        if inside || token.kind == TokenKind::Drawing {
            kept.push_str(token.text(text));
        }
        inside &= token.kind != TokenKind::BlockEnd;
    }
    kept
}
