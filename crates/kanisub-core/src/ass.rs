//! Reading and writing ASS. What KaniSub does not edit yet (script info,
//! styles, attached fonts, unknown sections) is kept as it was written.

use std::{
    collections::HashSet,
    fmt::{self, Write as _},
    sync::Arc,
};

use crate::{
    document::{Document, Line, Span},
    time,
};

const FORMAT: &str = "Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text";

/// A script: its lines, and the text around them.
#[derive(Debug, Clone)]
pub struct Script {
    /// Everything before the `[Events]` section.
    pub before: String,
    pub events: Document,
    /// Rows of `[Events]` that are neither dialogue nor comments.
    pub other_events: Vec<String>,
    /// Everything after the section.
    pub after: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoadError {
    /// Neither UTF-8 nor UTF-16.
    Encoding,
    /// No `[Events]` section.
    NotAss,
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            LoadError::Encoding => "the file is neither UTF-8 nor UTF-16",
            LoadError::NotAss => "the file has no [Events] section",
        })
    }
}

impl std::error::Error for LoadError {}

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
    Unknown,
}

fn fields(format: &str) -> Vec<Field> {
    format
        .split(',')
        .map(|name| match name.trim().to_ascii_lowercase().as_str() {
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
            _ => Field::Unknown,
        })
        .collect()
}

/// The same style and actor names come back thousands of times: one copy of
/// each is enough.
#[derive(Default)]
struct Names(HashSet<Arc<str>>);

impl Names {
    fn get(&mut self, name: &str) -> Arc<str> {
        if let Some(known) = self.0.get(name) {
            return known.clone();
        }
        let name: Arc<str> = name.into();
        self.0.insert(name.clone());
        name
    }
}

fn event(comment: bool, row: &str, fields: &[Field], names: &mut Names) -> Option<(Span, Line)> {
    let mut span = Span::default();
    let mut line = Line { comment, ..Line::default() };
    let mut parts = row.splitn(fields.len(), ',');
    for field in fields {
        let part = parts.next()?;
        let number = || part.trim().trim_start_matches("Marked=").parse().unwrap_or(0);
        match field {
            Field::Layer => line.layer = number(),
            Field::Start => span.start = time::parse(part)?,
            Field::End => span.end = time::parse(part)?,
            Field::Style => line.style = names.get(part.trim()),
            Field::Name => line.actor = names.get(part.trim()),
            Field::MarginL => line.margins[0] = number(),
            Field::MarginR => line.margins[1] = number(),
            Field::MarginV => line.margins[2] = number(),
            Field::Effect => line.effect = names.get(part.trim()),
            Field::Text => line.text = part.into(),
            Field::Unknown => return None,
        }
    }
    Some((span, line))
}

/// The text of a file: UTF-8, or UTF-16 with a byte order mark.
pub fn decode(bytes: &[u8]) -> Result<String, LoadError> {
    let wide = |rest: &[u8], unit: fn([u8; 2]) -> u16| {
        let units: Vec<u16> = rest.as_chunks::<2>().0.iter().map(|pair| unit(*pair)).collect();
        String::from_utf16(&units).map_err(|_| LoadError::Encoding)
    };
    match bytes {
        [0xEF, 0xBB, 0xBF, rest @ ..] => std::str::from_utf8(rest).map(str::to_owned).map_err(|_| LoadError::Encoding),
        [0xFF, 0xFE, rest @ ..] => wide(rest, u16::from_le_bytes),
        [0xFE, 0xFF, rest @ ..] => wide(rest, u16::from_be_bytes),
        _ => std::str::from_utf8(bytes).map(str::to_owned).map_err(|_| LoadError::Encoding),
    }
}

fn write_line(out: &mut String, span: Span, line: &Line) {
    let kind = if line.comment { "Comment" } else { "Dialogue" };
    let [left, right, vertical] = line.margins;
    let _ = writeln!(
        out,
        "{kind}: {},{},{},{},{},{left},{right},{vertical},{},{}",
        line.layer,
        time::format(span.start),
        time::format(span.end),
        line.style,
        line.actor,
        line.effect,
        line.text
    );
}

/// Lines as text for the clipboard, the way they stand in a file.
pub fn lines_to_text<'a>(lines: impl IntoIterator<Item = (Span, &'a Line)>) -> String {
    let mut out = String::new();
    for (span, line) in lines {
        write_line(&mut out, span, line);
    }
    out
}

/// Lines out of the clipboard: a file's `Dialogue` and `Comment` rows, and
/// any other row as the text of a line two seconds long.
pub fn lines_from_text(text: &str) -> Vec<(Span, Line)> {
    let layout = fields(&FORMAT["Format:".len()..]);
    let mut names = Names::default();
    let rows = text.lines().filter(|row| !row.trim().is_empty());
    rows.map(|row| {
        let parsed = row.split_once(": ").and_then(|(kind, rest)| match kind.trim() {
            "Dialogue" => event(false, rest, &layout, &mut names),
            "Comment" => event(true, rest, &layout, &mut names),
            _ => None,
        });
        parsed.unwrap_or_else(|| (Span { start: 0, end: 2000 }, Line { text: row.into(), ..Line::default() }))
    })
    .collect()
}

