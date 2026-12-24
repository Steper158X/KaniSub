// Copyright 2026 KaniSub contributors
// SPDX-License-Identifier: Apache-2.0

//! Spelling. A word's script picks its dictionary: Thai, or the one for
//! Latin letters. Words in other scripts are never wrong, because there is
//! nothing to check them by.

use std::{
    collections::{BTreeSet, HashSet},
    fmt,
    ops::Range,
};

use spellbook::Dictionary;

pub use crate::thai::key as thai_key;
use crate::{
    charset::Charset,
    tags::{TokenKind, split_words_with, tokenize, words::split_with},
    thai::{self, UserWords},
};

/// How many suggestions are worth reading.
const SUGGESTIONS: usize = 8;

/// A dictionary file that cannot be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BadDictionary(String);

impl fmt::Display for BadDictionary {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "the dictionary cannot be read: {}", self.0)
    }
}

impl std::error::Error for BadDictionary {}

/// A word to put in place of a part of a line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Suggestion {
    /// In bytes.
    pub replaces: Range<usize>,
    pub word: String,
}

/// Checks words against the dictionaries and the user's own list.
pub struct Speller {
    latin: Option<Dictionary>,
    user: BTreeSet<String>,
    thai: UserWords,
    /// Words to leave alone until the program closes.
    ignored: HashSet<String>,
    /// Whether words in capitals are never wrong, as Aegisub has it at first.
    pub skip_uppercase: bool,
}

impl fmt::Debug for Speller {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Speller")
            .field("latin", &self.latin.is_some())
            .field("user", &self.user)
            .finish_non_exhaustive()
    }
}

impl Default for Speller {
    /// Thai only.
    fn default() -> Self {
        Speller {
            latin: None,
            user: BTreeSet::new(),
            thai: UserWords::default(),
            ignored: HashSet::new(),
            skip_uppercase: true,
        }
    }
}

/// The text of a Hunspell file, in the charset its `SET` row names.
fn dictionary_text(bytes: &[u8], charset: Charset) -> String {
    crate::charset::decode(bytes, charset).text.into_owned()
}

impl Speller {
    /// Thai and American English. Reading the English one takes tens of
    /// milliseconds, so not on the interface's thread.
    pub fn with_english() -> Self {
        let mut speller = Speller::default();
        speller
            .set_latin(include_bytes!("../data/en_US.aff"), include_bytes!("../data/en_US.dic"))
            .expect("data/en_US is a dictionary");
        speller
    }

    /// Checks words in Latin letters by a Hunspell dictionary from here on.
    pub fn set_latin(&mut self, aff: &[u8], dic: &[u8]) -> Result<(), BadDictionary> {
        let named =
            |row: &[u8]| std::str::from_utf8(row).ok()?.trim().strip_prefix("SET ").and_then(Charset::from_name);
        let charset = aff.split(|&b| b == b'\n').find_map(named).unwrap_or(Charset::UTF_8);
        let dictionary = Dictionary::new(&dictionary_text(aff, charset), &dictionary_text(dic, charset))
            .map_err(|error| BadDictionary(error.to_string()))?;
        self.latin = Some(dictionary);
        Ok(())
    }

    /// Whether a word is spelled right, or cannot be told to be wrong.
    pub fn check(&self, word: &str) -> bool {
        if self.ignored.contains(word) || self.user.contains(word) {
            return true;
        }
        if let Some(key) = thai::key(word) {
            return thai::is_word(&key, &self.thai);
        }
        let latin = |c: char| c.is_ascii_alphabetic() || matches!(c, '\u{C0}'..='\u{24F}' | '\u{1E00}'..='\u{1EFF}');
        let Some(dictionary) = self.latin.as_ref().filter(|_| word.chars().any(latin)) else { return true };
        if self.skip_uppercase && !word.chars().any(char::is_lowercase) {
            return true;
        }
        dictionary.check(word)
    }

    /// The misspelled words of a line, in bytes. Tags, comments and drawings
    /// have none.
    pub fn misspellings(&self, line: &str) -> Vec<Range<usize>> {
        let mut tokens = tokenize(line, false);
        split_words_with(line, &mut tokens, &self.thai);
        tokens.retain(|token| token.kind == TokenKind::Word);
        // Before a full stop a few consonants are an abbreviation.
        let abbreviation = |range: &Range<usize>| {
            line[range.end..].starts_with('.')
                && line[range.clone()].chars().all(|c| matches!(c, 'ก'..='ฮ'))
                && range.len() <= 9
        };
        tokens
            .into_iter()
            .map(|token| token.start..token.end)
            .filter(|range| !self.check(&line[range.clone()]) && !abbreviation(range))
            .collect()
    }

