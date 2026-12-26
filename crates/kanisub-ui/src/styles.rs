//! The styles of the script, and those stored for other scripts, as in
//! Aegisub's Styles Manager. The stored ones are kept with the settings, so
//! that a browser has them too; Aegisub's own files are read and written on
//! request only.

use std::{ops::Range, rc::Rc, time::Duration};

use kanisub_core::{
    Format, Selection, Style, charset,
    styles::{self, Move},
};
use nsh_core::{
    AccessibilityValue,
    keymap::{Keystroke, When},
    prelude::*,
};
use serde_json::{Value, json};

use crate::{
    ask::Answer,
    colours::Recent,
    dialogs::{cancel, frame, label},
    editor::{Editor, Modal, Status, Why},
    grid::{go, press},
    icons::Icon,
    platform::{
        clipboard,
        files::{self, HAVE_PLACES},
        settings as store, work,
    },
    settings::{Kept, kept},
    theme::*,
    tool::{Action, Dock, Panel, group},
    widgets::{Say, choice, field, icon_button, one_line, small_button, tick},
};

/// Where the stored styles are kept: the name of each storage and its styles
/// as a `.sty` file has them.
const STORAGES: &str = "style_storages";
/// The storage there is before the user makes any, as in Aegisub.
const FIRST: &str = "Default";

/// The two lists of the panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum List {
    Stored,
    Script,
}

use self::List::{Script, Stored};

impl List {
    fn other(self) -> List {
        match self {
            Stored => Script,
            Script => Stored,
        }
    }
}

/// Styles kept under a name.
#[derive(Debug, Clone, PartialEq)]
struct Storage {
    name: String,
    styles: Rc<Vec<Style>>,
}

/// What the panel asks before it does something. The answer says whether to
/// do all of it; `false` leaves those alone that are already there.
#[derive(Debug, Clone, PartialEq)]
pub enum Ask {
    DeleteStorage(String),
    DeleteStored(usize),
    Sort,
    /// Styles of these names are there already.
    Overwrite(Vec<String>),
}

/// A style in the editor.
#[derive(Debug, Clone, PartialEq)]
pub struct Editing {
    pub list: List,
    /// Its place in the list; a new one has none.
    pub at: Option<usize>,
    pub style: Style,
}

#[derive(Clone, Copy, PartialEq)]
pub struct Styling {
    /// None before the panel was opened.
    storages: Signal<Vec<Storage>>,
    /// The name of the one in view.
    storage: Kept<String>,
    /// Those of the open script.
    pub script: Signal<Rc<Vec<Style>>>,
    /// The chosen rows of the stored ones and of the script's.
    chosen: [Signal<Selection>; 2],
    places: [ElementRef; 2],
    /// A style while it is being edited: what the video shows in the place of
    /// the one with this number.
    pub trying: Signal<Option<(usize, Style)>>,
    pub recent: Recent,
    /// What the editor shows a style on.
    pub sample: Kept<String>,
    pub behind: Kept<String>,
}

impl Styling {
    pub fn load() -> Self {
        Styling {
            storages: signal(Vec::new()),
            storage: kept("style_storage", FIRST.to_owned()),
            script: signal(Rc::default()),
            chosen: [signal(Selection::at(0)), signal(Selection::at(0))],
            places: [element_ref(), element_ref()],
            trying: signal(None),
            recent: Recent::load(),
            sample: kept("style_sample", String::new()),
            behind: kept("style_behind", "7D99B0".to_owned()),
        }
    }

    /// Reads what is stored, once.
    fn open(self) {
        if !self.storages.with_untracked(Vec::is_empty) {
            return;
        }
        let kept = store::read(STORAGES).and_then(|kept| serde_json::from_str::<Vec<Value>>(&kept).ok());
        let read = |value| {
            let (name, text): (String, String) = serde_json::from_value(value).ok()?;
            Some(Storage { name, styles: Rc::new(styles::read(&text)) })
        };
        let mut storages: Vec<_> = kept.into_iter().flatten().filter_map(read).collect();
        if storages.is_empty() {
            storages.push(Storage { name: FIRST.to_owned(), styles: Rc::new(vec![Style::default()]) });
        }
        self.storages.set(storages);
    }

