// Copyright 2026 KaniSub contributors
// SPDX-License-Identifier: Apache-2.0

//! Entries that a program proposes. They wait beside the glossary, in one of
//! their own, until the user takes them. A program can add, and fill in what
//! is empty; it cannot change what the user wrote.

use serde_json::Value;

use super::{Character, Glossary, MOST_FORMS, MOST_OTHERS, Word, find::folded};

/// What may wait at once. More would be a glossary nobody looks through.
pub const MOST_WAITING: usize = 500;

/// Where an entry that waits says who proposed it.
const BY: &str = "by";

/// Why an entry was not put with those that wait.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refused {
    /// The glossary has it, and all that it says is said there.
    Known,
    /// Too many wait already.
    Full,
}

fn text(own: &str, new: &mut String) {
    if !own.is_empty() {
        new.clear();
    }
}

/// Those of `new` that `own` has not.
fn more(own: &[String], new: &mut Vec<String>) {
    new.retain(|new| !own.iter().any(|own| folded(own) == folded(new)));
    new.truncate(MOST_FORMS.saturating_sub(own.len()));
}

/// What a proposed word would add to the one that is there. `None` for
/// nothing.
fn beyond_word(own: &Word, mut new: Word) -> Option<Word> {
    more(&own.spellings, &mut new.spellings);
    if own.is_kept || !own.translations.is_empty() {
        new.translations.clear();
    }
    text(&own.note, &mut new.note);
    let is_any = !new.spellings.is_empty() || !new.translations.is_empty() || !new.note.is_empty();
    new.spellings.insert(0, own.name().to_owned());
    // These are the user's to say.
    (new.kind, new.is_kept, new.has_case) = (own.kind, own.is_kept, own.has_case);
    is_any.then_some(new)
}

fn beyond_character(own: &Character, mut new: Character) -> Option<Character> {
    more(&own.names, &mut new.names);
    if !own.translations.is_empty() {
        new.translations.clear();
    }
    text(&own.own, &mut new.own);
    text(&own.other, &mut new.other);
    text(&own.endings, &mut new.endings);
    text(&own.note, &mut new.note);
    new.manners.retain(|new| !own.manners.iter().any(|own| folded(&own.to) == folded(&new.to)));
    let is_any = !new.names.is_empty() || !new.translations.is_empty() || new.has_manner();
    new.names.insert(0, own.name().to_owned());
    is_any.then_some(new)
}

/// Who proposed an entry.
pub fn by(more: &serde_json::Map<String, Value>) -> &str {
    more.get(BY).and_then(Value::as_str).unwrap_or_default()
}

/// Puts a word that `who` proposes with those that wait. Another for the same
/// word takes the place of the one before.
pub fn word(glossary: &Glossary, waiting: &mut Glossary, new: Word, who: &str) -> Result<(), Refused> {
    let own = glossary.word(new.name());
    let mut new = match own {
        Some(own) => beyond_word(&glossary.words[own], new).ok_or(Refused::Known)?,
        None => new,
    };
    new.unmarked = Default::default();
    new.more = [(BY.to_owned(), who.into())].into_iter().collect();
    match waiting.word(new.name()) {
        Some(at) => waiting.words[at] = new,
        None if waiting.len() < MOST_WAITING => waiting.words.push(new),
        None => return Err(Refused::Full),
    }
    Ok(())
}

pub fn character(glossary: &Glossary, waiting: &mut Glossary, new: Character, who: &str) -> Result<(), Refused> {
    let own = glossary.character(new.name());
    let mut new = match own {
        Some(own) => beyond_character(&glossary.characters[own], new).ok_or(Refused::Known)?,
        None => new,
    };
    new.unmarked = Default::default();
    new.more = [(BY.to_owned(), who.into())].into_iter().collect();
    match waiting.character(new.name()) {
        Some(at) => waiting.characters[at] = new,
        None if waiting.len() < MOST_WAITING => waiting.characters.push(new),
        None => return Err(Refused::Full),
    }
    Ok(())
}

/// The user takes a word: into the glossary, or into what is empty of the one
/// that is there by now.
pub fn take_word(glossary: &mut Glossary, mut new: Word) {
    new.more.clear();
    let Some(at) = glossary.word(new.name()) else { return glossary.words.push(new) };
    let own = &mut glossary.words[at];
    if let Some(new) = beyond_word(own, new) {
        own.spellings.extend(new.spellings.into_iter().skip(1));
        own.translations.extend(new.translations);
        own.note.push_str(&new.note);
    }
}