    /// What a misspelled word at `wrong` may have been, best first. A slip
    /// breaks a Thai word in pieces of which only one looks wrong, so the
    /// words beside it may be part of what a suggestion replaces.
    pub fn suggest(&self, line: &str, wrong: Range<usize>) -> Vec<Suggestion> {
        let word = &line[wrong.clone()];
        if thai::key(word).is_some() {
            return self.suggest_thai(line, wrong);
        }
        let mut found = Vec::new();
        if let Some(dictionary) = &self.latin {
            dictionary.suggest(word, &mut found);
            // "Dont" is a hurried "Don't" before it is anything else.
            found.sort_by_key(|right| right.replace('\'', "") != word);
        }
        found.truncate(SUGGESTIONS);
        found.into_iter().map(|word| Suggestion { replaces: wrong.clone(), word }).collect()
    }

    fn suggest_thai(&self, line: &str, wrong: Range<usize>) -> Vec<Suggestion> {
        let words = split_with(line, &self.thai);
        let Some(at) = words.iter().position(|word| word.start == wrong.start) else { return Vec::new() };
        let key =
            |at: usize| thai::key(words.get(at).filter(|word| word.is_word).map(|word| &line[word.start..word.end])?);
        let (before, after) = (at.checked_sub(1).and_then(key), key(at + 1));
        let cost = |word: &Option<Vec<u8>>| word.as_ref().map_or(0, |key| thai::cost(key, &self.thai));
        let mut found: Vec<(u32, Suggestion)> = Vec::new();
        for (joins_before, joins_after) in [(false, false), (true, false), (false, true), (true, true)] {
            if joins_before && before.is_none() || joins_after && after.is_none() {
                continue;
            }
            let start = if joins_before { words[at - 1].start } else { wrong.start };
            let end = if joins_after { words[at + 1].end } else { wrong.end };
            let Some(key) = thai::key(&line[start..end]) else { continue };
            // What stays beside a suggestion still has to make sense.
            let rest = if joins_before { 0 } else { cost(&before) } + if joins_after { 0 } else { cost(&after) };
            // Two slips leave little of a short word.
            for distance in 1..=if key.len() > 5 { 2 } else { 1 } {
                let known = found.len();
                found.extend(
                    thai::similar(&key, distance, &self.thai)
                        .map(|(cost, word)| (cost + rest, Suggestion { replaces: start..end, word })),
                );
                if found.len() > known {
                    break;
                }
            }
        }
        found.sort_by_key(|(cost, _)| *cost);
        found.into_iter().map(|(_, suggestion)| suggestion).take(SUGGESTIONS).collect()
    }

    /// Leaves a word alone until the program closes.
    pub fn ignore(&mut self, word: &str) {
        self.ignored.insert(word.to_owned());
    }

    /// Adds a word to the user's list. `false` when it is there already or
    /// cannot be one.
    pub fn add(&mut self, word: &str) -> bool {
        let word = word.trim();
        if word.is_empty() || word.contains(['\n', '\r']) {
            return false;
        }
        if let Some(key) = thai::key(word) {
            self.thai.insert(key);
        }
        self.user.insert(word.to_owned())
    }

    pub fn remove(&mut self, word: &str) -> bool {
        if let Some(key) = thai::key(word) {
            self.thai.remove(&key);
        }
        self.user.remove(word)
    }

    /// Whether a word is on the user's list, and so can be taken off it.
    pub fn is_added(&self, word: &str) -> bool {
        self.user.contains(word)
    }

    /// Adds the words of a list by [`user_words`](Self::user_words) or by
    /// Aegisub (`user_en_US.dic`): a count, then a word a row.
    pub fn add_list(&mut self, list: &str) {
        let list = list.strip_prefix('\u{feff}').unwrap_or(list);
        let counted = list.lines().next().is_some_and(|row| row.trim().parse::<usize>().is_ok());
        for word in list.lines().skip(usize::from(counted)) {
            self.add(word);
        }
    }

    /// The user's list, to keep in a file.
    pub fn user_words(&self) -> String {
        let words: String = self.user.iter().map(|word| format!("{word}\n")).collect();
        format!("{}\n{words}", self.user.len())
    }
}
