// Copyright 2026 KaniSub contributors
// SPDX-License-Identifier: Apache-2.0

//! Breaks a line that is wider than the picture with `\N`, where a reader
//! would: between Thai words, in rows about as long as each other. How wide
//! the words are, whoever draws them says.

use std::{fmt::Write, ops::Range};

use super::{
    Block, blocks,
    words::{self, Piece, row_may_end},
};
use crate::thai::{UserWords, is_thai};

/// A row ends here only when there is no other way: between two words of a
/// name in Latin letters.
const LAST_RESORT: f64 = 10.0;
/// The others, beside what rows of different lengths cost: a tenth of the
/// room more in one row than in the other is 0.005.
/// A space stands between two parts of a sentence.
const NO_SPACE: f64 = 0.06;
/// So does what a word that begins one stands before.
const CLAUSE: f64 = 0.03;
const UNLIKELY: f64 = 0.04;
/// The word may go on past what the dictionary does not know.
const UNKNOWN: f64 = 0.3;

/// Words that belong to what comes after them, and to what is before them.
const LEAD: [&str; 44] = [
    "ที่",
    "ซึ่ง",
    "อัน",
    "และ",
    "แต่",
    "หรือ",
    "ว่า",
    "เพราะ",
    "ถ้า",
    "หาก",
    "เมื่อ",
    "การ",
    "ความ",
    "ของ",
    "ใน",
    "นอก",
    "บน",
    "ใต้",
    "กับ",
    "จะ",
    "ไม่",
    "ให้",
    "เป็น",
    "คือ",
    "จาก",
    "ถึง",
    "โดย",
    "ก็",
    "ผู้",
    "นัก",
    "คุณ",
    "นาย",
    "นาง",
    "แห่ง",
    "เพื่อ",
    "ยัง",
    "เคย",
    "กำลัง",
    "ต้อง",
    "อย่า",
    "ทุก",
    "บาง",
    "หลาย",
    "ช่าง",
];
/// Those of them that begin a part of a sentence.
const BEGIN: [&str; 14] = ["ที่", "ซึ่ง", "และ", "แต่", "หรือ", "ว่า", "เพราะ", "ถ้า", "หาก", "เมื่อ", "กับ", "จาก", "โดย", "เพื่อ"];
const TRAIL: [&str; 27] = [
    "นะ",
    "ครับ",
    "ค่ะ",
    "คะ",
    "ขา",
    "สิ",
    "ซิ",
    "ล่ะ",
    "ละ",
    "หรอก",
    "เลย",
    "ด้วย",
    "จ้ะ",
    "จ๊ะ",
    "จ้า",
    "น่ะ",
    "เถอะ",
    "ไหม",
    "มั้ย",
    "แล้ว",
    "นี้",
    "นั้น",
    "เอง",
    "กัน",
    "อยู่",
    "บ้าง",
    "เหรอ",
];

/// Where a row may start.
#[derive(Debug, Clone, PartialEq)]
struct Place {
    /// In the text: its first letter.
    letter: usize,
    /// Where `\N` goes, and the spaces it takes the place of.
    at: usize,
    spaces: Vec<Range<usize>>,
    cost: f64,
}

/// A line and where it may be broken.
#[derive(Debug, Clone, PartialEq)]
pub struct Breaks<'a> {
    text: &'a str,
    /// The rows the line has already, each with the places in it. The first
    /// place is where the row starts.
    rows: Vec<Vec<Place>>,
}

/// A line that was broken.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Broken {
    pub text: String,
    /// How many it has now.
    pub rows: usize,
}

fn is_latin(c: char) -> bool {
    c.is_alphabetic() && c < '\u{250}'
}

