// Copyright 2026 KaniSub contributors
// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//
// Ported from Aegisub src/subtitle_format_srt.cpp (commit b8896988).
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

//! SRT. Its tags become the ASS ones for the same thing, and those that SRT
//! has are written back.

use std::fmt::Write as _;

use crate::{
    ass::{self, Loaded, Warning, WarningKind},
    document::{Document, Line, Span},
    style::Colour,
    tags::{Block, Tag, blocks},
    time,
};

/// The tags that SRT has, by their ASS names.
pub(crate) const TAGS: [&str; 9] = ["b", "i", "u", "s", "c", "1c", "fn", "fs", "an"];

/// The times in a row like `00:00:04,070 --> 00:00:10,04`, and whether that is
/// all there is in it.
fn times(row: &str) -> Option<(Span, bool)> {
    let (start, rest) = row.split_once("-->")?;
    let rest = rest.trim_start();
    let end = rest.split_whitespace().next()?;
    let read = |text: &str| {
        let text = text.trim();
        let good = text.contains(':') && text.bytes().all(|b| b.is_ascii_digit() || matches!(b, b':' | b',' | b'.'));
        good.then(|| time::parse_any(text)).flatten()
    };
    Some((Span { start: read(start)?, end: read(end)? }, rest.len() == end.len()))
}

/// `None` when no row has a pair of times.
pub fn read(text: &str) -> Option<Loaded> {
    let text = text.trim_start_matches('\u{feff}');
    let old_mac;
    let text = if text.contains('\n') {
        text
    } else {
        old_mac = text.replace('\r', "\n");
        &old_mac
    };
    let rows: Vec<&str> = text.split('\n').map(|row| row.trim_end_matches('\r')).collect();
    // The first row of each subtitle, which is its number if it has one, the
    // row of its times, and the times.
    let cues: Vec<(usize, usize, Span, bool)> = rows
        .iter()
        .enumerate()
        .filter_map(|(at, row)| {
            let (span, clean) = times(row.trim())?;
            let number = |row: &str| !row.trim().is_empty() && row.trim().bytes().all(|b| b.is_ascii_digit());
            Some((at - usize::from(at > 0 && number(rows[at - 1])), at, span, clean))
        })
        .collect();
    let mut warnings = Vec::new();
    for at in (0..cues.first()?.0).filter(|&at| !rows[at].trim().is_empty()) {
        warnings.push(Warning { row: at + 1, kind: WarningKind::TextDropped });
    }
    let mut lines = Vec::with_capacity(cues.len());
    for (n, &(_, at, span, clean)) in cues.iter().enumerate() {
        if !clean {
            warnings.push(Warning { row: at + 1, kind: WarningKind::LineRepaired });
        }
        let end = cues.get(n + 1).map_or(rows.len(), |next| next.0);
        let body = rows.get(at + 1..end).unwrap_or_default();
        let blank = body.iter().rev().take_while(|row| row.trim().is_empty()).count();
        let text = to_ass(&body[..body.len() - blank].join("\\N"));
        lines.push((span, Line { text: text.into(), ..Line::default() }));
    }
    let mut document = ass::template();
    document.insert(0, lines);
    Some(Loaded { document, warnings })
}

/// What a `<font>` sets: the values of `\fn`, `\fs` and `\c`.
#[derive(Debug, Clone, Default, PartialEq)]
struct Font([Option<String>; 3]);

const FONT_TAGS: [&str; 3] = ["fn", "fs", "c"];

/// A tag at the start of `text`: its name in lower case, its attributes and
/// its length. `None` when that is no tag of SRT.
fn srt_tag(text: &str) -> Option<(String, &str, usize)> {
    let end = 1 + text[1..].find(['<', '>']).filter(|at| text[1 + at..].starts_with('>'))?;
    let inside = text[1..end].trim_end_matches('/');
    let name = inside.split(char::is_whitespace).next()?;
    let known = ["b", "i", "u", "s", "font"].contains(&name.trim_start_matches('/').to_ascii_lowercase().as_str());
    known.then(|| (name.to_ascii_lowercase(), &inside[name.len()..], end + 1))
}

