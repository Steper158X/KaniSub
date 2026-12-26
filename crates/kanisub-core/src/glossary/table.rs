// Copyright 2026 KaniSub contributors
// SPDX-License-Identifier: Apache-2.0

//! The glossary as a table for Excel and Google Sheets: CSV in UTF-8 with the
//! mark at its start by which Excel knows Thai. Tables made elsewhere are read
//! too, with commas, semicolons or tabs, and with headings in any language of
//! the interface.

use std::collections::HashMap;

use super::{Character, Glossary, Kind, MOST_CHARACTERS, MOST_WORDS, Manner, Word, find::folded};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Column {
    Word,
    Translation,
    Kind,
    Keep,
    Case,
    Note,
    Name,
    Own,
    Other,
    Endings,
    Manners,
}

impl Column {
    pub const ALL: [Column; 11] = [
        Column::Word,
        Column::Translation,
        Column::Kind,
        Column::Keep,
        Column::Case,
        Column::Note,
        Column::Name,
        Column::Own,
        Column::Other,
        Column::Endings,
        Column::Manners,
    ];
    const WORDS: [Column; 6] =
        [Column::Word, Column::Translation, Column::Kind, Column::Keep, Column::Case, Column::Note];
    const CHARACTERS: [Column; 7] =
        [Column::Name, Column::Translation, Column::Own, Column::Other, Column::Endings, Column::Manners, Column::Note];
}

/// The words of a table in one language of the interface.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Labels {
    /// In the order of [`Column::ALL`].
    pub columns: Vec<String>,
    /// In the order of [`Kind::ALL`].
    pub kinds: Vec<String>,
    pub yes: String,
}

/// Which of the two tables.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Sheet {
    #[default]
    Words,
    Characters,
}

/// Stands between several values in a cell.
const AND: &str = " | ";
/// From what somebody calls themselves to what they call the other.
const TO: &str = " → ";

/// What a spreadsheet would take for a formula.
fn is_formula(text: &str) -> bool {
    text.trim_start_matches('\'').starts_with(['=', '+', '-', '@'])
}

fn cell(text: &str) -> String {
    let text = if is_formula(text) { format!("'{text}") } else { text.to_owned() };
    if text.contains([',', ';', '"', '\n', '\r', '\t']) || text.starts_with(' ') {
        format!("\"{}\"", text.replace('"', "\"\""))
    } else {
        text
    }
}

/// Several values as one text, as a cell has them.
pub fn joined<'a>(texts: impl IntoIterator<Item = &'a str>) -> String {
    texts.into_iter().map(|text| text.replace('|', "\\|")).collect::<Vec<_>>().join(AND)
}

/// The values of a cell again.
pub fn split(cell: &str) -> Vec<String> {
    let mut all = vec![String::new()];
    let mut chars = cell.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' if chars.peek() == Some(&'|') => {
                chars.next();
                all.last_mut().expect("it has one").push('|');
            }
            '|' | '\n' => all.push(String::new()),
            _ => all.last_mut().expect("it has one").push(c),
        }
    }
    all.into_iter().map(|one| one.trim().to_owned()).filter(|one| !one.is_empty()).collect()
}

fn manners(all: &[Manner]) -> String {
    let all: Vec<String> =
        all.iter().map(|one| format!("{}: {}{TO}{}", one.to, one.own, one.other).trim().to_owned()).collect();
    joined(all.iter().map(String::as_str))
}

fn manner(text: &str) -> Option<Manner> {
    let (to, said) = text.split_once(':')?;
    let both = ["→", "->", "/"].into_iter().find_map(|sign| said.split_once(sign)).unwrap_or((said, ""));
    let [to, own, other] = [to, both.0, both.1].map(|text| text.trim().to_owned());
    Some(Manner { to, own, other })
}

/// One of the two tables as text.
pub fn write(glossary: &Glossary, sheet: Sheet, labels: &Labels) -> String {
    let label = |column: Column| labels.columns.get(column as usize).cloned().unwrap_or_default();
    let is = |is: bool| if is { labels.yes.clone() } else { String::new() };
    let texts = |all: &[String]| joined(all.iter().map(String::as_str));
    let mut text = String::from("\u{FEFF}");
    let mut row = |cells: Vec<String>| {
        text.push_str(&cells.iter().map(|text| cell(text)).collect::<Vec<_>>().join(","));
        text.push_str("\r\n");
    };
    match sheet {
        Sheet::Words => {
            row(Column::WORDS.map(label).to_vec());
            for word in &glossary.words {
                row(vec![
                    texts(&word.spellings),
                    texts(&word.translations),
                    labels.kinds.get(word.kind as usize).cloned().unwrap_or_default(),
                    is(word.is_kept),
                    is(word.has_case),
                    word.note.clone(),
                ]);
            }
        }
        Sheet::Characters => {
            row(Column::CHARACTERS.map(label).to_vec());
            for one in &glossary.characters {
                row(vec![
                    texts(&one.names),
                    texts(&one.translations),
                    one.own.clone(),
                    one.other.clone(),
                    one.endings.clone(),
                    manners(&one.manners),
                    one.note.clone(),
                ]);
            }
        }
    }
    text
}

