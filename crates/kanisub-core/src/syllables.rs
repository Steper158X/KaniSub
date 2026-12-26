// Copyright 2026 KaniSub contributors
// SPDX-License-Identifier: Apache-2.0

//! The syllables of a lyric that has no spaces to tell them: Thai by the
//! words of the dictionary and the ways a syllable is written, Japanese by
//! its kana. And the least parts that splitting by hand may leave: a Thai
//! consonant with all that is written around it.

use std::ops::Range;

use icu_segmenter::GraphemeClusterSegmenter;

use crate::{
    tags::words,
    thai::{is_mark, is_thai, may_split_at},
};

const TRUE_FIRST: &str = "กขคตทปผพบดฟศสซ";
const SONORANTS: &str = "งญณนมยรลว";
/// Said with a short vowel of their own before a sonorant, as in ตลาด.
const LEADS: &str = "กขจฉตถทบปผฝพศษสอ";
const TONES: &str = "่้๊๋";
/// None of these ends a syllable.
const NEVER_LAST: &str = "ฉผฝฌหฮอ";

/// Words that are not written the way they are said.
const ODD: &[&str] = &[
    "จริง",
    "ก|รุ|ณา",
    "ข|บวน",
    "เหตุ|ผล",
    "ม|หา|ส|มุทร",
    "ท|ร|มาน",
    "พรหม",
    "ปรารถ|นา",
    "สา|มารถ",
    "เกียรติ",
    "ผ|ลิต",
    "ส|เน่ห์",
    "ก|ร|ณี",
    "ศี|รษะ",
];

fn is_consonant(c: char) -> bool {
    matches!(c, 'ก'..='ฮ') && !matches!(c, 'ฤ' | 'ฦ')
}

fn is_leading(c: char) -> bool {
    matches!(c, 'เ' | 'แ' | 'โ' | 'ใ' | 'ไ')
}

/// Two consonants said as one, or with a ห or อ that only sets the tone.
fn is_cluster(first: char, second: char) -> bool {
    match second {
        'ร' => TRUE_FIRST.contains(first) || first == 'ห',
        'ล' => "กขคปผพบฟห".contains(first),
        'ว' => "กขคห".contains(first),
        'ย' => matches!(first, 'ห' | 'อ'),
        _ => first == 'ห' && SONORANTS.contains(second),
    }
}

/// The same, or with a short vowel between them that is not written.
fn is_pair(first: char, second: char) -> bool {
    is_cluster(first, second) || LEADS.contains(first) && first != 'อ' && SONORANTS.contains(second)
}

/// The letter at `at`, or none.
fn letter(text: &[char], at: usize) -> char {
    text.get(at).copied().unwrap_or('\0')
}

/// Whether what follows a consonant at `at` is written on it.
fn has_vowel(text: &[char], at: usize) -> bool {
    let next = letter(text, at + 1);
    is_mark(next) || matches!(next, 'า' | 'ะ')
}

/// Where the vowel written around the consonant after `at`, a vowel that
/// stands before it, ends.
fn end_around(text: &[char], at: usize) -> usize {
    let lead = text[at];
    let past_marks = |mut at: usize| {
        while is_mark(letter(text, at)) {
            at += 1;
        }
        at
    };
    let first = at + 1;
    if !is_consonant(letter(text, first)) {
        return first;
    }
    // The end when the vowel is around the consonants up to `last`, and
    // whether anything of it is on or after those.
    let around = |last: usize| {
        let end = past_marks(last + 1);
        let on = &text[last + 1..end];
        let next = letter(text, end);
        let more = match lead {
            'เ' if on.contains(&'ี') => next == 'ย',
            'เ' if on.contains(&'ื') => next == 'อ',
            'เ' => next == 'อ' && !on.contains(&'ิ') && !has_vowel_but_a(text, end),
            _ => false,
        };
        let end = end + usize::from(more);
        let is_around = more
            || on.iter().any(|c| TONES.contains(*c) || matches!(c, '็'))
            || lead == 'เ' && on.contains(&'ิ')
            || matches!(lead, 'ไ' | 'ใ')
            || matches!(next, 'า' | 'ะ') && is_cluster(text[last - 1], text[last]);
        (end, is_around)
    };
    let (end, _) = around(first);
    let second = first + 1;
    if end == second && is_consonant(letter(text, second)) && is_pair(text[first], text[second]) {
        let (end, is_around) = around(second);
        if is_around {
            return end;
        }
    }
    end
}

