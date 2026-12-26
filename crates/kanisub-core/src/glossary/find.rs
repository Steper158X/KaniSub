// Copyright 2026 KaniSub contributors
// SPDX-License-Identifier: Apache-2.0

//! Finding the words of a glossary in a line, whatever tags and row breaks are
//! in the middle of them.

use std::{borrow::Cow, collections::HashMap, ops::Range};

use icu_normalizer::DecomposingNormalizerBorrowed;
use icu_properties::{
    CodePointMapData, CodePointMapDataBorrowed,
    props::{GeneralCategory, GeneralCategoryGroup},
};

use super::{Entry, Glossary, Kind};
use crate::{
    search::fold,
    spelling::Composed,
    tags::{Block, blocks},
    thai,
};

const CATEGORIES: CodePointMapDataBorrowed<'static, GeneralCategory> = CodePointMapData::<GeneralCategory>::new();

/// Stands where a word cannot go on, as at a drawing.
const WALL: char = '\u{1}';

/// How letters make words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Script {
    /// Nothing that is in a word.
    None,
    /// Words with something between them.
    Spaced,
    /// Words with nothing between them: Japanese, Chinese, Thai, Lao, Khmer,
    /// Burmese.
    Joined,
    /// Korean has spaces, but what follows a word is written to it.
    Hangul,
}

pub(super) fn is_mark(c: char) -> bool {
    !c.is_ascii() && (thai::is_mark(c) || GeneralCategoryGroup::Mark.contains(CATEGORIES.get(c)))
}

fn script(c: char) -> Script {
    match c {
        _ if c.is_ascii() => {
            if c.is_ascii_alphanumeric() {
                Script::Spaced
            } else {
                Script::None
            }
        }
        '\u{E01}'..='\u{E4E}' | '\u{E80}'..='\u{EDF}' | '\u{1000}'..='\u{109F}' | '\u{1780}'..='\u{17D3}' => {
            Script::Joined
        }
        '\u{3005}'..='\u{3007}' | '\u{3041}'..='\u{30FF}' | '\u{31F0}'..='\u{31FF}' => Script::Joined,
        '\u{3400}'..='\u{4DBF}' | '\u{4E00}'..='\u{9FFF}' | '\u{F900}'..='\u{FAFF}' | '\u{20000}'..='\u{3FFFF}' => {
            Script::Joined
        }
        '\u{1100}'..='\u{11FF}' | '\u{AC00}'..='\u{D7A3}' => Script::Hangul,
        _ if c.is_alphanumeric() || is_mark(c) => Script::Spaced,
        _ => Script::None,
    }
}

/// A text as it is compared: without tags, in one row, and every letter in one
/// way only, whatever way it was typed.
#[derive(Debug, Default)]
pub(super) struct Flat {
    chars: Vec<char>,
    /// The same with the case it had.
    cased: Vec<char>,
    /// Where each was, in bytes.
    places: Vec<(u32, u32)>,
}

impl Flat {
    pub(super) fn new(text: &str) -> Self {
        let mut flat = Flat::default();
        if text.contains(['{', '\\']) {
            for block in blocks(text) {
                match block {
                    Block::Text(part) => flat.rows(part, part.as_ptr() as usize - text.as_ptr() as usize),
                    Block::Drawing(part) => {
                        let at = part.as_ptr() as usize - text.as_ptr() as usize;
                        flat.put(WALL, WALL, at..at + part.len());
                    }
                    _ => {}
                }
            }
        } else {
            flat.piece(text, 0);
        }
        // A row that ends in a space says nothing.
        if flat.chars.last() == Some(&' ') {
            flat.pop();
        }
        flat
    }

    fn put(&mut self, folded: char, cased: char, place: Range<usize>) {
        self.chars.push(folded);
        self.cased.push(cased);
        self.places.push((place.start as u32, place.end as u32));
    }

    fn pop(&mut self) {
        self.chars.pop();
        self.cased.pop();
        self.places.pop();
    }

    fn space(&mut self, place: Range<usize>) {
        if self.chars.last().is_some_and(|last| *last != ' ') {
            self.put(' ', ' ', place);
        }
    }

    /// Text between tags, with its row breaks.
    fn rows(&mut self, part: &str, at: usize) {
        let mut from = 0;
        while let Some(back) = part[from..].find('\\').map(|n| from + n) {
            let is_break = matches!(part.as_bytes().get(back + 1), Some(b'N' | b'n'));
            if !is_break && part.as_bytes().get(back + 1) != Some(&b'h') {
                self.piece(&part[from..=back], at + from);
                from = back + 1;
                continue;
            }
            self.piece(&part[from..back], at + from);
            let last = self.chars.last().copied().unwrap_or(' ');
            // Where words have nothing between them, neither has a row break.
            if !(is_break && (last == '-' || script(last) == Script::Joined)) {
                self.space(at + back..at + back + 2);
            }
            from = back + 2;
        }
        self.piece(&part[from..], at + from);
    }

