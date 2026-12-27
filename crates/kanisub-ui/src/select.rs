//! Choosing lines by what is in them.

use std::sync::Arc;

use kanisub_core::{
    Document, Selection,
    search::{self, Choose, Finder, Kinds, Query, Way},
};
use nsh_core::prelude::*;

use crate::{
    editor::{Editor, Status},
    find::{Recent, mistake, part, recent_field, wrong},
    settings::{Settings, kept},
    tool::{self, Action, Dock, Panel, choices, group, one, switch},
    widgets,
};

/// Which lines to choose, kept while the panel is closed.
#[derive(Clone, Copy, PartialEq)]
pub struct Choosing {
    text: Signal<String>,
    recent: Recent,
    /// 1 for the lines that do not match.
    lacks: Signal<usize>,
    match_case: Signal<bool>,
    way: Signal<usize>,
    part: Signal<usize>,
    dialogues: Signal<bool>,
    comments: Signal<bool>,
    action: Signal<usize>,
}

const WAYS: [Way; 3] = [Way::Exact, Way::Contains, Way::Regex];

impl Choosing {
    pub fn load(settings: Settings) -> Self {
        Choosing {
            text: *kept("select_text", String::new()),
            recent: Recent::load("select_recent", settings.recent_texts),
            lacks: *kept("select_lacks", 0),
            match_case: *kept("select_match_case", false),
            way: *kept("select_way", 1),
            part: *kept("select_part", 0),
            dialogues: *kept("select_dialogues", true),
            comments: *kept("select_comments", false),
            action: *kept("select_action", 0),
        }
    }
}

impl Editor {
    /// Chooses the lines as the panel says, and does `then` when that went
    /// well.
    fn choose_lines(self, then: impl FnOnce(Editor) + 'static) {
        let choosing = self.choosing;
        let query = untracked(|| Query {
            find: choosing.text.get(),
            part: part(choosing.part.get()),
            way: WAYS.get(choosing.way.get()).copied().unwrap_or_default(),
            match_case: choosing.match_case.get(),
            ..Query::default()
        });
        choosing.recent.add(&query.find);
        let finder = match Finder::new(query) {
            Ok(finder) => Arc::new(finder),
            Err(error) => return self.status.set(wrong(error)),
        };
        let kinds = untracked(|| Kinds { dialogues: choosing.dialogues.get(), comments: choosing.comments.get() });
        let has = choosing.lacks.get_untracked() == 0;
        let action = Choose::EACH.get(choosing.action.get_untracked()).copied().unwrap_or_default();
        let make = move |_: Editor| {
            let finder = finder.clone();
            move |document: &Document, selection: &Selection, goes_on: &dyn Fn() -> bool| {
                let rows = search::rows(document, &finder, kinds, has, goes_on)?;
                Ok(action.apply(selection, rows))
            }
        };
        self.look(make, move |editor, (selection, count)| {
            // There is always a line in the edit box, so one stays selected.
            if !selection.is_empty() {
                editor.select(|old| *old = selection);
            }
            editor.status.set(Status::Chosen(action, count));
            then(editor);
        });
    }
}

pub fn panel(editor: Editor) -> AnyElement {
    let choosing = editor.choosing;
    let pair = |a, b| choices().child(a).child(b);
    let ways: [fn() -> String; 3] = [|| t!("select.exact"), || t!("select.contains"), || t!("select.regex")];
    let mut way = view().gap(px(5.0));
    for (at, name) in ways.into_iter().enumerate() {
        way = way.child(one(name, choosing.way, at));
    }
    let names: [fn() -> String; 4] =
        [|| t!("select.set"), || t!("select.add"), || t!("select.remove"), || t!("select.keep")];
    let mut action = view().gap(px(5.0));
    for (at, name) in names.into_iter().enumerate() {
        action = action.child(one(name, choosing.action, at));
    }
    // One of them is always on: with neither nothing could be found.
    let kind = |name: fn() -> String, value: Signal<bool>, other: Signal<bool>| {
        let set = move |on: bool| {
            batch(|| {
                value.set(on);
                if !on {
                    other.set(true);
                }
            });
        };
        widgets::tick(name, move || value.get(), set)
    };
    let first = element_ref();
    let contents = view()
        .gap(px(10.0))
        .child(group(
            || t!("select.match"),
            pair(
                one(|| t!("select.has"), choosing.lacks, 0).into_element(),
                one(|| t!("select.lacks"), choosing.lacks, 1).into_element(),
            ),
        ))
        .child(recent_field(choosing.text, choosing.recent, || t!("select.text"), Some(&first)))
        .child(mistake(choosing.text, move || choosing.way.get() == 2))
        .child(switch(|| t!("find.match_case"), choosing.match_case))
        .child(way)
        .child(tool::parts(choosing.part))
        .child(group(
            || t!("select.kinds"),
            pair(
                kind(|| t!("select.dialogues"), choosing.dialogues, choosing.comments).into_element(),
                kind(|| t!("select.comments"), choosing.comments, choosing.dialogues).into_element(),
            ),
        ))
        .child(group(|| t!("select.action"), action));
    let ok = move || editor.choose_lines(|editor| editor.close_tool());
    Panel {
        title: Box::new(|| t!("command.select_lines")),
        dock: Dock::Right,
        width: 270.0,
        more: None,
        contents: contents.into_element(),
        fills: false,
        first: Some(first),
        enter: Some(Box::new(ok)),
        actions: vec![
            Action::new(|| t!("dialog.ok"), ok),
            Action::new(|| t!("dialog.apply"), move || editor.choose_lines(|_| {})),
            Action::new(|| t!("dialog.cancel"), move || editor.close_tool()),
        ],
    }
    .show(editor)
}