    fn keep(self) {
        let each = |storage: &Storage| json!([storage.name, styles::write(&storage.styles)]);
        let all = self.storages.with_untracked(|storages| storages.iter().map(each).collect::<Vec<_>>());
        store::write(STORAGES, json!(all).to_string());
    }

    /// The place of the storage in view; the first when it is gone.
    fn at(self) -> usize {
        let name = self.storage.get();
        self.storages.with(|storages| storages.iter().position(|one| styles::is_same(&one.name, &name)).unwrap_or(0))
    }

    pub fn of(self, list: List) -> Rc<Vec<Style>> {
        match list {
            Script => self.script.get(),
            Stored => {
                let at = self.at();
                self.storages.with(|storages| storages.get(at).map(|one| one.styles.clone()).unwrap_or_default())
            }
        }
    }

    fn now(self, list: List) -> Rc<Vec<Style>> {
        untracked(|| self.of(list))
    }

    /// Changes the styles in view.
    fn change(self, change: impl FnOnce(&mut Vec<Style>)) {
        let at = untracked(|| self.at());
        self.storages.update(|storages| {
            if let Some(storage) = storages.get_mut(at) {
                change(Rc::make_mut(&mut storage.styles));
            }
        });
        self.keep();
    }

    fn chosen(self, list: List) -> Signal<Selection> {
        self.chosen[list as usize]
    }

    /// The chosen rows that are there.
    fn rows(self, list: List) -> Vec<Range<usize>> {
        let count = self.of(list).len();
        self.chosen(list).with(|chosen| {
            let within = |rows: &Range<usize>| rows.start.min(count)..rows.end.min(count);
            chosen.ranges().iter().map(within).filter(|rows| !rows.is_empty()).collect()
        })
    }

    fn picked(self, list: List) -> Vec<Style> {
        let styles = self.of(list);
        self.rows(list).into_iter().flatten().map(|row| styles[row].clone()).collect()
    }

    /// The only chosen one.
    fn one(self, list: List) -> Option<usize> {
        match &self.rows(list)[..] {
            [rows] if rows.len() == 1 => Some(rows.start),
            _ => None,
        }
    }

    fn choose(self, list: List, names: &[String]) {
        let styles = self.now(list);
        let rows: Vec<_> = names.iter().filter_map(|name| styles::find(&styles, name)).collect();
        if let Some(&last) = rows.last() {
            self.chosen(list).set(Selection::of(rows.iter().map(|&row| row..row + 1), last));
        }
    }

    /// `name`, or a copy's name when there is one of it.
    fn free(self, styles: &[Style], name: &str) -> String {
        let is_free = |name: &str| styles::find(styles, name).is_none();
        if is_free(name) {
            return name.to_owned();
        }
        let first = t!("styles.copy_name", name = name);
        let more = (2..).map(|number| t!("styles.copy_number", name = name, number = number));
        std::iter::once(first).chain(more).find(|name| is_free(name)).unwrap_or_default()
    }

    fn add_storage(self, name: &str, styles: Vec<Style>) {
        let is_there =
            |name: &str| self.storages.with_untracked(|all| all.iter().any(|one| styles::is_same(&one.name, name)));
        let mut free = name.to_owned();
        let mut number = 2;
        while is_there(&free) {
            free = format!("{name} ({number})");
            number += 1;
        }
        batch(|| {
            self.storages.update(|storages| {
                storages.push(Storage { name: free.clone(), styles: Rc::new(styles) });
                storages.sort_by_key(|storage| storage.name.to_lowercase());
            });
            self.storage.set(free);
            self.chosen(Stored).set(Selection::at(0));
        });
        self.keep();
    }
}

impl Editor {
    /// Keeps the list of the script's styles, whatever changes them.
    pub fn follow_styles(self) {
        let before = std::cell::RefCell::new(None);
        effect(move || {
            let script = self.with_document(kanisub_core::Document::without_lines);
            let is_same = before.borrow().as_ref().is_some_and(|before| script.same_script(before));
            if !is_same {
                let styles = script.styles();
                let names = styles.iter().map(|style| style.name.as_str().into()).collect();
                before.replace(Some(script));
                untracked(|| {
                    self.styles.set(names);
                    self.styling.script.set(Rc::new(styles));
                });
            }
        });
    }