    fn piece(&mut self, part: &str, at: usize) {
        // As the spell checker reads Thai.
        let composed = Composed::new(part);
        let (text, places): (Cow<'_, str>, Option<&[usize]>) = match &composed {
            Some(composed) => (Cow::Borrowed(&composed.text), Some(&composed.places)),
            None => (Cow::Borrowed(part), None),
        };
        let place = |byte: usize| at + places.map_or(byte, |places| places[byte]);
        for (byte, c) in text.char_indices() {
            let range = place(byte)..place(byte + c.len_utf8()).max(place(byte) + 1);
            match c {
                ' ' | '\t' | '\n' | '\r' => self.space(range),
                '\u{20}'..='\u{7E}' => self.put(c.to_ascii_lowercase(), c, range),
                '\u{E00}'..='\u{E7F}' | '\u{4E00}'..='\u{9FFF}' | '\u{AC00}'..='\u{D7A3}' => self.put(c, c, range),
                '\u{2018}' | '\u{2019}' | '\u{02BC}' | '\u{FF07}' => self.put('\'', '\'', range),
                '\u{2010}' | '\u{2011}' => self.put('-', '-', range),
                // They show nothing.
                '\u{AD}' | '\u{200B}'..='\u{200F}' | '\u{2060}' | '\u{FEFF}' => {}
                _ if c.is_whitespace() => self.space(range),
                _ if c.is_control() => {}
                _ => {
                    let parts = DecomposingNormalizerBorrowed::new_nfkd().normalize_iter(std::iter::once(c));
                    for part in parts {
                        if part == ' ' {
                            self.space(range.clone());
                        } else {
                            fold(part, |folded| self.put(folded, part, range.clone()));
                        }
                    }
                }
            }
        }
    }

    /// Only what shows.
    pub(super) fn without_spaces(self) -> Vec<char> {
        self.chars.into_iter().filter(|c| *c != ' ').collect()
    }

    fn may_begin(&self, at: usize) -> bool {
        let first = self.chars[at];
        if is_mark(first) {
            return false;
        }
        let Some(before) = at.checked_sub(1).map(|n| self.chars[n]) else { return true };
        match script(first) {
            Script::None => true,
            Script::Joined => !thai::is_thai(before) || !thai::is_thai(first) || thai::may_split_at(before, first),
            Script::Hangul => script(before) != Script::Hangul,
            Script::Spaced if before == '\'' => {
                // `O'Brien` is another name, but `l'Allemagne` is not.
                let word = self.chars[..at - 1].iter().rev().take_while(|c| script(**c) == Script::Spaced);
                let word: String = word.collect();
                word.is_empty() || matches!(&*word, "l" | "d" | "j" | "m" | "n" | "s" | "t" | "c" | "uq")
            }
            Script::Spaced => script(before) != Script::Spaced,
        }
    }

    /// Whether a word can end before `at`. `may_be_many`: with an `s` after it.
    fn may_end(&self, at: usize, may_be_many: bool) -> bool {
        let Some(&after) = self.chars.get(at) else { return true };
        let last = self.chars[at - 1];
        if is_mark(after) {
            return false;
        }
        match script(last) {
            Script::None | Script::Hangul => return true,
            Script::Joined => return !thai::is_thai(last) || !thai::is_thai(after) || thai::may_split_at(last, after),
            Script::Spaced => {}
        }
        let is_limit = |at: usize| self.chars.get(at).is_none_or(|c| script(*c) != Script::Spaced);
        let rest = &self.chars[at..];
        let ends = |ending: &str| {
            let count = ending.chars().count();
            rest.len() >= count && rest.iter().copied().take(count).eq(ending.chars()) && is_limit(at + count)
        };
        if after == '\'' {
            return is_limit(at + 1) || ["'s", "'ll", "'d", "'re", "'ve", "'m"].into_iter().any(ends);
        }
        is_limit(at) || may_be_many && (ends("s") || ends("es"))
    }
}

/// A text as two are compared that are to be the same.
pub fn folded(text: &str) -> Vec<char> {
    let mut chars = Flat::new(text).chars;
    if chars.first() == Some(&' ') {
        chars.remove(0);
    }
    chars
}

/// The same without spaces: rows break where the translator likes, and Thai
/// has spaces where one may be.
pub(super) fn dense(text: &str) -> Vec<char> {
    Flat::new(text).without_spaces()
}

