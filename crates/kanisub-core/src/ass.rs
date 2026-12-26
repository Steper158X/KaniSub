// Copyright 2026 KaniSub contributors
// SPDX-License-Identifier: Apache-2.0

//! Reading and writing ASS and SSA. What KaniSub does not edit is written as
//! it was read; what it cannot read is told and kept.

use std::{
    collections::HashSet,
    fmt::{self, Write as _},
    sync::{Arc, OnceLock},
};

use crate::{
    document::{Document, Kept, Line, Span},
    script::{EVENT_FORMAT, Frame, Section, Text},
    style::{self, Style},
    time,
};

/// The file has no `[section]` at all.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotAss;

impl fmt::Display for NotAss {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("this is not an ASS or SSA file")
    }
}

impl std::error::Error for NotAss {}

/// Something in the file that is not as it should be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Warning {
    /// The row of the file, from 1.
    pub row: usize,
    pub kind: WarningKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WarningKind {
    /// A line that cannot be read, or that stands outside `[Events]`. It is
    /// not among the lines, but is written back.
    LineNotShown,
    /// A time or number that is not one, or a line that does not follow the
    /// format, was read as well as it could be and will be written that way.
    LineRepaired,
    /// A style with too few or too many values. It is written back.
    OddStyle,
    /// The file has no `[Events]`, so no lines.
    NoEvents,
    /// Text that belongs to no line and cannot be kept.
    TextDropped,
}

#[derive(Debug, Clone)]
pub struct Loaded {
    pub document: Document,
    pub warnings: Vec<Warning>,
}

static FONT: OnceLock<String> = OnceLock::new();

/// The font of new scripts, where it is not to be Tahoma. Only the first call
/// counts.
pub fn write_in(font: String) {
    let _ = FONT.set(font);
}