/// The places in a row, by what is seen of it. `raw` has the place in the
/// line of each byte of `seen`.
fn places(seen: &str, raw: &[usize], user: &UserWords, has_thai: bool) -> Vec<Place> {
    let Some(first) = seen.find(|c: char| !c.is_whitespace()) else { return Vec::new() };
    let mut places = vec![Place { letter: raw[first], at: raw[first], spaces: Vec::new(), cost: 0.0 }];
    let pieces = words::split_with(seen, user);
    let is_unknown = |piece: &Piece| !piece.is_known;
    for (index, piece) in pieces.iter().enumerate().filter(|(_, piece)| piece.start > first) {
        let (before, after) = seen.split_at(piece.start);
        if !row_may_end(before, after) {
            continue;
        }
        let trimmed = before.trim_end_matches(|c: char| c.is_whitespace() && c != '\u{A0}');
        let (Some(last), Some(next)) = (trimmed.chars().next_back(), after.chars().next()) else { continue };
        if last == '\u{A0}' || next == '\u{A0}' {
            continue;
        }
        let has_letters = |word: Option<&str>| word.is_some_and(|word| word.contains(char::is_alphanumeric));
        // Neither the dash of a speaker nor what ends a sentence stands alone.
        if !has_letters(trimmed.split_whitespace().next_back())
            || !(has_letters(after.split_whitespace().next()) || matches!(next, '-' | '–' | '—'))
        {
            continue;
        }
        let has_space = trimmed.len() < before.len();
        let word = &seen[piece.start..piece.end];
        let mut cost = match has_space {
            true => 0.0,
            false if BEGIN.contains(&word) => CLAUSE,
            false => NO_SPACE,
        };
        let of_name = |c: char| is_latin(c) || c.is_ascii_digit();
        if has_thai && of_name(last) && of_name(next) {
            cost += LAST_RESORT;
        } else if last.is_numeric() {
            // What is counted comes after the number.
            cost += UNLIKELY;
        }
        if !has_space {
            let word_before = pieces.get(index.wrapping_sub(1));
            if word_before.is_some_and(is_unknown) || is_unknown(piece) {
                cost += UNKNOWN;
            }
        }
        let before = pieces[..index].iter().rfind(|piece| piece.is_word).map(|piece| &seen[piece.start..piece.end]);
        if before.is_some_and(|word| LEAD.contains(&word)) || TRAIL.contains(&word) {
            cost += UNLIKELY;
        }
        let spaces = seen[trimmed.len()..piece.start].char_indices().map(|(at, space)| {
            let start = raw[trimmed.len() + at];
            start..start + space.len_utf8()
        });
        let spaces: Vec<_> = spaces.collect();
        let at = spaces.first().map_or(raw[trimmed.len() - 1] + 1, |space| space.start);
        places.push(Place { letter: raw[piece.start], at, spaces, cost });
    }
    places
}

impl<'a> Breaks<'a> {
    pub(crate) fn new(text: &'a str, user: &UserWords) -> Self {
        let mut rows = Vec::new();
        let (mut seen, mut raw) = (String::new(), Vec::new());
        let has_thai = text.contains(is_thai);
        for block in blocks(text) {
            let Block::Text(part) = block else { continue };
            let mut at = part.as_ptr() as usize - text.as_ptr() as usize;
            let mut rest = part;
            while let Some(next) = rest.chars().next() {
                let length = match rest.as_bytes() {
                    [b'\\', b'N', ..] => {
                        rows.push(places(&seen, &raw, user, has_thai));
                        seen.clear();
                        raw.clear();
                        2
                    }
                    // Spaces that somebody put there to stay.
                    [b'\\', b'n' | b'h', ..] => {
                        seen.push('\u{A0}');
                        raw.extend([at, at + 1]);
                        2
                    }
                    _ => {
                        seen.push(next);
                        raw.extend(at..at + next.len_utf8());
                        next.len_utf8()
                    }
                };
                at += length;
                rest = &rest[length..];
            }
        }
        rows.push(places(&seen, &raw, user, has_thai));
        Breaks { text, rows }
    }

    /// For a text whose words are all in the dictionary.
    pub fn of(text: &'a str) -> Self {
        Breaks::new(text, &UserWords::default())
    }

    /// The line to be drawn for its widths: each piece that stays together in
    /// a colour of its own, [`Breaks::colour`], and no row but those of `\N`.
    pub fn marked(&self) -> String {
        let mut letters = self.rows.iter().flatten().map(|place| place.letter).enumerate().peekable();
        let mut now = 0;
        let mut out = String::from("{\\q2}");
        // Writing to a text never fails.
        let mark = |out: &mut String, piece| {
            let _ = write!(out, "{{\\1c&H{:06X}&}}", Self::colour(piece));
        };
        for block in blocks(self.text) {
            match block {
                Block::Text(part) => {
                    let mut from = part.as_ptr() as usize - self.text.as_ptr() as usize;
                    let end = from + part.len();
                    while let Some((piece, at)) = letters.next_if(|(_, at)| *at < end) {
                        out.push_str(&self.text[from..at]);
                        mark(&mut out, piece);
                        (from, now) = (at, piece);
                    }
                    out.push_str(&self.text[from..end]);
                }
                Block::Tags(tags) => {
                    out.push('{');
                    // Those of colours, of times, and for the rows.
                    let others = ["c", "1c", "2c", "k", "kf", "ko", "K", "kt", "t", "q"];
                    tags.iter().filter(|tag| !others.contains(&tag.name)).for_each(|tag| out.push_str(tag.raw));
                    out.push('}');
                    mark(&mut out, now);
                }
                Block::Drawing(_) | Block::Comment(_) => {}
            }
        }
        out
    }