/// A word of the glossary in a text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    pub entry: Entry,
    /// In bytes, with the tags that are in its middle.
    pub range: Range<usize>,
}

/// How exactly the case has to be as in the glossary.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Case {
    Any,
    /// Or all of it in capitals.
    Name,
    Exact,
}

#[derive(Debug)]
struct Pattern {
    entry: Entry,
    chars: Vec<char>,
    cased: Vec<char>,
    case: Case,
    may_be_many: bool,
}

/// Every spelling there is, by how it begins, the longest first.
#[derive(Debug, Default)]
pub(super) struct Finder {
    patterns: Vec<Pattern>,
    by_start: HashMap<(char, Option<char>), Vec<u32>>,
}

impl Finder {
    pub(super) fn new(glossary: &Glossary) -> Self {
        let mut finder = Finder::default();
        for (at, word) in glossary.words.iter().enumerate() {
            let case = if word.has_case { Case::Exact } else { Case::Any };
            for spelling in &word.spellings {
                finder.add(Entry::Word(at), spelling, case, word.kind == Kind::Term);
            }
        }
        for (at, character) in glossary.characters.iter().enumerate() {
            // What only says how somebody speaks is not looked for.
            if character.translations.is_empty() {
                continue;
            }
            for name in &character.names {
                finder.add(Entry::Character(at), name, Case::Name, false);
            }
        }
        let Finder { patterns, by_start } = &mut finder;
        for found in by_start.values_mut() {
            // Of two that are the same the first one stays before the other.
            found.sort_by_key(|at| std::cmp::Reverse(patterns[*at as usize].chars.len()));
        }
        finder
    }

    fn add(&mut self, entry: Entry, spelling: &str, case: Case, is_term: bool) {
        let Flat { chars, cased, .. } = Flat::new(spelling);
        let Some(&first) = chars.first() else { return };
        // `as` would be found in `ass`; words this short have no plural.
        let may_be_many = is_term && chars.len() >= 4 && chars.last() != Some(&'s');
        let start = (first, chars.get(1).copied());
        self.by_start.entry(start).or_default().push(self.patterns.len() as u32);
        self.patterns.push(Pattern { entry, chars, cased, case, may_be_many });
    }

    pub(super) fn hits(&self, text: &str) -> Vec<Hit> {
        if self.patterns.is_empty() || text.is_empty() {
            return Vec::new();
        }
        let flat = Flat::new(text);
        // Where each begins, how long it is, and which it is.
        let mut found: Vec<(usize, usize, Entry)> = Vec::new();
        for at in 0..flat.chars.len() {
            found.extend(self.at(&flat, at).map(|pattern| (at, pattern.chars.len(), pattern.entry)));
        }
        if found.windows(2).any(|two| two[0].0 + two[0].1 > two[1].0) {
            // The longest first; of two as long, the one that is earlier.
            found.sort_by_key(|(_, length, _)| std::cmp::Reverse(*length));
            let mut taken: Vec<(usize, usize, Entry)> = Vec::new();
            for one in found {
                if taken.iter().all(|other| one.0 + one.1 <= other.0 || other.0 + other.1 <= one.0) {
                    taken.push(one);
                }
            }
            taken.sort_by_key(|(at, ..)| *at);
            found = taken;
        }
        let place = |(at, length, entry): (usize, usize, Entry)| Hit {
            entry,
            range: flat.places[at].0 as usize..flat.places[at + length - 1].1 as usize,
        };
        found.into_iter().map(place).collect()
    }

    /// Every spelling that is written at `at`, the longest first.
    fn at<'a>(&'a self, flat: &'a Flat, at: usize) -> impl Iterator<Item = &'a Pattern> {
        let first = flat.chars[at];
        let two = flat.chars.get(at + 1).and_then(|next| self.by_start.get(&(first, Some(*next))));
        let one = self.by_start.get(&(first, None));
        let may_begin = (two.is_some() || one.is_some()) && flat.may_begin(at);
        let all = two.into_iter().chain(one).filter(move |_| may_begin).flatten();
        all.map(|n| &self.patterns[*n as usize]).filter(move |pattern| {
            let end = at + pattern.chars.len();
            flat.chars.get(at..end) == Some(&pattern.chars[..])
                && has_case(&flat.cased[at..end], &pattern.cased, pattern.case)
                && flat.may_end(end, pattern.may_be_many)
        })
    }
}

fn has_case(text: &[char], wanted: &[char], case: Case) -> bool {
    match case {
        Case::Any => true,
        Case::Exact => text == wanted,
        Case::Name => text == wanted || !text.iter().any(|c| c.is_lowercase()),
    }
}
