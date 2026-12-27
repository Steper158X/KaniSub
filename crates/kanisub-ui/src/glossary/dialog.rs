//! The dialog that looks after the glossary: its words, its characters, and
//! what AI programs propose for it. Whatever is changed counts at once; undo
//! is in the dialog.

use std::{cell::Cell, collections::HashMap, rc::Rc, time::Duration};

use kanisub_core::{
    Selection, charset,
    glossary::{
        Character, Entry, Glossary, Kind, LONGEST, MOST_CHARACTERS, Manner, Unmarked, Word, offer,
        table::{self, Labels, Sheet, split},
        tidy,
    },
};
use nsh_base::{button, tab, tabs};
use nsh_core::{element::Memo, prelude::*};

use super::{
    entry::{kind_name, kinds, part, texts},
    here::is_same,
};
use crate::{
    LOCALES,
    dialogs::{self, label, shell},
    editor::{Editor, Place as Panel},
    icons::Icon,
    platform::{
        files::{self, HAVE_PLACES},
        glossary::is_in_a_file,
        work,
    },
    rows::{Rows, chosen_of, rows},
    theme::*,
    widgets::{Say, choice, field, icon_button, one_line, small_button, tick},
};

#[derive(Debug, Clone, Copy, PartialEq)]
enum Page {
    Words,
    Characters,
    Offers,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Order {
    /// As they were added.
    Added,
    Name,
    Translation,
    Kind,
}

/// What came of something, under the lists.
#[derive(Debug, Clone, PartialEq)]
enum Note {
    None,
    Read(table::Taken),
    NoTable,
    Written(String),
    Filled(usize),
    Failed(String),
}

impl Note {
    fn text(&self) -> String {
        match self {
            Note::None => String::new(),
            Note::Read(taken) if taken.left_out > 0 => {
                t!("glossary.read_full", added = taken.added, changed = taken.changed, left = taken.left_out)
            }
            Note::Read(taken) => t!("glossary.read", added = taken.added, changed = taken.changed),
            Note::NoTable => t!("glossary.no_table"),
            Note::Written(name) => t!("glossary.written", name = name),
            Note::Filled(0) => t!("glossary.no_actors"),
            Note::Filled(count) => t!("glossary.filled", count = count),
            Note::Failed(error) => t!("status.failed", error = error),
        }
    }

    fn is_bad(&self) -> bool {
        matches!(self, Note::NoTable | Note::Failed(_)) || matches!(self, Note::Read(taken) if taken.left_out > 0)
    }
}

/// What the parts of the dialog share.
#[derive(Clone, Copy)]
struct Table {
    editor: Editor,
    page: Signal<Page>,
    wanted: Signal<String>,
    order: Signal<Order>,
    /// The entry the form is about; `None` for one that is still to be made.
    one: Signal<Option<Entry>>,
    chosen: Signal<Selection>,
    /// The entries in the list, in its order.
    listed: Memo<Vec<Entry>>,
    /// The entry was just made: the next field is for its translation.
    is_made: Signal<bool>,
    note: Signal<Note>,
}

/// The words of the tables in the language of the interface.
fn labels(say: impl Fn(&str) -> String) -> Labels {
    let columns = [
        "glossary.word",
        "glossary.translation",
        "glossary.kind",
        "glossary.keep",
        "glossary.case",
        "glossary.note",
        "glossary.name",
        "glossary.own",
        "glossary.other",
        "glossary.endings",
        "glossary.manners",
    ];
    Labels {
        columns: columns.iter().map(|key| say(key)).collect(),
        kinds: ["glossary.kind_name", "glossary.kind_place", "glossary.kind_term"].iter().map(|key| say(key)).collect(),
        yes: say("glossary.yes"),
    }
}

/// In every language there is: a table may come from somebody with another.
fn all_labels() -> Vec<Labels> {
    let read = |json: &str| {
        let texts: HashMap<String, String> = serde_json::from_str(json).unwrap_or_default();
        labels(|key| texts.get(key).cloned().unwrap_or_default())
    };
    LOCALES.iter().map(|(_, json)| read(json)).collect()
}

/// Everything of an entry that is looked through.
fn is_about(glossary: &Glossary, entry: Entry, wanted: &str) -> bool {
    let has = |text: &str| text.to_lowercase().contains(wanted);
    let any = |texts: &[String]| texts.iter().any(|text| has(text));
    match entry {
        Entry::Word(at) => {
            let word = &glossary.words[at];
            any(&word.spellings) || any(&word.translations) || has(&word.note)
        }
        Entry::Character(at) => {
            let one = &glossary.characters[at];
            let of_manners = one.manners.iter().any(|manner| has(&manner.to) || has(&manner.own) || has(&manner.other));
            any(&one.names)
                || any(&one.translations)
                || [&one.own, &one.other, &one.endings, &one.note].into_iter().any(|text| has(text))
                || of_manners
        }
    }
}

fn list_of(glossary: &Glossary, page: Page, wanted: &str, order: Order) -> Vec<Entry> {
    let words = (0..glossary.words.len()).map(Entry::Word);
    let characters = (0..glossary.characters.len()).map(Entry::Character);
    let mut all: Vec<Entry> = match page {
        Page::Words => words.collect(),
        Page::Characters => characters.collect(),
        Page::Offers => words.chain(characters).collect(),
    };
    let wanted = wanted.trim().to_lowercase();
    if !wanted.is_empty() {
        all.retain(|entry| is_about(glossary, *entry, &wanted));
    }
    let kind = |entry: &Entry| match entry {
        Entry::Word(at) => glossary.words[*at].kind,
        Entry::Character(_) => Kind::Name,
    };
    match order {
        Order::Added => {}
        Order::Name => all.sort_by_cached_key(|entry| glossary.name(*entry).to_lowercase()),
        Order::Translation => all.sort_by_cached_key(|entry| glossary.translation(*entry).to_lowercase()),
        Order::Kind => all.sort_by_key(kind),
    }
    all
}

impl Table {
    fn source(self) -> Signal<std::sync::Arc<Glossary>> {
        let glossary = self.editor.glossary;
        if self.page.get() == Page::Offers { glossary.offered } else { glossary.now }
    }

