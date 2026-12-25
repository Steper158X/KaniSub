// Copyright 2026 KaniSub contributors
// SPDX-License-Identifier: Apache-2.0

//! Which lines may be told to be wider than the picture. Whoever draws them
//! finds how wide they are.

use crate::{
    document::{Document, Line},
    style::Style,
    tags::{Block, Tag, blocks},
};

/// How far a letter may stand out, in parts of the picture's width. Two
/// columns of 1920 are not seen, and what draws differs by that much.
pub const TOLERANCE: f64 = 0.001;

/// Tags that put text where its writer wants it, and those that turn it.
const PLACING: [&str; 11] = ["pos", "move", "clip", "iclip", "fr", "frx", "fry", "frz", "fax", "fay", "org"];
/// What changes how wide a text is while it is on the picture.
const GROWING: [&str; 5] = ["\\fs", "\\fr", "\\fa", "\\clip", "\\iclip"];

/// The style a line has, as libass looks for it: the last of that name, and
/// for a name that is not there `Default` or the first.
pub fn style_of<'a>(styles: &'a [Style], name: &str) -> Option<&'a Style> {
    let name = name.trim_start_matches('*');
    let name = if name.eq_ignore_ascii_case("Default") { "Default" } else { name };
    let named = |name: &str| styles.iter().rfind(|style| style.name.trim_start_matches('*') == name);
    named(name).or_else(|| named("Default")).or(styles.first())
}

/// The styles that a line changes to with `\r`.
pub fn resets(text: &str) -> Vec<&str> {
    if !text.contains("\\r") {
        return Vec::new();
    }
    let names = tags(text).filter(|tag| tag.name == "r").map(|tag| tag.value.trim());
    names.filter(|name| !name.is_empty()).collect()
}

fn tags(text: &str) -> impl Iterator<Item = Tag<'_>> {
    let tags = blocks(text).into_iter().filter_map(|block| match block {
        Block::Tags(tags) => Some(tags),
        _ => None,
    });
    tags.flatten()
}

/// Whether a line is one of speech, that ought to be inside the picture as a
/// whole. A sign, a drawing, and what moves or turns may be outside on
/// purpose. `styles` are those of the script.
pub fn is_judged(line: &Line, styles: &[Style]) -> bool {
    let effect = line.effect.trim_start();
    if line.comment || line.text.trim().is_empty() || ["Banner", "Scroll"].iter().any(|e| effect.starts_with(e)) {
        return false;
    }
    let Some(style) = style_of(styles, &line.style) else { return false };
    let upright = |style: &Style| style.angle == 0.0 && !style.font.trim_start().starts_with('@');
    if !upright(style) || margins(line, style).iter().any(|&margin| margin < 0) {
        return false;
    }
    if !line.text.contains('{') {
        return true;
    }
    blocks(&line.text).iter().all(|block| match block {
        Block::Text(_) | Block::Comment(_) => true,
        Block::Drawing(drawing) => drawing.trim().is_empty(),
        Block::Tags(tags) => tags.iter().all(|tag| match tag.name {
            "t" => !GROWING.iter().any(|name| tag.value.contains(name)),
            "fn" => !tag.value.trim_start().starts_with('@'),
            "r" => styles.iter().find(|style| style.name == tag.value.trim()).is_none_or(upright),
            name => !PLACING.contains(&name),
        }),
    })
}

/// The margins at the left and the right that hold for a line: its own, or
/// those of its style where it has none.
pub fn margins(line: &Line, style: &Style) -> [i32; 2] {
    [0, 1].map(|side| if line.margins[side] == 0 { style.margins[side] } else { line.margins[side] })
}

/// The size a script is written for, with what libass takes for a side that
/// is not given. None when neither is.
pub fn resolution(script: &Document) -> Option<(i32, i32)> {
    let side = |key| {
        let value = script.value("Script Info", key)?;
        let digits = value.split(|c: char| !c.is_ascii_digit()).next()?;
        digits.parse::<i32>().ok().filter(|&side| side > 0)
    };
    match (side("PlayResX"), side("PlayResY")) {
        (None, None) => None,
        (Some(width), Some(height)) => Some((width, height)),
        (Some(1280), None) => Some((1280, 1024)),
        (Some(width), None) => Some((width, (width - 1 - (width - 1) / 4).max(1))),
        (None, Some(1024)) => Some((1280, 1024)),
        (None, Some(height)) => Some((height.saturating_add(height / 3), height)),
    }
}

