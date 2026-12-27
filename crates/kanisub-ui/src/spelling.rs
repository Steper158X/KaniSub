//! Spelling: the words underlined in the fields for text, what the menu of the
//! right button has to say about them, and the panel that goes through a whole
//! script.

use std::{cell::Cell, ops::Range, rc::Rc, sync::Arc, time::Duration};

use kanisub_core::{
    Document, Edit, Selection,
    spelling::{Speller, Suggestion},
};
use nsh_base::{
    editor::{EditorContextMenuEvent, EditorDecoration, EditorEdit, EditorPosition, EditorRange, EditorSelection},
    menu_item, radio, radio_group,
};
use nsh_core::{
    TouchEvent, TouchPhase,
    element::{SignalEquals, StyleRefinement},
    geometry::Axis,
    prelude::*,
    time,
};

use crate::{
    editor::{Caret, Editor, Status, to_bytes, to_units},
    icons::Icon,
    menu,
    platform::{settings as store, work},
    settings::{Kept, kept, once},
    theme::*,
    tool::{Action, Dock, Panel, Tool, group, switch},
    widgets::{field, one_line},
};

/// Where the user's own words are kept: a row each.
const WORDS: &str = "spell_words";

/// How long after the last key the word at the caret counts as written. Until
/// then nothing says that half a word is wrong.
const PAUSE: Duration = Duration::from_millis(800);

/// Two presses within this are a double click.
const TWICE: Duration = Duration::from_millis(500);

/// Where the caret is after typing that made `new` of `old`. When a letter is
/// typed beside one like it, either place is in the same word.
fn caret_after(old: &str, new: &str) -> usize {
    let same = old.chars().rev().zip(new.chars().rev()).take_while(|(a, b)| a == b);
    new.len() - same.map(|(c, _)| c.len_utf8()).sum::<usize>()
}

/// A misspelled word that the panel shows.
#[derive(Debug, Clone, PartialEq)]
struct Found {
    row: usize,
    text: Arc<str>,
    at: Range<usize>,
    /// What the field's word goes in place of: a slip may have broken the
    /// words beside it too.
    replaces: Range<usize>,
    fixes: Vec<Suggestion>,
}

impl Found {
    fn word(&self) -> &str {
        &self.text[self.at.clone()]
    }
}

#[derive(Debug, Clone, PartialEq)]
enum Stage {
    Looking,
    At(Found),
    /// Everything was gone through. Whether there was anything.
    Over(bool),
}

/// What the menu of the right button is about.
#[derive(Debug, Clone, PartialEq)]
struct About {
    text: String,
    at: Range<usize>,
    is_wrong: bool,
    /// `None` until they are found.
    fixes: Option<Vec<Suggestion>>,
}

#[derive(Clone, Copy, PartialEq)]
pub struct Spelling {
    /// Words are underlined while they are typed.
    pub marks: Kept<bool>,
    pub skip_uppercase: Kept<bool>,
    skip_comments: Kept<bool>,
    speller: Signal<Option<Arc<Speller>>>,
    is_loading: Signal<bool>,
    /// The line being typed in and the place of the caret in the field's text,
    /// in bytes.
    typing: Signal<Option<(usize, usize)>>,
    /// Counts the keys.
    typed: Signal<u32>,
    stage: Signal<Stage>,
    with: Signal<String>,
    /// Where the panel began, and how far it came from there: past the end of
    /// a script it goes on at its start.
    start: Signal<(usize, usize)>,
    passed: Signal<Option<(usize, usize)>>,
    /// The right button on the text of a field.
    pub pressed: Signal<Option<EditorContextMenuEvent>>,
    about: Signal<Option<About>>,
}

impl Spelling {
    pub fn load() -> Self {
        let spelling = Spelling {
            marks: kept("spell_check", true),
            skip_uppercase: kept("spell_skip_uppercase", false),
            skip_comments: kept("spell_skip_comments", false),
            speller: once("speller", || signal_with(None, SignalEquals::Never)),
            is_loading: once("speller_loading", || signal(false)),
            typing: signal(None),
            typed: signal(0),
            stage: signal(Stage::Looking),
            with: signal(String::new()),
            start: signal((0, 0)),
            passed: signal(None),
            pressed: signal_with(None, SignalEquals::Never),
            about: signal(None),
        };
        once("speller_follows", || {
            effect(move || {
                let skips = spelling.skip_uppercase.get();
                spelling.change(|speller| speller.skip_uppercase = skips);
            });
            effect(move || {
                if spelling.marks.get() {
                    spawn(async move {
                        // The window comes first.
                        timer(Duration::from_millis(300)).await;
                        spelling.ready().await;
                    });
                }
            });
        });
        spelling
    }