    /// Puts styles in the script as one step: in the place of those of the
    /// same name, or after the last.
    fn put_in_script(self, new: &[Style]) {
        self.describe(|document| {
            for style in new {
                let there = document.styles();
                document.set_style(styles::find(&there, &style.name).unwrap_or(there.len()), style);
            }
        });
        // Its list follows after this.
        self.styling.script.set(Rc::new(self.with_document_now(|document| document.styles())));
    }

    fn put(self, list: List, new: &[Style]) {
        let styling = self.styling;
        match list {
            Script => self.put_in_script(new),
            Stored => styling.change(|styles| {
                for style in new {
                    match styles::find(styles, &style.name) {
                        Some(at) => styles[at] = style.clone(),
                        None => styles.push(style.clone()),
                    }
                }
            }),
        }
        styling.choose(list, &new.iter().map(|style| style.name.clone()).collect::<Vec<_>>());
    }

    /// The same, but asks about those that are there already.
    async fn put_or_ask(self, list: List, mut new: Vec<Style>) {
        let there = self.styling.now(list);
        let is_there = |style: &Style| styles::find(&there, &style.name).is_some();
        let twice: Vec<_> = new.iter().filter(|style| is_there(style)).map(|style| style.name.clone()).collect();
        if !twice.is_empty() {
            match self.ask(|answer| Modal::AskStyles(Ask::Overwrite(twice), answer)).await {
                Some(true) => {}
                Some(false) => new.retain(|style| !is_there(style)),
                None => return,
            }
        }
        if !new.is_empty() {
            self.put(list, &new);
        }
    }

    /// Takes a style back from the editor.
    pub fn finish_style(self, editing: &Editing, style: &Style, renames: bool) {
        match (editing.list, editing.at) {
            (Script, at) => {
                let at = at.unwrap_or_else(|| self.styling.now(Script).len());
                self.describe(|document| {
                    document.set_style(at, style);
                    if renames {
                        document.rename_style(&editing.style.name, &style.name);
                    }
                });
                self.styling.script.set(Rc::new(self.with_document_now(|document| document.styles())));
            }
            (Stored, Some(at)) => self.styling.change(|styles| {
                if let Some(old) = styles.get_mut(at) {
                    *old = style.clone();
                }
            }),
            (Stored, None) => self.styling.change(|styles| styles.push(style.clone())),
        }
        self.styling.choose(editing.list, std::slice::from_ref(&style.name));
    }

    /// Whether the script has the style of the active line.
    pub fn has_line_style(self) -> bool {
        let styles = self.styling.of(Script);
        self.active_line().is_some_and(|(_, line)| styles::find(&styles, &line.style).is_some())
    }

    /// Opens the editor with the style of the active line.
    pub fn edit_line_style(self) {
        let Some((_, line)) = untracked(|| self.active_line()) else { return };
        let styles = self.styling.now(Script);
        if let Some(at) = styles::find(&styles, &line.style) {
            self.edit_style(Editing { list: Script, at: Some(at), style: styles[at].clone() });
        }
    }

    fn edit_style(self, editing: Editing) {
        self.modal.set(Some(Modal::Style(editing)));
    }

    fn edit_chosen(self, list: List) {
        if let Some(at) = untracked(|| self.styling.one(list)) {
            self.edit_style(Editing { list, at: Some(at), style: self.styling.now(list)[at].clone() });
        }
    }

    fn new_style(self, list: List) {
        let name = self.styling.free(&self.styling.now(list), &t!("styles.new_name"));
        self.edit_style(Editing { list, at: None, style: Style { name, ..Style::default() } });
    }

    fn copy_style(self, list: List) {
        let styles = self.styling.now(list);
        if let Some(at) = untracked(|| self.styling.one(list)) {
            let name = self.styling.free(&styles, &styles[at].name);
            self.edit_style(Editing { list, at: None, style: Style { name, ..styles[at].clone() } });
        }
    }