    /// Changes an entry; one whose name another window changed is found by it.
    fn edit(self, entry: Entry, change: impl FnOnce(&mut Glossary, usize) + 'static) {
        let name = self.editor.glossary.now.with_untracked(|now| now.name(entry).to_owned());
        self.editor.glossary.change(self.editor, move |glossary| {
            let at = match entry {
                Entry::Word(at) if glossary.name(entry) == name => Some(at),
                Entry::Character(at) if glossary.name(entry) == name => Some(at),
                Entry::Word(_) => glossary.word(&name),
                Entry::Character(_) => glossary.character(&name),
            };
            if let Some(at) = at {
                change(glossary, at);
            }
        });
    }

    /// Changes the word `entry`, as long as something of it is left.
    fn edit_word(self, entry: Entry, change: impl FnOnce(&mut Word) + 'static) {
        self.edit(entry, move |glossary, at| {
            let mut word = glossary.words[at].clone();
            change(&mut word);
            if let Some(word) = word.tidied() {
                glossary.words[at] = word;
            }
        });
    }

    fn edit_character(self, entry: Entry, change: impl FnOnce(&mut Character) + 'static) {
        self.edit(entry, move |glossary, at| {
            let mut one = glossary.characters[at].clone();
            change(&mut one);
            if let Some(one) = one.tidied() {
                glossary.characters[at] = one;
            }
        });
    }

    /// The entries that are chosen in the list.
    fn entries(self) -> Vec<Entry> {
        let listed = self.listed.get_untracked();
        chosen_of(self.chosen, listed.len()).into_iter().map(|row| listed[row]).collect()
    }

    fn show(self, entry: Option<Entry>) {
        batch(|| {
            self.one.set(entry);
            let row = self.listed.with_untracked(|all| all.iter().position(|one| Some(*one) == entry));
            if let Some(row) = row {
                self.chosen.set(Selection::at(row));
            }
        });
    }

    /// Makes the entry whose name was typed, or goes to the one that has it.
    fn make(self, name: &str) {
        let names = split(name);
        let Some(first) = names.first().map(|name| tidy(name, LONGEST)).filter(|name| !name.is_empty()) else { return };
        let is_word = self.page.get_untracked() == Page::Words;
        let of = move |glossary: &Glossary| {
            let at = if is_word { glossary.word(&first) } else { glossary.character(&first) };
            at.map(if is_word { Entry::Word } else { Entry::Character })
        };
        let after = of.clone();
        self.wanted.set(String::new());
        self.editor.glossary.change(self.editor, move |glossary| {
            if of(glossary).is_some() {
                return;
            }
            if is_word {
                let kind = if names[0].starts_with(char::is_uppercase) { Kind::Name } else { Kind::Term };
                glossary.words.extend(Word { spellings: names, kind, ..Word::default() }.tidied());
            } else {
                glossary.characters.extend(Character { names, ..Character::default() }.tidied());
            }
        });
        // The first entry waits until there is a file for it.
        spawn(async move {
            for _ in 0..200 {
                let entry = self.editor.glossary.now.with_untracked(|now| after(now));
                if entry.is_some() {
                    self.is_made.set(true);
                    return self.show(entry);
                }
                timer(Duration::from_millis(10)).await;
            }
        });
    }

    fn delete(self) {
        if self.page.get_untracked() == Page::Offers {
            return self.answer(self.entries(), false);
        }
        let gone = self.entries();
        self.editor.glossary.change(self.editor, move |glossary| remove(glossary, &gone));
    }

    /// Takes proposals into the glossary, or throws them away.
    fn answer(self, entries: Vec<Entry>, takes: bool) {
        let glossary = self.editor.glossary;
        let offered = glossary.offered.get_untracked();
        batch(|| {
            if takes {
                let (offered, entries) = (offered, entries.clone());
                glossary.change(self.editor, move |glossary| {
                    for entry in entries {
                        match entry {
                            Entry::Word(at) => offer::take_word(glossary, offered.words[at].clone()),
                            Entry::Character(at) => offer::take_character(glossary, offered.characters[at].clone()),
                        }
                    }
                });
            }
            glossary.change_offers(self.editor, |offers| remove(offers, &entries));
        });
    }

    /// The actors of the script that nobody knows yet become characters.
    fn fill(self) {
        let glossary = self.editor.glossary;
        let known = glossary.now.get_untracked();
        let mut new: Vec<String> = Vec::new();
        self.editor.with_document_now(|document| {
            let mut last = "".into();
            for (_, line) in document.iter().filter(|(_, line)| !line.comment) {
                if line.actor == last {
                    continue;
                }
                last = line.actor.clone();
                let name = tidy(&line.actor, LONGEST);
                if !name.is_empty() && known.speakers(&name).is_empty() && !new.iter().any(|one| is_same(one, &name)) {
                    new.push(name);
                }
            }
        });
        new.truncate(MOST_CHARACTERS.saturating_sub(known.characters.len()));
        self.note.set(Note::Filled(new.len()));
        glossary.change(self.editor, move |glossary| {
            let all = new.into_iter().map(|name| Character { names: vec![name], ..Character::default() });
            glossary.characters.extend(all);
        });
    }

