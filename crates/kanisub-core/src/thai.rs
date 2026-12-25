// Copyright 2026 KaniSub contributors
// SPDX-License-Identifier: Apache-2.0

//! Thai words: a dictionary, and the most likely way to split text that has
//! no spaces into them.
//!
//! The dictionary is PyThaiNLP's list of words weighed by how often the Thai
//! National Corpus has them (`data/README.md`). The time a split takes grows
//! with the length of the text and nothing else.

use std::{collections::BTreeSet, sync::LazyLock};

use fst::raw::{Fst, Node};

static WORDS: LazyLock<Fst<&'static [u8]>> =
    LazyLock::new(|| Fst::new(&include_bytes!("../data/thai.fst")[..]).expect("data/thai.fst is a dictionary"));

/// What splitting costs, in bits: every word more, a word of the user's, and
/// a character that is in no word. The rarest word is 27.
const ANOTHER_WORD: u32 = 2;
const USER_WORD: u32 = 12;
const UNKNOWN: u32 = 32;

/// Vowels, consonants and marks of Thai words, but not its digits.
pub fn is_thai(c: char) -> bool {
    matches!(c, '\u{E01}'..='\u{E3A}' | '\u{E40}'..='\u{E4E}')
}

/// Vowels and tone marks that are one character with what is before them.
pub fn is_mark(c: char) -> bool {
    matches!(c, '\u{E31}' | '\u{E33}'..='\u{E3A}' | '\u{E47}'..='\u{E4E}')
}

/// Whether a word may end between two letters: not after a vowel that is
/// written before its consonant, nor before one that needs it.
fn may_split(before: u8, after: u8) -> bool {
    let leads = matches!(before, 0x40..=0x44);
    let follows = matches!(after, 0x30..=0x3A | 0x45 | 0x47..=0x4E);
    !leads && !follows
}

/// The same between two characters of a text, both Thai.
pub fn may_split_at(before: char, after: char) -> bool {
    let letter = |c: char| (u32::from(c) & 0x7F) as u8;
    is_thai(before) && is_thai(after) && may_split(letter(before), letter(after))
}

/// A word with one byte a letter; `None` when some are not Thai.
pub fn key(word: &str) -> Option<Vec<u8>> {
    let key: Option<Vec<u8>> = word.chars().map(|c| is_thai(c).then_some((u32::from(c) & 0x7F) as u8)).collect();
    key.filter(|key| !key.is_empty())
}

fn text(key: &[u8]) -> String {
    key.iter().filter_map(|&b| char::from_u32(0xE00 + u32::from(b))).collect()
}

/// Words the user added, as keys.
#[derive(Debug, Clone, Default)]
pub struct UserWords {
    words: BTreeSet<Vec<u8>>,
    longest: usize,
}

impl UserWords {
    pub fn insert(&mut self, key: Vec<u8>) {
        self.longest = self.longest.max(key.len());
        self.words.insert(key);
    }

    pub fn remove(&mut self, key: &[u8]) {
        self.words.remove(key);
    }
}

pub fn is_word(key: &[u8], user: &UserWords) -> bool {
    // Letters of the alphabet name themselves.
    matches!(key, [0x01..=0x2E]) || cost(key, user) < UNKNOWN
}

/// What a word costs in a split.
pub fn cost(key: &[u8], user: &UserWords) -> u32 {
    let listed = WORDS.get(key).map(|cost| cost.value() as u32);
    let added = user.words.contains(key).then_some(USER_WORD);
    ANOTHER_WORD + listed.into_iter().chain(added).min().unwrap_or(UNKNOWN)
}

/// A word of a run of Thai, in letters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Word {
    pub start: usize,
    pub end: usize,
    /// It is in a dictionary.
    pub known: bool,
}

