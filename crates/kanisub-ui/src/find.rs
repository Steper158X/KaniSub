//! Finding and replacing, with a panel that stays open while the user goes on
//! working, and without it.

use std::{ops::Range, sync::Arc, time::Duration};

use kanisub_core::{
    Document, Edit, Selection,
    search::{self, Finder, Part, Query, Replaced, Template, Way, Wrong},
};
use nsh_base::{SelectEntry, SelectItem, select};
use nsh_core::{prelude::*, time};

use crate::{
    editor::{Caret, Editor, Status, Why},
    icons::{Icon, icon},
    platform::{settings as store, work},
    settings::{Kept, Settings, kept, once},
    theme::*,
    tool::{self, Action, Dock, Panel, Tool, choices, group, one, switch},
    widgets::{field, icon_button, one_line, popup},
};

/// How long looking may take. A browser stands still meanwhile.
const LIMIT: Duration = Duration::from_secs(if cfg!(target_arch = "wasm32") { 2 } else { 10 });

/// Texts used before, the last one first.
#[derive(Clone, Copy, PartialEq)]
pub struct Recent {
    key: &'static str,
    all: Signal<Vec<String>>,
    /// How many are kept.
    most: Kept<u32>,
}

impl Recent {
    pub fn load(key: &'static str, most: Kept<u32>) -> Self {
        once(key, || {
            let kept = store::read(key).and_then(|kept| serde_json::from_str(&kept).ok());
            Recent { key, all: signal(kept.unwrap_or_default()), most }
        })
    }

    pub fn add(&self, text: &str) {
        if text.is_empty() || self.all.with_untracked(|all| all.first().is_some_and(|first| first == text)) {
            return;
        }
        self.all.update(|all| {
            all.retain(|other| other != text);
            all.insert(0, text.to_owned());
            all.truncate(self.most.get_untracked() as usize);
        });
        store::write(self.key, serde_json::json!(self.all.get_untracked()).to_string());
    }

    fn last(&self) -> Option<String> {
        self.all.with_untracked(|all| all.first().cloned())
    }
}

/// What is looked for and how, kept while the panel is closed.
#[derive(Clone, Copy, PartialEq)]
pub struct Finding {
    pub find: Signal<String>,
    pub with: Signal<String>,
    /// The panel can replace too.
    pub replaces: Signal<bool>,
    pub at_bottom: Signal<bool>,
    match_case: Signal<bool>,
    regex: Signal<bool>,
    skip_comments: Signal<bool>,
    skip_tags: Signal<bool>,
    part: Signal<usize>,
    /// Which lines: 1 for the selected ones.
    limit: Signal<usize>,
    finds: Recent,
    withs: Recent,
    /// What was found last, for a field that does not show it as selected.
    found: Signal<Option<(u64, usize, Range<usize>)>>,
    is_busy: Signal<bool>,
}

impl Finding {
    pub fn load(settings: Settings) -> Self {
        Finding {
            find: once("find_text", || signal(String::new())),
            with: once("find_with", || signal(String::new())),
            replaces: once("find_replaces", || signal(true)),
            at_bottom: *kept("find_at_bottom", false),
            match_case: *kept("find_match_case", false),
            regex: *kept("find_regex", false),
            skip_comments: *kept("find_skip_comments", false),
            skip_tags: *kept("find_skip_tags", false),
            part: *kept("find_part", 0),
            limit: *kept("find_limit", 0),
            finds: Recent::load("find_recent", settings.recent_texts),
            withs: Recent::load("replace_recent", settings.recent_texts),
            found: signal(None),
            is_busy: signal(false),
        }
    }

    fn query(&self) -> Query {
        Query {
            find: self.find.get(),
            part: part(self.part.get()),
            way: if self.regex.get() { Way::Regex } else { Way::Contains },
            match_case: self.match_case.get(),
            skip_comments: self.skip_comments.get(),
            skip_tags: self.skip_tags.get(),
        }
    }
}

/// The part of a line at this place in the panels.
pub fn part(at: usize) -> Part {
    Part::EACH.get(at).copied().unwrap_or_default()
}

pub fn wrong(wrong: Wrong) -> Status {
    match wrong {
        Wrong::Pattern(error) => Status::BadPattern(error),
        Wrong::Slow => Status::TooSlow,
    }
}

/// What replacing one place comes to.
enum Step {
    Found(Option<(usize, Range<usize>)>),
    Changed { text: String, range: Range<usize>, next: Option<(usize, Range<usize>)> },
}