impl Script {
    pub fn parse(source: &str) -> Result<Self, LoadError> {
        let mut script = Script {
            before: String::new(),
            events: Document::default(),
            other_events: Vec::new(),
            after: String::new(),
        };
        let mut layout = fields(&FORMAT["Format:".len()..]);
        let mut names = Names::default();
        let mut events = Vec::new();
        let (mut inside, mut found) = (false, false);
        for row in source.lines() {
            let trimmed = row.trim();
            if trimmed.starts_with('[') && trimmed.ends_with(']') {
                inside = trimmed.eq_ignore_ascii_case("[events]");
                found |= inside;
                if inside {
                    continue;
                }
            }
            if !inside {
                let kept = if found { &mut script.after } else { &mut script.before };
                kept.push_str(row);
                kept.push('\n');
                continue;
            }
            let (kind, rest) = row.split_once(':').unwrap_or((row, ""));
            let rest = rest.strip_prefix(' ').unwrap_or(rest);
            let parsed = match kind.trim() {
                "Format" => {
                    layout = fields(rest);
                    continue;
                }
                "Dialogue" => event(false, rest, &layout, &mut names),
                "Comment" => event(true, rest, &layout, &mut names),
                "" => continue,
                _ => None,
            };
            match parsed {
                Some(event) => events.push(event),
                None => script.other_events.push(row.to_owned()),
            }
        }
        if !found {
            return Err(LoadError::NotAss);
        }
        script.events = events.into_iter().collect();
        Ok(script)
    }

    /// The names of the script's styles, in their order.
    pub fn styles(&self) -> Vec<Arc<str>> {
        self.before
            .lines()
            .chain(self.after.lines())
            .filter_map(|l| l.strip_prefix("Style:"))
            .filter_map(|l| l.split(',').next())
            .map(|name| name.trim().into())
            .collect()
    }

    /// The file's text, with the line endings ASS files have.
    pub fn write(&self) -> String {
        let mut out = String::with_capacity(self.before.len() + self.events.len() * 100);
        let _ = write!(out, "{}[Events]\n{FORMAT}\n", self.before);
        for (span, line) in self.events.iter() {
            write_line(&mut out, span, line);
        }
        for row in &self.other_events {
            let _ = writeln!(out, "{row}");
        }
        if !self.after.is_empty() {
            let _ = write!(out, "\n{}", self.after);
        }
        out.replace('\n', "\r\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "[Script Info]\r\nTitle: ทดสอบ\r\n\r\n[V4+ Styles]\r\nStyle: Default,Tahoma,48\r\nStyle: Sign,Tahoma,40\r\n\r\n[Events]\r\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\r\nDialogue: 1,0:00:01.00,0:00:03.50,Default,สมชาย,1,2,3,fx,น้ำใจ, ที่ให้กัน\\Nหมดไป\r\nComment: 0,0:00:04.00,0:00:05.00,Sign,,0,0,0,,note\r\nPicture: 0,odd\r\n\r\n[Fonts]\r\nfontname: a.ttf\r\nABC\r\n";

    #[test]
    fn lines_go_through_the_clipboard() {
        let script = Script::parse(SAMPLE).unwrap();
        let text = lines_to_text(script.events.iter());
        let back = lines_from_text(&(text + "\r\nแค่ข้อความ: ธรรมดา\r\n"));
        assert_eq!(back.len(), 3);
        assert_eq!(back[0].1, *script.events.line(0).unwrap());
        assert_eq!(&*back[2].1.text, "แค่ข้อความ: ธรรมดา");
    }

    #[test]
    fn a_script_round_trips() {
        let script = Script::parse(SAMPLE).unwrap();
        assert_eq!(script.write(), SAMPLE);
        assert_eq!(script.events.len(), 2);
        let line = script.events.line(0).unwrap();
        assert_eq!(&*line.text, "น้ำใจ, ที่ให้กัน\\Nหมดไป");
        assert_eq!((&*line.actor, line.margins, line.layer), ("สมชาย", [1, 2, 3], 1));
        assert!(script.events.line(1).unwrap().comment);
        assert_eq!(script.styles().iter().map(|s| &**s).collect::<Vec<_>>(), ["Default", "Sign"]);
    }

    #[test]
    fn the_format_row_decides_the_order() {
        let source =
            "[Events]\nFormat: Start, End, Text\nDialogue: 0:00:01.00,0:00:02.00,a, b\nDialogue: soon,later,x\n";
        let script = Script::parse(source).unwrap();
        assert_eq!(&*script.events.line(0).unwrap().text, "a, b");
        // A row it cannot read is kept, not dropped.
        assert_eq!(script.other_events, ["Dialogue: soon,later,x"]);
    }

    #[test]
    fn encodings() {
        let wide: Vec<u8> = [0xFF, 0xFE].into_iter().chain("ไทย".encode_utf16().flat_map(u16::to_le_bytes)).collect();
        assert_eq!(decode(&wide).unwrap(), "ไทย");
        assert_eq!(decode("\u{feff}ไทย".as_bytes()).unwrap(), "ไทย");
        assert_eq!(decode(&[0xE0, 0x20]), Err(LoadError::Encoding));
        assert_eq!(Script::parse("hello").unwrap_err(), LoadError::NotAss);
    }
}
