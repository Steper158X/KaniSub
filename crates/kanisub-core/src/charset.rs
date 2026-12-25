// Copyright 2026 KaniSub contributors
// SPDX-License-Identifier: Apache-2.0

//! Which encoding a file's bytes are in, and the text they stand for.
//!
//! A byte order mark and valid UTF-8 settle it. Anything else is a guess:
//! [`detect`] says how sure it is and what else the bytes could be, with a
//! piece of the text to choose by. [`decode`] takes the same bytes again with
//! whatever the user picks, and counts what it could not read.

use std::{borrow::Cow, fmt};

use chardetng::{EncodingDetector, Iso2022JpDetection, Utf8Detection};
use encoding_rs::Encoding;

/// What a guess looks at: enough for any language, quick for any file.
const SAMPLE: usize = 256 * 1024;
/// The size of a preview: rows, and characters in a row.
const PREVIEW: (usize, usize) = (3, 60);

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Charset(Kind);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Bytes(&'static Encoding),
    /// Not on the web, so not in `encoding_rs`.
    Utf32 {
        big_endian: bool,
    },
}

impl Charset {
    pub const UTF_8: Charset = Charset(Kind::Bytes(encoding_rs::UTF_8));
    pub const UTF_16LE: Charset = Charset(Kind::Bytes(encoding_rs::UTF_16LE));
    pub const UTF_16BE: Charset = Charset(Kind::Bytes(encoding_rs::UTF_16BE));
    pub const UTF_32LE: Charset = Charset(Kind::Utf32 { big_endian: false });
    pub const UTF_32BE: Charset = Charset(Kind::Utf32 { big_endian: true });
    pub const WINDOWS_874: Charset = Charset(Kind::Bytes(encoding_rs::WINDOWS_874));
    pub const SHIFT_JIS: Charset = Charset(Kind::Bytes(encoding_rs::SHIFT_JIS));

    /// Every charset, for a list to choose from.
    pub fn all() -> impl Iterator<Item = Charset> {
        use encoding_rs::*;
        const BYTES: [&Encoding; 37] = [
            UTF_8,
            UTF_16LE,
            UTF_16BE,
            WINDOWS_874,
            SHIFT_JIS,
            EUC_JP,
            ISO_2022_JP,
            GB18030,
            GBK,
            BIG5,
            EUC_KR,
            WINDOWS_1250,
            WINDOWS_1251,
            WINDOWS_1252,
            WINDOWS_1253,
            WINDOWS_1254,
            WINDOWS_1255,
            WINDOWS_1256,
            WINDOWS_1257,
            WINDOWS_1258,
            ISO_8859_2,
            ISO_8859_3,
            ISO_8859_4,
            ISO_8859_5,
            ISO_8859_6,
            ISO_8859_7,
            ISO_8859_8,
            ISO_8859_10,
            ISO_8859_13,
            ISO_8859_14,
            ISO_8859_15,
            ISO_8859_16,
            KOI8_R,
            KOI8_U,
            IBM866,
            MACINTOSH,
            X_MAC_CYRILLIC,
        ];
        BYTES.into_iter().map(|e| Charset(Kind::Bytes(e))).chain([Charset::UTF_32LE, Charset::UTF_32BE])
    }

    /// By name, as [`name`](Self::name) gives it or any the web knows
    /// (`tis-620`, `sjis`).
    pub fn from_name(name: &str) -> Option<Charset> {
        match name.trim().to_ascii_lowercase().as_str() {
            "utf-32le" => Some(Charset::UTF_32LE),
            "utf-32be" => Some(Charset::UTF_32BE),
            other => Encoding::for_label_no_replacement(other.as_bytes()).map(|e| Charset(Kind::Bytes(e))),
        }
    }

    pub fn name(self) -> &'static str {
        match self.0 {
            Kind::Bytes(encoding) => encoding.name(),
            Kind::Utf32 { big_endian: false } => "UTF-32LE",
            Kind::Utf32 { big_endian: true } => "UTF-32BE",
        }
    }

    fn mark(self) -> &'static [u8] {
        const MARKS: [(Charset, &[u8]); 5] = [
            (Charset::UTF_8, &[0xEF, 0xBB, 0xBF]),
            (Charset::UTF_16LE, &[0xFF, 0xFE]),
            (Charset::UTF_16BE, &[0xFE, 0xFF]),
            (Charset::UTF_32LE, &[0xFF, 0xFE, 0, 0]),
            (Charset::UTF_32BE, &[0, 0, 0xFE, 0xFF]),
        ];
        MARKS.iter().find(|(charset, _)| *charset == self).map_or(&[], |(_, mark)| mark)
    }
}