/// What was in a table.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Table {
    pub sheet: Sheet,
    /// Which columns it has: the others say nothing about an entry.
    columns: Vec<Column>,
    words: Vec<Word>,
    characters: Vec<Character>,
    /// Rows without a word or a name.
    pub skipped: usize,
}

/// The rows of a text with values between separators.
fn rows(text: &str) -> Vec<Vec<String>> {
    let text = text.trim_start_matches('\u{FEFF}');
    // Excel's own word for which separator it is.
    let (said, text) = match text.strip_prefix("sep=") {
        Some(rest) => (rest.chars().next(), rest.split_once('\n').map_or("", |(_, rest)| rest)),
        None => (None, text),
    };
    let mut is_quoted = false;
    let first: String = text
        .chars()
        .take_while(|c| {
            is_quoted ^= *c == '"';
            is_quoted || !matches!(c, '\n' | '\r')
        })
        .collect();
    let mut is_quoted = false;
    let outside: Vec<char> = first
        .chars()
        .filter(|c| {
            is_quoted ^= *c == '"';
            !is_quoted
        })
        .collect();
    let count = |sign: char| outside.iter().filter(|c| **c == sign).count();
    let separator = said.unwrap_or_else(|| ['\t', ';', ','].into_iter().max_by_key(|sign| count(*sign)).unwrap_or(','));
    let mut rows = vec![vec![String::new()]];
    let mut chars = text.chars().peekable();
    let mut is_quoted = false;
    while let Some(c) = chars.next() {
        let row = rows.last_mut().expect("it has one");
        let cell = row.last_mut().expect("it has one");
        match c {
            '"' if is_quoted && chars.peek() == Some(&'"') => {
                chars.next();
                cell.push('"');
            }
            '"' if is_quoted => is_quoted = false,
            '"' if cell.trim().is_empty() => {
                cell.clear();
                is_quoted = true;
            }
            _ if is_quoted => cell.push(c),
            '\r' if chars.peek() == Some(&'\n') => {}
            '\n' | '\r' => rows.push(vec![String::new()]),
            _ if c == separator => row.push(String::new()),
            _ => cell.push(c),
        }
    }
    rows.retain(|row| row.iter().any(|cell| !cell.trim().is_empty()));
    for cell in rows.iter_mut().flatten() {
        let text = cell.trim();
        let text = if is_formula(text) { text.strip_prefix('\'').unwrap_or(text) } else { text };
        if text.len() != cell.len() {
            *cell = text.to_owned();
        }
    }
    rows
}