/// Whether the อ at `at` has a vowel of its own, other than the ะ of เ-อะ.
fn has_vowel_but_a(text: &[char], at: usize) -> bool {
    has_vowel(text, at) && letter(text, at + 1) != 'ะ' && letter(text, at + 2) != '์'
}

/// Marks where Thai must not be cut: `keep[n]` is whether letter `n` stays
/// with the one before.
fn kept_together(text: &[char]) -> Vec<bool> {
    let mut keep = vec![false; text.len() + 1];
    for at in 1..text.len() {
        keep[at] |= is_thai(text[at - 1]) && is_thai(text[at]) && !may_split_at(text[at - 1], text[at]);
    }
    for at in 0..text.len() {
        if is_leading(text[at]) {
            for keep in &mut keep[at + 1..end_around(text, at).min(text.len())] {
                *keep = true;
            }
        }
        // ตัว, มือ and กรรม.
        if matches!(text[at], 'ั' | 'ื') {
            let next = at + 1 + usize::from(TONES.contains(letter(text, at + 1)));
            if letter(text, next) == if text[at] == 'ั' { 'ว' } else { 'อ' } {
                keep[next] = true;
            }
        }
        if is_consonant(text[at]) && letter(text, at + 1) == 'ร' && letter(text, at + 2) == 'ร' {
            keep[at + 1] = !has_vowel(text, at + 2);
            keep[at + 2] = !has_vowel(text, at + 2);
        }
    }
    keep
}

/// The parts of a text that splitting by hand leaves whole: characters as
/// readers see them, Thai consonants with their vowels and marks on all
/// sides, and `\N`, `\n` and `\h`.
pub fn cells(text: &str) -> Vec<Range<usize>> {
    let letters: Vec<char> = text.chars().collect();
    let keep = kept_together(&letters);
    let mut clusters = GraphemeClusterSegmenter::new().segment_str(text).peekable();
    let mut cells: Vec<Range<usize>> = Vec::new();
    for (n, (at, c)) in text.char_indices().enumerate() {
        while clusters.next_if(|cluster| *cluster < at).is_some() {}
        let is_code = matches!(c, 'N' | 'n' | 'h') && n > 0 && letters[n - 1] == '\\';
        let end = at + c.len_utf8();
        match cells.last_mut() {
            Some(cell) if keep[n] || is_code || clusters.peek() != Some(&at) => cell.end = end,
            _ => cells.push(at..end),
        }
    }
    cells
}

