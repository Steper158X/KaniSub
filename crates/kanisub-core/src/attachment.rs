// Copyright 2026 KaniSub contributors
// SPDX-License-Identifier: Apache-2.0

//! Files that travel inside another one. They come from strangers, and so do
//! their names.

use std::sync::Arc;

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