pub fn take_character(glossary: &mut Glossary, mut new: Character) {
    new.more.clear();
    let Some(at) = glossary.character(new.name()) else { return glossary.characters.push(new) };
    let own = &mut glossary.characters[at];
    if let Some(new) = beyond_character(own, new) {
        own.names.extend(new.names.into_iter().skip(1));
        own.translations.extend(new.translations);
        own.own.push_str(&new.own);
        own.other.push_str(&new.other);
        own.endings.push_str(&new.endings);
        own.note.push_str(&new.note);
        own.manners.extend(new.manners);
        own.manners.truncate(MOST_OTHERS);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::glossary::Manner;

    fn one(spelling: &str, translation: &str) -> Word {
        let translations = (!translation.is_empty()).then(|| translation.to_owned()).into_iter().collect();
        Word { spellings: vec![spelling.to_owned()], translations, ..Word::default() }
    }

    #[test]
    fn a_program_adds_and_changes_nothing() {
        let mut glossary =
            Glossary { words: vec![one("Aura", "ออร่า"), one("Himmel", "")], ..Glossary::default() };
        let mut waiting = Glossary::default();
        assert_eq!(word(&glossary, &mut waiting, one("aura", "อาวรา"), "AI"), Err(Refused::Known));
        assert_eq!(word(&glossary, &mut waiting, one("Himmel", "ฮิมเมล"), "AI"), Ok(()));
        assert_eq!(word(&glossary, &mut waiting, one("Stark", "ชตาร์ค"), "AI"), Ok(()));
        assert_eq!(word(&glossary, &mut waiting, one("Stark", "สตาร์ค"), "AI"), Ok(()));
        assert_eq!(waiting.words.len(), 2);
        assert_eq!(by(&waiting.words[1].more), "AI");
        for new in waiting.words {
            take_word(&mut glossary, new);
        }
        assert_eq!(glossary.words, [one("Aura", "ออร่า"), one("Himmel", "ฮิมเมล"), one("Stark", "สตาร์ค")]);
    }

    #[test]
    fn what_the_user_wrote_meanwhile_stays() {
        let mut glossary = Glossary::default();
        let mut waiting = Glossary::default();
        word(&glossary, &mut waiting, one("Himmel", "ฮิมเมล"), "AI").unwrap();
        glossary.words.push(one("Himmel", "ฮิมเมิล"));
        take_word(&mut glossary, waiting.words.remove(0));
        assert_eq!(glossary.words, [one("Himmel", "ฮิมเมิล")]);
    }

    #[test]
    fn a_character_gets_what_was_not_known() {
        let to = |name: &str, own: &str| Manner { to: name.into(), own: own.into(), other: String::new() };
        let known = Character {
            names: vec!["Fern".into()],
            own: "ฉัน".into(),
            manners: vec![to("Stark", "ฉัน")],
            ..Default::default()
        };
        let mut glossary = Glossary { characters: vec![known], ..Glossary::default() };
        let mut waiting = Glossary::default();
        let new = Character {
            names: vec!["FERN".into()],
            own: "ดิฉัน".into(),
            endings: "ค่ะ".into(),
            manners: vec![to("Stark", "หนู"), to("Frieren", "หนู")],
            ..Default::default()
        };
        character(&glossary, &mut waiting, new.clone(), "AI").unwrap();
        take_character(&mut glossary, waiting.characters.remove(0));
        let fern = &glossary.characters[0];
        assert_eq!((&*fern.own, &*fern.endings), ("ฉัน", "ค่ะ"));
        assert_eq!(fern.manners, [to("Stark", "ฉัน"), to("Frieren", "หนู")]);
        assert_eq!(character(&glossary, &mut waiting, new, "AI"), Err(Refused::Known));
    }

    #[test]
    fn so_many_wait_and_no_more() {
        let mut waiting = Glossary::default();
        for number in 0..MOST_WAITING {
            word(&Glossary::default(), &mut waiting, one(&format!("w{number}"), "ก"), "AI").unwrap();
        }
        assert_eq!(word(&Glossary::default(), &mut waiting, one("more", "ก"), "AI"), Err(Refused::Full));
        assert_eq!(word(&Glossary::default(), &mut waiting, one("w3", "ข"), "AI"), Ok(()));
    }
}