/// The size of the picture a script was made on, for when there is none.
pub fn picture(script: &Document) -> Option<(usize, usize)> {
    let side =
        |key| script.value("Script Info", key).and_then(|value| value.parse::<i32>().ok()).filter(|&side| side > 0);
    let (width, height) = side("LayoutResX").zip(side("LayoutResY")).or_else(|| resolution(script))?;
    // More than any video has, as the size of a file somebody sent.
    const MOST: i32 = 16_384;
    (width <= MOST && height <= MOST).then_some((width as usize, height as usize))
}

/// A script for a file that has no styles, as SRT, with the smallest letters
/// that players are known to show such a file in at first: mpv's 38 of 720.
/// FFmpeg has 40, VLC 45, and mpv had 55 until 2024. A line that is too wide
/// even so is too wide for everybody.
pub fn smallest(script: &Document) -> Document {
    let mut script = script.without_lines();
    let (_, height) = resolution(&script).unwrap_or((384, 288));
    let size = f64::from(height) * 38.0 / 720.0;
    for (index, style) in script.styles().into_iter().enumerate() {
        script.set_style(
            index,
            &Style { font: "Arial".into(), size, margins: [0; 3], name: style.name, ..Style::default() },
        );
    }
    script
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speech_is_judged_and_signs_are_not() {
        let slanted = Style { name: "Slanted".into(), angle: 5.0, ..Style::default() };
        let styles = [Style::default(), slanted];
        let line = |text: &str| Line { text: text.into(), ..Line::default() };
        let judged = |text: &str| is_judged(&line(text), &styles);
        for text in [
            "speech",
            "{\\an8\\i1}above{\\r}",
            "{a note}said",
            "{\\fad(100,100)}in",
            "{\\t(\\1c&HFF&)}red",
            "{\\p0}no",
            "{\\q2\\k20}ka{\\k10}ra",
            "{\\rNone}no such style",
        ] {
            assert!(judged(text), "{text}");
        }
        for text in [
            "",
            "  ",
            "{\\pos(1,2)}sign",
            "{\\an5\\move(0,0,1,1)}moves",
            "{\\frz10}turned",
            "{\\fax0.2}leans",
            "{\\clip(0,0,1,1)}cut",
            "{\\p1}m 0 0 l 1 1",
            "{\\t(\\fscx200)}grows",
            "{\\t(0,10,\\frz10)}turns",
            "{\\fn@Tahoma}down",
            "a{\\rSlanted}b",
        ] {
            assert!(!judged(text), "{text}");
        }
        let with = |change: fn(&mut Line)| {
            let mut line = line("speech");
            change(&mut line);
            is_judged(&line, &styles)
        };
        assert!(!with(|line| line.comment = true));
        assert!(!with(|line| line.effect = "Banner;10".into()));
        assert!(!with(|line| line.style = "Slanted".into()));
        assert!(!with(|line| line.margins[0] = -5));
        assert!(with(|line| line.style = "Gone".into()));
        assert!(!is_judged(&line("no styles"), &[]));
    }

    #[test]
    fn the_style_and_size_libass_takes() {
        let named = |name: &str, size| Style { name: name.into(), size, ..Style::default() };
        let styles = [named("A", 1.0), named("Default", 2.0), named("A", 3.0)];
        let size = |name| style_of(&styles, name).map(|style| style.size);
        assert_eq!([size("A"), size("*A"), size("default"), size("a")], [Some(3.0), Some(3.0), Some(2.0), Some(2.0)]);
        let mut script = Document::default();
        assert_eq!(resolution(&script), None);
        script.set_value("Script Info", "PlayResY", Some("720"));
        assert_eq!(resolution(&script), Some((960, 720)));
        script.set_value("Script Info", "PlayResX", Some("1280"));
        assert_eq!(resolution(&script), Some((1280, 720)));
        script.set_value("Script Info", "PlayResY", None);
        assert_eq!(resolution(&script), Some((1280, 1024)));
        assert_eq!(resets("{\\rA}x{\\r}y{\\i1\\rB b}"), ["A", "B b"]);
    }
}