    fn delete_styles(self, list: List) {
        let rows: Vec<_> = untracked(|| self.styling.rows(list)).into_iter().flatten().collect();
        let Some(&first) = rows.first() else { return };
        let chosen = self.styling.chosen(list);
        if list == Script {
            // Undo brings them back, so there is nothing to ask.
            self.describe(|document| rows.iter().rev().for_each(|&row| document.remove_style(row)));
            chosen.set(Selection::at(first));
            return;
        }
        work::start(async move {
            let count = rows.len();
            if self.ask(|answer| Modal::AskStyles(Ask::DeleteStored(count), answer)).await == Some(true) {
                self.styling.change(|styles| {
                    for &row in rows.iter().rev() {
                        if row < styles.len() {
                            styles.remove(row);
                        }
                    }
                });
                chosen.set(Selection::at(first));
            }
        });
    }

    fn arrange(self, list: List, order: &[usize]) {
        match list {
            Script => self.describe(|document| document.arrange_styles(order)),
            Stored => self.styling.change(|styles| *styles = order.iter().map(|&row| styles[row].clone()).collect()),
        }
    }

    fn move_styles(self, list: List, how: Move) {
        let (rows, count) = untracked(|| (self.styling.rows(list), self.styling.of(list).len()));
        let [rows] = &rows[..] else { return };
        if let Some((order, rows)) = how.order(count, rows) {
            self.arrange(list, &order);
            self.styling.chosen(list).set(Selection::of([rows.clone()], rows.start));
        }
    }

    fn sort_styles(self, list: List) {
        let Some(order) = styles::sorted(&self.styling.now(list)) else { return };
        work::start(async move {
            // The script's can be undone.
            if list == Stored && self.ask(|answer| Modal::AskStyles(Ask::Sort, answer)).await != Some(true) {
                return;
            }
            self.arrange(list, &order);
            self.styling.chosen(list).set(Selection::at(0));
        });
    }

    fn copy_across(self, from: List) {
        let picked = untracked(|| self.styling.picked(from));
        work::start(self.put_or_ask(from.other(), picked));
    }

    fn copy_as_text(self, list: List) {
        let rows: Vec<_> = untracked(|| self.styling.picked(list)).iter().map(Style::row).collect();
        if !rows.is_empty() {
            clipboard::write(rows.join("\n"));
        }
    }

    fn paste_styles(self, list: List) {
        work::start(async move {
            let mut new = styles::read(&clipboard::read().await);
            if new.is_empty() {
                return self.status.set(Status::NoStyles);
            }
            let mut all = self.styling.now(list).to_vec();
            for style in &mut new {
                style.name = self.styling.free(&all, &style.name);
                all.push(style.clone());
            }
            self.put(list, &new);
        });
    }

    /// Lets the user choose among the styles of a script, or of a `.sty`.
    fn import_styles(self) {
        work::start(async move {
            let scripts = vec!["ass", "ssa", "sty"];
            let opened = match files::open(vec![(t!("styles.scripts"), scripts), (t!("file.any"), vec![])]).await {
                Ok(Some(opened)) => opened,
                Ok(None) => return,
                Err(error) => return self.status.set(Status::Failed(Why::Said(error))),
            };
            let name = opened.name.clone();
            let read = move || {
                let text = decoded(&opened.bytes);
                let found = match Format::Ass.read(&text) {
                    Ok(script) => script.document.styles(),
                    Err(_) => Vec::new(),
                };
                if found.is_empty() { styles::read(&text) } else { found }
            };
            let found = work::run(read).await.unwrap_or_default();
            if found.is_empty() {
                return self.status.set(Status::NoStyles);
            }
            let choice = found.clone();
            let chosen = self.ask(|answer| Modal::ImportStyles { name, styles: Rc::new(choice), answer }).await;
            if let Some(chosen) = chosen {
                self.put_or_ask(Script, chosen.into_iter().map(|at| found[at].clone()).collect()).await;
            }
        });
    }

