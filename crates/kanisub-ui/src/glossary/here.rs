//! What the glossary has to say about the line being translated.

use std::{cell::Cell, ops::Range, sync::Arc};

use kanisub_core::{
    Document, Line,
    glossary::{Character, Checker, Entry, Glossary, find},
    original::{Progress, parts, progress, waiting},
    proposals::original,
};
use nsh_core::prelude::*;

use crate::{
    editor::{Editor, Status},
    layout::Layout,
};

/// How far around a line somebody may be who is spoken to in it.
const NEAR: usize = 4;

/// A word of the glossary in the original of the line.
#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    pub entry: Entry,
    /// What the entry is called, and what goes into the line for it.
    pub name: String,
    pub translation: String,
    pub note: String,
    /// Where it is in the original, each time.
    pub places: Vec<Range<usize>>,
    /// The translation has it already.
    pub is_there: bool,
    /// The line is translated without it, and that is marked.
    pub is_missed: bool,
}

/// How whoever speaks the line does so.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Speech {
    pub short: String,
    pub whole: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Here {
    pub original: Arc<str>,
    pub words: Vec<Found>,
    pub speech: Option<Speech>,
}

/// What of the line is a translation already.
fn translated(document: &Document, line: &Line) -> String {
    let Some(source) = document.source().filter(|_| !line.origin.is_none()) else { return line.text.to_string() };
    if progress(line, source) == Progress::Done {
        return line.text.to_string();
    }
    let done = parts(&line.text).into_iter().zip(waiting(line, source)).filter(|(_, waits)| !waits);
    done.map(|(place, _)| &line.text[place]).collect::<Vec<_>>().join(" ")
}

pub fn words(checker: &Checker, document: &Document, line: &Line) -> Vec<Found> {
    let glossary = checker.glossary();
    let text = translated(document, line);
    let misses = checker.line_misses(document, line);
    let mut words: Vec<Found> = Vec::new();
    for hit in checker.hits(&original(document, line)) {
        if let Some(there) = words.iter_mut().find(|word| word.entry == hit.entry) {
            there.places.push(hit.range);
            continue;
        }
        words.push(Found {
            entry: hit.entry,
            name: glossary.name(hit.entry).to_owned(),
            translation: glossary.translation(hit.entry).to_owned(),
            note: glossary.note(hit.entry).to_owned(),
            places: vec![hit.range],
            is_there: checker.is_in(hit.entry, &text),
            is_missed: misses.iter().any(|miss| miss.entry == hit.entry),
        });
    }
    words
}

/// `ฉัน → เธอ`; only what is known.
fn calls(own: &str, other: &str) -> String {
    match (own, other) {
        ("", "") => String::new(),
        (own, "") => own.to_owned(),
        ("", other) => format!("→ {other}"),
        (own, other) => format!("{own} → {other}"),
    }
}

/// Those `character` speaks to in a way of their own, `near` first.
fn speech(glossary: &Glossary, character: &Character, near: &[usize]) -> Option<Speech> {
    if !character.has_manner() {
        return None;
    }
    let is_near = |to: &str| {
        let of_it = glossary.character(to);
        near.iter().any(|near| of_it == Some(*near))
    };
    let to_one = |to: &str, own: &str, other: &str| {
        // What does not differ is not said again in the file.
        let own = if own.is_empty() { &character.own } else { own };
        let other = if other.is_empty() { &character.other } else { other };
        t!("glossary.to_one", name = to, calls = calls(own, other))
    };
    let mut short = vec![calls(&character.own, &character.other), character.endings.clone()];
    let mut whole = short.clone();
    for manner in &character.manners {
        let one = to_one(&manner.to, &manner.own, &manner.other);
        if is_near(&manner.to) {
            short.push(one.clone());
        }
        whole.push(one);
    }
    whole.push(character.note.clone());
    let said = |mut all: Vec<String>, between: &str| {
        all.retain(|one| !one.is_empty());
        all.join(between)
    };
    let short = said(short, " · ");
    let short = if short.is_empty() { character.note.clone() } else { short };
    let name = character.name();
    Some(Speech { short: format!("{name}: {short}"), whole: format!("{name}\n{}", said(whole, "\n")) })
}