/// Reads a table. `known` are the words of every language, and `sheet` says
/// what it is when its headings do not.
pub fn read(text: &str, known: &[Labels], sheet: Sheet) -> Table {
    let mut rows = rows(text);
    let same = |a: &str, b: &str| !b.is_empty() && folded(a) == folded(b);
    let heading = |cell: &String| {
        let is = |column: &Column| {
            known.iter().any(|labels| labels.columns.get(*column as usize).is_some_and(|label| same(cell, label)))
        };
        Column::ALL.into_iter().find(is)
    };
    let headings: Vec<Option<Column>> = rows.first().map(|row| row.iter().map(heading).collect()).unwrap_or_default();
    let has = |column| headings.contains(&Some(column));
    let (sheet, columns) = if has(Column::Word) || has(Column::Name) || has(Column::Translation) {
        rows.remove(0);
        let sheet = match (has(Column::Word), has(Column::Name)) {
            (true, _) => Sheet::Words,
            (_, true) => Sheet::Characters,
            _ => sheet,
        };
        (sheet, headings)
    } else {
        // A plain list, as people have them.
        let first = if sheet == Sheet::Words { Column::Word } else { Column::Name };
        (sheet, [first, Column::Translation, Column::Note].map(Some).to_vec())
    };
    let mut table = Table { sheet, columns: columns.iter().flatten().copied().collect(), ..Table::default() };
    let is_yes = |cell: &str| {
        let words = ["yes", "y", "true", "1", "x", "✓"];
        words.iter().any(|yes| same(cell, yes)) || known.iter().any(|labels| same(cell, &labels.yes))
    };
    let kind = |cell: &str| {
        let is = |kind: &Kind| {
            known.iter().any(|labels| labels.kinds.get(*kind as usize).is_some_and(|label| same(cell, label)))
        };
        Kind::ALL.into_iter().find(is).or_else(|| Kind::from_id(cell)).unwrap_or_default()
    };
    for row in rows {
        let get = |wanted: Column| {
            let at = columns.iter().position(|column| *column == Some(wanted));
            at.and_then(|at| row.get(at)).cloned().unwrap_or_default()
        };
        match sheet {
            Sheet::Words => {
                let word = Word {
                    spellings: split(&get(Column::Word)),
                    translations: split(&get(Column::Translation)),
                    kind: kind(&get(Column::Kind)),
                    is_kept: is_yes(&get(Column::Keep)),
                    has_case: is_yes(&get(Column::Case)),
                    note: get(Column::Note),
                    ..Word::default()
                };
                match word.tidied().filter(|_| table.words.len() < MOST_WORDS) {
                    Some(word) => table.words.push(word),
                    None => table.skipped += 1,
                }
            }
            Sheet::Characters => {
                let one = Character {
                    names: split(&get(Column::Name)),
                    translations: split(&get(Column::Translation)),
                    own: get(Column::Own),
                    other: get(Column::Other),
                    manners: split(&get(Column::Manners)).iter().filter_map(|text| manner(text)).collect(),
                    endings: get(Column::Endings),
                    note: get(Column::Note),
                    ..Character::default()
                };
                match one.tidied().filter(|_| table.characters.len() < MOST_CHARACTERS) {
                    Some(one) => table.characters.push(one),
                    None => table.skipped += 1,
                }
            }
        }
    }
    table
}

/// How many entries a table added and changed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Taken {
    pub added: usize,
    pub changed: usize,
    /// There was no more room.
    pub left_out: usize,
}

fn put<T: Clone + PartialEq>(
    all: &mut Vec<T>,
    new: Vec<T>,
    most: usize,
    names: impl Fn(&T) -> &[String],
    merge: impl Fn(&mut T, T),
) -> Taken {
    let mut taken = Taken::default();
    let mut places: HashMap<Vec<char>, usize> = HashMap::new();
    for (at, one) in all.iter().enumerate() {
        for name in names(one) {
            places.entry(folded(name)).or_insert(at);
        }
    }
    for one in new {
        let known = names(&one).first().and_then(|name| places.get(&folded(name)).copied());
        if let Some(at) = known {
            let before = all[at].clone();
            merge(&mut all[at], one);
            taken.changed += usize::from(all[at] != before);
        } else if all.len() < most {
            for name in names(&one) {
                places.entry(folded(name)).or_insert(all.len());
            }
            all.push(one);
            taken.added += 1;
        } else {
            taken.left_out += 1;
        }
    }
    taken
}

impl Table {
    pub fn len(&self) -> usize {
        self.words.len() + self.characters.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Puts it into a glossary. What the table has no column for stays as it
    /// was, and nothing is deleted.
    pub fn put_into(self, glossary: &mut Glossary) -> Taken {
        let Table { columns, words, characters, .. } = self;
        let has = |column| columns.contains(&column);
        let words = put(
            &mut glossary.words,
            words,
            MOST_WORDS,
            |word| &word.spellings,
            |was, new| {
                was.spellings = new.spellings;
                if has(Column::Translation) {
                    was.translations = new.translations;
                }
                if has(Column::Kind) {
                    was.kind = new.kind;
                }
                if has(Column::Keep) {
                    was.is_kept = new.is_kept;
                }
                if has(Column::Case) {
                    was.has_case = new.has_case;
                }
                if has(Column::Note) {
                    was.note = new.note;
                }
            },
        );
        let characters = put(
            &mut glossary.characters,
            characters,
            MOST_CHARACTERS,
            |one| &one.names,
            |was, new| {
                was.names = new.names;
                if has(Column::Translation) {
                    was.translations = new.translations;
                }
                if has(Column::Own) {
                    was.own = new.own;
                }
                if has(Column::Other) {
                    was.other = new.other;
                }
                if has(Column::Endings) {
                    was.endings = new.endings;
                }
                if has(Column::Manners) {
                    was.manners = new.manners;
                }
                if has(Column::Note) {
                    was.note = new.note;
                }
            },
        );
        Taken {
            added: words.added + characters.added,
            changed: words.changed + characters.changed,
            left_out: words.left_out + characters.left_out,
        }
    }
}