    /// The dictionaries, read when they are first asked for.
    pub async fn ready(self) -> Option<Arc<Speller>> {
        while self.is_loading.get_untracked() {
            timer(Duration::from_millis(20)).await;
        }
        if let Some(speller) = self.speller.get_untracked() {
            return Some(speller);
        }
        self.is_loading.set(true);
        let speller = work::run(Speller::with_english).await.map(|mut speller| {
            speller.skip_uppercase = self.skip_uppercase.get_untracked();
            speller.add_list(&store::read(WORDS).unwrap_or_default());
            Arc::new(speller)
        });
        self.is_loading.set(false);
        self.speller.set(speller.clone());
        speller
    }

    /// Everything was gone through, for the measurements.
    pub fn is_over(self) -> bool {
        self.stage.with_untracked(|stage| matches!(stage, Stage::Over(_)))
    }

    /// Other threads may be reading the old one.
    fn change(self, change: impl FnOnce(&mut Speller)) {
        if let Some(mut speller) = self.speller.get_untracked() {
            change(Arc::make_mut(&mut speller));
            self.speller.set(Some(speller));
        }
    }

    fn add(self, word: &str) {
        self.change(|speller| {
            speller.add(word);
            store::write(WORDS, speller.user_words());
        });
    }

    fn remove(self, word: &str) {
        self.change(|speller| {
            speller.remove(word);
            store::write(WORDS, speller.user_words());
        });
    }

    fn is_added(self, word: &str) -> bool {
        self.speller.with(|speller| speller.as_ref().is_some_and(|speller| speller.is_added(word)))
    }

    /// The user typed in line `row`, which made `new` of the text of a field.
    pub fn typed(self, row: usize, old: &str, new: &str) {
        if !self.marks.get_untracked() || old == new {
            return;
        }
        self.typing.set(Some((row, caret_after(old, new))));
        self.typed.update(|n| *n = n.wrapping_add(1));
        let now = self.typed.get_untracked();
        work::start(async move {
            timer(PAUSE).await;
            if self.typed.get_untracked() == now {
                self.stopped();
            }
        });
    }

    /// The word at the caret is written.
    pub fn stopped(self) {
        if self.typing.get_untracked().is_some() {
            self.typing.set(None);
        }
    }

    /// The lines under the misspelled words of a field's text.
    pub fn marked(self, row: usize, text: &str) -> Vec<EditorDecoration> {
        if text.is_empty() || !self.marks.get() {
            return Vec::new();
        }
        let wrong = self.speller.with(|speller| speller.as_ref().map(|speller| speller.misspellings(text)));
        let typing = self.typing.get().filter(|(of, _)| *of == row).map(|(_, at)| at);
        let is_written = |at: &Range<usize>| typing.is_none_or(|caret| caret < at.start || at.end < caret);
        let wavy = || {
            let style = StyleRefinement::default().underline().text_decoration_wavy();
            style.text_decoration_color(ERROR).into()
        };
        let mark = |at: Range<usize>| {
            let mut piece = EditorDecoration::default();
            let place = |at: usize| EditorPosition::new(0, to_units(&text[..at]));
            piece.range = EditorRange::new(place(at.start), place(at.end));
            piece.style = Some(wavy());
            piece
        };
        wrong.into_iter().flatten().filter(is_written).map(mark).collect()
    }
}

// --- The menu of the right button ---

impl Editor {
    /// The right button was pressed on the text of the field.
    pub fn press_text(&self, event: &EditorContextMenuEvent) {
        self.look_at_word(Some(event.position));
        self.spelling.pressed.set(Some(*event));
    }

