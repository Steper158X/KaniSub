// Copyright 2026 KaniSub contributors
// SPDX-License-Identifier: Apache-2.0

//! The glossary of a series: how its words are translated, and how its
//! characters speak. It is a file of its own beside the subtitles, and no file
//! of subtitles ever has any of it. Why it is so: docs/decisions/glossary.md.
//!
//! [`file`] reads and writes it, [`table`] does the same for spreadsheets,
//! [`find`] looks for its words in a line, [`offer`] is about entries that a
//! program proposes, and [`Checker`] alone says which
//! lines do not follow it.

pub mod file;
pub mod find;
pub mod merge;
pub mod naming;
pub mod offer;
pub mod table;

use std::sync::Arc;

use serde_json::{Map, Value};

use crate::{
    document::{Document, Line},
    original::{Progress, progress},
    proposals,
};
use find::{Finder, Flat, Hit};

/// The most there can be of each. A glossary can come from anybody, and
/// without an end one could fill the memory.
pub const MOST_WORDS: usize = 5000;
pub const MOST_CHARACTERS: usize = 1000;
/// Spellings or translations of one entry, people a character speaks to
/// differently, and lines an entry is left alone in.
pub const MOST_FORMS: usize = 20;
pub const MOST_OTHERS: usize = 50;
pub const MOST_LEFT: usize = 500;
/// In characters.
pub const LONGEST: usize = 200;
pub const LONGEST_NOTE: usize = 1000;

/// What a word is.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Kind {
    Name,
    Place,
    #[default]
    Term,
}

impl Kind {
    pub const ALL: [Kind; 3] = [Kind::Name, Kind::Place, Kind::Term];

    /// As files and programs call it.
    pub fn id(self) -> &'static str {
        match self {
            Kind::Name => "name",
            Kind::Place => "place",
            Kind::Term => "term",
        }
    }

    pub fn from_id(id: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|kind| kind.id().eq_ignore_ascii_case(id.trim()))
    }
}

/// Where lines that do not follow an entry are not marked.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Unmarked {
    pub everywhere: bool,
    /// In the lines with these originals: a [`sum`] of each.
    pub lines: Vec<String>,
}

/// A word of the original and how it is translated.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Word {
    /// Every way it is written in the original. The first one is its name.
    pub spellings: Vec<String>,
    /// Every way to translate it. The first one is what goes into a line.
    pub translations: Vec<String>,
    pub kind: Kind,
    /// It stays as it is in the original.
    pub is_kept: bool,
    /// `Will` is not `will`.
    pub has_case: bool,
    pub note: String,
    pub unmarked: Unmarked,
    /// What a newer KaniSub wrote about it.
    pub more: Map<String, Value>,
}

/// How a character speaks to one other.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Manner {
    pub to: String,
    pub own: String,
    pub other: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Character {
    /// As in the Actor field, and in the original.
    pub names: Vec<String>,
    pub translations: Vec<String>,
    /// What they call themselves, and others: `ผม`, `คุณ`.
    pub own: String,
    pub other: String,
    /// Where that differs by who is spoken to.
    pub manners: Vec<Manner>,
    /// `ครับ`, `ค่ะ`.
    pub endings: String,
    pub note: String,
    pub unmarked: Unmarked,
    pub more: Map<String, Value>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Glossary {
    pub words: Vec<Word>,
    pub characters: Vec<Character>,
    pub more: Map<String, Value>,
}

/// One entry of a glossary, by its place.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Entry {
    Word(usize),
    Character(usize),
}

/// A text of a glossary as it may be, wherever it comes from: in one row, no
/// longer than `longest`, and with nothing that hides or turns around other
/// text. Braces would make tags of it in a line.
pub fn tidy(text: &str, longest: usize) -> String {
    let is_wanted = |c: &char| {
        !c.is_control()
            && !matches!(c, '{' | '}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}' | '\u{FEFF}' | '\u{2028}' | '\u{2029}')
    };
    let spaced = text.chars().map(|c| if matches!(c, '\n' | '\r' | '\t' | '\u{2028}' | '\u{2029}') { ' ' } else { c });
    let text: String = spaced.filter(is_wanted).collect();
    text.trim().chars().take(longest).collect::<String>().trim_end().to_owned()
}

/// Several of them: none empty and none twice.
pub fn tidy_all<T: AsRef<str>>(texts: impl IntoIterator<Item = T>) -> Vec<String> {
    let mut all: Vec<String> = Vec::new();
    for text in texts {
        let text = tidy(text.as_ref(), LONGEST);
        if !text.is_empty() && !all.contains(&text) && all.len() < MOST_FORMS {
            all.push(text);
        }
    }
    all
}

/// What tells one original from another in a file: short, and it does not say
/// what the line was.
pub fn sum(original: &str) -> String {
    let hash = original
        .bytes()
        .fold(0xCBF2_9CE4_8422_2325_u64, |hash, byte| (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01B3));
    format!("{hash:016x}")
}