fn speech_at(glossary: &Glossary, document: &Document, row: usize) -> Option<Speech> {
    let speakers = glossary.speakers(&document.line(row)?.actor);
    let near = row.saturating_sub(NEAR)..(row + NEAR + 1).min(document.len());
    let mut others: Vec<usize> = Vec::new();
    for line in near.filter_map(|row| document.line(row)) {
        others.extend(glossary.speakers(&line.actor).into_iter().filter(|one| !speakers.contains(one)));
    }
    let all: Vec<Speech> =
        speakers.iter().filter_map(|one| speech(glossary, &glossary.characters[*one], &others)).collect();
    let join = |of: fn(&Speech) -> &str, between: &str| all.iter().map(of).collect::<Vec<_>>().join(between);
    (!all.is_empty()).then(|| Speech { short: join(|one| &one.short, "   "), whole: join(|one| &one.whole, "\n\n") })
}

impl Editor {
    /// Keeps [`Glossaries::here`](super::Glossaries::here) as the line, its
    /// text and the glossary are.
    /// It comes and goes with the switch for all of it.
    pub(crate) fn follow_glossary(self) {
        let was_on = Cell::new(self.glossary.is_on.get_untracked());
        effect(move || {
            let is_on = self.glossary.is_on.get();
            if was_on.replace(is_on) != is_on {
                untracked(|| self.glossary.turned(self, is_on));
            }
        });
        let here = computed(move || {
            if self.settings.panels.layout.get() != Layout::Translation {
                return Here::default();
            }
            self.glossary.checker.with(|checker| {
                let Some(checker) = checker else { return Here::default() };
                let row = self.active();
                self.with_document(|d| {
                    let Some(line) = d.line(row) else { return Here::default() };
                    Here {
                        original: original(d, line),
                        words: words(checker, d, line),
                        speech: speech_at(checker.glossary(), d, row),
                    }
                })
            })
        });
        effect(move || self.glossary.here.set(here.get()));
    }

    /// Puts the next word that the translation lacks where the caret is.
    pub(crate) fn insert_term(self) {
        let next = self.glossary.here.with_untracked(|here| {
            let next = here.words.iter().find(|word| !word.is_there && !word.translation.is_empty());
            next.map(|word| word.translation.clone())
        });
        match next {
            Some(text) => self.insert_text(&text),
            None => self.status.set(Status::NothingToInsert),
        }
    }

    /// What is selected, for an entry to be made of it: in the original and
    /// in the translation.
    pub(crate) fn draft(self) -> super::Draft {
        use nsh_base::editor::EditorApi;
        let selected = |field: &EditorApi| {
            let text = field.value().to_string();
            let one = field.selections().last().copied()?;
            let place = |at| crate::editor::to_bytes(&text, field.position_to_offset(at));
            let (a, b) = (place(one.anchor), place(one.head));
            let selected = crate::grid::without_tags(&text[a.min(b)..a.max(b)], " ");
            let selected = kanisub_core::glossary::tidy(&selected, kanisub_core::glossary::LONGEST);
            (!selected.is_empty()).then_some(selected)
        };
        let of_original = self.translation.original.api::<EditorApi>().and_then(|field| selected(&field));
        let of_text = self.text_api().and_then(|field| selected(&field));
        let (original, text) = match (of_original, self.is_translating()) {
            (Some(original), _) => (original, of_text.unwrap_or_default()),
            (None, true) => (String::new(), of_text.unwrap_or_default()),
            // In the other layouts there is only one text.
            (None, false) => (of_text.unwrap_or_default(), String::new()),
        };
        super::Draft::of(&self.glossary.now.get_untracked(), &original, text)
    }
}

/// Letters that count as the same are the same here.
pub fn is_same(a: &str, b: &str) -> bool {
    find::folded(a) == find::folded(b)
}