    /// Finds out what the menu that opens says about the word there.
    pub fn look_at_word(self, pressed: Option<EditorPosition>) {
        let spelling = self.spelling;
        spelling.about.set(None);
        let (Some(field), Some(speller)) = (self.text_api(), spelling.speller.get_untracked()) else { return };
        let text = field.value().to_string();
        let one = field.selections().last().copied();
        let place = |at| to_bytes(&text, field.position_to_offset(at));
        let selected = one.map(|one| (place(one.anchor), place(one.head)));
        let selected = selected.map(|(a, b)| a.min(b)..a.max(b)).unwrap_or_default();
        let at = pressed.map_or(selected.end, place);
        // Of a name nobody knows only a piece may be marked: the user can
        // select all of it.
        let chosen = text[selected.clone()].trim();
        let start = selected.start + text[selected.clone()].len() - text[selected.clone()].trim_start().len();
        let is_chosen = !chosen.is_empty() && !chosen.contains(char::is_whitespace) && !chosen.contains(['{', '\\']);
        let wrong = speller.misspellings(&text).into_iter().find(|word| word.start <= at && at <= word.end);
        let about = match wrong {
            Some(wrong) if !is_chosen || wrong == (start..start + chosen.len()) => {
                About { at: wrong, is_wrong: true, fixes: None, text }
            }
            _ if is_chosen => About { at: start..start + chosen.len(), is_wrong: false, fixes: None, text },
            _ => return,
        };
        spelling.about.set(Some(about.clone()));
        if !about.is_wrong {
            return;
        }
        work::start(async move {
            let (text, at) = (about.text.clone(), about.at.clone());
            let fixes = work::run(move || speller.suggest(&text, at)).await.unwrap_or_default();
            if spelling.about.get_untracked().as_ref() == Some(&about) {
                spelling.about.set(Some(About { fixes: Some(fixes), ..about }));
            }
        });
    }

    fn fix(&self, about: &About, fix: &Suggestion) {
        let Some(field) = self.text_api().filter(|field| *field.value() == *about.text) else { return };
        self.seal();
        let place = |at: usize| field.offset_to_position(to_units(&about.text[..at]));
        let range = EditorRange::new(place(fix.replaces.start), place(fix.replaces.end));
        field.edit(vec![EditorEdit::new(range, fix.word.clone())]);
        let end = to_units(&about.text[..fix.replaces.start]) + to_units(&fix.word);
        field.set_selections(vec![EditorSelection::caret(field.offset_to_position(end))]);
        self.seal();
        self.spelling.stopped();
    }
}

/// The items about the word the menu was asked for at.
pub fn word_items(editor: Editor) -> impl IntoElement {
    const MOST: usize = 5;
    let spelling = editor.spelling;
    dynamic(move || {
        let about = spelling.about.get()?;
        let word = about.text[about.at.clone()].to_owned();
        let mut items = view();
        let line = |shown: Icon, label: Reactive<SharedString>, choose: Box<dyn Fn()>| {
            menu_item().on_select(choose).focus(|s| s.bg(HOVER)).child(menu::plain_row(Some(shown), label, true))
        };
        if about.is_wrong {
            let fixes = about.fixes.clone();
            if fixes.as_ref().is_none_or(Vec::is_empty) {
                let is_there = fixes.is_some();
                let label = move || if is_there { t!("spelling.no_suggestions") } else { t!("spelling.looking") };
                items =
                    items.child(menu_item().disabled(true).child(menu::plain_row(None, label.into_reactive(), false)));
            }
            for fix in fixes.into_iter().flatten().take(MOST) {
                let (about, shown) = (about.clone(), fix.word.clone());
                items = items.child(line(
                    Icon::Spelling,
                    shown.into_reactive(),
                    Box::new(move || editor.fix(&about, &fix)),
                ));
            }
            items = items.child(menu::separator());
        }
        let (named, shown) = (word.clone(), word.clone());
        if spelling.is_added(&word) {
            items = items.child(line(
                Icon::RemoveWord,
                (move || t!("spelling.remove_word", word = shown)).into_reactive(),
                Box::new(move || spelling.remove(&named)),
            ));
        } else {
            items = items.child(line(
                Icon::AddWord,
                (move || t!("spelling.add_word", word = shown)).into_reactive(),
                Box::new(move || spelling.add(&named)),
            ));
            if about.is_wrong {
                let label = move || t!("spelling.ignore_all");
                let ignore = move || spelling.change(|speller| speller.ignore(&word));
                items = items.child(line(Icon::EyeOff, label.into_reactive(), Box::new(ignore)));
            }
        }
        Some(items.child(menu::separator()))
    })
}

// --- The panel ---