impl Editor {
    /// Runs a job on the document away from the interface, and `then` with
    /// what it gives. When the user went on meanwhile `make` makes another job
    /// of what is there now. Only one runs at a time.
    pub(crate) fn look<J, T>(self, make: impl Fn(Editor) -> J + 'static, then: impl FnOnce(Editor, T) + 'static)
    where
        J: FnOnce(&Document, &Selection, &dyn Fn() -> bool) -> Result<T, Wrong> + Send + 'static,
        T: Send + 'static,
    {
        let is_busy = self.finding.is_busy;
        if is_busy.get_untracked() {
            return;
        }
        is_busy.set(true);
        work::start(async move {
            let end = time::now() + LIMIT;
            loop {
                let before = (self.revision(), self.chosen());
                let (document, selection, job) = (self.document(), before.1.clone(), make(self));
                let done = work::run(move || job(&document, &selection, &|| time::now() < end)).await;
                let is_same = before == (self.revision(), self.chosen());
                match done {
                    Some(Ok(result)) if is_same => then(self, result),
                    Some(Ok(_)) if time::now() < end => continue,
                    Some(Ok(_)) => self.status.set(Status::TooSlow),
                    Some(Err(error)) => self.status.set(wrong(error)),
                    None => self.status.set(Status::Failed(Why::Command)),
                }
                break;
            }
            is_busy.set(false);
        });
    }

    /// What to look for. Without any text the panel asks for one.
    fn finder(&self) -> Option<Arc<Finder>> {
        let query = untracked(|| self.finding.query());
        if query.find.is_empty() {
            if self.tools.open.get_untracked() != Some(Tool::Find) {
                self.open_tool(Tool::Find);
            }
            return None;
        }
        self.finding.finds.add(&query.find);
        match Finder::new(query) {
            Ok(finder) => Some(Arc::new(finder)),
            Err(error) => {
                self.status.set(wrong(error));
                None
            }
        }
    }

    /// What is selected in the active line, also where the field does not show
    /// what was found.
    fn selected_or_found(&self) -> Range<usize> {
        let (row, revision) = (self.selection.with_untracked(Selection::active), self.revision());
        let found = self.finding.found.get_untracked().filter(|_| self.is_translating());
        found
            .filter(|(of, at, _)| (*of, *at) == (revision, row))
            .map_or_else(|| self.selected_text(), |(_, _, range)| range)
    }

    fn show_found(self, found: Option<(usize, Range<usize>)>) {
        let Some((row, range)) = found else { return self.status.set(Status::NotFound) };
        let stays = self.finding.limit.get_untracked() == 1;
        batch(|| {
            self.select(|selection| match stays && selection.len() > 1 {
                true => selection.activate(row),
                false => *selection = Selection::at(row),
            });
            if part(self.finding.part.get_untracked()) == Part::Text {
                self.set_caret(Caret::At(range.start, range.end));
                self.finding.found.set(Some((self.revision(), row, range)));
            }
            self.status.set(Status::Ready);
        });
    }

    pub fn find_next(self) {
        let Some(finder) = self.finder() else { return };
        let make = move |editor: Editor| {
            let (finder, at) = (finder.clone(), editor.selected_or_found().end);
            let within = editor.finding.limit.get_untracked() == 1;
            move |document: &Document, selection: &Selection, goes_on: &dyn Fn() -> bool| {
                search::next(document, &finder, (selection.active(), at), within.then_some(selection), goes_on)
            }
        };
        self.look(make, Editor::show_found);
    }

    /// Replaces what is selected when that is what is looked for, and goes to
    /// the next.
    pub fn replace_next(self) {
        let Some(finder) = self.finder() else { return };
        let with = self.finding.with.get_untracked();
        self.finding.withs.add(&with);
        let make = move |editor: Editor| {
            let (finder, selected) = (finder.clone(), editor.selected_or_found());
            let template = Template::new(&with, finder.query());
            let within = editor.finding.limit.get_untracked() == 1;
            move |document: &Document, selection: &Selection, goes_on: &dyn Fn() -> bool| {
                let (row, within) = (selection.active(), within.then_some(selection));
                let Some(line) = document.line(row) else { return Ok(Step::Found(None)) };
                match search::replace(line, selected.clone(), &finder, &template)? {
                    None => {
                        let next = search::next(document, &finder, (row, selected.start), within, goes_on)?;
                        Ok(Step::Found(next))
                    }
                    Some(Replaced::Show(range)) => Ok(Step::Found(Some((row, range)))),
                    Some(Replaced::Done(text, range)) => {
                        let mut document = document.clone();
                        document.update(row, |line| search::put(line, finder.query().part, text.clone()));
                        let next = search::next(&document, &finder, (row, range.end), within, goes_on)?;
                        Ok(Step::Changed { text, range, next })
                    }
                }
            }
        };
        self.look(make, |editor, step| match step {
            Step::Found(found) => editor.show_found(found),
            Step::Changed { text, range, next } => batch(|| {
                editor.seal();
                let row = editor.selection.with_untracked(Selection::active);
                let part = part(editor.finding.part.get_untracked());
                editor.edit(Edit::Lines, |document| document.update(row, |line| search::put(line, part, text)));
                editor.show_found(Some(next.unwrap_or((row, range))));
            }),
        });
    }

    pub fn replace_all(self) {
        let Some(finder) = self.finder() else { return };
        let with = self.finding.with.get_untracked();
        self.finding.withs.add(&with);
        let make = move |editor: Editor| {
            let (finder, template) = (finder.clone(), Template::new(&with, finder.query()));
            let within = editor.finding.limit.get_untracked() == 1;
            move |document: &Document, selection: &Selection, goes_on: &dyn Fn() -> bool| {
                let mut document = document.clone();
                let count =
                    search::replace_all(&mut document, &finder, &template, within.then_some(selection), goes_on)?;
                Ok((document, count))
            }
        };
        self.look(make, |editor, (document, count)| {
            if count > 0 {
                editor.replace(document);
            }
            editor.status.set(if count == 0 { Status::NotFound } else { Status::MatchesReplaced(count) });
        });
    }
}