/// Each way to read a syllable of `word` from `at`: where it ends, and how
/// odd it would be.
fn read(word: &[char], at: usize, reach: &mut impl FnMut(usize, u32)) {
    const SYLLABLE: u32 = 10;
    let c = |at: usize| letter(word, at);
    let lead = Some(c(at)).filter(|c| is_leading(*c));
    let onset = at + usize::from(lead.is_some());
    if matches!(c(onset), 'ฤ' | 'ฦ') {
        reach(onset + 1, SYLLABLE);
        if is_consonant(c(onset + 1)) {
            reach(onset + 2, SYLLABLE + 4);
        }
        return;
    }
    if !is_consonant(c(onset)) {
        return;
    }
    // What is written and not said: ร์, ทร์, ธิ์.
    let ends = |end: usize, cost: u32, reach: &mut dyn FnMut(usize, u32)| {
        reach(end, cost);
        for silent in 1..=3 {
            if !is_consonant(c(end)) || silent > 1 && !matches!(c(end + silent - 1), 'ก'..='ฮ' | 'ิ' | 'ุ') {
                break;
            }
            if c(end + silent) == '์' {
                reach(end + silent + 1, cost + 1);
            }
        }
    };
    // With one more consonant at the end.
    let closed = |end: usize, cost: u32, is_long: bool, reach: &mut dyn FnMut(usize, u32)| {
        // Past the ร์ of เสิร์ต.
        let end = if c(end + 1) == '์' && is_consonant(c(end + 2)) { end + 2 } else { end };
        if !is_consonant(c(end)) || NEVER_LAST.contains(c(end)) {
            return;
        }
        ends(end + 1, cost + 1, reach);
        // บัตร, เพชร; ชาติ, เหตุ.
        if end + 2 == word.len() {
            let is_silent = match c(end + 1) {
                'ร' => "ตกทช".contains(c(end)),
                'ิ' | 'ุ' => c(end) == 'ต' && is_long,
                _ => false,
            };
            if is_silent {
                reach(end + 2, cost + 2);
            }
        }
    };
    for length in 1..=2 {
        let mut cost = SYLLABLE;
        if length == 2 {
            let (first, second) = (c(onset), c(onset + 1));
            if !is_consonant(second) {
                break;
            }
            cost += match lead {
                _ if is_cluster(first, second) => 0,
                Some(_) if is_pair(first, second) => 3,
                Some(_) if LEADS.contains(first) => 6,
                _ => continue,
            };
        }
        let mut end = onset + length;
        let above = Some(c(end)).filter(|c| matches!(c, 'ั' | '็' | 'ิ'..='ู'));
        end += usize::from(above.is_some());
        let has_tone = TONES.contains(c(end));
        end += usize::from(has_tone);
        let next = c(end);
        let a = |end: usize| end + usize::from(c(end) == 'ะ');
        match (lead, above) {
            (None, Some('ั')) => {
                if next == 'ว' {
                    ends(a(end + 1), cost, reach);
                }
                closed(end, cost, true, reach);
            }
            (None, Some('็')) => {
                if next == 'อ' {
                    closed(end + 1, cost, true, reach);
                }
                ends(end, cost + 3, reach);
            }
            (None, Some('ื')) => {
                if next == 'อ' {
                    ends(end + 1, cost, reach);
                }
                closed(end, cost, true, reach);
            }
            (None, Some(_)) => {
                ends(end, cost, reach);
                closed(end, cost, true, reach);
            }
            (None, None) => match next {
                'ะ' | 'ำ' => ends(end + 1, cost, reach),
                'า' => {
                    ends(end + 1, cost, reach);
                    closed(end + 1, cost, true, reach);
                }
                'ฤ' => {
                    ends(end + 1, cost, reach);
                    closed(end + 1, cost, true, reach);
                }
                _ => {
                    if next == 'อ' {
                        ends(end + 1, cost, reach);
                        closed(end + 1, cost, true, reach);
                    }
                    // Not the ว of สวรรค์.
                    if next == 'ว' && (c(end + 1), c(end + 2)) != ('ร', 'ร') {
                        closed(end + 1, cost, true, reach);
                    }
                    if next == 'ร' && c(end + 1) == 'ร' {
                        ends(end + 2, cost, reach);
                        closed(end + 2, cost, true, reach);
                    }
                    closed(end, cost + 3, false, reach);
                    if !has_tone && length == 1 {
                        // ส|บาย: less odd before a sonorant, never the last.
                        let leads = LEADS.contains(c(onset)) && SONORANTS.contains(next);
                        reach(
                            end,
                            cost + if end == word.len() {
                                25
                            } else if leads {
                                7
                            } else {
                                9
                            },
                        );
                    }
                }
            },
            (Some('เ'), Some(over @ ('ี' | 'ื'))) => {
                if next == if over == 'ี' { 'ย' } else { 'อ' } {
                    ends(a(end + 1), cost, reach);
                    closed(end + 1, cost, true, reach);
                }
            }
            (Some('เ'), Some('ิ' | '็')) | (Some('แ'), Some('็')) => closed(end, cost, true, reach),
            (Some(_), Some(_)) => {}
            (Some(lead), None) => {
                match next {
                    'ะ' => ends(end + 1, cost, reach),
                    'า' if lead == 'เ' => {
                        let odd = if length == 2 && !is_cluster(c(onset), c(onset + 1)) { 12 } else { 0 };
                        ends(a(end + 1), cost + if c(end + 1) == 'ะ' { 0 } else { odd }, reach);
                    }
                    'อ' if lead == 'เ' => {
                        ends(a(end + 1), cost, reach);
                        closed(end + 1, cost, true, reach);
                    }
                    _ => {}
                }
                if !matches!(lead, 'ไ' | 'ใ') || lead == 'ไ' && next == 'ย' {
                    closed(end, cost, true, reach);
                }
                // A tone mark on the second of two says that they are one.
                ends(end, cost, reach);
            }
        }
    }
}

