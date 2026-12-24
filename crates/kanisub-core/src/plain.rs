// Copyright 2026 KaniSub contributors
// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//
// Ported from Aegisub src/subtitle_format_txt.cpp (commit b8896988).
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

//! Plain text: a line a row, without times, with who speaks before a colon.

use crate::{
    ass::{self, Loaded},
    document::{Document, Line, Span},
    tags::{Block, blocks},
};

/// How rows of a text are read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Import {
    /// What stands between a speaker and the text; empty for no speakers. A
    /// row that starts with a space never has one.
    pub actor_separator: String,
    /// What a comment starts with; empty for no comments.
    pub comment_starter: String,
    /// Whether an empty row makes a line, which is a comment.
    pub blank_rows: bool,
}

impl Default for Import {
    fn default() -> Self {
        Import { actor_separator: ":".into(), comment_starter: "#".into(), blank_rows: false }
    }
}

/// Reads any text. A row without a speaker has the one before.
pub fn read(text: &str, how: &Import) -> Loaded {
    let rows = text.trim_start_matches('\u{feff}').split('\n').map(|row| row.trim_end_matches('\r'));
    // What follows the last line end is a row only if there is something.
    let count = rows.clone().count() - usize::from(text.is_empty() || text.ends_with('\n'));
    let mut actor = "".into();
    let lines = rows.take(count).filter(|row| how.blank_rows || !row.is_empty()).map(|row| {
        let is = |mark: &str| !mark.is_empty() && row.starts_with(mark);
        let mut comment = is(&how.comment_starter);
        let mut value = if comment { &row[how.comment_starter.len()..] } else { row };
        if !comment
            && !how.actor_separator.is_empty()
            && !row.starts_with([' ', '\t'])
            && let Some((name, rest)) = row.split_once(how.actor_separator.as_str())
        {
            actor = name.trim().into();
            value = rest;
        }
        value = value.trim_start();
        comment |= value.is_empty();
        let actor = if comment { "".into() } else { std::sync::Arc::clone(&actor) };
        (Span::default(), Line { comment, actor, text: value.into(), ..Line::default() })
    });
    let mut document = ass::template();
    document.insert(0, lines.collect::<Vec<_>>());
    Loaded { document, warnings: Vec::new() }
}

/// Whether so many lines have a speaker that they are worth writing.
pub(crate) fn writes_actors(document: &Document) -> bool {
    let lines = document.iter().filter(|(_, line)| !line.comment);
    let (all, named) =
        lines.fold((0, 0), |(all, named), (_, line)| (all + 1, named + usize::from(!line.actor.is_empty())));
    named > all / 2
}

/// The file: the text of every line that has one, without tags.
pub fn write(document: &Document) -> String {
    let actors = writes_actors(document);
    let mut out = String::from("\u{feff}");
    for (_, line) in document.iter() {
        let text: String = blocks(&line.text)
            .into_iter()
            .filter_map(|block| if let Block::Text(text) = block { Some(text) } else { None })
            .collect();
        if text.is_empty() {
            continue;
        }
        if line.comment {
            out.push_str("# ");
        }
        if actors {
            out.push_str(&line.actor);
            out.push_str(": ");
        }
        out.push_str(&text.replace(['\r', '\n'], ""));
        out.push_str("\r\n");
    }
    out
}
