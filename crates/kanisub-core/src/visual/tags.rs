// Copyright 2026 KaniSub contributors
// SPDX-License-Identifier: Apache-2.0 AND ISC
//
// Ported from Aegisub src/visual_tool.cpp (commit b8896988).
// Copyright (c) 2013, Thomas Goyne <plorkyeran@aegisub.org>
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

//! What the visual tools read from the tags of a line, and how they put one
//! there.
//!
//! Aegisub writes all tags of the line anew when it changes one. Here only the
//! tag itself changes: everything else stays as it was typed.

use super::point::{Point, at};
use crate::{Line, Style};

/// The tags the tools know. One that others start with comes after them.
const KNOWN: [&str; 19] = [
    "alpha", "iclip", "clip", "move", "fscx", "fscy", "pos", "org", "pbo", "frx", "fry", "frz", "fax", "fay", "fr",
    "fs", "an", "a", "p",
];

fn name(tag: &str) -> &'static str {
    let after = tag.strip_prefix('\\').unwrap_or("");
    KNOWN.into_iter().find(|name| after.starts_with(name)).unwrap_or("")
}

/// Where the first override block of `text` ends, if `text` starts with one:
/// after its `{` and before its `}`.
fn block(text: &str) -> Option<(&str, &str)> {
    let (inside, after) = text.strip_prefix('{')?.split_once('}')?;
    // Without a tag it is a comment.
    (inside.is_empty() || inside.contains('\\')).then_some((inside, after))
}

/// The tags of a block, each with its backslash. What comes before the first
/// is one too.
fn tags(block: &str) -> Vec<&str> {
    let (mut all, mut start, mut depth) = (Vec::new(), 0, 0);
    for (index, c) in block.char_indices() {
        match c {
            '(' => depth += 1,
            ')' if depth > 0 => depth -= 1,
            '\\' if depth == 0 && index > start => {
                all.push(&block[start..index]);
                start = index;
            }
            _ => {}
        }
    }
    if start < block.len() {
        all.push(&block[start..]);
    }
    all
}

/// The values of a tag.
fn values(tag: &str) -> Vec<&str> {
    let value = tag[1 + name(tag).len()..].trim();
    let Some(inside) = value.strip_prefix('(') else {
        return if value.is_empty() { Vec::new() } else { vec![value] };
    };
    let (mut all, mut start, mut depth) = (Vec::new(), 0, 0);
    for (index, c) in inside.char_indices() {
        match c {
            '(' => depth += 1,
            ')' if depth > 0 => depth -= 1,
            ')' => {
                all.push(inside[start..index].trim());
                // What follows counts as one more.
                all.extend(Some(inside[index + 1..].trim()).filter(|rest| !rest.is_empty()));
                return all;
            }
            ',' if depth == 0 => {
                all.push(inside[start..index].trim());
                start = index + 1;
            }
            _ => {}
        }
    }
    all.push(inside[start..].trim());
    all
}

/// A number as C reads it: as much of the start as is one.
pub(super) fn number(text: &str) -> f64 {
    let text = text.trim_start();
    let sign = usize::from(text.starts_with(['-', '+']));
    let digits = |from: usize| text[from..].bytes().take_while(u8::is_ascii_digit).count();
    let mut end = sign + digits(sign);
    if text[end..].starts_with('.') {
        end += 1 + digits(end + 1);
    }
    if text[end..].starts_with(['e', 'E']) {
        let sign = usize::from(text[end + 1..].starts_with(['-', '+']));
        let exponent = digits(end + 1 + sign);
        if exponent > 0 {
            end += 1 + sign + exponent;
        }
    }
    text[..end].parse().unwrap_or(0.0)
}