/// Where the syllables of a Thai word start, but the first.
fn cuts_in_word(word: &[char]) -> Vec<usize> {
    let is_it = |odd: &&&str| odd.chars().filter(|c| *c != '|').eq(word.iter().copied());
    if let Some(odd) = ODD.iter().find(is_it) {
        let parts: Vec<usize> = odd.split('|').map(|part| part.chars().count()).collect();
        let ends = parts.iter().scan(0, |at, part| {
            *at += part;
            Some(*at)
        });
        return ends.take(parts.len() - 1).collect();
    }
    let keep = kept_together(word);
    let mut best = vec![(u32::MAX, 0); word.len() + 1];
    best[0].0 = 0;
    for at in 0..word.len() {
        let cost = best[at].0;
        if cost == u32::MAX {
            continue;
        }
        let mut reach = |end: usize, more: u32| {
            if end <= word.len() && !keep[end] && cost + more < best[end].0 {
                best[end] = (cost + more, at);
            }
        };
        read(word, at, &mut reach);
        // What cannot be read stays in one piece as far as it must.
        let next = (at + 1..word.len()).find(|&end| !keep[end]).unwrap_or(word.len());
        reach(next, 60);
    }
    let mut cuts = Vec::new();
    let mut at = best[word.len()].1;
    while at > 0 {
        cuts.push(at);
        at = best[at].1;
    }
    cuts.reverse();
    cuts
}

fn is_kana(c: char) -> bool {
    matches!(c, 'ぁ'..='ゖ' | 'ァ'..='ヺ' | 'ー' | 'ゝ' | 'ゞ' | 'ヽ' | 'ヾ' | 'ｦ'..='ﾝ')
}

/// Small kana that change the one before.
fn is_small(c: char) -> bool {
    "ゃゅょぁぃぅぇぉゎャュョァィゥェォヮｬｭｮｧｨｩｪｫﾞﾟ".contains(c)
}

fn is_kanji(c: char) -> bool {
    matches!(c, '㐀'..='䶿' | '一'..='鿿' | '豈'..='\u{FAFF}' | '𠀀'..='𯿿' | '々' | '〆' | '〇')
}