/// A new script: 1080p, one style and no lines.
pub fn template() -> Document {
    let mut document = Document::default();
    let font = FONT.get().map_or("Tahoma", String::as_str).into();
    let style = Style { font, size: 72.0, outline: 3.0, margins: [20, 20, 40], ..Style::default() };
    document.set_style(0, &style);
    let info = [
        ("ScriptType", "v4.00+"),
        ("WrapStyle", "0"),
        ("ScaledBorderAndShadow", "yes"),
        ("PlayResX", "1920"),
        ("PlayResY", "1080"),
    ];
    for (key, value) in info {
        document.set_value("Script Info", key, Some(value));
    }
    document
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Field {
    Layer,
    Start,
    End,
    Style,
    Name,
    MarginL,
    MarginR,
    MarginV,
    Effect,
    Text,
    /// The place in [`Frame::columns`].
    Unknown(usize),
}

const FIELDS: [Field; 10] = [
    Field::Layer,
    Field::Start,
    Field::End,
    Field::Style,
    Field::Name,
    Field::MarginL,
    Field::MarginR,
    Field::MarginV,
    Field::Effect,
    Field::Text,
];

/// What the columns of a `Format:` row are. Names not known are added to
/// `unknown`.
fn fields(format: &str, unknown: &mut Vec<String>) -> Vec<Field> {
    let names = format.split_once(':').map_or(format, |(_, names)| names).split(',').map(str::trim);
    names
        .map(|name| match name.to_ascii_lowercase().as_str() {
            "layer" | "marked" => Field::Layer,
            "start" => Field::Start,
            "end" => Field::End,
            "style" => Field::Style,
            "name" | "actor" => Field::Name,
            "marginl" => Field::MarginL,
            "marginr" => Field::MarginR,
            "marginv" => Field::MarginV,
            "effect" => Field::Effect,
            "text" => Field::Text,
            _ => Field::Unknown(unknown.iter().position(|known| known == name).unwrap_or_else(|| {
                unknown.push(name.to_owned());
                unknown.len() - 1
            })),
        })
        .collect()
}

/// The same style and actor names come back thousands of times: one copy of
/// each is enough.
#[derive(Default)]
struct Names {
    all: HashSet<Arc<str>>,
    last: [Arc<str>; 3],
}

impl Names {
    /// `column` tells apart names that are often the same as the line before.
    fn get(&mut self, column: usize, name: &str) -> Arc<str> {
        if *self.last[column] != *name {
            self.last[column] = self.all.get(name).cloned().unwrap_or_else(|| {
                let name: Arc<str> = name.into();
                self.all.insert(name.clone());
                name
            });
        }
        self.last[column].clone()
    }
}

/// Reads rows after `Dialogue:` and `Comment:`.
struct Reader {
    layout: Vec<Field>,
    names: Names,
}

impl Reader {
    fn new() -> Self {
        Reader { layout: FIELDS.to_vec(), names: Names::default() }
    }

    /// The line, and whether all of it was as it should be.
    fn line(&mut self, comment: bool, row: &str) -> Option<(Span, Line, bool)> {
        self.line_by_format(comment, row).or_else(|| {
            // Most programs never look at the format, and so write what they
            // like under one that is not theirs.
            let layout = std::mem::replace(&mut self.layout, FIELDS.to_vec());
            let line = if layout == FIELDS { None } else { self.line_by_format(comment, row) };
            self.layout = layout;
            line.map(|(span, line, _)| (span, line, false))
        })
    }

    fn line_by_format(&mut self, comment: bool, row: &str) -> Option<(Span, Line, bool)> {
        let mut span = Span::default();
        let mut line = Line { comment, ..Line::default() };
        let mut kept = Kept::default();
        let mut sound = true;
        let mut parts = row.strip_prefix(' ').unwrap_or(row).splitn(self.layout.len(), ',');
        for field in &self.layout {
            let part = parts.next()?;
            let mut number = |part: &str| {
                part.parse().unwrap_or_else(|_| {
                    sound = false;
                    whole(part)
                })
            };
            match field {
                Field::Layer => {
                    let part = part.trim();
                    let marked = part.get(..7).is_some_and(|name| name.eq_ignore_ascii_case("marked="));
                    line.layer = number(if marked { &part[7..] } else { part });
                }
                Field::Start | Field::End => {
                    if !part.contains(':') {
                        return None;
                    }
                    let time = time::parse(part).or_else(|| {
                        sound = false;
                        time::parse_any(part)
                    })?;
                    *(if *field == Field::Start { &mut span.start } else { &mut span.end }) = time;
                }
                Field::Style => line.style = self.names.get(0, part.trim()),
                Field::Name => line.actor = self.names.get(1, part.trim()),
                Field::MarginL => line.margins[0] = number(part.trim()),
                Field::MarginR => line.margins[1] = number(part.trim()),
                Field::MarginV => line.margins[2] = number(part.trim()),
                Field::Effect => line.effect = self.names.get(2, part.trim()),
                Field::Text => {
                    let (extradata, text) = split_extradata(part);
                    extradata.clone_into(&mut kept.extradata);
                    line.text = text.into();
                }
                Field::Unknown(at) => {
                    if kept.fields.len() <= *at {
                        kept.fields.resize(at + 1, String::new());
                    }
                    part.trim().clone_into(&mut kept.fields[*at]);
                }
            }
        }
        if kept != Kept::default() {
            line.kept = Some(Arc::new(kept));
        }
        Some((span, line, sound))
    }
}

/// The number a player makes of a value: as many digits as it starts with.
fn whole(text: &str) -> i32 {
    let digits = text.strip_prefix(['-', '+']).unwrap_or(text);
    let end = text.len() - digits.len() + digits.bytes().take_while(u8::is_ascii_digit).count();
    text[..end].parse().unwrap_or(0)
}

/// `{=1=2}` at the start of a text names data of Aegisub's scripts.
fn split_extradata(text: &str) -> (&str, &str) {
    let ids = text.strip_prefix('{').and_then(|rest| rest.split_once('}'));
    match ids {
        Some((ids, rest))
            if ids.starts_with('=')
                && ids[1..].split('=').all(|id| !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit())) =>
        {
            (ids, rest)
        }
        _ => ("", text),
    }
}