    /// Of the piece with this number, as a tag has it: blue, green, red.
    pub fn colour(piece: usize) -> u32 {
        // Black is what is not there.
        piece as u32 + 1
    }

    /// How many pieces there are.
    pub fn count(&self) -> usize {
        self.rows.iter().map(Vec::len).sum()
    }

    /// Breaks the rows that are wider than `room` into as few as fit, about
    /// as long as each other. `ink` has where each piece starts and ends, if
    /// anything of it is seen. None when there is nothing to break, or no way.
    pub fn fit(&self, ink: &[Option<(f64, f64)>], room: f64) -> Option<Broken> {
        let mut chosen: Vec<&Place> = Vec::new();
        let mut rows = 0;
        let mut first = 0;
        for places in &self.rows {
            let ink = ink.get(first..first + places.len())?;
            first += places.len();
            rows += 1;
            if width(ink) > room {
                let starts = split(places, ink, room)?;
                rows += starts.len();
                chosen.extend(starts.into_iter().map(|at| &places[at]));
            }
        }
        if chosen.is_empty() {
            return None;
        }
        let mut text = self.text.to_owned();
        for place in chosen.into_iter().rev() {
            place.spaces.iter().rev().for_each(|space| text.replace_range(space.clone(), ""));
            text.insert_str(place.at, "\\N");
        }
        Some(Broken { text, rows })
    }
}

fn width(ink: &[Option<(f64, f64)>]) -> f64 {
    let ends = ink.iter().flatten().fold((f64::MAX, f64::MIN), |all, one| (all.0.min(one.0), all.1.max(one.1)));
    (ends.1 - ends.0).max(0.0)
}