fn whole(text: &str) -> i32 {
    let text = text.trim_start();
    let sign = usize::from(text.starts_with(['-', '+']));
    let digits = text[sign..].bytes().take_while(u8::is_ascii_digit).count();
    text[..sign + digits].parse().unwrap_or(0)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Move {
    pub from: Point,
    pub to: Point,
    /// From when until when, after the start of the line. Both zero is all of
    /// it.
    pub times: (i32, i32),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Clip {
    None,
    Rectangle(Point, Point),
    /// Its scale and its drawing.
    Drawing(i32, String),
}

/// The tags of all blocks of a line.
pub struct Tags<'a>(Vec<&'a str>);

impl<'a> Tags<'a> {
    pub fn of(text: &'a str) -> Self {
        let (mut all, mut rest) = (Vec::new(), text);
        while let Some(start) = rest.find('{') {
            rest = &rest[start..];
            // One that is never closed is text.
            let Some(end) = rest.find('}') else { break };
            if let Some((inside, _)) = block(rest) {
                all.extend(tags(inside));
            }
            rest = &rest[end + 1..];
        }
        Tags(all)
    }

    /// The values of the first tag of this name.
    fn find(&self, wanted: &str) -> Option<Vec<&'a str>> {
        self.0.iter().find(|tag| name(tag) == wanted).map(|tag| values(tag))
    }

    /// A place among the values of a tag; none if some of it is missing.
    fn place(&self, tag: &str, first: usize) -> Option<Point> {
        let values = self.find(tag)?;
        Some(at(number(values.get(first)?) as f32, number(values.get(first + 1)?) as f32))
    }

    fn value(&self, tag: &str) -> Option<f32> {
        self.find(tag)?.first().map(|value| number(value) as f32)
    }

    pub fn origin(&self) -> Option<Point> {
        self.place("org", 0)
    }

    pub fn movement(&self) -> Option<Move> {
        let values = self.find("move")?;
        let time = |index: usize| values.get(index).map_or(0, |time| whole(time));
        Some(Move { from: self.place("move", 0)?, to: self.place("move", 2)?, times: (time(4), time(5)) })
    }

    /// Where the line is, by its tags or its style. In a script of this size.
    pub fn position(&self, line: &Line, style: Option<&Style>, script: Point) -> Point {
        if let Some(place) = self.place("pos", 0).or_else(|| self.place("move", 0)) {
            return place;
        }
        let mut margins = line.margins;
        if let Some(style) = style {
            for (own, of_style) in margins.iter_mut().zip(style.margins) {
                if *own == 0 {
                    *own = of_style;
                }
            }
        }
        let [left, right, vertical] = margins.map(|margin| margin as f32);
        let said = match (self.find("an"), self.find("a")) {
            (Some(values), _) => values.first().map(|value| whole(value)),
            (None, Some(values)) => Some(from_ssa(values.first().map_or(2, |value| whole(value)))),
            (None, None) => None,
        };
        let alignment =
            said.filter(|a| (1..=9).contains(a)).unwrap_or_else(|| style.map_or(2, |style| style.alignment)) - 1;
        let x = match alignment % 3 {
            0 => left,
            1 => (script.x + left - right) / 2.0,
            _ => script.x - right,
        };
        let y = match alignment / 3 {
            0 => script.y - vertical,
            1 => script.y / 2.0,
            _ => vertical,
        };
        at(x.trunc(), y.trunc())
    }

    /// Around x, y and z, in degrees.
    pub fn rotation(&self, style: Option<&Style>) -> [f32; 3] {
        let of_style = style.map_or(0.0, |style| style.angle as f32);
        let around_z = if self.find("frz").is_some() { self.value("frz") } else { self.value("fr") };
        [self.value("frx").unwrap_or(0.0), self.value("fry").unwrap_or(0.0), around_z.unwrap_or(of_style)]
    }

    pub fn shear(&self) -> Point {
        at(self.value("fax").unwrap_or(0.0), self.value("fay").unwrap_or(0.0))
    }

    /// In percent.
    pub fn scale(&self, style: Option<&Style>) -> Point {
        let of_style = style.map_or(at(100.0, 100.0), |style| at(style.scale_x as f32, style.scale_y as f32));
        at(self.value("fscx").unwrap_or(of_style.x), self.value("fscy").unwrap_or(of_style.y))
    }

    /// What shows of the line, or with `true` what does not.
    pub fn clip(&self) -> (Clip, bool) {
        let hides = self.find("iclip");
        let is_inverse = hides.is_some();
        let Some(values) = hides.or_else(|| self.find("clip")) else { return (Clip::None, false) };
        let clip = match values[..] {
            [] => Clip::None,
            [left, top, right, bottom] => {
                let side = |text| number(text) as f32;
                Clip::Rectangle(at(side(left), side(top)), at(side(right), side(bottom)))
            }
            [scale, drawing] => Clip::Drawing(whole(scale).max(1), drawing.to_owned()),
            [drawing, ..] => Clip::Drawing(1, drawing.to_owned()),
        };
        (clip, is_inverse)
    }
}

