//! The small dialog that makes an entry of what is selected.

use kanisub_core::glossary::{
    Entry, Glossary, Kind, Word,
    table::{joined, split},
    tidy_all,
};
use nsh_core::prelude::*;

use super::here::is_same;
use crate::{
    dialogs::{cancel, frame, label},
    editor::{Editor, Modal, Status},
    theme::*,
    widgets::{choice, field, one_line, tick},
};

/// An entry as it is before the user says yes.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Draft {
    word: Word,
    /// The one in the glossary that this will change.
    known: Option<String>,
}

impl Draft {
    /// Of a word and its translation; of the one that is there already, if
    /// there is one.
    pub fn of(glossary: &Glossary, original: &str, text: String) -> Self {
        let at = if original.is_empty() { None } else { glossary.word(original) };
        let Some(at) = at else {
            let kind = if original.starts_with(char::is_uppercase) { Kind::Name } else { Kind::Term };
            let spellings = tidy_all([original]);
            return Draft {
                word: Word { spellings, translations: tidy_all([text]), kind, ..Word::default() },
                known: None,
            };
        };
        let mut word = glossary.words[at].clone();
        if !text.is_empty() && !word.translations.iter().any(|known| is_same(known, &text)) {
            word.translations.push(text);
        }
        Draft { known: Some(word.name().to_owned()), word }
    }

    /// The dialog for it. A name that is a character's is looked after there.
    pub fn modal(self, glossary: &Glossary) -> Modal {
        let character = if self.known.is_none() { glossary.character(self.word.name()) } else { None };
        match character {
            Some(at) if !self.word.name().is_empty() => Modal::Glossary(Some(Entry::Character(at))),
            _ => Modal::Term(self),
        }
    }
}

/// How the kinds are called where one is chosen.
pub fn kinds() -> Vec<(String, String)> {
    Kind::ALL.into_iter().map(|kind| (kind.id().to_owned(), kind_name(kind))).collect()
}

pub fn kind_name(kind: Kind) -> String {
    match kind {
        Kind::Name => t!("glossary.kind_name"),
        Kind::Place => t!("glossary.kind_place"),
        Kind::Term => t!("glossary.kind_term"),
    }
}

pub fn texts(all: &[String]) -> String {
    joined(all.iter().map(String::as_str))
}

/// A row of a form: what it is, and the field for it.
pub fn part(name: fn() -> String, control: impl IntoElement) -> View {
    view().gap(px(3.0)).child(label(name).text_size(SMALL)).child(control)
}

pub fn add(editor: Editor, draft: Draft) -> impl IntoElement {
    let Draft { word, known } = draft;
    let (original, translation, note) =
        (signal(texts(&word.spellings)), signal(texts(&word.translations)), signal(word.note.clone()));
    let (kind, is_kept) = (signal(word.kind), signal(word.is_kept));
    let lacks_word = signal(false);
    let line = move |name: fn() -> String, value: Signal<String>, is_first: bool| {
        let input = one_line(name).value(move || value.get()).on_change(move |text: &str| {
            lacks_word.set(false);
            value.set(text.to_owned());
        });
        part(name, field().child(input.auto_focus(is_first)))
    };
    let has_original = !word.spellings.is_empty();
    let is_known = known.is_some();
    let contents = view()
        .gap(px(10.0))
        .child(when(is_known, || label(|| t!("glossary.is_there")).text_color(FAINT)))
        .child(line(|| t!("glossary.word"), original, !has_original))
        .child(line(|| t!("glossary.translation"), translation, has_original))
        .child(label(|| t!("glossary.several")).text_size(SMALL).text_color(FAINT))
        .child(
            view()
                .flex_row()
                .flex_wrap()
                .items_center()
                .gap(px(14.0))
                .child(choice(
                    kinds,
                    move || kind.get().id().to_owned(),
                    || t!("glossary.kind"),
                    px(130.0),
                    move |id| kind.set(Kind::from_id(id).unwrap_or_default()),
                ))
                .child(tick(|| t!("glossary.keep"), move || is_kept.get(), move |on| is_kept.set(on))),
        )
        .child(line(|| t!("glossary.note"), note, false))
        .child(when(move || lacks_word.get(), || label(|| t!("glossary.lacks_word")).text_color(ERROR)));
    let ok = move || {
        let new = Word {
            spellings: split(&original.get_untracked()),
            translations: split(&translation.get_untracked()),
            note: note.get_untracked(),
            kind: kind.get_untracked(),
            is_kept: is_kept.get_untracked(),
            ..word.clone()
        };
        let Some(new) = new.tidied() else { return lacks_word.set(true) };
        let known = known.clone();
        editor.status.set(Status::GlossaryAdded(new.name().to_owned()));
        editor.glossary.change(editor, move |glossary| {
            let at = known.as_ref().and_then(|known| glossary.word(known)).or_else(|| glossary.word(new.name()));
            match at {
                Some(at) => glossary.words[at] = Word { unmarked: glossary.words[at].unmarked.clone(), ..new },
                None => glossary.words.push(new),
            }
        });
        editor.modal.set(None);
    };
    frame(editor, || t!("glossary.add_to"), 420.0, contents, (|| t!("glossary.add"), ok), vec![cancel(editor)])
}