/// Splits a run of Thai where the words are likeliest.
pub fn split(run: &[u8], user: &UserWords) -> Vec<Word> {
    #[derive(Clone, Copy)]
    struct Best {
        cost: u32,
        from: usize,
        known: bool,
    }
    let open = |at: usize| at == 0 || at == run.len() || may_split(run[at - 1], run[at]);
    let mut best = vec![Best { cost: u32::MAX, from: 0, known: false }; run.len() + 1];
    best[0].cost = 0;
    let root = WORDS.root();
    for from in 0..run.len() {
        let cost = best[from].cost;
        if cost == u32::MAX {
            continue;
        }
        let mut reach = |to: usize, more: u32, known: bool| {
            if cost + more < best[to].cost {
                best[to] = Best { cost: cost + more, from, known };
            }
        };
        let mut node = root;
        let mut value = 0;
        for (at, &letter) in run.iter().enumerate().skip(from) {
            let Some(next) = node.find_input(letter) else { break };
            let next = node.transition(next);
            value += next.out.value() as u32;
            node = WORDS.node(next.addr);
            if node.is_final() && open(at + 1) {
                reach(at + 1, value + node.final_output().value() as u32 + ANOTHER_WORD, true);
            }
        }
        for length in 1..=user.longest.min(run.len() - from) {
            if open(from + length) && user.words.contains(&run[from..from + length]) {
                reach(from + length, USER_WORD, true);
            }
        }
        // ๆ repeats the word before it.
        if run[from] == 0x46 && open(from + 1) {
            reach(from + 1, 0, true);
        }
        let end = (from + 1..=run.len()).find(|&at| open(at)).unwrap_or(run.len());
        reach(end, UNKNOWN, false);
    }
    let mut words: Vec<Word> = Vec::new();
    let mut end = run.len();
    while end > 0 {
        let Best { from, known, .. } = best[end];
        match words.last_mut() {
            // Unknown letters in a row are one unknown word.
            Some(after) if !known && !after.known => after.start = from,
            _ => words.push(Word { start: from, end, known }),
        }
        end = from;
    }
    words.reverse();
    words
}

/// The words like `key` and how unlikely each is to be meant: up to
/// `distance` letters added, left out, changed or swapped with the next one.
pub fn similar(key: &[u8], distance: u8, user: &UserWords) -> impl Iterator<Item = (u32, String)> {
    let mut search = Search { key, distance, prefix: Vec::new(), found: Vec::new() };
    let first: Vec<u8> = (0..=key.len()).map(|n| n.min(255) as u8).collect();
    search.visit(WORDS.root(), 0, &[], &first);
    for word in &user.words {
        let away = distance_between(key, word);
        if away <= distance {
            search.found.push((away, USER_WORD, word.clone()));
        }
    }
    // A slip of one letter is worth about as much as a word a thousand times
    // as common.
    search.found.into_iter().map(|(away, cost, key)| (u32::from(away) * 10 + cost + ANOTHER_WORD, text(&key)))
}

/// The next row of the table of edit distances, for the word so far.
fn next_row(key: &[u8], prefix: &[u8], before: &[u8], row: &[u8]) -> Vec<u8> {
    let letter = prefix[prefix.len() - 1];
    let mut next = Vec::with_capacity(row.len());
    next.push(row[0].saturating_add(1));
    for at in 1..row.len() {
        let changed = row[at - 1].saturating_add(u8::from(key[at - 1] != letter));
        let mut least = changed.min(row[at].saturating_add(1)).min(next[at - 1].saturating_add(1));
        let swapped = at > 1 && prefix.len() > 1 && key[at - 2] == letter && key[at - 1] == prefix[prefix.len() - 2];
        if swapped {
            least = least.min(before[at - 2].saturating_add(1));
        }
        next.push(least);
    }
    next
}

fn distance_between(key: &[u8], word: &[u8]) -> u8 {
    let mut before = Vec::new();
    let mut row: Vec<u8> = (0..=key.len()).map(|n| n.min(255) as u8).collect();
    for end in 1..=word.len() {
        let next = next_row(key, &word[..end], &before, &row);
        before = std::mem::replace(&mut row, next);
    }
    row[key.len()]
}

struct Search<'a> {
    key: &'a [u8],
    distance: u8,
    prefix: Vec<u8>,
    found: Vec<(u8, u32, Vec<u8>)>,
}

impl Search<'_> {
    fn visit(&mut self, node: Node<'static>, value: u32, before: &[u8], row: &[u8]) {
        let away = row[row.len() - 1];
        if node.is_final() && away <= self.distance {
            self.found.push((away, value + node.final_output().value() as u32, self.prefix.clone()));
        }
        for step in node.transitions() {
            self.prefix.push(step.inp);
            let next = next_row(self.key, &self.prefix, before, row);
            if next.iter().any(|&away| away <= self.distance) {
                self.visit(WORDS.node(step.addr), value + step.out.value() as u32, row, &next);
            }
            self.prefix.pop();
        }
    }
}
