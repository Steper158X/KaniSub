// Copyright 2026 KaniSub contributors
// SPDX-License-Identifier: Apache-2.0

//! What a file holds besides its lines: script info, styles, attachments and
//! anything else. Every section is kept as it was written, and a change
//! rewrites only the row it is about.

use std::{
    ops::{Deref, DerefMut, Range},
    sync::Arc,
};

use crate::{
    ass,
    document::Document,
    style::{self, Style},
};

/// The columns of `[Events]` as every program expects them.
pub(crate) const EVENT_FORMAT: &str = "Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text";

/// A part of the file under a heading like `[Fonts]`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Section {
    /// The heading's row; empty for rows before the first heading.
    pub heading: String,
    /// The rows below it, each ending in `\n`.
    pub text: Text,
}

/// The text of a section. Copies share it until one changes: fonts in a script
/// are megabytes, and every step of the history is a copy.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Text(Arc<String>);

impl Deref for Text {
    type Target = String;

    fn deref(&self) -> &String {
        &self.0
    }
}

impl DerefMut for Text {
    fn deref_mut(&mut self) -> &mut String {
        Arc::make_mut(&mut self.0)
    }
}

impl From<String> for Text {
    fn from(text: String) -> Self {
        Text(Arc::new(text))
    }
}

impl std::fmt::Display for Text {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl Section {
    /// Whether this is the section `name`, given without brackets.
    pub fn is(&self, name: &str) -> bool {
        let heading = self.heading.trim();
        heading.strip_prefix('[').and_then(|h| h.strip_suffix(']')).is_some_and(|h| h.eq_ignore_ascii_case(name))
    }

    fn is_styles(&self) -> bool {
        self.is("V4+ Styles") || self.is("V4 Styles")
    }

    /// The bytes of each row, without its line end.
    pub(crate) fn rows(&self) -> impl Iterator<Item = Range<usize>> {
        let mut at = 0;
        self.text.split_inclusive('\n').map(move |row| {
            let start = at;
            at += row.len();
            start..start + row.strip_suffix('\n').unwrap_or(row).len()
        })
    }

    /// Where a row goes that is added at the end: before the blank rows that
    /// part this section from the next.
    pub(crate) fn end(&self) -> usize {
        let end = self.rows().filter(|row| !self.text[row.clone()].trim().is_empty()).last();
        end.map_or(0, |row| (row.end + 1).min(self.text.len()))
    }

    fn insert(&mut self, at: usize, row: &str) {
        self.text.insert_str(at, &format!("{row}\n"));
    }

    fn remove(&mut self, row: Range<usize>) {
        let end = (row.end + 1).min(self.text.len());
        self.text.replace_range(row.start..end, "");
    }

    /// The row and value of each `key: value` with this key.
    fn values<'a>(&'a self, key: &str) -> impl Iterator<Item = (Range<usize>, &'a str)> {
        self.rows().filter_map(move |row| {
            let (name, value) = self.text[row.clone()].split_once(':')?;
            name.trim().eq_ignore_ascii_case(key).then(|| (row, value.trim()))
        })
    }
}

/// The file around the lines.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Frame {
    pub before: Vec<Section>,
    /// The heading of the lines; `None` while the file has no such section.
    pub heading: Option<String>,
    pub format: String,
    /// Columns of the lines that KaniSub does not know, by name. They are
    /// written just before the text.
    pub columns: Vec<String>,
    /// Rows after the last line.
    pub tail: String,
    pub after: Vec<Section>,
    pub crlf: bool,
}

impl Default for Frame {
    fn default() -> Self {
        Frame {
            before: Vec::new(),
            heading: None,
            format: EVENT_FORMAT.to_owned(),
            columns: Vec::new(),
            tail: String::new(),
            after: Vec::new(),
            crlf: true,
        }
    }
}

impl Frame {
    fn sections(&self) -> impl Iterator<Item = &Section> {
        self.before.iter().chain(&self.after)
    }

    /// About how many bytes `other` does not have.
    pub fn weight(&self, other: &Frame) -> usize {
        let is_shared = |section: &&Section| other.sections().any(|other| Arc::ptr_eq(&section.text.0, &other.text.0));
        self.sections().filter(|section| !is_shared(section)).map(|section| section.text.len()).sum()
    }

