// Copyright 2026 KaniSub contributors
// SPDX-License-Identifier: Apache-2.0

//! One glossary out of two that were changed at the same time, as in two
//! windows of KaniSub: whatever only one of them changed is as it is there.
//! Undo is the same thing: it takes back one step and leaves what others did
//! since.

use std::collections::{HashMap, HashSet};

use super::{Character, Glossary, MOST_CHARACTERS, MOST_WORDS, Unmarked, Word};

/// `mine` with what became of `base` in `theirs`. Where both changed the same,
/// `mine` counts; what one deleted and the other changed stays.
pub fn merge(base: &Glossary, mine: &Glossary, theirs: &Glossary) -> Glossary {
    let mut words = entries(&base.words, &mine.words, &theirs.words);
    let mut characters = entries(&base.characters, &mine.characters, &theirs.characters);
    words.truncate(MOST_WORDS);
    characters.truncate(MOST_CHARACTERS);
    Glossary { words, characters, more: pick(&base.more, &mine.more, &theirs.more) }
}

trait Mergeable: Clone + PartialEq {
    /// An entry is the same one as long as its first spelling is.
    fn name(&self) -> &str;
    fn merged(base: &Self, mine: &Self, theirs: &Self) -> Self;
}

fn pick<T: Clone + PartialEq>(base: &T, mine: &T, theirs: &T) -> T {
    if mine == base { theirs.clone() } else { mine.clone() }
}

fn unmarked(base: &Unmarked, mine: &Unmarked, theirs: &Unmarked) -> Unmarked {
    let mut lines: Vec<String> = theirs.lines.clone();
    lines.retain(|line| mine.lines.contains(line) || !base.lines.contains(line));
    let added = mine.lines.iter().filter(|line| !base.lines.contains(line) && !theirs.lines.contains(line));
    lines.extend(added.cloned());
    Unmarked { everywhere: pick(&base.everywhere, &mine.everywhere, &theirs.everywhere), lines }
}

impl Mergeable for Word {
    fn name(&self) -> &str {
        Word::name(self)
    }

    fn merged(base: &Self, mine: &Self, theirs: &Self) -> Self {
        Word {
            spellings: pick(&base.spellings, &mine.spellings, &theirs.spellings),
            translations: pick(&base.translations, &mine.translations, &theirs.translations),
            kind: pick(&base.kind, &mine.kind, &theirs.kind),
            is_kept: pick(&base.is_kept, &mine.is_kept, &theirs.is_kept),
            has_case: pick(&base.has_case, &mine.has_case, &theirs.has_case),
            note: pick(&base.note, &mine.note, &theirs.note),
            unmarked: unmarked(&base.unmarked, &mine.unmarked, &theirs.unmarked),
            more: pick(&base.more, &mine.more, &theirs.more),
        }
    }
}

impl Mergeable for Character {
    fn name(&self) -> &str {
        Character::name(self)
    }

    fn merged(base: &Self, mine: &Self, theirs: &Self) -> Self {
        Character {
            names: pick(&base.names, &mine.names, &theirs.names),
            translations: pick(&base.translations, &mine.translations, &theirs.translations),
            own: pick(&base.own, &mine.own, &theirs.own),
            other: pick(&base.other, &mine.other, &theirs.other),
            manners: pick(&base.manners, &mine.manners, &theirs.manners),
            endings: pick(&base.endings, &mine.endings, &theirs.endings),
            note: pick(&base.note, &mine.note, &theirs.note),
            unmarked: unmarked(&base.unmarked, &mine.unmarked, &theirs.unmarked),
            more: pick(&base.more, &mine.more, &theirs.more),
        }
    }
}

type Key<'a> = (&'a str, usize);

/// By name, and by how many with the same name came before.
fn by_name<T: Mergeable>(all: &[T]) -> impl Iterator<Item = (Key<'_>, &T)> {
    let mut seen: HashMap<&str, usize> = HashMap::new();
    all.iter().map(move |one| {
        let count = seen.entry(one.name()).or_default();
        *count += 1;
        ((one.name(), *count), one)
    })
}

fn entries<T: Mergeable>(base: &[T], mine: &[T], theirs: &[T]) -> Vec<T> {
    if mine == base {
        return theirs.to_vec();
    }
    if theirs == base {
        return mine.to_vec();
    }
    let was: HashMap<Key, &T> = by_name(base).collect();
    let other: HashMap<Key, &T> = by_name(theirs).collect();
    let mut merged: Vec<T> = Vec::new();
    let mut taken: HashSet<Key> = HashSet::new();
    for (key, own) in by_name(mine) {
        taken.insert(key);
        match (was.get(&key), other.get(&key)) {
            (Some(was), Some(other)) => merged.push(T::merged(was, own, other)),
            // They deleted it, and it was not changed here.
            (Some(was), None) if *was == own => {}
            _ => merged.push(own.clone()),
        }
    }
    // What is not here was deleted, unless it is new or was changed there.
    let left = by_name(theirs).filter(|(key, one)| !taken.contains(key) && was.get(key) != Some(one));
    merged.extend(left.map(|(_, one)| one.clone()));
    merged
}