    /// Makes a storage of a `.sty` file, or of each that Aegisub has.
    fn import_storage(self, of_aegisub: bool) {
        work::start(async move {
            let found = if of_aegisub {
                files::aegisubs_styles().await
            } else {
                let opened = files::open(vec![(t!("styles.sty"), vec!["sty"]), (t!("file.any"), vec![])]).await;
                opened.map(|opened| {
                    let name = |name: &str| name.rsplit_once('.').map_or(name, |(name, _)| name).to_owned();
                    opened.map(|file| (name(&file.name), file.bytes)).into_iter().collect()
                })
            };
            let found = match found {
                Ok(found) if found.is_empty() && of_aegisub => return self.status.set(Status::NoStyles),
                Ok(found) => found,
                Err(error) => return self.status.set(Status::Failed(Why::Said(error))),
            };
            let mut count = 0;
            for (name, bytes) in found {
                let new = styles::read(&decoded(&bytes));
                // Once is enough.
                let is_there = self.styling.storages.with_untracked(|storages| {
                    let same = |one: &Storage| styles::is_same(&one.name, &name) && *one.styles == new;
                    storages.iter().any(same)
                });
                if !new.is_empty() {
                    count += new.len();
                    if !is_there {
                        self.styling.add_storage(&name, new);
                    }
                }
            }
            self.status.set(if count == 0 { Status::NoStyles } else { Status::StylesRead(count) });
        });
    }

    fn export_storage(self) {
        let name = untracked(|| self.styling.storages.with(|all| all[self.styling.at()].name.clone()));
        let text = styles::write(&self.styling.now(Stored));
        work::start(async move {
            let safe = name.replace(['<', '>', ':', '"', '/', '\\', '|', '?', '*'], "_");
            let kinds = vec![(t!("styles.sty"), vec!["sty"])];
            let written = match files::ask_where(format!("{safe}.sty"), None, kinds).await {
                Ok(Some((name, place))) => files::write(&name, place, text).await.map(|()| name),
                Ok(None) => return,
                Err(error) => Err(error),
            };
            self.status.set(match written {
                Ok(name) => Status::Saved(name),
                Err(error) => Status::Failed(Why::Said(error)),
            });
        });
    }

    fn delete_storage(self) {
        work::start(async move {
            let name = untracked(|| self.styling.storages.with(|all| all[self.styling.at()].name.clone()));
            let gone = name.clone();
            if self.ask(|answer| Modal::AskStyles(Ask::DeleteStorage(name), answer)).await == Some(true) {
                self.styling.storages.update(|storages| storages.retain(|one| one.name != gone));
                self.styling.storage.set(self.styling.storages.with_untracked(|storages| storages[0].name.clone()));
                self.styling.keep();
            }
        });
    }
}

fn decoded(bytes: &[u8]) -> String {
    match charset::detect(bytes) {
        Some(found) => charset::decode(bytes, found.charset).text.into_owned(),
        None => String::new(),
    }
}

// --- The dialogs ---

/// The name of a new storage.
pub fn new_storage(editor: Editor) -> impl IntoElement {
    let styling = editor.styling;
    let name = signal(String::new());
    let is_there =
        move || styling.storages.with(|all| all.iter().any(|one| styles::is_same(&one.name, name.get().trim())));
    let input = one_line(|| t!("styles.storage_name"))
        .value(move || name.get())
        .on_change(move |text: &str| name.set(text.to_owned()))
        .auto_focus(true);
    let warning = label(|| t!("styles.storage_there")).text_color(ERROR);
    let contents = view()
        .gap(px(8.0))
        .child(label(|| t!("styles.storage_name")))
        .child(field().child(input))
        .child(view().min_h(px(16.0)).child(when(is_there, move || warning.clone())));
    let ok = move || {
        let wanted = name.with_untracked(|name| name.trim().to_owned());
        if !wanted.is_empty() && !untracked(is_there) {
            styling.add_storage(&wanted, Vec::new());
            editor.modal.set(None);
        }
    };
    frame(editor, || t!("styles.new_storage"), 340.0, contents, (|| t!("dialog.ok"), ok), vec![cancel(editor)])
}