    fn section_mut(&mut self, wanted: impl Fn(&Section) -> bool) -> Option<&mut Section> {
        self.before.iter_mut().chain(&mut self.after).find(|section| wanted(section))
    }

    /// The section `name`, made when the file has none.
    pub(crate) fn section(&mut self, name: &str) -> &mut Section {
        if !self.sections().any(|section| section.is(name)) {
            // A blank row parts it from the section before.
            if let Some(last) = self.before.last_mut()
                && !(last.text.is_empty() || last.text.ends_with("\n\n"))
            {
                last.text.push('\n');
            }
            let text = if name.ends_with("Styles") { format!("{}\n\n", style::FORMAT) } else { "\n".into() };
            let at = if name == "Script Info" { 0 } else { self.before.len() };
            self.before.insert(at, Section { heading: format!("[{name}]"), text: text.into() });
        }
        self.section_mut(|section| section.is(name)).expect("it was just made")
    }
}

impl Document {
    /// The value of a key: `value("Script Info", "PlayResX")`.
    pub fn value<'a>(&'a self, section: &str, key: &str) -> Option<&'a str> {
        self.frame.sections().filter(|s| s.is(section)).find_map(|s| s.values(key).next().map(|(_, value)| value))
    }

    /// Changes the value of a key, or takes it out.
    pub fn set_value(&mut self, section: &str, key: &str, value: Option<&str>) {
        if self.value(section, key) == value {
            return;
        }
        let section = self.frame_mut().section(section);
        let rows: Vec<_> = section.values(key).map(|(row, _)| row).collect();
        let row = value.map(|value| format!("{key}: {}", one_row(value)));
        for old in rows.iter().skip(usize::from(row.is_some())).rev() {
            section.remove(old.clone());
        }
        match (row, rows.first()) {
            (Some(row), Some(old)) => section.text.replace_range(old.clone(), &row),
            (Some(row), None) => section.insert(section.end(), &row),
            (None, _) => {}
        }
    }

    /// Sections of the file other than the lines'.
    pub fn sections(&self) -> impl Iterator<Item = &Section> {
        self.frame.sections()
    }

    /// The styles, in the order of the file.
    pub fn styles(&self) -> Vec<Style> {
        let sections = self.frame.sections().filter(|section| section.is_styles());
        sections.flat_map(|section| style_rows(section).map(|(_, style)| style).collect::<Vec<_>>()).collect()
    }

    /// Changes the style number `index`, or adds one after the last. The
    /// columns KaniSub does not know stay as they are.
    pub fn set_style(&mut self, index: usize, style: &Style) {
        let frame = self.frame_mut();
        let mut left = index;
        for section in frame.before.iter_mut().chain(&mut frame.after).filter(|section| section.is_styles()) {
            let rows: Vec<_> = style_rows(section).collect();
            if let Some((row, old)) = rows.get(left) {
                if old != style {
                    let layout = layout_at(section, row.start);
                    let written = layout.write(style, &section.text[row.clone()]);
                    section.text.replace_range(row.clone(), &written);
                }
                return;
            }
            left -= rows.len();
        }
        let name = if frame.sections().any(|section| section.is("V4 Styles")) { "V4 Styles" } else { "V4+ Styles" };
        let section = frame.section(name);
        let end = section.end();
        let row = layout_at(section, end).write(style, "");
        section.insert(end, &row);
    }

    /// Takes the style number `index` out.
    pub fn remove_style(&mut self, index: usize) {
        let frame = self.frame_mut();
        let mut left = index;
        for section in frame.before.iter_mut().chain(&mut frame.after).filter(|section| section.is_styles()) {
            let rows: Vec<_> = style_rows(section).map(|(row, _)| row).collect();
            if let Some(row) = rows.get(left) {
                section.remove(row.clone());
                return;
            }
            left -= rows.len();
        }
    }

    /// Writes the styles in another order: `order[n]` is the one that comes
    /// as number `n`.
    pub(crate) fn reorder_styles(&mut self, order: &[usize], styles: &[Style]) {
        let frame = self.frame_mut();
        let mut rows: Vec<(usize, String)> = Vec::with_capacity(styles.len());
        let mut sections: Vec<_> =
            frame.before.iter_mut().chain(&mut frame.after).filter(|section| section.is_styles()).collect();
        for (number, section) in sections.iter().enumerate() {
            rows.extend(style_rows(section).map(|(row, _)| (number, section.text[row].to_owned())));
        }
        let mut at = 0;
        for (number, section) in sections.iter_mut().enumerate() {
            let places: Vec<_> = style_rows(section).map(|(row, _)| row).collect();
            // From the last, so that those before stay where they are.
            for (nth, place) in places.iter().enumerate().rev() {
                let from = order[at + nth];
                let (home, text) = &rows[from];
                let layout = layout_at(section, place.start);
                // Another section may have other columns.
                let text = if *home == number { text.clone() } else { layout.write(&styles[from], "") };
                section.text.replace_range(place.clone(), &text);
            }
            at += places.len();
        }
    }

    /// The same script with none of its lines.
    pub fn without_lines(&self) -> Document {
        let mut document = Document::default();
        document.frame = self.frame.clone();
        document
    }

    /// Whether all but the lines is the same.
    pub fn same_script(&self, other: &Document) -> bool {
        std::sync::Arc::ptr_eq(&self.frame, &other.frame) || self.frame.sections().eq(other.frame.sections())
    }

    /// Whether the file is SSA, the format before ASS.
    pub fn is_ssa(&self) -> bool {
        let old = |version: &str| version.trim().eq_ignore_ascii_case("v4.00");
        ass::is_marked(&self.frame.format)
            || self.value("Script Info", "ScriptType").is_some_and(old)
            || self.frame.sections().any(|section| section.is("V4 Styles"))
    }

    /// The same script as ASS.
    pub fn to_ass(&self) -> Document {
        let mut document = self.clone();
        document.set_value("Script Info", "ScriptType", Some("v4.00+"));
        let marked = ass::is_marked(&document.frame.format);
        let frame = document.frame_mut();
        EVENT_FORMAT.clone_into(&mut frame.format);
        for section in frame.before.iter_mut().chain(&mut frame.after).filter(|section| section.is("V4 Styles")) {
            let mut text = String::new();
            let mut rows = style_rows(section).peekable();
            for row in section.rows() {
                if let Some((_, style)) = rows.next_if(|(at, _)| *at == row) {
                    text.push_str(&style::Layout::new(None, false).write(&style, ""));
                } else if section.text[row.clone()].starts_with("Format:") {
                    text.push_str(style::FORMAT);
                } else {
                    text.push_str(&section.text[row]);
                }
                text.push('\n');
            }
            drop(rows);
            *section = Section { heading: "[V4+ Styles]".into(), text: text.into() };
        }
        if marked {
            // The mark is no layer.
            let rows: Vec<_> =
                document.iter().enumerate().filter(|(_, (_, line))| line.layer != 0).map(|(row, _)| row).collect();
            rows.into_iter().for_each(|row| document.update(row, |line| line.layer = 0));
        }
        document
    }

    pub(crate) fn frame_mut(&mut self) -> &mut Frame {
        std::sync::Arc::make_mut(&mut self.frame)
    }
}

/// The columns that hold for a row of a section of styles.
fn layout_at(section: &Section, at: usize) -> style::Layout {
    let format = section.text[..at].lines().rfind(|row| row.starts_with("Format:"));
    style::Layout::new(format, section.is("V4 Styles"))
}

fn style_rows(section: &Section) -> impl Iterator<Item = (Range<usize>, Style)> {
    let mut layout = style::Layout::new(None, section.is("V4 Styles"));
    section.rows().filter_map(move |row| {
        let text = &section.text[row.clone()];
        if text.starts_with("Format:") {
            layout = style::Layout::new(Some(text), section.is("V4 Styles"));
        }
        Some((row, layout.read(text)?))
    })
}

/// A value that stays in its row whatever is in it.
fn one_row(value: &str) -> String {
    value.replace(['\r', '\n'], " ")
}