impl Editor {
    /// Opens the panel, at the first mistake from the caret on.
    pub fn check_spelling(self) {
        let spelling = self.spelling;
        let start = (self.selection.with_untracked(Selection::active), self.selected_text().start);
        batch(|| {
            spelling.start.set(start);
            spelling.passed.set(None);
            spelling.stage.set(Stage::Looking);
            self.open_tool(Tool::Spelling);
        });
        work::start(async move {
            if spelling.ready().await.is_some() {
                self.next_mistake(start);
            }
        });
    }

    /// Shows the next mistake at or after `from`, or that there is none.
    fn next_mistake(self, from: (usize, usize)) {
        let spelling = self.spelling;
        let make = move |_: Editor| {
            let speller = spelling.speller.get_untracked();
            let skips = spelling.skip_comments.get_untracked();
            move |document: &Document, _: &Selection, goes_on: &dyn Fn() -> bool| {
                let Some(speller) = speller else { return Ok(None) };
                let found = speller.next(document, from, skips, goes_on)?;
                Ok(found.and_then(|(row, at)| {
                    let text = document.line(row)?.text.clone();
                    let fixes = speller.suggest(&text, at.clone());
                    Some((document.len(), Found { row, text, replaces: at.clone(), at, fixes }))
                }))
            }
        };
        self.look(make, move |editor, found| {
            let (start, passed) = (spelling.start.get_untracked(), spelling.passed.get_untracked());
            // How far from the start it is. The part of the first line before
            // the start comes at the end.
            let way = |count: usize, found: &Found| match (found.row, found.at.start) {
                (row, at) if row == start.0 && at < start.1 => (count, at),
                (row, at) => ((row + count - start.0.min(count)) % count, at),
            };
            let found = found.map(|(count, found)| (way(count, &found), found));
            batch(|| match found.filter(|(way, _)| passed.is_none_or(|passed| passed < *way)) {
                Some((way, found)) => {
                    spelling.passed.set(Some(way));
                    spelling.with.set(found.word().to_owned());
                    editor.go_to(found.row);
                    editor.set_caret(Caret::At(found.at.start, found.at.end));
                    editor.status.set(Status::Ready);
                    spelling.stage.set(Stage::At(found));
                }
                None => {
                    spelling.stage.set(Stage::Over(passed.is_some()));
                }
            });
        });
    }

    /// On from the word that is shown, or from where the user went meanwhile.
    fn go_on_checking(self, from: usize) {
        let Stage::At(found) = self.spelling.stage.get_untracked() else { return };
        let row = self.selection.with_untracked(Selection::active);
        if row == found.row {
            return self.next_mistake((row, from));
        }
        let start = (row, self.selected_text().start);
        batch(|| {
            self.spelling.start.set(start);
            self.spelling.passed.set(None);
        });
        self.next_mistake(start);
    }

    fn replace_word(self) {
        let Stage::At(found) = self.spelling.stage.get_untracked() else { return };
        let with = self.spelling.with.get_untracked();
        let is_there = self.with_document_now(|d| d.line(found.row).is_some_and(|line| line.text == found.text));
        if !is_there {
            return self.go_on_checking(found.at.start);
        }
        let Range { start, end } = found.replaces;
        if found.text[start..end] != *with {
            let text = format!("{}{with}{}", &found.text[..start], &found.text[end..]);
            self.seal();
            self.edit(Edit::Lines, |document| document.update(found.row, |line| line.text = text.into()));
        }
        self.go_on_checking(start + with.len());
    }

    fn replace_word_everywhere(self) {
        let spelling = self.spelling;
        let Stage::At(found) = spelling.stage.get_untracked() else { return };
        let (text, with) = (found.text[found.replaces.clone()].to_owned(), spelling.with.get_untracked());
        if text == with {
            return self.replace_word();
        }
        let from = found.replaces.start + with.len();
        let make = move |_: Editor| {
            let (text, with, speller) = (text.clone(), with.clone(), spelling.speller.get_untracked());
            let skips = spelling.skip_comments.get_untracked();
            move |document: &Document, _: &Selection, goes_on: &dyn Fn() -> bool| {
                let mut document = document.clone();
                let count = speller.map(|speller| speller.replace_all(&mut document, &text, &with, skips, goes_on));
                Ok((document, count.transpose()?.unwrap_or(0)))
            }
        };
        self.look(make, move |editor, (document, count)| {
            if count > 0 {
                editor.replace(document);
            }
            work::start(async move {
                // Looking again waits until this is over.
                timer(Duration::ZERO).await;
                editor.go_on_checking(from);
                editor.status.set(Status::MatchesReplaced(count));
            });
        });
    }

