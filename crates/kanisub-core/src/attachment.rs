// Copyright 2026 KaniSub contributors
// SPDX-License-Identifier: Apache-2.0

//! Files that travel inside another one: fonts and pictures in a script, and
//! what is attached to a video. They come from strangers, and so do their
//! names.

use std::{ops::Range, sync::Arc};

use crate::{document::Document, script::Section};

/// The section of a script that a file is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    Font,
    Graphic,
}

impl Kind {
    fn section(self) -> &'static str {
        match self {
            Kind::Font => "Fonts",
            Kind::Graphic => "Graphics",
        }
    }
}

/// A file in a script.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Embedded {
    pub kind: Kind,
    /// As the script has it. See [`Self::file_name`].
    pub name: String,
    /// The bytes of the file itself, not of its text.
    pub size: usize,
    /// Its text breaks off or has rows that are none of it.
    pub is_damaged: bool,
    /// The section among all of them, and there all of its rows and those
    /// with its bytes.
    section: usize,
    rows: Range<usize>,
    data: Range<usize>,
}

impl Embedded {
    /// The name of the file it was made of. In a script `.ttf` files have
    /// after their name the charset, and whether it is the bold or the italic
    /// one: `Arial_B0.ttf`.
    pub fn file_name(&self) -> String {
        let whole = || self.name.clone();
        let Some((stem, extension)) = self.name.rsplit_once('.') else { return whole() };
        let Some((own, mark)) = stem.rsplit_once('_').filter(|_| extension.eq_ignore_ascii_case("ttf")) else {
            return whole();
        };
        let charset = mark.strip_prefix('B').unwrap_or(mark);
        let charset = charset.strip_prefix('I').unwrap_or(charset);
        let is_mark = (1..=3).contains(&charset.len()) && charset.bytes().all(|byte| byte.is_ascii_digit());
        if is_mark && !own.is_empty() { format!("{own}.{extension}") } else { whole() }
    }
}

/// No larger file goes into a script: its text would be too much for most
/// programs that read scripts.
pub const LARGEST: u64 = 100 << 20;

/// How many characters a row has.
const ROW: usize = 80;

/// The rows of a script that hold a file.
pub fn encoded(kind: Kind, file_name: &str, data: &[u8]) -> String {
    let name = file_name.replace(['\r', '\n'], " ");
    // The 0 stands for a charset that nobody looks at.
    let name = match name.len().checked_sub(4).filter(|at| name.is_char_boundary(*at)) {
        Some(at) if name[at..].eq_ignore_ascii_case(".ttf") => format!("{}_0{}", &name[..at], &name[at..]),
        _ => name,
    };
    let characters = data.len().div_ceil(3) * 4;
    let mut out = String::with_capacity(name.len() + 12 + characters + characters / ROW + 1);
    out.push_str(if kind == Kind::Font { "fontname: " } else { "filename: " });
    out.push_str(&name);
    out.push('\n');
    for row in data.chunks(ROW / 4 * 3) {
        for part in row.chunks(3) {
            let bits = part.iter().chain(&[0, 0]).take(3).fold(0, |bits, byte| bits << 8 | u32::from(*byte));
            out.extend((0..=part.len()).map(|n| char::from((bits >> (18 - 6 * n) & 63) as u8 + 33)));
        }
        out.push('\n');
    }
    out
}

/// What the rows of a file hold.
fn decoded(rows: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(rows.len() / 4 * 3);
    let (mut bits, mut count) = (0_u32, 0);
    for byte in rows.bytes().filter(|byte| !matches!(byte, b'\n' | b'\r')) {
        bits = bits << 6 | u32::from(byte.wrapping_sub(33) & 63);
        count += 1;
        if count == 4 {
            out.extend(&bits.to_be_bytes()[1..]);
            (bits, count) = (0, 0);
        }
    }
    // Two characters make one byte, three make two.
    if count > 1 {
        out.extend(&(bits << (6 * (4 - count))).to_be_bytes()[1..count]);
    }
    out
}