/// Reads a file's text. Only one without any section is refused.
pub fn read(text: &str) -> Result<Loaded, NotAss> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    if !text.contains('\n') && text.contains('\r') {
        return read(&text.replace('\r', "\n"));
    }
    let mut frame =
        Frame { crlf: text.split_once('\n').is_none_or(|(row, _)| row.ends_with('\r')), ..Frame::default() };
    let mut warnings = Vec::new();
    let mut reader = Reader::new();
    let mut lines: Vec<(Span, Line)> = Vec::new();
    let mut section = Section::default();
    // Rows since the last line.
    let mut rows = String::new();
    let (mut inside, mut formatted, mut any) = (false, false, false);
    // Whether the rows of an attachment go on, and those of a section may be
    // styles or lines.
    let (mut attached, mut attachments, mut styles) = (false, false, None::<style::Layout>);
    let close = |frame: &mut Frame, section: Section| {
        if !(section.heading.is_empty() && section.text.is_empty()) {
            (if frame.heading.is_none() { &mut frame.before } else { &mut frame.after }).push(section);
        }
    };

    for (at, row) in text.lines().enumerate() {
        let row = row.trim_end_matches('\r');
        let mut warn = |kind| warnings.push(Warning { row: at + 1, kind });
        // Data of an attachment may look like a heading.
        let data = attached && !row.is_empty() && row.len() <= 80 && row.bytes().all(|b| (33..97).contains(&b));
        attached = data && row.len() == 80;
        let trimmed = row.trim();
        if !data && trimmed.starts_with('[') && trimmed.ends_with(']') {
            any = true;
            let next = Section { heading: row.to_owned(), text: Text::default() };
            if inside {
                frame.tail.push_str(&std::mem::take(&mut rows));
            } else {
                close(&mut frame, std::mem::take(&mut section));
            }
            inside = next.is("Events");
            attachments = next.is("Fonts") || next.is("Graphics");
            let ssa = next.is("V4 Styles");
            styles = (ssa || next.is("V4+ Styles")).then(|| style::Layout::new(None, ssa));
            if !inside {
                section = next;
            } else if frame.heading.is_none() {
                frame.heading = Some(next.heading);
            } else {
                // Lines of a second section follow those of the first.
                rows = std::mem::take(&mut frame.tail);
            }
            continue;
        }
        if inside {
            let line = if let Some(rest) = row.strip_prefix("Dialogue:") {
                reader.line(false, rest)
            } else if let Some(rest) = row.strip_prefix("Comment:") {
                reader.line(true, rest)
            } else {
                if row.starts_with("Format:") {
                    let known = frame.columns.len();
                    reader.layout = fields(row, &mut frame.columns);
                    // Written again as it is only if every line can be.
                    if !formatted && lines.is_empty() && reader.layout == FIELDS {
                        row.clone_into(&mut frame.format);
                    } else if reader.layout != FIELDS || known > 0 {
                        EVENT_FORMAT.clone_into(&mut frame.format);
                    }
                    formatted = true;
                } else {
                    rows.push_str(row);
                    rows.push('\n');
                }
                continue;
            };
            if let Some((span, mut line, sound)) = line {
                if !sound {
                    warn(WarningKind::LineRepaired);
                }
                if !rows.is_empty() {
                    line.keep(|kept| kept.before = std::mem::take(&mut rows));
                }
                lines.push((span, line));
            } else {
                warn(WarningKind::LineNotShown);
                rows.push_str(row);
                rows.push('\n');
            }
            continue;
        }
        if attachments {
            attached |= row.starts_with("fontname: ") || row.starts_with("filename: ");
        } else if row.starts_with("Dialogue:") {
            warn(WarningKind::LineNotShown);
        } else if let Some(layout) = &mut styles {
            if row.starts_with("Format:") {
                *layout = style::Layout::new(Some(row), section.is("V4 Styles"));
            } else if row.starts_with("Style:") && !layout.fits(row) {
                warn(WarningKind::OddStyle);
            }
        }
        section.text.push_str(row);
        section.text.push('\n');
    }
    if !any {
        return Err(NotAss);
    }
    if inside {
        frame.tail.push_str(&rows);
    } else {
        close(&mut frame, section);
    }
    if frame.heading.is_none() {
        warnings.push(Warning { row: text.lines().count(), kind: WarningKind::NoEvents });
    }
    let mut document: Document = lines.into_iter().collect();
    document.frame = Arc::new(frame);
    Ok(Loaded { document, warnings })
}

/// Text that stays in its row.
fn push_row(out: &mut String, text: &str) {
    if text.contains(['\r', '\n']) {
        out.extend(text.chars().filter(|c| !matches!(c, '\r' | '\n')));
    } else {
        out.push_str(text);
    }
}

/// Text that stays in its column.
fn push_field(out: &mut String, text: &str) {
    if text.contains(',') {
        push_row(out, &text.replace(',', ";"));
    } else {
        push_row(out, text);
    }
    out.push(',');
}

fn push_number(out: &mut String, number: i32) {
    match number {
        0..=9 => out.push(char::from(b'0' + number as u8)),
        _ => {
            let _ = write!(out, "{number}");
        }
    }
    out.push(',');
}