    /// Goes on after the word shown, once `change` is done to the dictionary.
    fn pass_word(self, change: impl FnOnce(&mut Speller)) {
        let Stage::At(found) = self.spelling.stage.get_untracked() else { return };
        self.spelling.change(change);
        self.go_on_checking(found.at.end);
    }
}

/// What the user typed belongs on their list rather than the piece of it that
/// is marked, when it stands in the line: a name the program cut in pieces.
fn to_add(found: &Found, with: &str) -> String {
    let around = found.text.match_indices(with).any(|(at, _)| at <= found.at.start && at + with.len() >= found.at.end);
    if !with.is_empty() && around { with.to_owned() } else { found.word().to_owned() }
}

/// The suggestions: a stop of the keyboard where the arrows go along them.
fn suggestions(editor: Editor) -> impl IntoElement {
    let spelling = editor.spelling;
    let fixes = computed(move || match spelling.stage.get() {
        Stage::At(found) => found.fixes,
        _ => Vec::new(),
    });
    let last = Rc::new(Cell::new(None));
    dynamic(move || {
        let fixes = fixes.get();
        if fixes.is_empty() {
            let none = text(|| t!("spelling.no_suggestions")).text_size(SMALL).text_color(FAINT);
            return view().p(px(6.0)).child(none).into_element();
        }
        let mut list = radio_group()
            .axis(Some(Axis::Vertical))
            .accessibility_label(|| Some(SharedString::from(t!("spelling.suggestions"))))
            .p(px(2.0));
        for (n, fix) in fixes.into_iter().enumerate() {
            let (word, last) = (fix.word.clone(), last.clone());
            let choose = move || {
                batch(|| {
                    spelling.with.set(fix.word.clone());
                    spelling.stage.update(|stage| {
                        if let Stage::At(found) = stage {
                            found.replaces = fix.replaces.clone();
                        }
                    });
                });
            };
            let shown = word.clone();
            let is_on = computed(move || spelling.with.with(|with| *with == word));
            let place = element_ref();
            place.on_focus_in(choose.clone());
            // The second press of two takes it, as in any list.
            let choose_it = choose.clone();
            let press = move |touch: &TouchEvent| {
                if touch.phase != TouchPhase::End {
                    return;
                }
                let now = time::now();
                let is_second = last.replace(Some((n, now))).is_some_and(|(of, then)| of == n && now - then < TWICE);
                choose_it();
                if is_second {
                    editor.replace_word();
                }
            };
            let one = radio()
                .checked(move || is_on.get())
                .on_change(move |_: &bool| choose())
                .rounded(px(2.0))
                .border_1()
                .border_color(PAPER)
                .bg(move || if is_on.get() { ROW_SELECTED } else { PAPER })
                .focus_visible(|s| s.border_color(ACCENT))
                .child(
                    view()
                        .on_touch(press)
                        .px(px(6.0))
                        .py(px(3.0))
                        .child(text(shown).text_size(px(12.0)).text_color(TEXT)),
                );
            list = list.child(view().element_ref(&place).child(one));
        }
        list.into_element()
    })
}