/// The files in a section.
fn embedded(number: usize, section: &Section, kind: Kind) -> Vec<Embedded> {
    let mut all: Vec<Embedded> = Vec::new();
    // Whether the last one goes on, and whether rows still count as its.
    let (mut goes_on, mut belongs) = (false, false);
    let mut characters = 0;
    for row in section.rows() {
        let text = &section.text[row.clone()];
        let whole = row.start..(row.end + 1).min(section.text.len());
        let name = ["fontname:", "filename:"].iter().find_map(|head| text.strip_prefix(head));
        if let Some(name) = name {
            all.push(Embedded {
                kind,
                name: name.trim().to_owned(),
                size: 0,
                is_damaged: false,
                section: number,
                data: whole.end..whole.end,
                rows: whole,
            });
            (goes_on, belongs, characters) = (true, true, 0);
            continue;
        }
        let Some(file) = all.last_mut().filter(|_| belongs) else { continue };
        if text.trim().is_empty() {
            (goes_on, belongs) = (false, false);
            continue;
        }
        file.rows.end = whole.end;
        if goes_on && text.len() <= ROW && text.bytes().all(|byte| (33..97).contains(&byte)) {
            file.data.end = whole.end;
            characters += text.len();
            file.size = characters / 4 * 3 + (characters % 4).saturating_sub(1);
            file.is_damaged = characters % 4 == 1;
            goes_on = text.len() == ROW;
        } else {
            goes_on = false;
            file.is_damaged = true;
        }
    }
    all.iter_mut().for_each(|file| file.is_damaged |= file.size == 0);
    all
}

impl Document {
    /// The files in the script, in its order.
    pub fn embedded(&self) -> Vec<Embedded> {
        let kinds = [Kind::Font, Kind::Graphic];
        let kind = |section: &Section| kinds.into_iter().find(|kind| section.is(kind.section()));
        let sections = self.sections().enumerate().filter_map(|(at, section)| Some((at, section, kind(section)?)));
        sections.flat_map(|(at, section, kind)| embedded(at, section, kind)).collect()
    }

    /// The bytes of a file that [`Self::embedded`] of this script gave.
    pub fn embedded_bytes(&self, file: &Embedded) -> Vec<u8> {
        let rows = self.sections().nth(file.section).and_then(|section| section.text.get(file.data.clone()));
        decoded(rows.unwrap_or_default())
    }

    /// Puts a file, as [`encoded`] made it, after the others of its kind.
    pub fn embed(&mut self, kind: Kind, rows: &str) {
        let section = self.frame_mut().section(kind.section());
        let end = section.end();
        section.text.insert_str(end, rows);
        // A row that is full goes on in the next one, whatever that is.
        if end + rows.len() == section.text.len() {
            section.text.push('\n');
        }
    }

    /// Takes the files with these numbers in [`Self::embedded`] out. The rest
    /// of the script stays as it is.
    pub fn remove_embedded(&mut self, numbers: &[usize]) {
        let mut files = self.embedded();
        let mut at = 0;
        files.retain(|_| {
            at += 1;
            numbers.contains(&(at - 1))
        });
        let frame = self.frame_mut();
        let mut sections: Vec<_> = frame.before.iter_mut().chain(&mut frame.after).collect();
        for file in files.iter().rev() {
            sections[file.section].text.replace_range(file.rows.clone(), "");
        }
    }
}

/// A font with its bytes, out of a script or a video.
#[derive(Debug, Clone)]
pub struct Font {
    pub name: String,
    pub data: Arc<Vec<u8>>,
}

impl PartialEq for Font {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name && (Arc::ptr_eq(&self.data, &other.data) || self.data == other.data)
    }
}

/// Whether bytes start as those of a TrueType or OpenType font, or of several
/// in one file.
pub fn is_font(data: &[u8]) -> bool {
    [b"\0\x01\0\0", b"OTTO", b"true", b"ttcf"].iter().any(|start| data.starts_with(*start))
}

/// Whether a name ends as those of fonts do.
pub fn has_name_of_font(name: &str) -> bool {
    let extension = name.rsplit_once('.').map(|(_, extension)| extension);
    extension.is_some_and(|e| ["ttf", "otf", "ttc", "otc"].iter().any(|known| known.eq_ignore_ascii_case(e)))
}

/// No name is longer, in UTF-16 units: with a folder before it, Windows takes
/// 260 for the whole.
const LONGEST: usize = 120;

/// A name for a file in one folder made of the name a stranger gave: never a
/// path, a device, or something that shows as another name than it is.
pub fn safe_name(name: &str) -> String {
    let is_bad = |c: char| {
        c.is_control()
            || matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|')
            // These turn the letters after them around, or are not seen.
            || matches!(c, '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}')
    };
    let clean: String = name.chars().map(|c| if is_bad(c) { '_' } else { c }).collect();
    // Windows leaves these out at the end, which would make it another name.
    let clean = clean.trim_start().trim_end_matches(|c: char| c == '.' || c.is_whitespace());
    let clean = shortened(clean, LONGEST);
    if clean.is_empty() {
        return "attachment".to_owned();
    }
    if is_device(&clean) { format!("_{clean}") } else { clean }
}

