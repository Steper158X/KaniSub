// Copyright 2026 KaniSub contributors
// SPDX-License-Identifier: Apache-2.0 AND ISC
//
// Ported from Aegisub libaegisub/common/parser.cpp and libaegisub/ass/dialogue_parser.cpp (commit b8896988).
// Copyright (c) 2012, Thomas Goyne <plorkyeran@aegisub.org>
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

//! The text of a line, taken apart: override tags, comments, drawings and
//! words, each with its place in the text.

mod blocks;
pub mod breaks;
mod count;
mod problems;
mod toggle;
pub mod words;

use crate::thai::UserWords;

pub(crate) use blocks::{Block, Tag, blocks};
pub use count::{Ignore, characters, cps, longest_row, nth_character};
pub use problems::{Problem, ProblemKind, problems};
pub use toggle::{same_place, toggle, without_words};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenKind {
    Text,
    /// A word of the text; [`split_words`] finds them.
    Word,
    /// `\N`, `\n` or `\h`, or several in a row.
    LineBreak,
    BlockStart,
    BlockEnd,
    /// The backslash of a tag.
    TagStart,
    TagName,
    OpenParen,
    CloseParen,
    ArgSeparator,
    Arg,
    /// Something that cannot stand here.
    Error,
    /// Text in a block that belongs to no tag.
    Comment,
    Whitespace,
    /// A whole drawing; [`split_words`] takes it apart.
    Drawing,
    DrawingCommand,
    DrawingX,
    DrawingY,
    /// The point a curve ends at.
    DrawingEndX,
    DrawingEndY,
    /// `!code!` of a karaoke template.
    KaraokeTemplate,
    /// `$name` of a karaoke template.
    KaraokeVariable,
}

/// A piece of a text, in bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Token {
    pub kind: TokenKind,
    pub start: usize,
    pub end: usize,
}

impl Token {
    pub fn text(self, line: &str) -> &str {
        &line[self.start..self.end]
    }
}

/// Appends a piece, joining it to one of the same kind just before.
fn push(tokens: &mut Vec<Token>, kind: TokenKind, start: usize, end: usize) {
    match tokens.last_mut() {
        Some(last) if last.kind == kind && last.end == start => last.end = end,
        _ => tokens.push(Token { kind, start, end }),
    }
}

#[derive(Clone, Copy, PartialEq)]
enum State {
    Text,
    Block,
    Arg,
    TagStart,
    TagName,
}

fn is_space(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | b'\r' | 0x0B | 0x0C)
}

/// Splits a line at its override tags. The pieces cover the text without a
/// gap. `karaoke` also finds the variables and code of template lines.
pub fn tokenize(text: &str, karaoke: bool) -> Vec<Token> {
    use TokenKind as K;
    let bytes = text.as_bytes();
    let mut tokens = Vec::new();
    let mut state = State::Text;
    let mut depth = 0_i32;
    let mut at = 0;
    // Where the last `!` is: past it no template can end.
    let last_mark = if karaoke { bytes.iter().rposition(|&b| b == b'!') } else { None };
    while at < bytes.len() {
        let rest = &bytes[at..];
        let run = |matches: fn(u8) -> bool| rest.iter().take_while(|&&b| matches(b)).count();
        if karaoke {
            let name = || rest[1..].iter().take_while(|b| b.is_ascii_alphabetic() || **b == b'_').count();
            let (kind, length) = match rest[0] {
                b'!' if last_mark.is_some_and(|last| last > at) => {
                    (K::KaraokeTemplate, rest[1..].iter().position(|&b| b == b'!').map_or(0, |end| end + 2))
                }
                b'$' if name() > 0 => (K::KaraokeVariable, name() + 1),
                _ => (K::Text, 0),
            };
            if length > 0 {
                push(&mut tokens, kind, at, at + length);
                at += length;
                continue;
            }
        }
        let (kind, length, next) = match (state, rest[0]) {
            (State::Text, b'{') => {
                depth = 0;
                (K::BlockStart, 1, State::Block)
            }
            (State::Text, b'\\') if matches!(rest.get(1), Some(b'n' | b'N' | b'h')) => (K::LineBreak, 2, State::Text),
            (State::Text, _) => {
                // As much as cannot start anything else.
                let plain = rest[1..].iter().take_while(|b| !matches!(b, b'{' | b'\\' | b'!' | b'$')).count();
                (K::Text, 1 + plain, State::Text)
            }
            (_, b'}') => (K::BlockEnd, 1, State::Text),
            (_, b'\\') => (K::TagStart, 1, State::TagStart),
            (State::Block | State::Arg, b'{') => (K::Error, 1, state),
            (State::Block | State::Arg | State::TagStart, b) if is_space(b) => (K::Whitespace, run(is_space), state),
            (State::Block, _) => (K::Comment, 1, State::Block),
            (State::Arg | State::TagName, b'(') => {
                depth += 1;
                (K::OpenParen, 1, State::Arg)
            }
            (State::Arg | State::TagName, b')') => {
                depth -= 1;
                (K::CloseParen, 1, if depth == 0 { State::Block } else { state })
            }
            (State::Arg, b',') => (K::ArgSeparator, 1, State::Arg),
            (State::Arg, _) => (K::Arg, 1, State::Arg),
            (State::TagStart, b'f') if rest.get(1) == Some(&b'n') => (K::TagName, 2, State::Arg),
            (State::TagStart, b'r') => (K::TagName, 1, State::Arg),
            // Aegisub misses `\K`, the only tag in capitals.
            (State::TagStart, b'K') => (K::TagName, 1, State::Arg),
            (State::TagStart, b'a'..=b'z' | b'0'..=b'9') => (K::TagName, 1, State::TagName),
            (State::TagStart, _) => (K::Comment, 1, State::Block),
            (State::TagName, b'a'..=b'z') => (K::TagName, run(|b| b.is_ascii_lowercase()), State::Arg),
            (State::TagName, _) => (K::Arg, 1, State::Arg),
        };
        // To the end of a character; its other bytes are of the same kind,
        // whatever the state.
        let mut end = at + length;
        while !text.is_char_boundary(end) {
            end += 1;
        }
        push(&mut tokens, kind, at, end);
        state = next;
        at = end;
    }
    tokens
}