fn write_line(out: &mut String, span: Span, line: &Line, frame: &Frame, marked: bool) {
    out.push_str(if line.comment { "Comment: " } else { "Dialogue: " });
    if marked {
        out.push_str("Marked=");
    }
    push_number(out, line.layer);
    time::push(out, span.start);
    out.push(',');
    time::push(out, span.end);
    out.push(',');
    push_field(out, &line.style);
    push_field(out, &line.actor);
    line.margins.iter().for_each(|&margin| push_number(out, margin));
    push_field(out, &line.effect);
    let kept = line.kept.as_deref();
    for at in 0..frame.columns.len() {
        push_field(out, kept.and_then(|kept| kept.fields.get(at)).map_or("", String::as_str));
    }
    if let Some(kept) = kept.filter(|kept| !kept.extradata.is_empty()) {
        let _ = write!(out, "{{{}}}", kept.extradata);
    }
    push_row(out, &line.text);
}

/// The text of the file. It starts with a byte order mark as Aegisub's do:
/// some players take a file without one for an old charset.
pub fn write(document: &Document) -> String {
    let frame = &*document.frame;
    let end = if frame.crlf { "\r\n" } else { "\n" };
    let mut out = String::with_capacity(1000 + document.len() * 120);
    out.push('\u{feff}');
    let rows = |out: &mut String, text: &str| {
        if frame.crlf { out.push_str(&text.replace('\n', "\r\n")) } else { out.push_str(text) }
    };
    let section = |out: &mut String, section: &Section| {
        if !section.heading.is_empty() {
            out.push_str(&section.heading);
            out.push_str(end);
        }
        rows(out, &section.text);
    };
    frame.before.iter().for_each(|before| section(&mut out, before));
    if frame.heading.is_some() || !document.is_empty() {
        // Sections the file came with keep the space they had.
        if frame.heading.is_none() && frame.before.last().is_some_and(|last| !last.text.ends_with("\n\n")) {
            out.push_str(end);
        }
        out.push_str(frame.heading.as_deref().unwrap_or("[Events]"));
        out.push_str(end);
        if frame.columns.is_empty() {
            out.push_str(&frame.format);
        } else {
            let (known, text) = EVENT_FORMAT.rsplit_once(' ').unwrap_or_default();
            let _ = write!(out, "{known} {}, {text}", frame.columns.join(", "));
        }
        out.push_str(end);
        let marked = frame.columns.is_empty() && is_marked(&frame.format);
        for (span, line) in document.iter() {
            if let Some(kept) = &line.kept {
                rows(&mut out, &kept.before);
            }
            write_line(&mut out, span, line, frame, marked);
            out.push_str(end);
        }
        rows(&mut out, &frame.tail);
    }
    frame.after.iter().for_each(|after| section(&mut out, after));
    out
}

/// Whether the first column is SSA's mark instead of a layer.
pub(crate) fn is_marked(format: &str) -> bool {
    let first = format.split_once(':').and_then(|(_, names)| names.split(',').next());
    first.is_some_and(|name| name.trim().eq_ignore_ascii_case("marked"))
}

/// Lines as text for the clipboard, the way they stand in a file. No row ends
/// after the last one, so that a line can be pasted into a text.
pub fn lines_to_text<'a>(lines: impl IntoIterator<Item = (Span, &'a Line)>) -> String {
    let mut out = String::new();
    let frame = Frame::default();
    for (span, line) in lines {
        if !out.is_empty() {
            out.push_str("\r\n");
        }
        write_line(&mut out, span, line, &frame, false);
    }
    out
}

/// Lines out of the clipboard: a file's `Dialogue` and `Comment` rows, and
/// any other row as the text of a line with no time yet, as in Aegisub.
pub fn lines_from_text(text: &str) -> Vec<(Span, Line)> {
    let mut reader = Reader::new();
    let rows = text.split(['\r', '\n']).map(str::trim_start).filter(|row| !row.is_empty());
    rows.map(|row| {
        let line = match row.split_once(':') {
            Some(("Dialogue", rest)) => reader.line(false, rest),
            Some(("Comment", rest)) => reader.line(true, rest),
            _ => None,
        };
        line.map_or_else(
            || (Span::default(), Line { text: row.trim_end().into(), ..Line::default() }),
            |(span, line, _)| (span, line),
        )
    })
    .collect()
}