impl Unmarked {
    fn tidied(mut self) -> Self {
        self.lines.retain(|line| line.len() == 16 && line.bytes().all(|b| b.is_ascii_hexdigit()));
        // The newest are at the end.
        self.lines.drain(..self.lines.len().saturating_sub(MOST_LEFT));
        self
    }

    /// Whether a line with this original is not marked.
    pub fn has(&self, original: &str) -> bool {
        self.everywhere || !self.lines.is_empty() && self.lines.contains(&sum(original))
    }

    pub fn leave(&mut self, original: &str) {
        let sum = sum(original);
        if !self.lines.contains(&sum) {
            self.lines.push(sum);
            *self = std::mem::take(self).tidied();
        }
    }
}

impl Word {
    pub fn name(&self) -> &str {
        self.spellings.first().map_or("", String::as_str)
    }

    /// What goes into a line for it.
    pub fn translation(&self) -> &str {
        let own = if self.is_kept { self.spellings.first() } else { self.translations.first() };
        own.map_or("", String::as_str)
    }

    /// `None` when nothing is left of it.
    #[must_use]
    pub fn tidied(mut self) -> Option<Self> {
        self.spellings = tidy_all(self.spellings);
        self.translations = tidy_all(self.translations);
        self.note = tidy(&self.note, LONGEST_NOTE);
        self.unmarked = self.unmarked.tidied();
        (!self.spellings.is_empty()).then_some(self)
    }
}

impl Character {
    pub fn name(&self) -> &str {
        self.names.first().map_or("", String::as_str)
    }

    pub fn translation(&self) -> &str {
        self.translations.first().map_or("", String::as_str)
    }

    /// Whether anything is known of how they speak.
    pub fn has_manner(&self) -> bool {
        let texts = [&self.own, &self.other, &self.endings, &self.note];
        texts.iter().any(|text| !text.is_empty()) || !self.manners.is_empty()
    }

    #[must_use]
    pub fn tidied(mut self) -> Option<Self> {
        self.names = tidy_all(self.names);
        self.translations = tidy_all(self.translations);
        for text in [&mut self.own, &mut self.other, &mut self.endings] {
            *text = tidy(text, LONGEST);
        }
        self.note = tidy(&self.note, LONGEST_NOTE);
        for manner in &mut self.manners {
            for text in [&mut manner.to, &mut manner.own, &mut manner.other] {
                *text = tidy(text, LONGEST);
            }
        }
        self.manners.retain(|manner| !manner.to.is_empty() && !(manner.own.is_empty() && manner.other.is_empty()));
        self.manners.truncate(MOST_OTHERS);
        self.unmarked = self.unmarked.tidied();
        (!self.names.is_empty()).then_some(self)
    }
}

impl Glossary {
    pub fn is_empty(&self) -> bool {
        self.words.is_empty() && self.characters.is_empty()
    }

    pub fn len(&self) -> usize {
        self.words.len() + self.characters.len()
    }

    /// What an entry is called.
    pub fn name(&self, entry: Entry) -> &str {
        match entry {
            Entry::Word(at) => self.words.get(at).map_or("", Word::name),
            Entry::Character(at) => self.characters.get(at).map_or("", Character::name),
        }
    }

    /// What goes into a line for an entry; empty when that is not known.
    pub fn translation(&self, entry: Entry) -> &str {
        match entry {
            Entry::Word(at) => self.words.get(at).map_or("", Word::translation),
            Entry::Character(at) => self.characters.get(at).map_or("", Character::translation),
        }
    }

    pub fn note(&self, entry: Entry) -> &str {
        match entry {
            Entry::Word(at) => self.words.get(at).map_or("", |word| &word.note),
            Entry::Character(at) => self.characters.get(at).map_or("", |character| &character.note),
        }
    }

    pub fn unmarked_mut(&mut self, entry: Entry) -> Option<&mut Unmarked> {
        match entry {
            Entry::Word(at) => self.words.get_mut(at).map(|word| &mut word.unmarked),
            Entry::Character(at) => self.characters.get_mut(at).map(|character| &mut character.unmarked),
        }
    }

    /// The word that has this spelling, compared as in a line.
    pub fn word(&self, spelling: &str) -> Option<usize> {
        let wanted = find::folded(spelling);
        self.words.iter().position(|word| word.spellings.iter().any(|own| find::folded(own) == wanted))
    }

    pub fn character(&self, name: &str) -> Option<usize> {
        let wanted = find::folded(name);
        let has = |character: &Character| character.names.iter().any(|own| find::folded(own) == wanted);
        self.characters.iter().position(has)
    }

