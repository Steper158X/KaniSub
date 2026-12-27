// Copyright 2026 KaniSub contributors
// SPDX-License-Identifier: Apache-2.0

//! The file of a glossary: JSON with one entry in each row, so that it can be
//! read, compared and mended by hand. It can come from anybody, and it can be
//! damaged: what is whole in it is read, and the rest is counted.

use serde_json::{Map, Value};

use super::{Character, Glossary, Kind, MOST_CHARACTERS, MOST_WORDS, Manner, Unmarked, Word};

/// The key that makes a file one of these, with the version of the format.
const MARK: &str = "kanisub_glossary";
const VERSION: u32 = 1;

/// What the name of a file ends in.
pub const ENDING: &str = ".glossary.kanisub";

/// The largest file that is read, in bytes.
pub const LARGEST: u64 = 16 << 20;

/// What was in a file.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Read {
    pub glossary: Glossary,
    /// How many entries could not be read or were too many. Writing this
    /// glossary over the file would lose them.
    pub lost: usize,
}

/// It is no glossary, or nothing of it can be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotOne;

pub fn read(text: &str) -> Result<Read, NotOne> {
    let text = text.trim_start_matches('\u{FEFF}');
    match serde_json::from_str::<Value>(text) {
        Ok(Value::Object(all)) if all.contains_key(MARK) => Ok(whole(all)),
        Ok(_) => Err(NotOne),
        Err(_) if text.contains(MARK) => {
            let read = pieces(text);
            if read.glossary.is_empty() { Err(NotOne) } else { Ok(read) }
        }
        Err(_) => Err(NotOne),
    }
}

fn whole(mut all: Map<String, Value>) -> Read {
    let mut read = Read::default();
    let mut list = |key: &str| match all.remove(key) {
        Some(Value::Array(list)) => list,
        None => Vec::new(),
        // Whatever it is, it would be gone after writing.
        Some(_) => {
            read.lost += 1;
            Vec::new()
        }
    };
    let (words, characters) = (list("words"), list("characters"));
    for one in words {
        read.word(one);
    }
    for one in characters {
        read.character(one);
    }
    all.remove(MARK);
    read.glossary.more = all;
    read
}

/// What can be read of a file that was cut off or changed by hand and is no
/// JSON any more: every row stands for itself.
fn pieces(text: &str) -> Read {
    let mut read = Read::default();
    for row in text.lines() {
        let row = row.trim().trim_end_matches(',');
        if !row.starts_with('{') || row.len() < 2 {
            continue;
        }
        match serde_json::from_str::<Value>(row) {
            Ok(one) if one.get("names").is_some() => read.character(one),
            Ok(one) => read.word(one),
            Err(_) => read.lost += 1,
        }
    }
    // The end of the file may be what is missing.
    read.lost = read.lost.max(1);
    read
}

impl Read {
    fn word(&mut self, one: Value) {
        match word(one) {
            Some(word) if self.glossary.words.len() < MOST_WORDS => self.glossary.words.push(word),
            _ => self.lost += 1,
        }
    }

    fn character(&mut self, one: Value) {
        match character(one) {
            Some(one) if self.glossary.characters.len() < MOST_CHARACTERS => self.glossary.characters.push(one),
            _ => self.lost += 1,
        }
    }
}

/// The parts of an entry, taken out one by one: what is left is not known here.
struct Parts(Map<String, Value>);

impl Parts {
    fn text(&mut self, key: &str) -> String {
        match self.0.remove(key) {
            Some(Value::String(text)) => text,
            _ => String::new(),
        }
    }

    /// One text may stand there without brackets.
    fn texts(&mut self, key: &str) -> Vec<String> {
        match self.0.remove(key) {
            Some(Value::String(text)) => vec![text],
            Some(Value::Array(all)) => all.iter().filter_map(|one| one.as_str().map(str::to_owned)).collect(),
            _ => Vec::new(),
        }
    }

    fn is(&mut self, key: &str) -> bool {
        self.0.remove(key).and_then(|value| value.as_bool()).unwrap_or(false)
    }

    fn unmarked(&mut self) -> Unmarked {
        Unmarked { everywhere: self.is("unmarked"), lines: self.texts("unmarked_lines") }
    }
}

/// An entry as programs give it too.
pub fn word(one: Value) -> Option<Word> {
    let Value::Object(one) = one else { return None };
    let mut parts = Parts(one);
    let word = Word {
        spellings: parts.texts("word"),
        translations: parts.texts("translation"),
        kind: Kind::from_id(&parts.text("kind")).unwrap_or_default(),
        is_kept: parts.is("keep"),
        has_case: parts.is("case"),
        note: parts.text("note"),
        unmarked: parts.unmarked(),
        more: parts.0,
    };
    word.tidied()
}