impl fmt::Debug for Charset {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// Why a charset was chosen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    /// The file starts with a byte order mark.
    Signature,
    /// Every byte is valid UTF-8, and hardly any other text is.
    ValidUtf8,
    /// UTF-8 with some broken bytes in it.
    DamagedUtf8,
    /// It has the zero bytes of UTF-16 without the mark.
    Wide,
    /// It reads best this way.
    Guess,
}

/// A way to read a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    pub charset: Charset,
    /// The first rows with letters that tell charsets apart.
    pub preview: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Detection {
    /// The most likely charset.
    pub charset: Charset,
    pub reason: Reason,
    /// No other charset is likely. Otherwise, ask the user.
    pub sure: bool,
    /// The likely ones, best first, `charset` among them.
    pub candidates: Vec<Candidate>,
}

/// The text of a file, and what is missing from it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Decoded<'a> {
    pub text: Cow<'a, str>,
    pub charset: Charset,
    /// How many places could not be read. Each is U+FFFD in the text, and
    /// saving would lose what was there.
    pub damaged: usize,
    /// The row of the first such place, from 1.
    pub first_damaged_row: Option<usize>,
}

/// Works out the charset of a file; `None` when it is not text.
pub fn detect(bytes: &[u8]) -> Option<Detection> {
    let sure = |charset, reason| {
        let candidates = vec![Candidate { charset, preview: preview(bytes, charset) }];
        Some(Detection { charset, reason, sure: true, candidates })
    };
    // UTF-32LE before UTF-16LE: its mark starts with the other's.
    let marked = [Charset::UTF_8, Charset::UTF_32BE, Charset::UTF_32LE, Charset::UTF_16BE, Charset::UTF_16LE];
    if let Some(charset) = marked.into_iter().find(|c| bytes.starts_with(c.mark())) {
        return sure(charset, Reason::Signature);
    }
    // Matroska, which may hold subtitles but is not text.
    if bytes.starts_with(&[0x1A, 0x45, 0xDF, 0xA3]) {
        return None;
    }
    if let Some(charset) = wide(bytes) {
        return sure(charset, Reason::Wide);
    }
    if is_binary(bytes) {
        return None;
    }
    let utf_8 = std::str::from_utf8(bytes).is_ok();
    // ISO-2022-JP is ASCII with escapes, so it is valid UTF-8 too.
    if utf_8 && !bytes.contains(&0x1B) {
        return sure(Charset::UTF_8, Reason::ValidUtf8);
    }
    let guesses = guesses(bytes);
    if utf_8 && !guesses.contains(&Charset(Kind::Bytes(encoding_rs::ISO_2022_JP))) {
        return sure(Charset::UTF_8, Reason::ValidUtf8);
    }
    let damaged_utf_8 = mostly_utf_8(bytes);
    let mut order: Vec<Charset> = damaged_utf_8.then_some(Charset::UTF_8).into_iter().collect();
    for charset in guesses {
        if !order.contains(&charset) {
            order.push(charset);
        }
    }
    // One that reads every byte goes before one that cannot.
    if !damaged_utf_8 {
        order.sort_by_key(|&charset| decode(bytes, charset).damaged > 0);
    }
    let charset = order[0];
    Some(Detection {
        charset,
        reason: if damaged_utf_8 { Reason::DamagedUtf8 } else { Reason::Guess },
        sure: order.len() == 1 && decode(bytes, charset).damaged == 0,
        candidates: order.into_iter().map(|charset| Candidate { charset, preview: preview(bytes, charset) }).collect(),
    })
}

/// Reads bytes as `charset`, whatever they are. A byte order mark of that
/// charset is not part of the text.
pub fn decode(bytes: &[u8], charset: Charset) -> Decoded<'_> {
    let bytes = bytes.strip_prefix(charset.mark()).unwrap_or(bytes);
    let (text, failed) = match charset.0 {
        Kind::Bytes(encoding) => encoding.decode_without_bom_handling(bytes),
        Kind::Utf32 { big_endian } => utf_32(bytes, big_endian),
    };
    if !failed {
        return Decoded { text, charset, damaged: 0, first_damaged_row: None };
    }
    // One may have been in the file as such, which only Unicode allows.
    let replaced = text.matches('\u{FFFD}').count();
    let written =
        if charset == Charset::UTF_8 { bytes.windows(3).filter(|w| *w == [0xEF, 0xBF, 0xBD]).count() } else { 0 };
    let first = text.find('\u{FFFD}').map(|at| text[..at].matches('\n').count() + 1);
    Decoded { charset, damaged: replaced.saturating_sub(written).max(1), first_damaged_row: first, text }
}

fn utf_32(bytes: &[u8], big_endian: bool) -> (Cow<'static, str>, bool) {
    let (units, rest) = bytes.as_chunks::<4>();
    let mut failed = !rest.is_empty();
    let mut text: String = units
        .iter()
        .map(|unit| {
            let code = if big_endian { u32::from_be_bytes(*unit) } else { u32::from_le_bytes(*unit) };
            char::from_u32(code).unwrap_or_else(|| {
                failed = true;
                '\u{FFFD}'
            })
        })
        .collect();
    if !rest.is_empty() {
        text.push('\u{FFFD}');
    }
    (Cow::Owned(text), failed)
}