    /// Who speaks a line, by its Actor field. More than one can: `Fern & Stark`.
    pub fn speakers(&self, actor: &str) -> Vec<usize> {
        if self.characters.is_empty() || actor.trim().is_empty() {
            return Vec::new();
        }
        if let Some(one) = self.character(actor) {
            return vec![one];
        }
        let mut found = Vec::new();
        for name in actor.split(['/', '&', ',', ';', '+', '、', '・']).filter(|name| !name.trim().is_empty()) {
            found.extend(self.character(name).filter(|one| !found.contains(one)));
        }
        found
    }
}

/// An entry whose word is in the original and whose translation is not in the
/// translation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Miss {
    pub entry: Entry,
    /// Where the word is in the original.
    pub hit: Hit,
}

/// A glossary made ready for looking at lines. It is the one place that says
/// whether a line follows the glossary.
#[derive(Debug, Default)]
pub struct Checker {
    glossary: Arc<Glossary>,
    finder: Finder,
    /// For each word and each character, what may stand for it.
    accepted: [Vec<Vec<Vec<char>>>; 2],
}

impl Checker {
    pub fn new(glossary: Arc<Glossary>) -> Self {
        let flat = |texts: &mut dyn Iterator<Item = &String>| -> Vec<Vec<char>> {
            texts.map(|text| find::dense(text)).filter(|text| !text.is_empty()).collect()
        };
        let words = glossary.words.iter().map(|word| {
            // A word that is kept may still have been given a translation.
            let kept = word.spellings.iter().filter(|_| word.is_kept);
            flat(&mut kept.chain(&word.translations))
        });
        let characters = glossary.characters.iter().map(|character| flat(&mut character.translations.iter()));
        let accepted = [words.collect(), characters.collect()];
        Checker { finder: Finder::new(&glossary), accepted, glossary }
    }

    pub fn glossary(&self) -> &Arc<Glossary> {
        &self.glossary
    }

    /// The words of the glossary in an original, from left to right.
    pub fn hits(&self, original: &str) -> Vec<Hit> {
        self.finder.hits(original)
    }

    /// What of the glossary `text`, a whole translation of `original`, does
    /// not follow: each entry once. `actor` speaks it: whoever says พี่ and not
    /// the name of somebody they call that is right.
    pub fn misses(&self, original: &str, actor: &str, text: &str) -> Vec<Miss> {
        let hits = self.hits(original);
        if hits.is_empty() {
            return Vec::new();
        }
        let text = find::dense(text);
        let mut misses: Vec<Miss> = Vec::new();
        for hit in hits {
            if misses.iter().any(|miss| miss.entry == hit.entry) {
                continue;
            }
            let (accepted, unmarked) = match hit.entry {
                Entry::Word(at) => (&self.accepted[0][at], &self.glossary.words[at].unmarked),
                Entry::Character(at) => (&self.accepted[1][at], &self.glossary.characters[at].unmarked),
            };
            let is_there = |wanted: &Vec<char>| text.windows(wanted.len()).any(|part| part == &wanted[..]);
            if !accepted.is_empty()
                && !accepted.iter().any(is_there)
                && !unmarked.has(original)
                && !self.called(hit.entry, actor).iter().any(is_there)
            {
                misses.push(Miss { entry: hit.entry, hit });
            }
        }
        misses
    }

    /// What the speakers of a line say to a character in place of the name.
    fn called(&self, entry: Entry, actor: &str) -> Vec<Vec<char>> {
        let Entry::Character(named) = entry else { return Vec::new() };
        let mut called = Vec::new();
        for speaker in self.glossary.speakers(actor) {
            let speaker = &self.glossary.characters[speaker];
            let own = speaker.manners.iter().find(|manner| self.glossary.character(&manner.to) == Some(named));
            let said = own.map(|manner| &manner.other).filter(|other| !other.is_empty()).unwrap_or(&speaker.other);
            called.extend(said.split(['/', ',', '|', ' ', '、']).map(find::dense).filter(|one| !one.is_empty()));
        }
        called
    }

    /// The same for a line of the script. One that is not translated yet
    /// cannot be wrong, and neither can one without an original.
    pub fn line_misses(&self, document: &Document, line: &Line) -> Vec<Miss> {
        let Some(source) = document.source().filter(|_| !line.origin.is_none()) else { return Vec::new() };
        if self.glossary.is_empty() || progress(line, source) != Progress::Done {
            return Vec::new();
        }
        self.misses(&proposals::original(document, line), &line.actor, &line.text)
    }

    /// Whether `text` has what may stand for an entry already.
    pub fn is_in(&self, entry: Entry, text: &str) -> bool {
        let accepted = match entry {
            Entry::Word(at) => self.accepted[0].get(at),
            Entry::Character(at) => self.accepted[1].get(at),
        };
        let text = Flat::new(text).without_spaces();
        accepted.is_some_and(|all| all.iter().any(|one| text.windows(one.len()).any(|part| part == &one[..])))
    }
}

#[cfg(test)]
mod tests;