pub fn panel(editor: Editor) -> AnyElement {
    let spelling = editor.spelling;
    let is_at = move || spelling.stage.with(|stage| matches!(stage, Stage::At(_)));
    let word = move || {
        spelling.stage.with(|stage| if let Stage::At(found) = stage { found.word().to_owned() } else { String::new() })
    };
    let adds = move || {
        let with = spelling.with.get();
        spelling.stage.with(|stage| if let Stage::At(found) = stage { to_add(found, &with) } else { String::new() })
    };
    let said = move || {
        spelling.stage.with(|stage| match stage {
            Stage::Looking => t!("post.counting"),
            Stage::At(_) => String::new(),
            Stage::Over(true) => t!("spelling.finished"),
            Stage::Over(false) => t!("spelling.none"),
        })
    };
    let is_over = move || spelling.stage.with(|stage| !matches!(stage, Stage::At(_)));
    let wrong = view()
        .min_h(px(26.0))
        .justify_center()
        .px(px(6.0))
        .border_1()
        .border_color(LINE)
        .rounded(px(2.0))
        .child(text(word).text_size(px(12.0)).text_color(ERROR).font_weight(FontWeight::BOLD));
    let with = field().h(px(26.0)).child(
        one_line(|| t!("find.with"))
            .value(spelling.with)
            .on_change(move |text: &str| spelling.with.set(text.to_owned()))
            .auto_focus(true)
            .text_size(px(12.0)),
    );
    let list = view()
        .h(px(170.0))
        .border_1()
        .border_color(FIELD_LINE)
        .rounded(px(2.0))
        .bg(PAPER)
        .child(scroll().child(suggestions(editor)));
    // The suggestion that had the keyboard is gone with its word, or the button
    // has nothing more to do: it goes to the first of the next suggestions.
    let (before_field, before_list) = (element_ref(), element_ref());
    let is_first = Cell::new(true);
    effect(move || {
        let has_fixes = spelling.stage.with(|stage| matches!(stage, Stage::At(found) if !found.fixes.is_empty()));
        if is_first.replace(false) {
            return;
        }
        spawn(async move {
            timer(Duration::from_millis(20)).await;
            if !editor.tools.has_keyboard.get_untracked() && editor.keyboard.get_untracked().is_none() {
                if has_fixes { before_list } else { before_field }.focus_past(None, true);
            }
        });
    });
    let with = view().child(view().element_ref(&before_field)).child(with);
    let list = view().child(view().element_ref(&before_list)).child(list);
    let contents = view()
        .gap(px(10.0))
        .child(when(is_over, move || text(said).text_size(px(12.0)).text_color(TEXT)))
        .child(group(|| t!("spelling.wrong"), wrong))
        .child(group(|| t!("find.with"), with))
        .child(group(|| t!("spelling.suggestions"), list))
        .child(
            view()
                .gap(px(5.0))
                .child(switch(|| t!("find.skip_comments"), *spelling.skip_comments))
                .child(switch(|| t!("spelling.skip_uppercase"), *spelling.skip_uppercase)),
        );
    let add = move || {
        let word = untracked(adds);
        editor.pass_word(|speller| {
            speller.add(&word);
            store::write(WORDS, speller.user_words());
        });
    };
    let ignore_all = move || {
        let word = untracked(word);
        editor.pass_word(|speller| speller.ignore(&word));
    };
    let actions = vec![
        Action::new(|| t!("spelling.replace"), move || editor.replace_word()).when(is_at),
        Action::new(|| t!("find.replace_all"), move || editor.replace_word_everywhere()).when(is_at),
        Action::new(|| t!("spelling.ignore"), move || editor.pass_word(|_| {})).when(is_at),
        Action::new(|| t!("spelling.ignore_all"), ignore_all).when(is_at),
        Action::new(move || if is_at() { t!("spelling.add_word", word = adds()) } else { t!("spelling.add") }, add)
            .when(is_at),
        Action::new(|| t!("spelling.remove"), move || spelling.remove(&spelling.with.get_untracked()))
            .when(move || is_at() && spelling.is_added(&spelling.with.get())),
        Action::new(|| t!("dialog.close"), move || editor.close_tool()),
    ];
    Panel {
        title: Box::new(|| t!("command.spelling")),
        dock: Dock::Right,
        width: 280.0,
        more: None,
        contents: contents.into_element(),
        fills: false,
        first: None,
        enter: Some(Box::new(move || editor.replace_word())),
        actions,
    }
    .show(editor)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_caret_is_after_what_was_typed() {
        assert_eq!(caret_after("", "a"), 1);
        assert_eq!(caret_after("ไป มา", "ไปที่ มา"), "ไปที่".len());
        assert_eq!(caret_after("one two", "one tw"), 6);
        assert_eq!(caret_after("one two", "on two"), 2);
        assert_eq!(caret_after("aa", "aaa"), 1);
    }

    #[test]
    fn a_name_is_added_whole() {
        let (text, piece) = ("ฮิโรชิกับ Mika", 0..6);
        let found = Found { row: 0, text: text.into(), at: piece.clone(), replaces: piece, fixes: Vec::new() };
        assert_eq!(to_add(&found, "ฮิโรชิ"), "ฮิโรชิ");
        assert_eq!(to_add(&found, "Mika"), "ฮิ");
        assert_eq!(to_add(&found, ""), "ฮิ");
    }
}