/// UTF-16 without a mark: the zero halves of its line ends and Latin letters
/// all fall on one side.
fn wide(bytes: &[u8]) -> Option<Charset> {
    let sample = &bytes[..bytes.len().min(SAMPLE) & !1];
    let (pairs, _) = sample.as_chunks::<2>();
    let zeros = |side: usize| pairs.iter().filter(|pair| pair[side] == 0).count();
    let (first, second) = (zeros(0), zeros(1));
    let charset = if second > 0 && first == 0 {
        Charset::UTF_16LE
    } else if first > 0 && second == 0 {
        Charset::UTF_16BE
    } else {
        return None;
    };
    // A stray zero in a text of bytes makes no line ends of two.
    let end: &[u8] = if charset == Charset::UTF_16LE { b"\n\0" } else { b"\0\n" };
    let plausible = first.max(second) * 4 >= pairs.len() || pairs.iter().any(|pair| pair == end);
    let text = decode(sample, charset);
    let odd = text.text.chars().filter(|&c| c.is_control() && !matches!(c, '\r' | '\n' | '\t')).count();
    (plausible && text.damaged <= 1 && odd == 0).then_some(charset)
}

/// Aegisub's rule: more than one byte in eight is a control character.
fn is_binary(bytes: &[u8]) -> bool {
    let sample = &bytes[..bytes.len().min(SAMPLE)];
    let odd = sample.iter().filter(|&&b| b < 32 && !matches!(b, b'\r' | b'\n' | b'\t')).count();
    odd > sample.len() / 8
}

/// Whether bytes above ASCII nearly always form UTF-8. Text in another
/// charset does so only by accident.
fn mostly_utf_8(bytes: &[u8]) -> bool {
    let (mut good, mut bad) = (0, 0);
    for chunk in bytes.utf8_chunks() {
        good += chunk.valid().chars().filter(|c| !c.is_ascii()).count();
        bad += usize::from(!chunk.invalid().is_empty());
    }
    bad > 0 && good >= bad * 20
}

/// The charsets the bytes may be in, most likely first. The detector weighs
/// a language's own charset a little more when told the country, so text that
/// comes out the same for all of them leaves no doubt.
fn guesses(bytes: &[u8]) -> Vec<Charset> {
    const COUNTRIES: [Option<&[u8]>; 9] =
        [None, Some(b"th"), Some(b"jp"), Some(b"cn"), Some(b"tw"), Some(b"kr"), Some(b"ru"), Some(b"pl"), Some(b"fr")];
    let mut detector = EncodingDetector::new(Iso2022JpDetection::Allow);
    let mut left = SAMPLE;
    // Rows of ASCII say nothing, and files start with hundreds of them.
    for row in bytes.split_inclusive(|&b| b == b'\n').filter(|row| !row.is_ascii() || row.contains(&0x1B)) {
        let row = &row[..row.len().min(left)];
        detector.feed(row, false);
        left -= row.len();
        if left == 0 {
            break;
        }
    }
    detector.feed(b"", left > 0);
    let mut found = Vec::new();
    for country in COUNTRIES {
        let charset = Charset(Kind::Bytes(detector.guess(country, Utf8Detection::Deny)));
        if !found.contains(&charset) {
            found.push(charset);
        }
    }
    // A word or two is too little to recognise Thai by, but not to offer it.
    if found.len() > 1 && !found.contains(&Charset::WINDOWS_874) {
        found.push(Charset::WINDOWS_874);
    }
    found
}

/// The first rows that are not plain ASCII, which look the same in every
/// charset; or the first rows, when there are no others.
pub fn preview(bytes: &[u8], charset: Charset) -> String {
    let start = &bytes[..bytes.len().min(SAMPLE)];
    let decoded = decode(start, charset);
    let rows = || decoded.text.lines().map(str::trim).filter(|row| !row.is_empty());
    let mut chosen: Vec<&str> = rows().filter(|row| !row.is_ascii()).take(PREVIEW.0).collect();
    if chosen.is_empty() {
        chosen = rows().take(PREVIEW.0).collect();
    }
    let short = |row: &str| -> String {
        // The text of an event comes last, after times and names.
        let tail = row.char_indices().find(|(_, c)| !c.is_ascii()).map_or(0, |(at, _)| at);
        let from = row[..tail].rfind([',', ' ']).map_or(0, |at| at + 1);
        row[from..].chars().take(PREVIEW.1).collect()
    };
    chosen.into_iter().map(short).collect::<Vec<_>>().join("\n")
}