/// Where rows start after the first.
fn split(places: &[Place], ink: &[Option<(f64, f64)>], room: f64) -> Option<Vec<usize>> {
    [LAST_RESORT, f64::MAX].into_iter().find_map(|most| {
        let mut starts: Vec<usize> = (1..places.len()).filter(|&at| places[at].cost < most).collect();
        starts.insert(0, 0);
        starts.push(places.len());
        let row = |from: usize, to: usize| width(&ink[starts[from]..starts[to]]);
        let last = starts.len() - 1;
        // As many as it takes when each is as full as can be.
        let (mut count, mut from) = (0, 0);
        while from < last {
            from = (from + 1..=last).take_while(|&to| row(from, to) <= room).last()?;
            count += 1;
        }
        let even = row(0, last) / f64::from(count);
        // The least cost of so many rows up to each place, and the row before.
        let mut best = vec![(f64::INFINITY, Vec::new()); starts.len()];
        best[0].0 = 0.0;
        for _ in 0..count {
            let mut next = vec![(f64::INFINITY, Vec::new()); starts.len()];
            for to in 1..=last {
                for from in 0..to {
                    let width = row(from, to);
                    if best[from].0.is_infinite() || width > room {
                        continue;
                    }
                    let place = if from == 0 { 0.0 } else { places[starts[from]].cost };
                    let cost = best[from].0 + ((width - even) / room).powi(2) + place;
                    if cost < next[to].0 {
                        let mut way = best[from].1.clone();
                        if from > 0 {
                            way.push(starts[from]);
                        }
                        next[to] = (cost, way);
                    }
                }
            }
            best = next;
        }
        let (cost, way) = best.pop()?;
        cost.is_finite().then_some(way)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every character that is not a mark is as wide as the others, and what
    /// is in braces has no width.
    fn broken(text: &str, room: usize) -> Option<String> {
        let breaks = Breaks::of(text);
        let mut inks = Vec::new();
        let mut at = 0;
        let marked = breaks.marked();
        for part in marked.split("{\\1c&H").skip(1) {
            let (number, rest) = part.split_once("&}").unwrap();
            let piece = u32::from_str_radix(number, 16).unwrap() as usize - 1;
            let rest = rest.split('{').next().unwrap();
            inks.resize(breaks.count(), None);
            for row in rest.split_inclusive("\\N") {
                let seen = row.trim_end_matches("\\N");
                let wide = seen.trim_end().chars().filter(|&c| !crate::thai::is_mark(c)).count();
                if wide > 0 {
                    let (from, to) = inks[piece].unwrap_or((f64::MAX, f64::MIN));
                    inks[piece] = Some((from.min(at as f64), to.max((at + wide) as f64)));
                }
                at = if row.ends_with("\\N") {
                    0
                } else {
                    at + seen.chars().filter(|&c| !crate::thai::is_mark(c)).count()
                };
            }
        }
        breaks.fit(&inks, room as f64).map(|broken| {
            assert_eq!(broken.rows, broken.text.matches("\\N").count() + 1);
            broken.text
        })
    }

    #[test]
    fn between_words_in_even_rows() {
        assert_eq!(broken("สั้น", 30), None);
        let long = "เมื่อวานนี้ฉันไปซื้อขนมที่ตลาดกับเพื่อน";
        assert_eq!(broken(long, 24).unwrap(), "เมื่อวานนี้ฉันไปซื้อขนม\\Nที่ตลาดกับเพื่อน");
        // A space is a better place.
        assert_eq!(broken("ฉันไปตลาดมา เธอไปไหนมา", 15).unwrap(), "ฉันไปตลาดมา\\Nเธอไปไหนมา");
        // Three when two do not hold it.
        assert_eq!(broken(long, 14).unwrap().matches("\\N").count(), 2);
        // A word that is too long stays as it is.
        assert_eq!(broken("Donaudampfschifffahrt", 10), None);
    }

    #[test]
    fn never_in_a_name_or_before_a_sign() {
        let text = "เราจะไปเที่ยว New York City พรุ่งนี้";
        for room in 16..34 {
            let Some(broken) = broken(text, room) else { continue };
            assert!(broken.contains("New York City"), "{room}: {broken}");
        }
        // There is no other way.
        assert!(broken("ก New York City Hall", 12).unwrap().contains("\\N"));
        for text in ["เขาเดินช้าๆ ไปตามทางเรื่อยๆจนถึงกรุงเทพฯแล้วหยุด", "- ไปไหนมา ! - ไปตลาดมา ..."]
        {
            for room in 8..40 {
                let Some(broken) = broken(text, room) else { continue };
                for row in broken.split("\\N") {
                    assert!(!row.starts_with(['ๆ', 'ฯ', '!', '.', ' ']) && row != "-", "{broken}");
                }
            }
        }
    }

    #[test]
    fn tags_and_rows_stay() {
        let text = "{\\i1}เมื่อวานนี้ฉันไป{\\i0} {\\b1}เดินเล่นที่ตลาดกับเพื่อน{\\b0}";
        assert_eq!(broken(text, 24).unwrap(), "{\\i1}เมื่อวานนี้ฉันไป{\\i0}\\N{\\b1}เดินเล่นที่ตลาดกับเพื่อน{\\b0}");
        // The first row is not too long.
        let text = "สั้น\\Nเมื่อวานนี้ฉันไปเดิน{\\i1}เล่นที่ตลาดกับเพื่อน";
        let broken_text = broken(text, 24).unwrap();
        assert!(broken_text.starts_with("สั้น\\N") && broken_text.replace("\\N", "") == text.replace("\\N", ""));
        // A tag in a word does not make two of it.
        for room in 5..12 {
            let broken = broken("ฉันไปตลา{\\i1}ดมา", room);
            assert!(broken.is_none_or(|broken| broken.contains("ตลา{\\i1}ด")));
        }
        // Nor is a space that is to stay one a place for a row to end.
        for room in 5..12 {
            assert!(broken("ฉันไปตลาด\\hกับเพื่อน", room).is_none_or(|broken| broken.contains("ตลาด\\hกับ")));
        }
    }

    #[test]
    fn what_is_drawn_for_the_widths() {
        let breaks = Breaks::of("{\\c&HFF&\\i1\\k20}ฉันไป{\\r}ตลาด{note}");
        assert_eq!(
            breaks.marked(),
            "{\\q2}{\\i1}{\\1c&H000001&}{\\1c&H000001&}ฉัน{\\1c&H000002&}ไป{\\r}{\\1c&H000002&}{\\1c&H000003&}ตลาด"
        );
        assert_eq!(breaks.count(), 3);
    }
}