/// The font after a `<font ...>`; `None` when an attribute makes no sense.
fn font(mut attributes: &str, old: &Font) -> Option<Font> {
    let mut font = old.clone();
    loop {
        attributes = attributes.trim_start();
        if attributes.is_empty() {
            return Some(font);
        }
        let (name, rest) = attributes.split_once('=')?;
        let (value, rest) = match rest.chars().next()? {
            quote @ ('"' | '\'') => rest[1..].split_once(quote)?,
            _ => rest.split_once(char::is_whitespace).unwrap_or((rest, "")),
        };
        attributes = rest;
        match name.trim().to_ascii_lowercase().as_str() {
            "face" => font.0[0] = Some(value.to_owned()),
            "size" => font.0[1] = Some(value.to_owned()),
            "color" => font.0[2] = Some(format!("&H{:06X}&", html_colour(value)?.0)),
            _ => return None,
        }
    }
}

fn html_colour(text: &str) -> Option<Colour> {
    const NAMES: [(&str, u32); 17] = [
        ("white", 0xFF_FFFF),
        ("black", 0),
        ("red", 0xFF_0000),
        ("lime", 0x00_FF00),
        ("green", 0x00_8000),
        ("blue", 0x00_00FF),
        ("yellow", 0xFF_FF00),
        ("cyan", 0x00_FFFF),
        ("aqua", 0x00_FFFF),
        ("magenta", 0xFF_00FF),
        ("fuchsia", 0xFF_00FF),
        ("silver", 0xC0_C0C0),
        ("gray", 0x80_8080),
        ("maroon", 0x80_0000),
        ("olive", 0x80_8000),
        ("purple", 0x80_0080),
        ("orange", 0xFF_A500),
    ];
    let named = NAMES.iter().find(|(name, _)| text.eq_ignore_ascii_case(name)).map(|(_, rgb)| *rgb);
    let digits = text.strip_prefix('#').unwrap_or(text);
    let hex = || (digits.len() == 6).then(|| u32::from_str_radix(digits, 16).ok()).flatten();
    let rgb = named.or_else(hex)?;
    Some(Colour(rgb >> 16 | rgb & 0xFF00 | (rgb & 0xFF) << 16))
}

/// The line of a subtitle that came without a file around it.
pub(crate) fn line(text: &str) -> Line {
    let rows: Vec<&str> = text.trim_end().lines().collect();
    Line { text: to_ass(&rows.join("\\N")).into(), ..Line::default() }
}

fn to_ass(srt: &str) -> String {
    let mut out = String::with_capacity(srt.len());
    // How deep each of b, i, u and s is nested.
    let mut levels = [0_u32; 4];
    let mut fonts: Vec<Font> = Vec::new();
    let mut rest = srt;
    // Tags next to each other share their braces.
    let mut tagged = 0;
    let mut tag = |out: &mut String, tag: &str| {
        if tagged > 0 && tagged == out.len() {
            out.pop();
        } else {
            out.push('{');
        }
        out.push_str(tag);
        out.push('}');
        tagged = out.len();
    };
    while let Some(at) = rest.find('<') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let Some((name, attributes, length)) = srt_tag(rest) else {
            out.push('<');
            rest = &rest[1..];
            continue;
        };
        let closes = name.starts_with('/');
        let name = name.trim_start_matches('/');
        if let Some(which) = ["b", "i", "u", "s"].iter().position(|toggle| *toggle == name) {
            let level = &mut levels[which];
            if closes {
                if *level == 1 {
                    tag(&mut out, &format!("\\{name}"));
                }
                *level = level.saturating_sub(1);
            } else {
                if *level == 0 {
                    tag(&mut out, &format!("\\{name}1"));
                }
                *level += 1;
            }
        } else {
            let old = fonts.last().cloned().unwrap_or_default();
            let new = if closes {
                fonts.pop();
                fonts.last().cloned().unwrap_or_default()
            } else {
                let Some(new) = font(attributes, &old) else {
                    out.push_str(&rest[..length]);
                    rest = &rest[length..];
                    continue;
                };
                fonts.push(new.clone());
                new
            };
            for ((name, old), new) in FONT_TAGS.iter().zip(&old.0).zip(&new.0) {
                if old != new {
                    tag(&mut out, &format!("\\{name}{}", new.as_deref().unwrap_or("")));
                }
            }
        }
        rest = &rest[length..];
    }
    out + rest
}

/// `00:00:01,234`
fn write_time(out: &mut String, ms: i32) {
    let ms = ms.max(0);
    let _ = write!(out, "{:02}:{:02}:{:02},{:03}", ms / 3_600_000, ms / 60_000 % 60, ms / 1000 % 60, ms % 1000);
}