    fn sheet(self) -> Sheet {
        if self.page.get_untracked() == Page::Characters { Sheet::Characters } else { Sheet::Words }
    }

    /// Reads a table the user picks. What it does not say stays.
    fn read_table(self) {
        let sheet = self.sheet();
        work::start(async move {
            let kinds = vec![(t!("glossary.tables"), vec!["csv", "tsv", "txt"])];
            let file = match files::open(kinds).await {
                Ok(Some(file)) => file,
                Ok(None) => return,
                Err(error) => return self.note.set(Note::Failed(error)),
            };
            let table = work::run(move || {
                let found = charset::detect(&file.bytes)?;
                Some(table::read(&charset::decode(&file.bytes, found.charset).text, &all_labels(), sheet))
            });
            match table.await.flatten().filter(|table| !table.is_empty()) {
                Some(table) => self.take_table(table),
                None => self.note.set(Note::NoTable),
            }
        });
    }

    fn take_table(self, table: table::Table) {
        let page = if table.sheet == Sheet::Words { Page::Words } else { Page::Characters };
        let note = self.note;
        batch(|| {
            self.page.set(page);
            self.editor.glossary.change(self.editor, move |glossary| note.set(Note::Read(table.put_into(glossary))));
        });
    }

    fn write_table(self) {
        let sheet = self.sheet();
        let glossary = self.editor.glossary;
        let series = glossary.file.with_untracked(|file| file.as_ref().map(|(name, _)| name.clone()));
        let of = if sheet == Sheet::Words { t!("glossary.words") } else { t!("glossary.characters") };
        let name =
            format!("{} – {of}.csv", series.filter(|name| !name.is_empty()).unwrap_or_else(|| t!("glossary.title")));
        let written = glossary.now.get_untracked();
        let text = table::write(&written, sheet, &labels(|key| t!(key)));
        let near = self.editor.file.with_untracked(|file| file.place.clone());
        work::start(async move {
            let kinds = vec![(t!("glossary.tables"), vec!["csv"])];
            let done = match files::ask_where(name, near.as_ref(), kinds).await {
                Ok(Some((name, place))) => files::write(&name, place, text).await.map(|()| name),
                Ok(None) => return,
                Err(error) => Err(error),
            };
            if done.is_ok() {
                is_in_a_file(&written, sheet);
            }
            self.note.set(done.map_or_else(Note::Failed, Note::Written));
        });
    }