/// Whether Windows takes it for a device, whatever its extension is.
fn is_device(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or(name).trim_end().to_uppercase();
    let numbered = ["COM", "LPT"].iter().find_map(|device| stem.strip_prefix(device));
    let is_port = |number: &str| {
        let mut digits = number.chars();
        matches!((digits.next(), digits.next()), (Some('0'..='9' | '¹' | '²' | '³'), None))
    };
    ["CON", "PRN", "AUX", "NUL", "CLOCK$", "CONIN$", "CONOUT$"].contains(&stem.as_str())
        || numbered.is_some_and(is_port)
}

/// Cut before its extension.
fn shortened(name: &str, longest: usize) -> String {
    let length = |text: &str| text.encode_utf16().count();
    if length(name) <= longest {
        return name.to_owned();
    }
    let extension = name.rfind('.').map(|dot| &name[dot..]).filter(|e| length(e) <= 10).unwrap_or("");
    let mut left = longest - length(extension);
    let kept = name.chars().take_while(|c| {
        let fits = left >= c.len_utf16();
        left = left.saturating_sub(c.len_utf16());
        fits
    });
    format!("{}{extension}", kept.collect::<String>().trim_end())
}

/// Names for files that go into one folder together: safe, and none twice,
/// also where the case of letters makes no difference.
pub fn safe_names<'a>(names: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    // Each with the number it had last, so that thousands of one name take no
    // time.
    let mut taken = std::collections::HashMap::<String, usize>::new();
    let mut of = |name: &str| {
        let name = safe_name(name);
        let dot = name.rfind('.').filter(|dot| *dot > 0).unwrap_or(name.len());
        let mut unique = name.clone();
        while taken.contains_key(&unique.to_lowercase()) {
            let number = taken.entry(name.to_lowercase()).or_insert(1);
            *number += 1;
            unique = format!("{} ({number}){}", &name[..dot], &name[dot..]);
        }
        taken.insert(unique.to_lowercase(), 1);
        unique
    };
    names.into_iter().map(&mut of).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ass;

    fn script(sections: &str) -> Document {
        let text = format!("[Script Info]\nTitle: a\n\n{sections}[Events]\n{}\n", crate::script::EVENT_FORMAT);
        ass::read(&text).unwrap().document
    }

    fn some_bytes(count: usize) -> Vec<u8> {
        (0..count).map(|n| (n * 151 + n / 7) as u8).collect()
    }

    #[test]
    fn bytes_come_back_whatever_their_number() {
        let mut document = script("");
        let sizes = [1, 2, 3, 4, 5, 59, 60, 61, 62, 119, 120, 121, 5000];
        for size in sizes {
            document.embed(Kind::Font, &encoded(Kind::Font, "ฟอนต์ a.TTF", &some_bytes(size)));
        }
        document.embed(Kind::Graphic, &encoded(Kind::Graphic, "b.png", &some_bytes(60)));
        for document in [document.clone(), ass::read(&ass::write(&document)).unwrap().document] {
            let files = document.embedded();
            assert_eq!(files.iter().map(|file| file.size).collect::<Vec<_>>(), [&sizes[..], &[60]].concat());
            for file in &files {
                assert!(!file.is_damaged);
                assert_eq!(document.embedded_bytes(file), some_bytes(file.size));
            }
            assert_eq!((files[0].name.as_str(), &*files[0].file_name()), ("ฟอนต์ a_0.TTF", "ฟอนต์ a.TTF"));
            assert_eq!((files[13].kind, files[13].name.as_str()), (Kind::Graphic, "b.png"));
        }
    }

    #[test]
    fn the_rest_of_the_script_stays() {
        let odd = "[Fonts]\n; mine\nfontname: a_0.ttf\n!!!!\n\nfontname:b.otf\n\"\"\"\n\n\n[Graphics]\nfilename: c.png\n####\n[Other]\nx\n\n";
        let mut document = script(odd);
        let before = ass::write(&document);
        let names = |document: &Document| document.embedded().into_iter().map(|file| file.name).collect::<Vec<_>>();
        assert_eq!(names(&document), ["a_0.ttf", "b.otf", "c.png"]);
        document.embed(Kind::Font, &encoded(Kind::Font, "new.otf", b"123"));
        assert_eq!(names(&document), ["a_0.ttf", "b.otf", "new.otf", "c.png"]);
        document.remove_embedded(&[2]);
        assert_eq!(ass::write(&document), before);
        document.remove_embedded(&[0, 2]);
        let left = before.replace("fontname: a_0.ttf\r\n!!!!\r\n", "").replace("fontname: a_0.ttf\n!!!!\n", "");
        let left = left.replace("filename: c.png\r\n####\r\n", "").replace("filename: c.png\n####\n", "");
        assert_eq!(ass::write(&document), left);
        assert_eq!(names(&document), ["b.otf"]);
    }

    #[test]
    fn files_that_are_broken() {
        let full = "!".repeat(80);
        for (rows, size, is_damaged) in [
            // It ends in the middle of a byte, or never began.
            ("fontname: a\n!!!!!\n", 3, true),
            ("fontname: a\n", 0, true),
            // A row that is too long, or has letters that are none of its.
            (&*format!("fontname: a\n{full}!\n"), 0, true),
            ("fontname: a\n!!!!\nabc def\n", 3, true),
            // One that is full, and then nothing or another file.
            (&*format!("fontname: a\n{full}\n"), 60, false),
            (&*format!("fontname: a\n{full}\nfontname: b\n!!!!\n"), 60, false),
            // What looks like a heading is not one here.
            (&*format!("fontname: a\n{full}\n[A]\n"), 62, false),
        ] {
            let document = script(&format!("[Fonts]\n{rows}\n"));
            let files = document.embedded();
            assert_eq!((files[0].size, files[0].is_damaged), (size, is_damaged), "{rows}");
            assert_eq!(document.embedded_bytes(&files[0]).len(), size);
        }
        assert!(script("[Fonts]\n!!!!\n\n").embedded().is_empty());
    }

    #[test]
    fn names_with_marks() {
        let of = |name: &str| {
            let document = script(&format!("[Fonts]\nfontname: {name}\n!!!!\n\n"));
            document.embedded()[0].file_name()
        };
        assert_eq!(of("chaucer_B0.ttf"), "chaucer.ttf");
        assert_eq!(of("a_BI222.TTF"), "a.TTF");
        assert_eq!(of("My_Font.ttf"), "My_Font.ttf");
        assert_eq!(of("My_Font_0.ttf"), "My_Font.ttf");
        assert_eq!(of("a_0.otf"), "a_0.otf");
        assert_eq!(of("_0.ttf"), "_0.ttf");
    }

    #[test]
    fn copies_of_a_script_share_its_fonts() {
        let mut document = script("");
        document.embed(Kind::Font, &encoded(Kind::Font, "a.otf", &some_bytes(1 << 20)));
        let before = document.clone();
        document.set_value("Script Info", "Title", Some("b"));
        assert!(document.weight(&before) < 10_000);
    }

    #[test]
    fn names_of_strangers() {
        let plain = ["Sarabun-Regular.ttf", "ฟอนต์ ไทย.otf", ".hidden", "a.tar.gz", "COMIC.ttf", "Console.ttf", "COM10"];
        for name in plain {
            assert_eq!(safe_name(name), name);
        }
        for (name, safe) in [
            ("..\\..\\Windows\\win.ini", ".._.._Windows_win.ini"),
            ("../../etc/passwd", ".._.._etc_passwd"),
            ("C:\\a.ttf", "C__a.ttf"),
            ("\\\\server\\share\\a.ttf", "__server_share_a.ttf"),
            ("a.ttf:stream", "a.ttf_stream"),
            ("a\0b\r\n.ttf", "a_b__.ttf"),
            ("a.ttf. . ", "a.ttf"),
            ("con", "_con"),
            ("NUL.ttf", "_NUL.ttf"),
            ("nul .ttf", "_nul .ttf"),
            ("com1.x.ttf", "_com1.x.ttf"),
            ("LPT³", "_LPT³"),
            ("font\u{202e}ftt.exe", "font_ftt.exe"),
            ("", "attachment"),
            (".", "attachment"),
            ("..", "attachment"),
            (" . ", "attachment"),
        ] {
            assert_eq!(safe_name(name), safe, "{name:?}");
        }
        let long = safe_name(&format!("{}.ttf", "ฟ𝄞".repeat(500)));
        assert!(long.ends_with(".ttf") && long.encode_utf16().count() <= LONGEST);
        assert!(safe_name(&"a".repeat(9000)).len() <= LONGEST);
    }

    #[test]
    fn the_same_name_twice() {
        assert_eq!(
            safe_names(["a.ttf", "A.TTF", "a (2).ttf", "a.ttf", "x", "x", ".b", ".b"]),
            ["a.ttf", "A (2).TTF", "a (2) (2).ttf", "a (3).ttf", "x", "x (2)", ".b", ".b (2)"]
        );
    }

    #[test]
    fn fonts_by_name() {
        assert_eq!(["a.TTF", "b.otc", "ttf", "c.ttf.txt"].map(has_name_of_font), [true, true, false, false]);
    }
}
