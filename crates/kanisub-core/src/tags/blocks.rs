// Copyright 2026 KaniSub contributors
// SPDX-License-Identifier: Apache-2.0

//! A line taken apart into text, drawings, comments and tags with their
//! values.

use super::{TokenKind, mark_drawings, tokenize};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Block<'a> {
    /// With its `\N`, `\n` and `\h`.
    Text(&'a str),
    Drawing(&'a str),
    /// `{...}` without a tag.
    Comment(&'a str),
    Tags(Vec<Tag<'a>>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Tag<'a> {
    /// From its backslash to the next tag.
    pub raw: &'a str,
    pub name: &'a str,
    /// What follows the name.
    pub value: &'a str,
}

impl Tag<'_> {
    /// The value as a whole number; 0 when it is none.
    pub fn number(&self) -> i32 {
        let digits = self.value.trim().split(|c: char| !matches!(c, '0'..='9' | '-')).next().unwrap_or("");
        digits.parse().unwrap_or(0)
    }
}

pub(crate) fn blocks(text: &str) -> Vec<Block<'_>> {
    let mut tokens = tokenize(text, false);
    mark_drawings(text, &mut tokens);
    let mut blocks = Vec::new();
    let mut tokens = tokens.into_iter().peekable();
    while let Some(token) = tokens.next() {
        match token.kind {
            TokenKind::BlockStart => {
                // Where each tag starts and its name ends; tags within
                // another's brackets are part of its value.
                let mut tags: Vec<(usize, usize)> = Vec::new();
                let mut depth = 0;
                let mut end = token.end;
                let mut inner = token.end;
                for token in tokens.by_ref() {
                    inner = token.start;
                    end = token.end;
                    match token.kind {
                        TokenKind::BlockEnd => break,
                        TokenKind::OpenParen => depth += 1,
                        TokenKind::CloseParen => depth -= 1,
                        TokenKind::TagStart if depth <= 0 => tags.push((token.start, token.end)),
                        TokenKind::TagName => {
                            if let Some(tag) = tags.last_mut().filter(|_| depth <= 0) {
                                tag.1 = token.end;
                            }
                        }
                        _ => {}
                    }
                    inner = end;
                }
                if tags.is_empty() {
                    blocks.push(Block::Comment(&text[token.start..end]));
                    continue;
                }
                let ends: Vec<usize> = tags.iter().skip(1).map(|tag| tag.0).chain([inner]).collect();
                let tags = tags.into_iter().zip(ends).map(|((start, name), end)| Tag {
                    raw: &text[start..end],
                    name: text[start + 1..name].trim(),
                    value: &text[name..end],
                });
                blocks.push(Block::Tags(tags.collect()));
            }
            TokenKind::Drawing => blocks.push(Block::Drawing(token.text(text))),
            _ => {
                let mut end = token.end;
                while let Some(more) = tokens.next_if(|t| !matches!(t.kind, TokenKind::BlockStart | TokenKind::Drawing))
                {
                    end = more.end;
                }
                blocks.push(Block::Text(&text[token.start..end]));
            }
        }
    }
    blocks
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_comes_apart() {
        let tag = |raw, name, value| Tag { raw, name, value };
        assert_eq!(
            blocks("a\\Nb{note}{\\i1 x\\t(0,1,\\b1)\\fnA B}c{\\p1}m 0 0{\\p0}{\\k-5}{\\i1"),
            [
                Block::Text("a\\Nb"),
                Block::Comment("{note}"),
                Block::Tags(vec![
                    tag("\\i1 x", "i", "1 x"),
                    tag("\\t(0,1,\\b1)", "t", "(0,1,\\b1)"),
                    tag("\\fnA B", "fn", "A B")
                ]),
                Block::Text("c"),
                Block::Tags(vec![tag("\\p1", "p", "1")]),
                Block::Drawing("m 0 0"),
                Block::Tags(vec![tag("\\p0", "p", "0")]),
                Block::Tags(vec![tag("\\k-5", "k", "-5")]),
                // A block that is never closed is text.
                Block::Text("{\\i1"),
            ]
        );
        assert_eq!(tag("", "", " -12.5").number(), -12);
        assert_eq!(tag("", "", "&H").number(), 0);
        assert_eq!(blocks(""), []);
    }
}
