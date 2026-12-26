// Copyright 2026 KaniSub contributors
// SPDX-License-Identifier: Apache-2.0

//! Spelling. A word's script picks its dictionary: Thai, or the one for
//! Latin letters. Words in other scripts are never wrong, because there is
//! nothing to check them by.

use std::{
    collections::{BTreeSet, HashSet},
    fmt,
    ops::Range,
    sync::Arc,
};

use spellbook::Dictionary;

pub use crate::thai::key as thai_key;
use crate::{
    Document,
    charset::Charset,
    search::{TURN, Wrong},
    tags::{
        Token, TokenKind,
        breaks::Breaks,
        split_words_with, tokenize,
        words::{Piece, split_with},
    },
    thai::{self, UserWords},
};

/// How many suggestions are worth reading.
const SUGGESTIONS: usize = 8;

/// How much likelier, in bits, a line has to be with one letter changed before
/// a Thai word that is in no dictionary counts as a slip and not as a name. A
/// short word is one letter away from almost anything, so it takes more. Set
/// by `examples/thai_quality.rs`: a false mark is worse than a missed slip.
fn surely(letters: usize) -> u32 {
    if letters <= 5 { 50 } else { 35 }
}

/// Names in other languages come out as unknown pieces close to each other: so
/// many words apart at most.
const SAME_NAME: usize = 4;

/// What one unknown piece is worth against a word put right.
const PIECE: u32 = 34;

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

/// Checks words against the dictionaries and the user's own list. A copy costs
/// little: the dictionaries are shared.
#[derive(Clone)]
pub struct Speller {
    latin: Option<Arc<Dictionary>>,
    user: BTreeSet<String>,
    thai: UserWords,
    /// Words to leave alone until the program closes.
    ignored: HashSet<String>,
    /// Whether words in capitals are never wrong.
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

/// A text whose vowels ำ are one letter each. Some keyboards and files have a
/// circle and า, which look the same.
pub(crate) struct Composed {
    pub(crate) text: String,
    /// Where each byte was.
    pub(crate) places: Vec<usize>,
}

impl Composed {
    /// `None` when there is nothing to change.
    pub(crate) fn new(line: &str) -> Option<Self> {
        const CIRCLE: char = '\u{E4D}';
        const AA: char = 'า';
        const AM: char = 'ำ';
        if !line.contains(CIRCLE) {
            return None;
        }
        let mut composed = Composed { text: String::with_capacity(line.len()), places: Vec::with_capacity(line.len()) };
        let mut put = |c: char, at: usize| {
            composed.text.push(c);
            composed.places.extend(at..at + c.len_utf8());
        };
        let mut rest = line.char_indices().peekable();
        while let Some((at, c)) = rest.next() {
            let mut after = line[at + c.len_utf8()..].chars();
            match (c, after.next(), after.next()) {
                (CIRCLE, Some(AA), _) => {
                    rest.next();
                    put(AM, at);
                }
                (CIRCLE, Some(tone @ '\u{E48}'..='\u{E4B}'), Some(AA)) => {
                    rest.next();
                    rest.next();
                    put(tone, at);
                    put(AM, at + 3);
                }
                _ => put(c, at),
            }
        }
        composed.places.push(line.len());
        (composed.text != line).then_some(composed)
    }

    fn before(&self, range: Range<usize>) -> Range<usize> {
        self.places[range.start]..self.places[range.end]
    }