fn from_ssa(alignment: i32) -> i32 {
    match alignment {
        1..=3 => alignment,
        5..=7 => alignment + 2,
        9..=11 => alignment - 5,
        _ => 2,
    }
}

/// The tag that cannot stand beside this one.
fn rival(tag: &str) -> Option<&'static str> {
    Some(match tag {
        "frz" => "fr",
        "pos" => "move",
        "move" => "pos",
        "clip" => "iclip",
        "iclip" => "clip",
        _ => return None,
    })
}

/// `text` with this tag at the end of its first block, instead of the ones
/// there that say the same. Without a block at the start it gets one.
pub fn set(text: &str, tag: &str, value: &str) -> String {
    let Some((inside, after)) = block(text) else { return format!("{{\\{tag}{value}}}{text}") };
    format!("{{{}\\{tag}{value}}}{after}", without(inside, tag))
}

fn without(block: &str, tag: &str) -> String {
    let is_other = |one: &&str| name(one) != tag && Some(name(one)) != rival(tag);
    tags(block).into_iter().filter(is_other).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const HD: Point = at(1920.0, 1080.0);

    fn position(text: &str) -> Point {
        Tags::of(text).position(&Line::default(), None, HD)
    }

    #[test]
    fn a_place_is_the_first_that_is_said() {
        assert_eq!(position("a{\\b1}b{\\pos( 1.5 , 2 )}{\\pos(3,4)}"), at(1.5, 2.0));
        assert_eq!(position("{\\move(5,6,7,8)\\pos(3,4)}"), at(3.0, 4.0));
        assert_eq!(position("{\\move(5,6,7,8)}"), at(5.0, 6.0));
        // Half a place is none, nor is one in a comment or never closed.
        for text in ["{\\pos(1)}", "{pos(1,2)}", "{\\pos(1,2)", ""] {
            assert_eq!(position(text), at(960.0, 1080.0), "{text}");
        }
        let moves = |text| Tags::of(text).movement();
        let there = |times| Some(Move { from: at(1.0, 2.0), to: at(3.0, 4.0), times });
        assert_eq!(moves("{\\move(1,2,3,4)}"), there((0, 0)));
        assert_eq!(moves("{\\move(1,2,3,4,50,60)}"), there((50, 60)));
        assert_eq!(moves("{\\move(1,2,3)}"), None);
        assert_eq!(Tags::of("{\\org(1,2)}").origin(), Some(at(1.0, 2.0)));
    }

    #[test]
    fn without_one_it_is_where_the_style_puts_it() {
        let style = Style { alignment: 9, margins: [11, 21, 31], ..Style::default() };
        let line = Line { margins: [0, 40, 0], ..Line::default() };
        let place = |text: &str| Tags::of(text).position(&line, Some(&style), HD);
        assert_eq!(place(""), at(1880.0, 31.0));
        assert_eq!(place("{\\an1}"), at(11.0, 1049.0));
        assert_eq!(place("{\\an5}"), at(945.0, 540.0));
        // As SSA counts, and numbers that are no alignment.
        assert_eq!(place("{\\a6}"), at(945.0, 31.0));
        assert_eq!(place("{\\a10}"), at(945.0, 540.0));
        assert_eq!(place("{\\an0}{\\a1}"), at(1880.0, 31.0));
        assert_eq!(place("{\\alpha&H20&}"), at(1880.0, 31.0));
    }

    #[test]
    fn turns_and_sizes_come_from_the_tag_or_the_style() {
        let style = Style { angle: 12.0, scale_x: 80.0, scale_y: 120.0, ..Style::default() };
        let of = |text: &str| (Tags::of(text).rotation(Some(&style)), Tags::of(text).scale(Some(&style)));
        assert_eq!(of(""), ([0.0, 0.0, 12.0], at(80.0, 120.0)));
        assert_eq!(of("{\\frx1\\fry2.5\\fr3\\fscx50}"), ([1.0, 2.5, 3.0], at(50.0, 120.0)));
        assert_eq!(of("{\\fr3\\frz-4}").0, [0.0, 0.0, -4.0]);
        // What an animation changes is not what the line starts with.
        assert_eq!(of("{\\t(0,500,\\frz90\\clip(0,0,1,1)\\fscx200)}").0, [0.0, 0.0, 12.0]);
        assert_eq!(Tags::of("{\\fax.5\\fay-1e-1}").shear(), at(0.5, -0.1));
    }

    #[test]
    fn clips_are_rectangles_or_drawings() {
        let of = |text| Tags::of(text).clip();
        assert_eq!(of("{\\clip(1,2,3.5,4)}"), (Clip::Rectangle(at(1.0, 2.0), at(3.5, 4.0)), false));
        assert_eq!(of("{\\clip(1,2,3,4)\\iclip(m 0 0)}"), (Clip::Drawing(1, "m 0 0".into()), true));
        assert_eq!(of("{\\clip(3, m 0 0 l 1 1 )}"), (Clip::Drawing(3, "m 0 0 l 1 1".into()), false));
        assert_eq!(of("text"), (Clip::None, false));
    }

    #[test]
    fn a_tag_goes_to_the_end_of_the_first_block() {
        for (before, after) in [
            ("text", "{\\pos(1,2)}text"),
            ("", "{\\pos(1,2)}"),
            ("{}text", "{\\pos(1,2)}text"),
            ("{\\an8}text", "{\\an8\\pos(1,2)}text"),
            ("{\\pos(9,9)\\an8\\move(1,1,1,1)}a{\\pos(3,3)}", "{\\an8\\pos(1,2)}a{\\pos(3,3)}"),
            // Notes, text before a block and one that is never closed.
            ("{note}a{\\b1}b", "{\\pos(1,2)}{note}a{\\b1}b"),
            ("a{\\b1}b", "{\\pos(1,2)}a{\\b1}b"),
            ("{\\b1 text", "{\\pos(1,2)}{\\b1 text"),
            // Everything else keeps its spaces and its mistakes.
            (
                "{*\\b1 \\fad( 1, 2 )\\pbo3\\pos(1 , 2)\\zz}a{ \\i1 }",
                "{*\\b1 \\fad( 1, 2 )\\pbo3\\zz\\pos(1,2)}a{ \\i1 }",
            ),
        ] {
            assert_eq!(set(before, "pos", "(1,2)"), after, "{before}");
        }
        let animated = "{\\fr10\\t(\\clip(0,0,1,1)\\frz20)\\frx5}a";
        assert_eq!(set(animated, "frz", "30"), "{\\t(\\clip(0,0,1,1)\\frz20)\\frx5\\frz30}a");
        assert_eq!(set("{\\clip(1,2,3,4)}a", "iclip", "(m 0 0 )"), "{\\iclip(m 0 0 )}a");
    }

    #[test]
    fn numbers_are_read_as_far_as_they_go() {
        let read = ["12.5px", "-.5", "+3", "1e2", "1e", "x", "", "."].map(number);
        assert_eq!(read, [12.5, -0.5, 3.0, 100.0, 1.0, 0.0, 0.0, 0.0]);
        assert_eq!(["12.9", "-3x", "x"].map(whole), [12, -3, 0]);
    }
}
