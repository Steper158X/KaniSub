// Copyright 2026 KaniSub contributors
// SPDX-License-Identifier: Apache-2.0

//! Mistakes in a line's override tags, which a player skips or shows as text.

use super::{Token, TokenKind, mark_drawings, tokenize};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProblemKind {
    /// A `{` that is never closed: the rest shows as text.
    UnclosedBlock,
    /// A `{` inside a block.
    NestedBlock,
    /// A `}` that closes nothing and shows as text.
    StrayBrace,
    UnclosedParen,
    /// A `)` that closes nothing.
    StrayParen,
    /// A backslash without a tag.
    EmptyTag,
    UnknownTag,
    /// The wrong number of arguments, or one of the wrong kind.
    BadArguments,
    /// Not a command or a coordinate, or in the wrong place.
    BadDrawing,
}

/// A mistake and where it is, in bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Problem {
    pub kind: ProblemKind,
    pub start: usize,
    pub end: usize,
}

#[derive(Clone, Copy, PartialEq)]
enum Arguments {
    Number,
    /// `&HBBGGRR&` or `&HAA&`
    Hex,
    Anything,
    /// In parentheses: any of these many.
    List(&'static [usize]),
}

fn arguments(tag: &str) -> Option<Arguments> {
    use Arguments::*;
    Some(match tag {
        "a" | "an" | "b" | "be" | "blur" | "bord" | "fax" | "fay" | "fe" | "fr" | "frx" | "fry" | "frz" | "fs"
        | "fsc" | "fscx" | "fscy" | "fsp" | "i" | "k" | "K" | "kf" | "ko" | "kt" | "p" | "pbo" | "q" | "s" | "shad"
        | "u" | "xbord" | "xshad" | "ybord" | "yshad" => Number,
        "c" | "1c" | "2c" | "3c" | "4c" | "alpha" | "1a" | "2a" | "3a" | "4a" => Hex,
        "fn" | "r" => Anything,
        "pos" | "org" => List(&[2]),
        "move" => List(&[4, 6]),
        "fad" | "fade" => List(&[2, 7]),
        "clip" | "iclip" => List(&[1, 2, 4]),
        "t" => List(&[1, 2, 3, 4]),
        _ => return None,
    })
}

/// Whether a tag's argument starts with a number, which is all a player reads.
fn is_number(text: &str) -> bool {
    let digits = text.trim().trim_start_matches(['+', '-']);
    digits.strip_prefix('.').unwrap_or(digits).starts_with(|c: char| c.is_ascii_digit())
}

fn is_hex(text: &str) -> bool {
    text.trim().trim_start_matches('&').trim_start_matches(['H', 'h']).starts_with(|c: char| c.is_ascii_hexdigit())
}

/// A tag whose parentheses are open.
struct Open {
    /// `None` for one that takes no list; it is reported already.
    tag: Option<(Token, &'static [usize])>,
    paren: Token,
    separators: usize,
}

/// The mistakes in a line, in the order they appear.
pub fn problems(line: &str) -> Vec<Problem> {
    use {ProblemKind as P, TokenKind as K};
    let mut tokens = tokenize(line, false);
    mark_drawings(line, &mut tokens);
    let mut found = Vec::new();
    let mut report = |kind, start, end| found.push(Problem { kind, start, end });
    let mut open: Vec<Open> = Vec::new();
    let mut inside = false;
    for (at, token) in tokens.iter().enumerate() {
        let next = tokens.get(at + 1);
        match token.kind {
            K::BlockStart => inside = true,
            K::BlockEnd => {
                for left in open.drain(..) {
                    report(P::UnclosedParen, left.paren.start, left.paren.end);
                }
                inside = false;
            }
            K::Error => report(P::NestedBlock, token.start, token.end),
            K::Text if !inside => {
                // A block that is never closed was turned into text.
                let opened = token.text(line).find('{').map(|brace| token.start + brace);
                let shown = &line[token.start..opened.unwrap_or(token.end)];
                for (brace, _) in shown.match_indices('}') {
                    report(P::StrayBrace, token.start + brace, token.start + brace + 1);
                }
                if let Some(brace) = opened {
                    report(P::UnclosedBlock, brace, line.len());
                    break;
                }
            }
            K::TagStart if next.is_none_or(|n| n.kind != K::TagName) => {
                let spaced = next.is_some_and(|n| n.kind == K::Whitespace)
                    && tokens.get(at + 2).is_some_and(|n| n.kind == K::TagName);
                if !spaced {
                    report(P::EmptyTag, token.start, token.end);
                }
            }
            K::TagName => {
                let name = token.text(line);
                let list = next.is_some_and(|n| n.kind == K::OpenParen);
                let value_end = tokens[at + 1..]
                    .iter()
                    .take_while(|t| matches!(t.kind, K::Arg | K::Whitespace))
                    .last()
                    .map_or(token.end, |t| t.end);
                let value = &line[token.end..value_end];
                let hex = |prefix: &str| {
                    name.strip_prefix(prefix).is_some_and(|rest| rest.bytes().all(|b| b.is_ascii_hexdigit()))
                };
                match arguments(name) {
                    None if hex("alpha") => {}
                    None => report(P::UnknownTag, token.start, token.end),
                    Some(Arguments::List(_)) if list => {}
                    Some(Arguments::List(_)) => report(P::BadArguments, token.start, value_end),
                    // An empty value resets to the style's.
                    Some(_) if list || value.trim().is_empty() => {}
                    Some(Arguments::Number) if !is_number(value) => report(P::BadArguments, token.start, value_end),
                    Some(Arguments::Hex) if !is_hex(value) => report(P::BadArguments, token.start, value_end),
                    Some(_) => {}
                }
            }
            K::OpenParen => {
                let name = at.checked_sub(1).map(|before| tokens[before]).filter(|t| t.kind == K::TagName);
                let tag = name.and_then(|name| match arguments(name.text(line)) {
                    Some(Arguments::List(counts)) => Some((name, counts)),
                    _ => None,
                });
                for paren in token.start..token.end {
                    let paren = Token { start: paren, end: paren + 1, ..*token };
                    open.push(Open { tag, paren, separators: 0 });
                }
            }
            K::ArgSeparator => {
                if let Some(open) = open.last_mut() {
                    open.separators += token.end - token.start;
                }
            }
            K::CloseParen => {
                for paren in token.start..token.end {
                    match open.pop() {
                        None => report(P::StrayParen, paren, paren + 1),
                        Some(Open { tag: Some((name, counts)), separators, paren: opened }) => {
                            let empty = line[opened.end..paren].trim().is_empty();
                            let tags = name.text(line) == "t" && !line[opened.end..paren].contains('\\');
                            if empty || tags || !counts.contains(&(separators + 1)) {
                                report(P::BadArguments, name.start, paren + 1);
                            }
                        }
                        Some(_) => {}
                    }
                }
            }
            K::Drawing => {
                let mut parts = Vec::new();
                super::split_drawing(line, *token, &mut parts);
                for part in parts.iter().filter(|part| part.kind == K::Error) {
                    report(P::BadDrawing, part.start, part.end);
                }
            }
            _ => {}
        }
    }
    found.sort_by_key(|problem| problem.start);
    found
}