pub fn ask(editor: Editor, ask: Ask, answer: Answer<bool>) -> impl IntoElement {
    let (title, ok): (Say, Say) = match ask {
        Ask::DeleteStorage(_) | Ask::DeleteStored(_) => (|| t!("styles.delete_title"), || t!("styles.delete")),
        Ask::Sort => (|| t!("styles.sort"), || t!("styles.sort_ok")),
        Ask::Overwrite(_) => (|| t!("styles.there_title"), || t!("styles.overwrite")),
    };
    let is_overwrite = matches!(ask, Ask::Overwrite(_));
    let says = move || match &ask {
        Ask::DeleteStorage(name) => t!("styles.delete_storage_ask", name = name),
        Ask::DeleteStored(count) => t!("styles.delete_ask", count = *count),
        Ask::Sort => t!("styles.sort_ask"),
        Ask::Overwrite(names) => t!("styles.there", names = names.join(", ")),
    };
    let give = move |all: bool| {
        let answer = answer.clone();
        move || {
            answer.give(all);
            editor.modal.set(None);
        }
    };
    let mut others = Vec::new();
    if is_overwrite {
        others.push(((|| t!("styles.keep_there")) as Say, Box::new(give(false)) as Box<dyn Fn()>));
    }
    others.push(cancel(editor));
    frame(editor, title, 420.0, label(says), (ok, give(true)), others)
}

/// The styles of another script, to choose from.
pub fn import(editor: Editor, name: String, styles: Rc<Vec<Style>>, answer: Answer<Vec<usize>>) -> impl IntoElement {
    let chosen = signal(vec![true; styles.len()]);
    let mut rows = view().gap(px(6.0)).p(px(6.0));
    for (at, style) in styles.iter().enumerate() {
        let name = style.name.clone();
        let set = move |on| chosen.update(|chosen| chosen[at] = on);
        rows = rows.child(tick(move || name.clone(), move || chosen.with(|chosen| chosen[at]), set));
    }
    let all = move |on: bool| move || chosen.update(|chosen| chosen.fill(on));
    let contents = view()
        .gap(px(8.0))
        .child(label(move || t!("styles.choose", name = name.clone())))
        .child(
            view()
                .border_1()
                .border_color(FIELD_LINE)
                .bg(PAPER)
                .max_h(px(260.0))
                .child(scroll().flex_shrink(1.0).flex_grow(0.0).child(rows)),
        )
        .child(
            view()
                .flex_row()
                .gap(px(6.0))
                .child(crate::dialogs::button(editor, small_button(|| t!("styles.all"), || true, all(true))))
                .child(crate::dialogs::button(editor, small_button(|| t!("styles.none"), || true, all(false)))),
        );
    let ok = move || {
        let each = chosen.with_untracked(|chosen| (0..chosen.len()).filter(|&at| chosen[at]).collect());
        answer.give(each);
        editor.modal.set(None);
    };
    frame(editor, || t!("styles.import"), 380.0, contents, (|| t!("dialog.ok"), ok), vec![cancel(editor)])
}

// --- The panel ---

type Do = fn(Editor, List);