pub fn character(one: Value) -> Option<Character> {
    let Value::Object(one) = one else { return None };
    let mut parts = Parts(one);
    let manners = match parts.0.remove("to") {
        Some(Value::Array(all)) => all.into_iter().filter_map(manner).collect(),
        _ => Vec::new(),
    };
    let character = Character {
        names: parts.texts("names"),
        translations: parts.texts("translation"),
        own: parts.text("self"),
        other: parts.text("others"),
        manners,
        endings: parts.text("endings"),
        note: parts.text("note"),
        unmarked: parts.unmarked(),
        more: parts.0,
    };
    character.tidied()
}

fn manner(one: Value) -> Option<Manner> {
    let Value::Object(one) = one else { return None };
    let mut parts = Parts(one);
    Some(Manner { to: parts.text("name"), own: parts.text("self"), other: parts.text("others") })
}

/// Writes one entry in a row, with its keys in our order.
struct Row(String);

impl Row {
    fn new() -> Self {
        Row("{".to_owned())
    }

    fn put(&mut self, key: &str, value: &Value) {
        if self.0.len() > 1 {
            self.0.push_str(", ");
        }
        self.0.push_str(&format!("{}: {}", Value::from(key), spaced(value)));
    }

    fn text(&mut self, key: &str, text: &str) {
        if !text.is_empty() {
            self.put(key, &text.into());
        }
    }

    fn texts(&mut self, key: &str, texts: &[String]) {
        match texts {
            [] => {}
            [one] => self.text(key, one),
            all => self.put(key, &all.into()),
        }
    }

    fn is(&mut self, key: &str, is: bool) {
        if is {
            self.put(key, &true.into());
        }
    }

    fn end(mut self, unmarked: &Unmarked, more: &Map<String, Value>) -> String {
        self.is("unmarked", unmarked.everywhere);
        self.texts("unmarked_lines", &unmarked.lines);
        for (key, value) in more {
            self.put(key, value);
        }
        self.0.push('}');
        self.0
    }
}

/// A word as a program is shown it: without what is only for the window.
pub fn shown_word(word: &Word) -> Value {
    let word = Word { unmarked: Unmarked::default(), more: Map::new(), ..word.clone() };
    serde_json::from_str(&word_row(&word)).unwrap_or_default()
}

pub fn shown_character(character: &Character) -> Value {
    let character = Character { unmarked: Unmarked::default(), more: Map::new(), ..character.clone() };
    serde_json::from_str(&character_row(&character)).unwrap_or_default()
}

/// Lists with a space after each comma, as in the rest of the row.
fn spaced(value: &Value) -> String {
    match value {
        Value::Array(all) => format!("[{}]", all.iter().map(spaced).collect::<Vec<_>>().join(", ")),
        other => other.to_string(),
    }
}

fn word_row(word: &Word) -> String {
    let mut row = Row::new();
    row.texts("word", &word.spellings);
    row.texts("translation", &word.translations);
    row.text("kind", word.kind.id());
    row.is("keep", word.is_kept);
    row.is("case", word.has_case);
    row.text("note", &word.note);
    row.end(&word.unmarked, &word.more)
}

fn character_row(character: &Character) -> String {
    let mut row = Row::new();
    row.texts("names", &character.names);
    row.texts("translation", &character.translations);
    row.text("self", &character.own);
    row.text("others", &character.other);
    row.text("endings", &character.endings);
    if !character.manners.is_empty() {
        let all = character.manners.iter().map(|manner| {
            let mut one = Map::new();
            for (key, text) in [("name", &manner.to), ("self", &manner.own), ("others", &manner.other)] {
                if !text.is_empty() {
                    one.insert(key.to_owned(), text.as_str().into());
                }
            }
            Value::Object(one)
        });
        row.put("to", &all.collect::<Vec<_>>().into());
    }
    row.text("note", &character.note);
    row.end(&character.unmarked, &character.more)
}

pub fn write(glossary: &Glossary) -> String {
    let list = |rows: Vec<String>| {
        if rows.is_empty() { "[]".to_owned() } else { format!("[\n{}\n]", rows.join(",\n")) }
    };
    let words = list(glossary.words.iter().map(word_row).collect());
    let characters = list(glossary.characters.iter().map(character_row).collect());
    let mut text = format!("{{\n\"{MARK}\": {VERSION},\n\"words\": {words},\n\"characters\": {characters}");
    for (key, value) in &glossary.more {
        text.push_str(&format!(",\n{}: {value}", Value::from(key.as_str())));
    }
    text.push_str("\n}\n");
    text
}