/// The file: every line that is no comment and has text, in the order of
/// their start.
pub fn write(document: &Document) -> String {
    let shown = |(span, line): (Span, &Line)| {
        let text = if line.comment { String::new() } else { to_srt(&line.text) };
        (!text.is_empty()).then_some((span, text))
    };
    let mut lines: Vec<(Span, String)> = document.iter().filter_map(shown).collect();
    lines.sort_by_key(|(span, _)| span.start);
    let mut out = String::from("\u{feff}");
    for (n, (span, text)) in lines.into_iter().enumerate() {
        let _ = write!(out, "{}\r\n", n + 1);
        write_time(&mut out, span.start);
        out.push_str(" --> ");
        write_time(&mut out, span.end);
        out.push_str("\r\n");
        out.push_str(&text.replace("\\N", "\r\n"));
        out.push_str("\r\n\r\n");
    }
    out
}

/// A tag of SRT that is open.
#[derive(Debug, Clone, PartialEq)]
enum Open {
    Toggle(String),
    Font(Font),
}

impl Open {
    fn start(&self) -> String {
        match self {
            Open::Toggle(name) => format!("<{name}>"),
            Open::Font(font) => {
                let mut out = "<font".to_owned();
                for (name, value) in ["face", "size", "color"].iter().zip(&font.0) {
                    if let Some(value) = value {
                        let _ = write!(out, " {name}=\"{value}\"");
                    }
                }
                out + ">"
            }
        }
    }

    fn end(&self) -> String {
        match self {
            Open::Toggle(name) => format!("</{name}>"),
            Open::Font(_) => "</font>".to_owned(),
        }
    }
}

/// Changes what is to be open by an ASS tag.
fn apply(wanted: &mut Vec<Open>, tag: &Tag<'_>) {
    let value = tag.value.trim();
    match tag.name {
        "b" | "i" | "u" | "s" => {
            let toggle = Open::Toggle(tag.name.to_owned());
            if tag.number() == 0 {
                wanted.retain(|open| *open != toggle);
            } else if !wanted.contains(&toggle) {
                wanted.push(toggle);
            }
        }
        "fn" | "fs" | "c" | "1c" => {
            let at = wanted.iter().position(|open| matches!(open, Open::Font(_)));
            let old = match at.map(|at| wanted.remove(at)) {
                Some(Open::Font(font)) => font,
                _ => Font::default(),
            };
            let mut font = old.clone();
            let which = FONT_TAGS.iter().position(|name| *name == tag.name).unwrap_or(2);
            font.0[which] = if which == 2 {
                let bgr = Colour::parse(value).filter(|_| !value.is_empty()).map(|colour| colour.0);
                bgr.map(|c| format!("#{:02x}{:02x}{:02x}", c & 0xFF, c >> 8 & 0xFF, c >> 16 & 0xFF))
            } else {
                Some(value.replace('"', "")).filter(|value| !value.is_empty())
            };
            if font != Font::default() {
                // In its old place while it is the same tag.
                let at = at.filter(|_| font == old).unwrap_or(wanted.len());
                wanted.insert(at, Open::Font(font));
            }
        }
        "r" => wanted.clear(),
        _ => {}
    }
}

/// The text of a line as SRT has it, with `\N` for a new row.
pub(crate) fn to_srt(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut open: Vec<Open> = Vec::new();
    let mut wanted: Vec<Open> = Vec::new();
    // Closes and opens tags so that they never overlap.
    let settle = |out: &mut String, open: &mut Vec<Open>, wanted: &[Open]| {
        let same = open.iter().zip(wanted).take_while(|(open, wanted)| open == wanted).count();
        for tag in open.drain(same..).rev() {
            out.push_str(&tag.end());
        }
        for tag in &wanted[same..] {
            out.push_str(&tag.start());
            open.push(tag.clone());
        }
    };
    for block in blocks(text) {
        match block {
            Block::Text(text) => {
                let text = text.replace(['\r', '\n'], "");
                if !text.is_empty() {
                    settle(&mut out, &mut open, &wanted);
                    out.push_str(&text.replace("\\h", " ").replace("\\n", "\\N"));
                }
            }
            Block::Tags(tags) => {
                for tag in tags {
                    // Players know this one also in SRT.
                    if tag.name == "an" {
                        let _ = write!(out, "{{\\an{}}}", tag.number());
                    }
                    apply(&mut wanted, &tag);
                }
            }
            Block::Comment(_) | Block::Drawing(_) => {}
        }
    }
    settle(&mut out, &mut open, &[]);
    // Blank rows at the end cannot be told from the one after each line.
    while let Some((head, last)) = out.rsplit_once("\\N")
        && last.trim().is_empty()
    {
        out.truncate(head.len());
    }
    if out.trim().is_empty() {
        out.clear();
    }
    out
}