/// Whether the argument of a `\p` turns drawing on.
fn starts_drawing(scale: &str) -> bool {
    scale.trim_start_matches('0').starts_with(|c: char| c.is_ascii_digit())
}

/// Where the drawing of a vector `\clip(` is, given the token of its name:
/// the first and the last-but-one token.
fn vector_clip(tokens: &[Token], name: usize) -> Option<(usize, usize)> {
    use TokenKind as K;
    if tokens.get(name + 1)?.kind != K::OpenParen {
        return None;
    }
    let mut start = None;
    for (at, token) in tokens.iter().enumerate().skip(name + 2) {
        match token.kind {
            // Three arguments are a rectangle.
            K::ArgSeparator if start.is_some() => return None,
            K::ArgSeparator => start = Some(at + 1),
            K::CloseParen => {
                let start = start.unwrap_or(name + 2);
                return (at > start).then_some((start, at));
            }
            K::Whitespace | K::Arg => {}
            _ => return None,
        }
    }
    None
}

/// Marks drawings (`\p` and vector clips), and turns a block that is never
/// closed back into text, which is how it is shown.
pub fn mark_drawings(line: &str, tokens: &mut Vec<Token>) {
    use TokenKind as K;
    let closed = tokens.iter().rposition(|t| t.kind == K::BlockEnd).map_or(0, |at| at + 1);
    let mut marked = Vec::with_capacity(tokens.len());
    let mut drawing = false;
    let mut at = 0;
    while at < closed {
        let mut token = tokens[at];
        let mut next = at + 1;
        match token.kind {
            K::Text if drawing => token.kind = K::Drawing,
            K::TagName => match token.text(line) {
                "clip" | "iclip" => {
                    if let Some((start, end)) = vector_clip(tokens, at) {
                        marked.extend_from_slice(&tokens[at..start]);
                        token = Token { kind: K::Drawing, start: tokens[start].start, end: tokens[end - 1].end };
                        next = end;
                    }
                }
                "p" => {
                    let scale = tokens[at + 1];
                    drawing = scale.kind == K::Arg && starts_drawing(scale.text(line));
                }
                _ => {}
            },
            _ => {}
        }
        marked.push(token);
        at = next;
    }
    for token in &tokens[closed..] {
        let kind = match token.kind {
            K::KaraokeTemplate | K::KaraokeVariable | K::LineBreak => token.kind,
            _ if drawing => K::Drawing,
            _ => K::Text,
        };
        push(&mut marked, kind, token.start, token.end);
    }
    *tokens = marked;
}

/// Splits text into words and drawings into commands and coordinates, after
/// [`mark_drawings`].
pub fn split_words(line: &str, tokens: &mut Vec<Token>) {
    split_words_with(line, tokens, &UserWords::default());
}