    fn choose_file(self) {
        work::start(async move {
            match files::pick(vec![(t!("glossary.title"), vec!["kanisub"])]).await {
                Ok(place) => self.editor.glossary.choose_file(self.editor, place).await,
                Err(error) => self.note.set(Note::Failed(error)),
            }
        });
    }
}

fn remove(glossary: &mut Glossary, gone: &[Entry]) {
    let mut at = 0..;
    glossary.words.retain(|_| !gone.contains(&Entry::Word(at.next().unwrap_or_default())));
    let mut at = 0..;
    glossary.characters.retain(|_| !gone.contains(&Entry::Character(at.next().unwrap_or_default())));
}

/// A field about the entry `one`. What was typed goes to the entry it was
/// typed for, even when another is chosen before the field is left.
fn line(
    table: Table,
    name: Say,
    get: impl Fn(&Glossary, Entry) -> String + Copy + 'static,
    set: impl Fn(Table, Entry, String) + Copy + 'static,
) -> Input {
    let draft = signal(None::<(Entry, String)>);
    let value = move || match (draft.get(), table.one.get()) {
        (Some((of, text)), Some(one)) if of == one => text,
        (_, Some(one)) => table.source().with(|glossary| get(glossary, one)),
        _ => String::new(),
    };
    let done = move || {
        let Some((of, text)) = draft.get_untracked() else { return };
        draft.set(None);
        if table.editor.glossary.now.with_untracked(|now| get(now, of)) != text {
            set(table, of, text);
        }
    };
    one_line(name)
        .value(value)
        .on_change(move |text: &str| {
            if let Some(one) = table.one.get_untracked() {
                draft.set(Some((one, text.to_owned())));
            }
        })
        .on_submit(move |_: &str| done())
        .on_blur(done)
}

fn word_of(glossary: &Glossary, entry: Entry) -> Option<&Word> {
    if let Entry::Word(at) = entry { glossary.words.get(at) } else { None }
}

fn character_of(glossary: &Glossary, entry: Entry) -> Option<&Character> {
    if let Entry::Character(at) = entry { glossary.characters.get(at) } else { None }
}

fn of_word(entry: Entry, glossary: &Glossary, get: impl Fn(&Word) -> String) -> String {
    word_of(glossary, entry).map(get).unwrap_or_default()
}

fn of_character(entry: Entry, glossary: &Glossary, get: impl Fn(&Character) -> String) -> String {
    character_of(glossary, entry).map(get).unwrap_or_default()
}

/// Whether lines that do not follow the entry are marked, and in how many
/// they are not.
fn marking(table: Table) -> impl IntoElement {
    let unmarked = computed(move || {
        let one = table.one.get()?;
        table.source().with(|glossary| match one {
            Entry::Word(at) => glossary.words.get(at).map(|word| word.unmarked.clone()),
            Entry::Character(at) => glossary.characters.get(at).map(|one| one.unmarked.clone()),
        })
    });
    let change = move |change: fn(&mut Unmarked, bool), on: bool| {
        let Some(one) = table.one.get_untracked() else { return };
        table.edit(one, move |glossary, at| {
            let entry = if matches!(one, Entry::Word(_)) { Entry::Word(at) } else { Entry::Character(at) };
            if let Some(unmarked) = glossary.unmarked_mut(entry) {
                change(unmarked, on);
            }
        });
    };
    let is_marked = move || unmarked.with(|unmarked| unmarked.as_ref().is_some_and(|unmarked| !unmarked.everywhere));
    let left = move || unmarked.with(|unmarked| unmarked.as_ref().map_or(0, |unmarked| unmarked.lines.len()));
    view()
        .gap(px(6.0))
        .child(tick(|| t!("glossary.marks"), is_marked, move |on| change(|unmarked, on| unmarked.everywhere = !on, on)))
        .child(when(
            move || left() > 0,
            move || {
                view()
                    .flex_row()
                    .flex_wrap()
                    .items_center()
                    .gap(px(8.0))
                    .child(label(move || t!("glossary.left", count = left())).text_size(SMALL).text_color(FAINT))
                    .child(small_button(
                        || t!("glossary.mark_again"),
                        || true,
                        move || change(|unmarked, _| unmarked.lines.clear(), true),
                    ))
            },
        ))
}

fn word_form(table: Table, after_name: ElementRef) -> View {
    let get = move |of: fn(&Word) -> bool| {
        move || {
            table.one.get().is_some_and(|one| table.source().with(|glossary| word_of(glossary, one).is_some_and(of)))
        }
    };
    let set = move |change: fn(&mut Word, bool)| {
        move |on: bool| {
            if let Some(one) = table.one.get_untracked() {
                table.edit_word(one, move |word| change(word, on));
            }
        }
    };
    let several = |name: Say, get: fn(&Word) -> String, set: fn(&mut Word, String)| {
        part(
            name,
            field().child(line(
                table,
                name,
                move |glossary, one| of_word(one, glossary, get),
                move |table, one, text| table.edit_word(one, move |word| set(word, text)),
            )),
        )
    };
    view()
        .gap(px(9.0))
        .child(several(
            || t!("glossary.word"),
            |word| texts(&word.spellings),
            |word, text| word.spellings = split(&text),
        ))
        .child(view().mt(px(-9.0)).element_ref(&after_name))
        .child(several(
            || t!("glossary.translation"),
            |word| texts(&word.translations),
            |word, text| word.translations = split(&text),
        ))
        .child(label(|| t!("glossary.several")).text_size(SMALL).text_color(FAINT))
        .child(part(
            || t!("glossary.kind"),
            choice(
                kinds,
                move || {
                    let of = |glossary: &Glossary, one| word_of(glossary, one).map(|word| word.kind);
                    let kind = table.one.get().and_then(|one| table.source().with(|glossary| of(glossary, one)));
                    kind.unwrap_or_default().id().to_owned()
                },
                || t!("glossary.kind"),
                px(150.0),
                move |id| {
                    let kind = Kind::from_id(id).unwrap_or_default();
                    if let Some(one) = table.one.get_untracked() {
                        table.edit_word(one, move |word| word.kind = kind);
                    }
                },
            ),
        ))
        .child(tick(|| t!("glossary.keep"), get(|word| word.is_kept), set(|word, on| word.is_kept = on)))
        .child(tick(|| t!("glossary.case"), get(|word| word.has_case), set(|word, on| word.has_case = on)))
        .child(several(|| t!("glossary.note"), |word| word.note.clone(), |word, text| word.note = text))
        .child(marking(table))
}

fn character_form(table: Table, after_name: ElementRef) -> View {
    let of = move |name: Say, get: fn(&Character) -> String, set: fn(&mut Character, String)| {
        part(
            name,
            field().child(line(
                table,
                name,
                move |glossary, one| of_character(one, glossary, get),
                move |table, one, text| table.edit_character(one, move |character| set(character, text)),
            )),
        )
    };
    view()
        .gap(px(9.0))
        .child(of(|| t!("glossary.name"), |one| texts(&one.names), |one, text| one.names = split(&text)))
        .child(view().mt(px(-9.0)).element_ref(&after_name))
        .child(of(
            || t!("glossary.translation"),
            |one| texts(&one.translations),
            |one, text| one.translations = split(&text),
        ))
        .child(label(|| t!("glossary.several")).text_size(SMALL).text_color(FAINT))
        .child(
            view()
                .flex_row()
                .gap(px(6.0))
                .child(
                    of(|| t!("glossary.own"), |one| one.own.clone(), |one, text| one.own = text)
                        .flex_1()
                        .min_w(px(80.0)),
                )
                .child(
                    of(|| t!("glossary.other"), |one| one.other.clone(), |one, text| one.other = text)
                        .flex_1()
                        .min_w(px(80.0)),
                )
                .child(
                    of(|| t!("glossary.endings"), |one| one.endings.clone(), |one, text| one.endings = text)
                        .flex_1()
                        .min_w(px(80.0)),
                ),
        )
        .child(part(|| t!("glossary.manners"), manners(table)))
        .child(of(|| t!("glossary.note"), |one| one.note.clone(), |one, text| one.note = text))
        .child(marking(table))
}

/// Whom the character speaks to in a way of their own, a row each, and an
/// empty row for one more.
fn manners(table: Table) -> impl IntoElement {
    let count = computed(move || {
        let of = |glossary: &Glossary, one| character_of(glossary, one).map_or(0, |one| one.manners.len());
        table.one.get().map_or(0, |one| table.source().with(|glossary| of(glossary, one)))
    });
    type Get = fn(&Manner) -> String;
    type Set = fn(&mut Manner, String);
    let parts: [(Say, Get, Set); 3] = [
        (|| t!("glossary.to"), |one| one.to.clone(), |one, text| one.to = text),
        (|| t!("glossary.own"), |one| one.own.clone(), |one, text| one.own = text),
        (|| t!("glossary.other"), |one| one.other.clone(), |one, text| one.other = text),
    ];
    let all = dynamic(move || {
        let mut all = view().gap(px(4.0));
        for at in 0..count.get() {
            let mut row = view().flex_row().gap(px(4.0));
            for (name, get, set) in parts {
                row = row.child(field().flex_1().min_w(px(40.0)).child(line(
                    table,
                    name,
                    move |glossary, one| {
                        of_character(one, glossary, |one| one.manners.get(at).map(get).unwrap_or_default())
                    },
                    move |table, one, text| {
                        table.edit_character(one, move |one| {
                            if let Some(manner) = one.manners.get_mut(at) {
                                set(manner, text);
                            }
                        });
                    },
                )));
            }
            let gone = move || {
                if let Some(one) = table.one.get_untracked() {
                    table.edit_character(one, move |one| {
                        if at < one.manners.len() {
                            one.manners.remove(at);
                        }
                    });
                }
            };
            let delete = icon_button(|| Icon::Delete, || t!("glossary.delete_manner"), || true, gone);
            all = all.child(row.child(dialogs::button(table.editor, delete)));
        }
        all
    });
    // The new one is kept here until it says something.
    let new = signal(Manner::default());
    effect(move || {
        table.one.get();
        new.set(Manner::default());
    });
    let done = move || {
        let manner = new.get_untracked();
        if manner.to.trim().is_empty() || manner.own.trim().is_empty() && manner.other.trim().is_empty() {
            return;
        }
        if let Some(one) = table.one.get_untracked() {
            table.edit_character(one, move |one| one.manners.push(manner));
        }
        new.set(Manner::default());
    };
    // Enter adds the row first.
    keep_enter(table.editor, move || new.with(|new| *new != Manner::default()));
    let (place, is_in) = (element_ref(), signal(false));
    place.on_focus_in(move || is_in.set(true));
    // On to the next field of the row, the row is not left.
    place.on_focus_out(move || {
        is_in.set(false);
        spawn(async move {
            timer(Duration::from_millis(20)).await;
            if !is_in.get_untracked() {
                done();
            }
        });
    });
    let mut row = view().element_ref(&place).flex_row().gap(px(4.0));
    for (name, get, set) in parts {
        let input = one_line(name)
            .placeholder(name)
            .value(move || new.with(get))
            .on_change(move |text: &str| new.update(|new| set(new, text.to_owned())))
            .on_submit(move |_: &str| done());
        row = row.child(field().flex_1().min_w(px(40.0)).child(input));
    }
    // As wide as the button of the others.
    let row = row.child(view().size(FIELD).flex_none());
    view().gap(px(4.0)).child(all).child(row)
}

/// What a program proposes, to be read before it is taken.
fn offer_form(table: Table) -> View {
    let lines = computed(move || {
        let one = table.one.get()?;
        table.editor.glossary.offered.with(|offered| {
            let mut lines: Vec<(Say, String)> = Vec::new();
            let more = match one {
                Entry::Word(at) => {
                    let word = offered.words.get(at)?;
                    lines.push((|| t!("glossary.word"), texts(&word.spellings)));
                    lines.push((|| t!("glossary.translation"), texts(&word.translations)));
                    lines.push((|| t!("glossary.kind"), kind_name(word.kind)));
                    lines.push((|| t!("glossary.keep"), if word.is_kept { t!("glossary.yes") } else { String::new() }));
                    lines.push((|| t!("glossary.note"), word.note.clone()));
                    &word.more
                }
                Entry::Character(at) => {
                    let one = offered.characters.get(at)?;
                    lines.push((|| t!("glossary.name"), texts(&one.names)));
                    lines.push((|| t!("glossary.translation"), texts(&one.translations)));
                    lines.push((|| t!("glossary.own"), one.own.clone()));
                    lines.push((|| t!("glossary.other"), one.other.clone()));
                    lines.push((|| t!("glossary.endings"), one.endings.clone()));
                    let to = |manner: &Manner| format!("{}: {} → {}", manner.to, manner.own, manner.other);
                    lines.push((|| t!("glossary.manners"), one.manners.iter().map(to).collect::<Vec<_>>().join("\n")));
                    lines.push((|| t!("glossary.note"), one.note.clone()));
                    &one.more
                }
            };
            lines.push((|| t!("glossary.by"), offer::by(more).to_owned()));
            lines.retain(|(_, text)| !text.is_empty());
            Some(lines)
        })
    });
    let is_known = move || {
        let Some(one) = table.one.get() else { return false };
        let name = table.editor.glossary.offered.with(|offered| offered.name(one).to_owned());
        table.editor.glossary.now.with(|now| match one {
            Entry::Word(_) => now.word(&name).is_some(),
            Entry::Character(_) => now.character(&name).is_some(),
        })
    };
    view().gap(px(8.0)).child(when(is_known, || label(|| t!("glossary.fills")).text_color(FAINT))).child(dynamic(
        move || {
            let mut all = view().gap(px(8.0));
            for (name, text) in lines.get().unwrap_or_default() {
                all = all.child(
                    view().child(label(name).text_size(SMALL).text_color(FAINT)).child(label(move || text.clone())),
                );
            }
            all
        },
    ))
}

/// Enter is not for the dialog while `is_used`.
fn keep_enter(editor: Editor, is_used: impl Fn() -> bool + 'static) {
    let (is_used, holds) = (computed(is_used), Rc::new(Cell::new(false)));
    let held = holds.clone();
    // The press of Enter that used it up is not for the dialog.
    let later = || timer(Duration::from_millis(20));
    let let_go = move || editor.keeps_enter.update(|count| *count = count.saturating_sub(1));
    effect(move || match (is_used.get(), holds.get()) {
        (true, false) => {
            holds.set(true);
            editor.keeps_enter.update(|count| *count += 1);
        }
        (false, true) => {
            let holds = holds.clone();
            spawn(async move {
                later().await;
                if !is_used.get_untracked() && holds.replace(false) {
                    let_go();
                }
            });
        }
        _ => {}
    });
    cleanup(move || {
        if held.replace(false) {
            work::start(async move {
                later().await;
                let_go();
            });
        }
    });
}

/// The field that begins a new entry.
fn new_form(table: Table) -> View {
    let is_word = table.page.get_untracked() == Page::Words;
    let name: Say = if is_word { || t!("glossary.word") } else { || t!("glossary.name") };
    let typed = signal(String::new());
    let done = move || {
        let text = typed.get_untracked();
        typed.set(String::new());
        if !text.trim().is_empty() && table.one.get_untracked().is_none() {
            table.make(&text);
        }
    };
    // Enter makes the entry first.
    keep_enter(table.editor, move || typed.with(|typed| !typed.trim().is_empty()));
    let input = one_line(name)
        .value(move || typed.get())
        .on_change(move |text: &str| typed.set(text.to_owned()))
        .on_submit(move |_: &str| done())
        .on_blur(done)
        .auto_focus(true);
    let how = move || if is_word { t!("glossary.how_word") } else { t!("glossary.how_character") };
    view().gap(px(8.0)).child(part(name, field().child(input))).child(label(how).text_size(SMALL).text_color(FAINT))
}

/// The name of a column, which sorts by it.
fn head(table: Table, name: Say, by: Order) -> impl IntoElement {
    let is_on = move || table.order.get() == by;
    let head = button()
        .accessibility_label(move || Some(SharedString::from(name())))
        .on_press(move || table.order.update(|order| *order = if *order == by { Order::Added } else { by }))
        .flex_row()
        .items_center()
        .gap(px(3.0))
        .rounded(px(2.0))
        .hover(|s| s.bg(HOVER))
        .focus_visible(|s| s.bg(HOVER))
        .text_color(TEXT)
        .child(label(name).text_size(SMALL).font_weight(FontWeight::BOLD).truncate())
        .child(when(is_on, || svg(nsh_core::element::ImageSrc::svg_markup(Icon::SortStart.markup())).size(px(12.0))));
    dialogs::button(table.editor, head)
}

fn list(table: Table, place: ElementRef) -> View {
    const KIND: f32 = 74.0;
    let count = computed(move || table.listed.with(Vec::len));
    let is_words = move || table.page.get() == Page::Words;
    let kind_of = move |glossary: &Glossary, entry: Entry| match entry {
        Entry::Word(at) => glossary.words.get(at).map(|word| kind_name(word.kind)).unwrap_or_default(),
        Entry::Character(_) => t!("glossary.character"),
    };
    let of = move |at: usize| {
        let entry = table.listed.with(|all| all.get(at).copied())?;
        let has_kind = table.page.get() != Page::Characters;
        Some(table.source().with(|glossary| {
            let kind = if has_kind { kind_of(glossary, entry) } else { String::new() };
            (glossary.name(entry).to_owned(), glossary.translation(entry).to_owned(), kind)
        }))
    };
    let shown = move |at: usize| {
        let Some((name, translation, kind)) = of(at) else { return view() };
        let column = |text: String| label(text).flex_1().min_w(px(0.0)).truncate().whitespace_nowrap();
        let row = view().flex_row().items_center().gap(px(8.0)).child(column(name)).child(column(translation));
        if kind.is_empty() {
            return row;
        }
        row.child(label(kind).w(px(KIND)).flex_none().text_size(SMALL).text_color(FAINT).truncate())
    };
    let spoken = move |at: usize| {
        of(at).map_or_else(String::new, |(name, translation, kind)| {
            [name, translation, kind].into_iter().filter(|text| !text.is_empty()).collect::<Vec<_>>().join(", ")
        })
    };
    let rows = rows(
        Rows {
            name: || t!("glossary.title"),
            count,
            chosen: table.chosen,
            shown: Rc::new(shown),
            spoken: Rc::new(spoken),
            open: None,
            delete: Some(Rc::new(move || table.delete())),
        },
        place,
    );
    let heads = view()
        .flex_row()
        .flex_none()
        .h(px(20.0))
        .items_center()
        .gap(px(8.0))
        .px(px(9.0))
        .child(view().flex_1().min_w(px(0.0)).flex_row().child(head(table, || t!("glossary.original"), Order::Name)))
        .child(view().flex_1().min_w(px(0.0)).flex_row().child(head(
            table,
            || t!("glossary.translation"),
            Order::Translation,
        )))
        .child(when(
            move || table.page.get() != Page::Characters,
            move || view().w(px(KIND)).flex_none().flex_row().child(head(table, || t!("glossary.kind"), Order::Kind)),
        ));
    let nothing = move || match () {
        () if !table.wanted.with(String::is_empty) => t!("status.not_found"),
        () if table.page.get() == Page::Offers => t!("glossary.no_offers"),
        () if is_words() => t!("glossary.no_words"),
        () => t!("glossary.no_characters"),
    };
    view().flex_1().min_w(px(0.0)).min_h(px(70.0)).child(heads).child(
        view().flex_1().min_h(px(48.0)).child(rows.flex_1()).child(when(
            move || count.get() == 0,
            move || {
                view()
                    .absolute()
                    .inset_0()
                    .p(px(16.0))
                    .items_center()
                    .justify_center()
                    .pointer_events(PointerEvents::None)
                    .child(label(nothing).text_color(FAINT).text_center())
            },
        )),
    )
}

pub fn glossary(editor: Editor, at: Option<Entry>) -> impl IntoElement {
    let glossary = editor.glossary;
    let has_offers = move || glossary.offered.with(|offered| !offered.is_empty());
    let page = signal(match at {
        Some(Entry::Character(_)) => Page::Characters,
        Some(Entry::Word(_)) => Page::Words,
        None if untracked(has_offers) => Page::Offers,
        None => Page::Words,
    });
    let (wanted, order) = (signal(String::new()), signal(Order::Added));
    let listed = computed(move || {
        let of = if page.get() == Page::Offers { glossary.offered } else { glossary.now };
        of.with(|of| wanted.with(|wanted| list_of(of, page.get(), wanted, order.get())))
    });
    let table = Table {
        editor,
        page,
        wanted,
        order,
        one: signal(at),
        chosen: signal(Selection::at(0)),
        listed,
        is_made: signal(false),
        note: signal(Note::None),
    };
    // The form stays with its entry while the list changes around it.
    let is_new = signal(false);
    effect(move || {
        let all = listed.get();
        untracked(|| {
            let row = table.one.get().and_then(|one| all.iter().position(|other| *other == one));
            let next = table.chosen.with(Selection::active).min(all.len().saturating_sub(1));
            match row {
                Some(row) if table.chosen.with(|chosen| chosen.contains(row)) => {}
                Some(row) => table.chosen.set(Selection::at(row)),
                None if is_new.get() => {}
                None => {
                    table.chosen.set(Selection::at(next));
                    table.one.set(all.get(next).copied());
                }
            }
        });
    });
    effect(move || {
        let row = table.chosen.with(Selection::active);
        untracked(|| {
            if let Some(one) = listed.with(|all| all.get(row).copied()) {
                table.one.set(Some(one));
                is_new.set(false);
            }
        });
    });
    effect(move || {
        if table.one.get().is_some() {
            is_new.set(false);
        }
    });
    let place = element_ref();
    if untracked(|| listed.with(|all| !all.is_empty())) {
        // After the dialog gave the keyboard to the first thing in it.
        spawn(async move {
            timer(Duration::from_millis(30)).await;
            place.focus();
        });
    }

    let mut pages = tabs()
        .accessibility_label(|| Some(SharedString::from(t!("glossary.title"))))
        .flex_row()
        .flex_none()
        .gap(px(2.0));
    let counted = move |of: Page| {
        let count = match of {
            Page::Words => glossary.now.with(|now| now.words.len()),
            Page::Characters => glossary.now.with(|now| now.characters.len()),
            Page::Offers => glossary.offered.with(|offered| offered.len()),
        };
        match of {
            Page::Words => t!("glossary.words_count", count = count),
            Page::Characters => t!("glossary.characters_count", count = count),
            Page::Offers => t!("glossary.offers_count", count = count),
        }
    };
    for one in [Page::Words, Page::Characters, Page::Offers] {
        let is_on = move || page.get() == one;
        let is_there = move || one != Page::Offers || has_offers() || page.get() == one;
        pages = pages.child(when(is_there, move || {
            tab()
                .selected(is_on)
                .on_press(move || {
                    batch(|| {
                        table.one.set(None);
                        is_new.set(false);
                        table.chosen.set(Selection::at(0));
                        page.set(one);
                        table.one.set(listed.with_untracked(|all| all.first().copied()));
                    });
                })
                .px(px(10.0))
                .h(FIELD)
                .justify_center()
                .rounded(px(3.0))
                .border_1()
                .border_color(move || if is_on() { FIELD_LINE } else { WINDOW })
                .bg(move || if is_on() { ROW_SELECTED } else { WINDOW })
                .hover(|s| s.border_color(FIELD_LINE))
                .focus_visible(|s| s.border_color(ACCENT))
                .child(label(move || counted(one)).whitespace_nowrap())
        }));
    }
    // Enter goes on to what was found.
    let (found, searches) = (place, signal(false));
    keep_enter(editor, move || searches.get() && wanted.with(|wanted| !wanted.is_empty()));
    let search = field().flex_1().min_w(px(90.0)).max_w(px(260.0)).child(
        one_line(|| t!("glossary.search"))
            .placeholder(|| t!("glossary.search"))
            .value(move || wanted.get())
            .on_change(move |text: &str| wanted.set(text.to_owned()))
            .on_focus(move || searches.set(true))
            .on_blur(move || searches.set(false))
            .on_submit(move |_: &str| found.focus()),
    );
    let back = move |icon: fn() -> Icon, name: Say, enabled: Box<dyn Fn() -> bool>, again: bool| {
        dialogs::button(editor, icon_button(icon, name, enabled, move || glossary.undo(editor, again)))
    };
    let top = view()
        .flex_none()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap(px(6.0))
        .child(dialogs::button(editor, pages))
        .child(search)
        .child(back(|| Icon::Undo, || t!("command.undo"), Box::new(move || glossary.can_undo()), false))
        .child(back(|| Icon::Redo, || t!("command.redo"), Box::new(move || glossary.can_redo()), true));
    let options = || KeyOptions { when: nsh_core::keymap::When::Always, ..KeyOptions::default() };
    on_key_with("mod+z", options(), move |_| glossary.undo(editor, false));
    on_key_with("mod+y", options(), move |_| glossary.undo(editor, true));

    let form =
        view().w(px(330.0)).flex_shrink(1.0).min_w(px(200.0)).child(scroll().flex_1().child(dynamic(move || {
            let one = table.one.with(Option::is_some);
            let after_name = element_ref();
            if one && untracked(|| table.is_made.get()) {
                table.is_made.set(false);
                spawn(async move {
                    timer(Duration::from_millis(20)).await;
                    after_name.focus_past(None, true);
                });
            }
            view().pr(px(8.0)).child(match (page.get(), one) {
                (Page::Offers, _) => offer_form(table),
                (_, false) if !is_new.get() && listed.with(|all| !all.is_empty()) => view(),
                (_, false) => new_form(table),
                (Page::Words, true) => word_form(table, after_name),
                (Page::Characters, true) => character_form(table, after_name),
            })
        })));
    let small = move |name: Say, enabled: Box<dyn Fn() -> bool>, run: Box<dyn Fn()>| {
        dialogs::button(editor, small_button(name, enabled, run))
    };
    let any = move || table.listed.with(|all| !all.is_empty());
    let begin = move || {
        batch(|| {
            is_new.set(true);
            table.one.set(None);
        });
    };
    let actions = dynamic(move || {
        let row = view().flex_none().flex_row().flex_wrap().gap(px(6.0));
        if page.get() == Page::Offers {
            return row
                .child(small(
                    || t!("glossary.take"),
                    Box::new(any),
                    Box::new(move || table.answer(table.entries(), true)),
                ))
                .child(small(
                    || t!("glossary.throw_away"),
                    Box::new(any),
                    Box::new(move || table.answer(table.entries(), false)),
                ))
                .child(small(
                    || t!("glossary.take_all"),
                    Box::new(any),
                    Box::new(move || table.answer(listed.get_untracked(), true)),
                ))
                .child(small(
                    || t!("glossary.throw_away_all"),
                    Box::new(any),
                    Box::new(move || table.answer(listed.get_untracked(), false)),
                ));
        }
        let row = row.child(small(|| t!("glossary.new_entry"), Box::new(|| true), Box::new(begin))).child(small(
            || t!("glossary.delete"),
            Box::new(any),
            Box::new(move || table.delete()),
        ));
        let row = if page.get() == Page::Characters {
            row.child(small(|| t!("glossary.from_actors"), Box::new(|| true), Box::new(move || table.fill())))
        } else {
            row
        };
        row.child(small(|| t!("glossary.read_table"), Box::new(|| true), Box::new(move || table.read_table())))
            .child(small(|| t!("glossary.write_table"), Box::new(any), Box::new(move || table.write_table())))
    });
    let is_there = move || glossary.file.with(Option::is_some);
    let kept = move || match glossary.file.get() {
        _ if !HAVE_PLACES => t!("glossary.kept_on_page"),
        Some((_, place)) if !place.is_empty() => t!("glossary.kept_in", place = place),
        _ => t!("glossary.kept_beside"),
    };
    let bottom = view()
        .flex_none()
        .flex_row()
        .items_center()
        .gap(px(6.0))
        .child(label(kept).flex_1().min_w(px(0.0)).text_size(SMALL).text_color(FAINT).truncate());
    let bottom = if HAVE_PLACES {
        bottom
            .child(small(|| t!("glossary.choose_file"), Box::new(|| true), Box::new(move || table.choose_file())))
            .child(small(|| t!("glossary.new_file"), Box::new(is_there), Box::new(move || glossary.begin_new())))
    } else {
        bottom
    };
    let note = table.note;
    let contents = view()
        .flex_shrink(1.0)
        .min_h(px(0.0))
        .p(px(12.0))
        .gap(px(8.0))
        .child(top)
        .child(
            view()
                .h(px(390.0))
                .flex_shrink(1.0)
                .min_h(px(0.0))
                .flex_row()
                .gap(px(10.0))
                .child(list(table, place))
                .child(form),
        )
        .child(actions)
        .child(when(
            move || note.with(|note| *note != Note::None),
            move || {
                label(move || note.with(Note::text))
                    .flex_none()
                    .text_color(move || if note.with(Note::is_bad) { ERROR } else { TEXT })
            },
        ))
        .child(bottom);
    let close = move || {
        editor.modal.set(None);
        editor.focus(Panel::Text);
    };
    shell(editor, || t!("glossary.open"), 880.0, contents, view(), (|| t!("dialog.close"), close), Vec::new())
}