/// A list to choose from with the pointer or the keyboard, one or several.
fn list_of(editor: Editor, of: List, name: fn() -> String) -> impl IntoElement {
    let styling = editor.styling;
    let (chosen, this) = (styling.chosen(of), styling.places[of as usize]);
    let count = computed(move || styling.of(of).len());
    let has_keyboard = signal(false);
    let (rows_view, height) = (element_ref(), signal(px(0.0)));
    let offset = signal(px(0.0));
    let row_height = px(21.0);
    effect(move || {
        let top = row_height * chosen.with(Selection::active).min(count.get().saturating_sub(1)) as f32;
        let (offset, height) = (offset.get_untracked(), height.get());
        if top < offset {
            rows_view.scroll_to_offset(top, false);
        } else if height > px(0.0) && top + row_height > offset + height {
            rows_view.scroll_to_offset(top + row_height - height, false);
        }
    });
    let name_at = move |at: usize| styling.of(of).get(at).map(|style| style.name.clone()).unwrap_or_default();
    let rows = list(count, move |at| {
        let is_on = move || chosen.with(|chosen| chosen.contains(at.index()));
        view()
            .h(row_height)
            .px(px(6.0))
            .flex_row()
            .items_center()
            .bg(move || if is_on() { ROW_SELECTED } else { PAPER })
            .role(AccessibilityRole::Option)
            .focusable(false)
            .label(move || SharedString::from(name_at(at.index())))
            .accessibility_state(move || AccessibilityState { selected: is_on(), ..AccessibilityState::default() })
            .on_press(move |event: &PressEvent| {
                this.focus();
                chosen.update(|chosen| press(chosen, at.index(), event.modifiers));
                if event.clicks == 2 {
                    editor.edit_chosen(of);
                }
            })
            .child(text(move || name_at(at.index())).text_size(px(12.0)).text_color(TEXT).truncate())
    })
    .element_ref(&rows_view)
    .estimated_item_size(row_height)
    .on_layout(move |bounds: &Bounds<Points>| height.set(bounds.size.height))
    .on_scroll(move |event: &ScrollEvent| offset.set(event.offset.y))
    .flex_1();
    let moves = ["up", "down", "pageup", "pagedown", "home", "end"];
    let moves = moves.iter().flat_map(|key| ["", "shift+", "ctrl+"].map(|held| format!("{held}{key}")));
    let keys = moves.chain(["enter".to_owned()]).filter_map(|key| Keystroke::parse(&key, os()).ok());
    // These are the grid's otherwise.
    effect(move || {
        if !has_keyboard.get() {
            return;
        }
        let ways: [(&str, Do); 4] = [
            ("mod+a", |editor, of| {
                let count = editor.styling.now(of).len();
                editor.styling.chosen(of).update(|chosen| chosen.select_all(count));
            }),
            ("mod+c", Editor::copy_as_text),
            ("mod+v", Editor::paste_styles),
            ("delete", Editor::delete_styles),
        ];
        for (key, run) in ways {
            let options = KeyOptions { when: When::Always, over_focused: true.into(), ..KeyOptions::default() };
            on_key_with(key, options, move |_| run(editor, of));
        }
    });
    view()
        .element_ref(&this)
        .focusable(true)
        .capture_keys(KeyCapture::keys(keys))
        .on_focus(move || {
            has_keyboard.set(true);
            editor.tools.back.set(Some(this));
        })
        .on_blur(move || has_keyboard.set(false))
        .on_key_down(move |event: &KeyEvent| {
            let (count, row) = (count.get_untracked(), chosen.with_untracked(Selection::active));
            let to = match event.key.as_str() {
                "ArrowUp" => row.saturating_sub(1),
                "ArrowDown" => row + 1,
                "PageUp" => row.saturating_sub(5),
                "PageDown" => row + 5,
                "Home" => 0,
                "End" => count,
                "Enter" => return editor.edit_chosen(of),
                _ => return,
            };
            chosen.update(|chosen| go(chosen, to.min(count.saturating_sub(1)), event.modifiers));
        })
        .role(AccessibilityRole::Listbox)
        .label(name)
        .accessibility_value(move || AccessibilityValue {
            text: Some(styling.rows(of).into_iter().flatten().map(name_at).collect::<Vec<_>>().join(", ").into()),
            ..AccessibilityValue::default()
        })
        .flex_1()
        .min_w(px(0.0))
        .h(px(136.0))
        .border_1()
        .border_color(move || if has_keyboard.get() { ACCENT } else { FIELD_LINE })
        .bg(PAPER)
        .child(rows)
}

fn buttons() -> View {
    view().flex_row().flex_wrap().gap(px(5.0))
}

/// A list, what moves its styles, and what is done to them.
fn part(editor: Editor, of: List, name: fn() -> String, across: fn() -> String) -> View {
    let styling = editor.styling;
    let count = move || styling.of(of).len();
    let can_move = move |how: Move| match &styling.rows(of)[..] {
        [rows] => how.order(count(), rows).is_some(),
        _ => false,
    };
    let one = move || styling.one(of).is_some();
    let any = move || !styling.rows(of).is_empty();
    let mut order = view().gap(px(1.0));
    let ways: [(Move, Icon, Say); 4] = [
        (Move::Up, Icon::ArrowUp, || t!("styles.up")),
        (Move::Down, Icon::ArrowDown, || t!("styles.down")),
        (Move::Top, Icon::ToTop, || t!("styles.top")),
        (Move::Bottom, Icon::ToBottom, || t!("styles.bottom")),
    ];
    for (how, shown, name) in ways {
        order =
            order.child(icon_button(move || shown, name, move || can_move(how), move || editor.move_styles(of, how)));
    }
    order = order.child(icon_button(
        || Icon::SortName,
        || t!("styles.sort"),
        move || count() > 1,
        move || editor.sort_styles(of),
    ));
    view()
        .gap(px(5.0))
        .child(view().flex_row().gap(px(4.0)).child(list_of(editor, of, name)).child(order))
        .child(buttons().child(small_button(across, any, move || editor.copy_across(of))))
        .child(
            buttons()
                .child(small_button(|| t!("styles.new"), || true, move || editor.new_style(of)))
                .child(small_button(|| t!("styles.edit"), one, move || editor.edit_chosen(of)))
                .child(small_button(|| t!("styles.copy"), one, move || editor.copy_style(of)))
                .child(small_button(|| t!("styles.delete"), any, move || editor.delete_styles(of))),
        )
}