/// A field for a text to look for, with those used before in a list.
pub fn recent_field(value: Signal<String>, recent: Recent, name: fn() -> String, first: Option<&ElementRef>) -> View {
    let mut input = one_line(name)
        .value(value)
        .on_change(move |text: &str| value.set(text.to_owned()))
        .auto_focus(first.is_some())
        .text_size(px(12.0));
    if let Some(first) = first {
        input = input.element_ref(first);
    }
    let list = select()
        .items(move || {
            recent
                .all
                .get()
                .into_iter()
                .take(recent.most.get() as usize)
                .map(|text| SelectItem::new(text.clone(), text))
                .collect::<Vec<_>>()
        })
        .value(|| None::<SharedString>)
        .on_change(move |next: &Option<SharedString>| {
            if let Some(next) = next {
                value.set(next.to_string());
            }
        })
        .accessibility_label(|| Some(SharedString::from(t!("find.recent"))))
        .popup_style(popup)
        .trigger(
            view()
                .w(px(18.0))
                .h_full()
                .items_center()
                .justify_center()
                .text_color(FAINT)
                .hover(|s| s.bg(HOVER))
                .child(icon(Icon::Down)),
        )
        .item_class("focus:bg-accent")
        .render_item(|item: &SelectEntry| {
            text(item.title.clone()).text_size(SMALL).text_color(TEXT).px(px(8.0)).py(px(4.0))
        });
    let has_any = move || recent.most.get() > 0 && recent.all.with(|all| !all.is_empty());
    let list = view().h_full().style_when(move || !has_any(), |s| s.hidden()).child(list);
    group(name, field().h(px(26.0)).child(input).child(list))
}

/// What is wrong with a regular expression, while it is typed.
pub fn mistake(find: Signal<String>, is_regex: impl Fn() -> bool + 'static) -> impl IntoElement {
    let error = computed(move || {
        let query = Query { find: find.get(), way: Way::Regex, ..Query::default() };
        is_regex().then(|| Finder::new(query).err()).flatten()
    });
    dynamic(move || {
        let Some(Wrong::Pattern(error)) = error.get() else { return None };
        Some(text(move || t!("find.bad_pattern", error = error)).text_size(SMALL).text_color(ERROR))
    })
}

pub fn panel(editor: Editor, dock: Dock) -> AnyElement {
    let finding = editor.finding;
    let replaces = finding.replaces.get();
    if finding.find.with_untracked(String::is_empty)
        && let Some(last) = finding.finds.last()
    {
        finding.find.set(last);
    }
    let is_right = dock == Dock::Right;
    let move_to = icon_button(
        move || if is_right { Icon::Bottom } else { Icon::Right },
        move || if is_right { t!("find.bottom") } else { t!("find.right") },
        || true,
        move || finding.at_bottom.set(is_right),
    );
    let first = element_ref();
    let mut fields =
        view().gap(px(8.0)).child(recent_field(finding.find, finding.finds, || t!("find.find"), Some(&first)));
    fields = fields.child(mistake(finding.find, move || finding.regex.get()));
    if replaces {
        fields = fields.child(recent_field(finding.with, finding.withs, || t!("find.with"), None));
    }
    let options = view()
        .gap(px(5.0))
        .child(switch(|| t!("find.match_case"), finding.match_case))
        .child(switch(|| t!("find.regex"), finding.regex))
        .child(switch(|| t!("find.skip_comments"), finding.skip_comments))
        .child(switch(|| t!("find.skip_tags"), finding.skip_tags));
    let limit = group(
        || t!("find.limit"),
        choices().child(one(|| t!("find.all_rows"), finding.limit, 0)).child(one(
            || t!("find.selected_rows"),
            finding.limit,
            1,
        )),
    );
    let part = tool::parts(finding.part);
    let contents = if is_right {
        view().gap(px(10.0)).child(fields).child(options).child(part).child(limit)
    } else {
        view()
            .flex_row()
            .gap(px(16.0))
            .child(fields.flex_1())
            .child(options.flex_none())
            .child(view().flex_none().w(px(230.0)).gap(px(10.0)).child(part).child(limit))
    };
    let mut actions = vec![Action::new(|| t!("find.next"), move || editor.find_next())];
    if replaces {
        actions.push(Action::new(|| t!("find.replace_next"), move || editor.replace_next()));
        actions.push(Action::new(|| t!("find.replace_all"), move || editor.replace_all()));
    }
    Panel {
        title: Box::new(move || if replaces { t!("command.find_replace") } else { t!("command.find") }),
        dock,
        width: 270.0,
        more: Some(move_to.into_element()),
        contents: contents.into_element(),
        fills: false,
        first: Some(first),
        enter: Some(Box::new(move || editor.find_next())),
        actions,
    }
    .show(editor)
}