/// The same, with Thai words of the user's own.
pub(crate) fn split_words_with(line: &str, tokens: &mut Vec<Token>, user: &UserWords) {
    use TokenKind as K;
    mark_drawings(line, tokens);
    let mut split = Vec::with_capacity(tokens.len());
    for token in tokens.iter() {
        match token.kind {
            K::Text => split.extend(words::split_with(token.text(line), user).into_iter().map(|word| Token {
                kind: if word.is_word { K::Word } else { K::Text },
                start: token.start + word.start,
                end: token.start + word.end,
            })),
            K::Drawing => split_drawing(line, *token, &mut split),
            _ => split.push(*token),
        }
    }
    *tokens = split;
}

fn split_drawing(line: &str, token: Token, out: &mut Vec<Token>) {
    use TokenKind as K;
    let bytes = &line.as_bytes()[token.start..token.end];
    let is_gap = |b: &u8| matches!(b, b' ' | b'\t');
    let (mut command, mut coordinates) = (None, 0);
    let mut start = token.start;
    for part in bytes.chunk_by(|a, b| is_gap(a) == is_gap(b)) {
        let kind = match part[0] {
            b' ' | b'\t' => K::Whitespace,
            // Every drawing starts by moving somewhere.
            first if command.is_none() && first != b'm' => K::Error,
            first @ (b'm' | b'n' | b'l' | b's' | b'b' | b'p' | b'c') => {
                let whole = part.len() == 1 && coordinates % 2 == 0;
                command = Some(first);
                coordinates = 0;
                if whole { K::DrawingCommand } else { K::Error }
            }
            _ => {
                let place = coordinates;
                coordinates += 1;
                let ends_curve = command == Some(b'b') && place % 6 >= 4;
                if !part.iter().all(|b| b.is_ascii_digit() || matches!(b, b'.' | b'+' | b'-' | b'e' | b'E')) {
                    K::Error
                } else if place % 2 == 0 {
                    if ends_curve { K::DrawingEndX } else { K::DrawingX }
                } else if ends_curve {
                    K::DrawingEndY
                } else {
                    K::DrawingY
                }
            }
        };
        out.push(Token { kind, start, end: start + part.len() });
        start += part.len();
    }
}

/// How to show a line. `karaoke` also finds the variables and code of template
/// lines.
pub fn highlighted(line: &str, karaoke: bool) -> Vec<Run> {
    let mut tokens = tokenize(line, karaoke);
    mark_drawings(line, &mut tokens);
    let mut split = Vec::with_capacity(tokens.len());
    for token in tokens {
        match token.kind {
            TokenKind::Drawing => split_drawing(line, token, &mut split),
            _ => split.push(token),
        }
    }
    highlight(line, &split, |_| false)
}

/// How the editor shows a piece of a line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Highlight {
    Normal,
    Comment,
    DrawingCommand,
    DrawingX,
    DrawingY,
    DrawingEndX,
    DrawingEndY,
    /// The braces of a block.
    Block,
    /// Backslashes, parentheses and commas.
    Punctuation,
    Tag,
    Error,
    Parameter,
    LineBreak,
    KaraokeTemplate,
    KaraokeVariable,
    Misspelled,
}

/// A run of text shown one way, in bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Run {
    pub highlight: Highlight,
    pub start: usize,
    pub end: usize,
}

/// How to show a line from [`split_words`]' tokens. `misspelled` is asked
/// about every word.
pub fn highlight(line: &str, tokens: &[Token], mut misspelled: impl FnMut(&str) -> bool) -> Vec<Run> {
    use {Highlight as H, TokenKind as K};
    let mut runs: Vec<Run> = Vec::new();
    for token in tokens {
        let highlight = match token.kind {
            K::Text | K::Drawing => H::Normal,
            K::Word if misspelled(token.text(line)) => H::Misspelled,
            K::Word => H::Normal,
            K::LineBreak => H::LineBreak,
            K::BlockStart | K::BlockEnd => H::Block,
            K::TagStart | K::OpenParen | K::CloseParen | K::ArgSeparator => H::Punctuation,
            K::TagName => H::Tag,
            K::Arg => H::Parameter,
            K::Error => H::Error,
            K::Comment => H::Comment,
            // A font name is one parameter, and a curve's end one point.
            K::Whitespace => match runs.last() {
                Some(Run { highlight: before @ (H::Parameter | H::DrawingEndX), .. }) => *before,
                _ => H::Normal,
            },
            K::DrawingCommand => H::DrawingCommand,
            K::DrawingX => H::DrawingX,
            K::DrawingY => H::DrawingY,
            K::DrawingEndX => H::DrawingEndX,
            K::DrawingEndY => H::DrawingEndY,
            K::KaraokeTemplate => H::KaraokeTemplate,
            K::KaraokeVariable => H::KaraokeVariable,
        };
        match runs.last_mut() {
            Some(last) if last.highlight == highlight => last.end = token.end,
            _ => runs.push(Run { highlight, start: token.start, end: token.end }),
        }
    }
    runs
}