pub fn panel(editor: Editor) -> AnyElement {
    let styling = editor.styling;
    styling.open();
    // The script may say which storage it was made with.
    let theirs = editor.with_document_now(|document| {
        document.value("Aegisub Project Garbage", "Last Style Storage").map(str::to_owned)
    });
    if let Some(theirs) = theirs
        && styling.storages.with_untracked(|all| all.iter().any(|one| styles::is_same(&one.name, &theirs)))
    {
        styling.storage.set(theirs);
    }
    // The script's list goes to the style of the active line.
    let of_line = computed(move || editor.active_line().map(|(_, line)| line.style.to_string()));
    effect(move || {
        if let Some(name) = of_line.get() {
            untracked(|| styling.choose(Script, &[name]));
        }
    });

    // The keyboard starts in it, after the panel has taken it.
    spawn(async move {
        timer(Duration::from_millis(40)).await;
        if editor.modal.with_untracked(Option::is_none) {
            styling.places[Script as usize].focus();
        }
    });

    let several = move || styling.storages.with(|all| all.len() > 1);
    let names =
        move || styling.storages.with(|all| all.iter().map(|one| (one.name.clone(), one.name.clone())).collect());
    let shown =
        move || styling.storages.with(|all| all.get(styling.at()).map(|one| one.name.clone()).unwrap_or_default());
    let choose = move |name: &str| {
        styling.storage.set(name.to_owned());
        styling.chosen(Stored).set(Selection::at(0));
    };
    let mut storages = view()
        .flex_row()
        .items_center()
        .gap(px(2.0))
        .child(choice(names, shown, || t!("styles.storages"), px(150.0), choose))
        .child(view().w(px(2.0)))
        .child(icon_button(
            || Icon::Longer,
            || t!("styles.new_storage"),
            || true,
            move || editor.modal.set(Some(Modal::NewStorage)),
        ))
        .child(icon_button(|| Icon::Delete, || t!("styles.delete_storage"), several, move || editor.delete_storage()))
        .child(icon_button(|| Icon::Open, || t!("styles.open_sty"), || true, move || editor.import_storage(false)))
        .child(icon_button(|| Icon::Save, || t!("styles.save_sty"), || true, move || editor.export_storage()));
    if HAVE_PLACES {
        storages = storages.child(icon_button(
            || Icon::Import,
            || t!("styles.from_aegisub"),
            || true,
            move || editor.import_storage(true),
        ));
    }
    let import = small_button(|| t!("styles.import"), || true, move || editor.import_styles());
    let contents = view()
        .gap(px(10.0))
        .child(group(|| t!("styles.storages"), storages))
        .child(part(editor, Stored, || t!("styles.stored"), || t!("styles.to_script")))
        .child(
            group(
                || t!("styles.of_script"),
                part(editor, Script, || t!("styles.of_script"), || t!("styles.to_storage")),
            )
            .pt(px(8.0))
            .border_t_1()
            .border_color(LINE),
        )
        .child(buttons().child(import));
    Panel {
        title: Box::new(|| t!("command.styles")),
        dock: Dock::Right,
        width: 316.0,
        more: None,
        contents: contents.into_element(),
        first: None,
        enter: None,
        actions: vec![Action::new(|| t!("dialog.close"), move || editor.close_tool())],
    }
    .show(editor)
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;

    #[test]
    fn text_of_any_charset_has_its_styles() {
        let row = Style { name: "ชื่อ".to_owned(), ..Style::default() }.row();
        for bytes in [row.clone().into_bytes(), format!("\u{feff}{row}").into_bytes()] {
            assert_eq!(styles::read(&decoded(&bytes))[0].name, "ชื่อ");
        }
        assert_eq!(decoded(b""), "");
    }
}