/// Where the syllables of a lyric start, but the first: by Thai syllables, by
/// kana, by kanji, and in other scripts after each space.
pub fn cuts(text: &str) -> Vec<usize> {
    let mut cuts = Vec::new();
    for piece in words::split(text) {
        let word = &text[piece.start..piece.end];
        if word.starts_with(is_thai) {
            cuts.push(piece.start);
            let letters: Vec<char> = word.chars().collect();
            cuts.extend(cuts_in_word(&letters).into_iter().map(|at| piece.start + at * 3));
        } else {
            let wide = |c: char| is_kana(c) || is_kanji(c);
            let mut before = text[..piece.start].chars().next_back().unwrap_or(' ');
            for (at, c) in word.char_indices() {
                let is_new =
                    if wide(c) { !is_small(c) } else { c.is_alphanumeric() && (wide(before) || is_thai(before)) };
                let after_space = before.is_whitespace() && !c.is_whitespace();
                if is_new || after_space {
                    cuts.push(piece.start + at);
                }
                before = c;
            }
        }
    }
    // Only between whole characters, and with something before each.
    let starts = cells(text).into_iter().map(|cell| cell.start);
    let is_opening = |c: char| "([{\"'“‘「『（【".contains(c);
    let mut done: Vec<usize> = Vec::new();
    for at in starts.filter(|at| cuts.binary_search(at).is_ok()) {
        // An opening bracket goes with what follows it.
        let kept = text[..at].trim_end_matches(is_opening);
        let at = if kept.len() < at && !kept.is_empty() && done.last().is_none_or(|last| *last < kept.len()) {
            kept.len()
        } else {
            at
        };
        if text[..at].chars().any(char::is_alphanumeric) && done.last() != Some(&at) {
            done.push(at);
        }
    }
    done
}

#[cfg(test)]
mod tests {
    use super::*;

    fn split(text: &str) -> String {
        let mut out = String::new();
        let mut from = 0;
        for at in cuts(text) {
            out += &text[from..at];
            out.push('|');
            from = at;
        }
        out + &text[from..]
    }

    fn parts(text: &str) -> String {
        cells(text).into_iter().map(|cell| &text[cell]).collect::<Vec<_>>().join("|")
    }

    #[test]
    fn a_consonant_keeps_what_is_written_around_it() {
        for (text, want) in [
            ("ที่รัก", "ที่|รั|ก"),
            ("เสียใจ", "เสีย|ใจ"),
            ("เปลี่ยน", "เปลี่ย|น"),
            ("เพื่อน", "เพื่อ|น"),
            ("ตัวเธอ", "ตัว|เธอ"),
            ("เวลา", "เว|ลา"),
            ("เปล่า", "เปล่า"),
            ("เวที", "เว|ที"),
            ("เกล็ด", "เกล็|ด"),
            ("น้ำ", "น้ำ"),
            ("ธรรม", "ธรร|ม"),
            ("ใกล้", "ใกล้"),
            ("คืออะไร", "คือ|อะ|ไร"),
            ("เลอะ", "เลอะ"),
            ("a\\Nb é", "a|\\N|b| |é"),
            ("きゃ", "き|ゃ"),
        ] {
            assert_eq!(parts(text), want);
        }
        assert!(cells("").is_empty());
    }

    #[test]
    fn a_lyric_comes_apart_in_syllables() {
        for (text, want) in [
            ("ขนม", "ข|นม"),
            ("สนุก", "ส|นุก"),
            ("ตลอด", "ต|ลอด"),
            ("เสมอ", "เสมอ"),
            ("แสดง", "แสดง"),
            ("สวัสดี", "ส|วัส|ดี"),
            ("ดวงจันทร์", "ดวง|จันทร์"),
            ("ธรรมชาติ", "ธรรม|ชาติ"),
            ("ราตรี", "รา|ตรี"),
            ("คอนเสิร์ต", "คอน|เสิร์ต"),
            ("ค่อยๆ ไป", "ค่อย|ๆ |ไป"),
            ("きゃっと走る", "きゃ|っ|と|走|る"),
            ("「君」が (oh yeah) さ!", "「君」|が |(oh |yeah) |さ!"),
            ("Hello my friend", "Hello |my |friend"),
            ("รัก you\\Nจริง", "รัก |you\\N|จริง"),
            ("", ""),
        ] {
            assert_eq!(split(text), want);
        }
    }
}