    fn now(&self, range: Range<usize>) -> Range<usize> {
        let place = |at: usize| self.places.partition_point(|&place| place < at);
        place(range.start)..place(range.end)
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
        self.latin = Some(Arc::new(dictionary));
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
    /// have none. A Thai word that is in no dictionary is one only when a
    /// slip of one letter explains it well; else it is taken for a name or a
    /// new word.
    pub fn misspellings(&self, line: &str) -> Vec<Range<usize>> {
        if let Some(composed) = Composed::new(line) {
            let found = self.misspellings(&composed.text);
            return found.into_iter().map(|range| composed.before(range)).collect();
        }
        let mut tokens = tokenize(line, false);
        split_words_with(line, &mut tokens, &self.thai);
        // Before a full stop a few consonants are an abbreviation.
        let abbreviation = |range: &Range<usize>| {
            line[range.end..].starts_with('.')
                && line[range.clone()].chars().all(|c| matches!(c, 'ก'..='ฮ'))
                && range.len() <= 9
        };
        let words = tokens.iter().filter(|token| token.kind == TokenKind::Word).map(|token| token.start..token.end);
        let mut wrong: Vec<Range<usize>> =
            words.filter(|range| !self.check(&line[range.clone()]) && !abbreviation(range)).collect();
        if wrong.is_empty() {
            return wrong;
        }
        if line.contains('{') {
            self.join_over_tags(line, &tokens, &mut wrong);
        }
        self.keep_slips(line, &mut wrong);
        wrong
    }

    /// Takes out what is only wrong because tags cut a word in two, as in
    /// karaoke.
    fn join_over_tags(&self, line: &str, tokens: &[Token], wrong: &mut Vec<Range<usize>>) {
        let (mut text, mut places) = (String::new(), Vec::new());
        for token in tokens {
            match token.kind {
                TokenKind::Word | TokenKind::Text => {
                    text.push_str(&line[token.start..token.end]);
                    places.extend(token.start..token.end);
                }
                TokenKind::LineBreak => {
                    text.push(' ');
                    places.push(token.start);
                }
                _ => {}
            }
        }
        let pieces = split_with(&text, &self.thai);
        wrong.retain(|range| {
            let is_in = |piece: &&Piece| places[piece.start] < range.end && places[piece.end - 1] >= range.start;
            !pieces.iter().filter(is_in).all(|piece| self.check(&text[piece.start..piece.end]))
        });
    }

    /// Leaves only the slips among Thai words that are in no dictionary.
    fn keep_slips(&self, line: &str, wrong: &mut Vec<Range<usize>>) {
        if !wrong.iter().any(|range| thai::key(&line[range.clone()]).is_some()) {
            return;
        }
        let pieces = split_with(line, &self.thai);
        let place = |range: &Range<usize>| pieces.iter().position(|piece| piece.start == range.start);
        let unknown: Vec<usize> =
            wrong.iter().filter(|range| thai::key(&line[(*range).clone()]).is_some()).filter_map(place).collect();
        wrong.retain(|range| {
            let word = &line[range.clone()];
            if thai::key(word).is_none() {
                return true;
            }
            let Some(at) = place(range) else { return false };
            // Letters that are not spoken are in words from other languages.
            !word.contains('\u{E4C}')
                && !unknown.iter().any(|&other| other != at && other.abs_diff(at) <= SAME_NAME)
                && self.is_slip(line, &pieces, at)
        });
    }

    /// Whether the line is much likelier with one letter changed in the
    /// unknown word at `at`, or in it and the words beside it.
    fn is_slip(&self, line: &str, pieces: &[Piece], at: usize) -> bool {
        let key = |piece: &Piece| thai::key(&line[piece.start..piece.end]).filter(|_| piece.is_word);
        let cost = |of: usize| {
            let key = key(&pieces[of])?;
            Some(match thai::is_word(&key, &self.thai) {
                _ if of == at => PIECE * key.len().min(2) as u32,
                true => thai::cost(&key, &self.thai),
                false => PIECE,
            })
        };
        [(0, 0), (1, 0), (0, 1), (1, 1), (2, 0), (0, 2)].into_iter().any(|(before, after)| {
            let (Some(first), last) = (at.checked_sub(before), at + after) else { return false };
            if last >= pieces.len() {
                return false;
            }
            let Some(now) = (first..=last).map(cost).sum::<Option<u32>>() else { return false };
            let Some(key) = thai::key(&line[pieces[first].start..pieces[last].end]) else { return false };
            let most = now.saturating_sub(surely(usize::MAX));
            key.len() > 1
                && thai::similar(&key, 1, &self.thai, most)
                    .any(|(cost, right)| cost + surely(right.chars().count()) <= now)
        })
    }

    /// What a misspelled word at `wrong` may have been, best first. A slip
    /// breaks a Thai word in pieces of which only one looks wrong, so the
    /// words beside it may be part of what a suggestion replaces.
    pub fn suggest(&self, line: &str, wrong: Range<usize>) -> Vec<Suggestion> {
        if let Some(composed) = Composed::new(line) {
            let mut found = self.suggest(&composed.text, composed.now(wrong));
            found.iter_mut().for_each(|fix| fix.replaces = composed.before(fix.replaces.clone()));
            return found;
        }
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
                    thai::similar(&key, distance, &self.thai, u32::MAX)
                        .map(|(cost, word)| (cost + rest, Suggestion { replaces: start..end, word })),
                );
                if found.len() > known {
                    break;
                }
            }
        }
        found.sort_by_key(|(cost, _)| *cost);
        // The same word may go in place of more or less: the best one is meant.
        let mut words = HashSet::new();
        let found = found.into_iter().map(|(_, suggestion)| suggestion);
        found.filter(|suggestion| words.insert(suggestion.word.clone())).take(SUGGESTIONS).collect()
    }

    /// The next misspelled word at or after `from`, a row and a place in its
    /// text, going round the end. `goes_on` is asked now and then.
    pub fn next(
        &self,
        document: &Document,
        from: (usize, usize),
        skip_comments: bool,
        goes_on: impl Fn() -> bool,
    ) -> Result<Option<(usize, Range<usize>)>, Wrong> {
        let count = document.len();
        for step in 0..=count {
            if step % TURN == TURN - 1 && !goes_on() {
                return Err(Wrong::Slow);
            }
            let row = (from.0 + step) % count.max(1);
            let Some(line) = document.line(row).filter(|line| !(skip_comments && line.comment)) else { continue };
            let mut found = self.misspellings(&line.text).into_iter();
            // What is before it in its own line comes last.
            let found = found.find(|range| step > 0 || range.start >= from.1);
            if let Some(range) = found.filter(|range| step < count || range.start < from.1) {
                return Ok(Some((row, range)));
            }
        }
        Ok(None)
    }

    /// Puts `with` in place of `text` wherever a misspelled word is in it; in
    /// how many places. After an error the document is as it was.
    pub fn replace_all(
        &self,
        document: &mut Document,
        text: &str,
        with: &str,
        skip_comments: bool,
        goes_on: impl Fn() -> bool,
    ) -> Result<usize, Wrong> {
        let (mut total, mut changes) = (0, Vec::new());
        for (row, (_, line)) in document.iter().enumerate() {
            if row % TURN == TURN - 1 && !goes_on() {
                return Err(Wrong::Slow);
            }
            if text.is_empty() || skip_comments && line.comment || !line.text.contains(text) {
                continue;
            }
            let wrong = self.misspellings(&line.text);
            let is_wrong = |at: usize| wrong.iter().any(|word| word.start >= at && word.end <= at + text.len());
            let mut new = String::new();
            let mut done = 0;
            for (at, _) in line.text.match_indices(text).filter(|(at, _)| is_wrong(*at)) {
                new = new + &line.text[done..at] + with;
                done = at + text.len();
                total += 1;
            }
            if done > 0 {
                changes.push((row, new + &line.text[done..]));
            }
        }
        for (row, text) in changes {
            document.update(row, |line| line.text = text.into());
        }
        Ok(total)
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

    /// Where a line may be broken, with the user's words kept whole.
    pub fn breaks<'a>(&self, text: &'a str) -> Breaks<'a> {
        Breaks::new(text, &self.thai)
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
