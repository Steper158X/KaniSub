//! What the window shows of AI programs: the proposal for the line being
//! translated, the sign that one is connected, and what to enter in it.

use std::time::Duration;

use kanisub_core::{
    Line, Proposals,
    proposals::{Fault, faults, original},
};
use nsh_base::{TooltipEvent, button, tooltip};
use nsh_core::prelude::*;

use super::{
    Review,
    apps::{App, Piece},
};
use crate::{
    command::{Command, with_keys},
    dialogs::{self, label},
    edit_box::{coloured, script_text},
    editor::Editor,
    icons::{Icon, icon},
    platform::{self, clipboard},
    settings::kept,
    theme::*,
    wide,
    widgets::{choice, hint, icon_button_with, named_button},
};

/// The word at a proposal in the grid. One for another original says so.
pub fn badge(is_old: impl Fn() -> bool + 'static) -> impl IntoElement {
    let is_old = computed(is_old);
    let colour = move || if is_old.get() { ERROR } else { ACCENT };
    view().flex_none().mx(px(3.0)).px(px(4.0)).rounded(px(3.0)).border_1().border_color(colour).child(
        text(move || if is_old.get() { t!("proposal.badge_old") } else { t!("proposal.badge") })
            .text_size(px(10.0))
            .line_height(px(13.0))
            .text_color(colour)
            .whitespace_nowrap(),
    )
}

/// What the box shows of the proposal for the active line.
#[derive(Clone, PartialEq)]
struct Shown {
    text: String,
    by: String,
    wrong: Vec<String>,
    /// The line as it would be.
    line: (usize, Line),
}

fn wrong(fault: Fault) -> String {
    match fault {
        Fault::TagsLost(tags) => t!("proposal.tags_lost", tags = tags.join(" ")),
        Fault::TagsAdded(tags) => t!("proposal.tags_added", tags = tags.join(" ")),
        Fault::TooFast { cps, .. } => t!("proposal.too_fast", cps = cps),
    }
}

fn shown(editor: Editor) -> Option<Shown> {
    let row = editor.active();
    editor.programs.proposals.with(|all| {
        if all.is_none() {
            return None;
        }
        editor.with_document(|d| {
            let (proposal, line, span) = (all.at(d, row)?, d.line(row)?, d.span(row)?);
            let mut said = Vec::new();
            if Proposals::is_old(proposal, d, row) {
                said.push(t!("proposal.old"));
            }
            said.extend(faults(&original(d, line), &proposal.text, span, editor.pace()).into_iter().map(wrong));
            let line = Line { text: proposal.text.clone(), ..line.clone() };
            Some(Shown { text: proposal.text.to_string(), by: proposal.by.to_string(), wrong: said, line: (row, line) })
        })
    })
}

/// The proposal for the line being translated, between its original and its
/// translation.
pub fn proposal_box(editor: Editor) -> impl IntoElement {
    let one = computed(move || shown(editor));
    let is_wide = editor.wide.watch(move || one.with(|one| one.as_ref().map(|one| one.line.clone())));
    let text_of = move || one.with(|one| one.as_ref().map_or_else(String::new, |one| one.text.clone()));
    let by = move || one.with(|one| t!("proposal.by", name = one.as_ref().map_or("", |one| &*one.by)));
    let wrong = move || one.with(|one| one.as_ref().map_or_else(String::new, |one| one.wrong.join(" · ")));
    let press = move |review: Review| {
        let command = Command::Review(review);
        move || {
            command.run(editor);
            editor.focus(crate::editor::Place::Text);
        }
    };
    let named = move |review: Review| {
        let command = Command::Review(review);
        move || with_keys(command.label(), command.keys_in_translation(editor))
    };
    let small = move |review: Review, word: fn() -> String| {
        let tip = named(review);
        named_button(word, tip, || true, press(review))
    };
    when(
        move || one.with(Option::is_some),
        move || {
            view()
                .flex_none()
                .mx(px(3.0))
                .mt(px(3.0))
                .border_1()
                .border_color(ACCENT)
                .rounded(px(3.0))
                .bg(WINDOW)
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap(px(6.0))
                        .px(px(6.0))
                        .pt(px(3.0))
                        .child(text(by).text_size(SMALL).text_color(ACCENT).font_weight(FontWeight::BOLD).flex_none())
                        .child(
                            text(wrong)
                                .text_size(SMALL)
                                .text_color(ERROR)
                                .flex_1()
                                .min_w(px(0.0))
                                .truncate()
                                .whitespace_nowrap(),
                        )
                        .child(when(move || is_wide.get(), wide::badge))
                        .child(small(Review::TakeNext, || t!("proposal.short_take_next")))
                        .child(small(Review::Take, || t!("proposal.short_take")))
                        .child(small(Review::Change, || t!("proposal.short_change")))
                        .child(small(Review::ThrowAway, || t!("proposal.short_throw_away"))),
                )
                .child(
                    view().h(px(44.0)).child(
                        script_text(editor.settings)
                            .value(move || Some(SharedString::from(text_of())))
                            .decorations(move || coloured(editor.settings, &text_of(), false))
                            .read_only(true)
                            .accessibility_label(|| Some(SharedString::from(t!("proposal.field"))))
                            .flex_1(),
                    ),
                )
        },
    )
}

/// While an AI program is connected: that it is, and a press that ends it.
pub fn sign(editor: Editor) -> impl IntoElement {
    let programs = editor.connection;
    let names = move || {
        let mut names = programs.here.with(|here| here.iter().map(|(_, name)| name.clone()).collect::<Vec<_>>());
        names.dedup();
        names.join(", ")
    };
    let says = move || t!("programs.end", name = names());
    when(
        move || programs.here.with(|here| !here.is_empty()),
        move || {
            button()
                .accessibility_label(move || Some(SharedString::from(says())))
                .tooltip(hint(says))
                .on_press(move || programs.end(editor))
                .h(px(19.0))
                .flex_none()
                .flex_row()
                .items_center()
                .gap(px(4.0))
                .mx(px(8.0))
                .px(px(6.0))
                .rounded(px(3.0))
                .border_1()
                .border_color(ACCENT)
                .hover(|s| s.bg(HOVER))
                .active(|s| s.bg(PRESSED))
                .focus_visible(|s| s.border_color(TEXT))
                .text_color(ACCENT)
                .child(icon(Icon::Program))
                .child(text(|| t!("programs.connected")).text_size(SMALL).text_color(ACCENT).whitespace_nowrap())
        },
    )
}

/// What has to be entered in the AI app that is chosen, ready to be copied.
/// Nothing while none may connect.
pub fn setup(editor: Editor) -> impl IntoElement {
    let app = kept("ai_app", App::ClaudeCode);
    let Some(program) = platform::programs::program() else { return view() };
    let note = |says: fn() -> String| label(says).text_size(SMALL).text_color(FAINT);
    let apps = || App::ALL.map(|(app, name)| (name.to_owned(), app.name())).into();
    let choose = move |name: &str| {
        if let Ok(next) = name.parse() {
            app.set(next);
        }
    };
    let chosen = move || {
        view()
            .gap(px(8.0))
            .mt(px(8.0))
            .child(
                view()
                    .flex_row()
                    .items_center()
                    .gap(px(12.0))
                    .child(label(|| t!("programs.app")).flex_1().min_w(px(0.0)))
                    .child(choice(apps, move || app.get().to_string(), || t!("programs.app"), px(190.0), choose))
                    // Below the switch, which has a way back there.
                    .child(view().size(FIELD).flex_none().ml(px(-6.0))),
            )
            .child({
                let program = program.clone();
                dynamic(move || {
                    let app = app.get();
                    let all = view().gap(px(7.0)).child(label(move || app.how()));
                    let all =
                        app.pieces(&program).into_iter().fold(all, |all, piece| all.child(to_copy(editor, piece)));
                    if app.has_file() { all.child(note(|| t!("programs.file_has_more"))) } else { all }
                })
            })
            .child(note(|| t!("programs.where_proposals")).mt(px(6.0)))
            .child(note(|| t!("programs.not_in_browser")))
    };
    view().child(when(move || editor.connection.may.get(), chosen))
}

/// Text in letters of one width, with a button in its corner that copies it.
fn to_copy(editor: Editor, piece: Piece) -> impl IntoElement {
    let Piece { name, text: what } = piece;
    let is_copied = signal(false);
    let copied = what.clone();
    let copy = move || {
        clipboard::write(copied.clone());
        is_copied.set(true);
        spawn(async move {
            timer(Duration::from_secs(2)).await;
            is_copied.set(false);
        });
    };
    let word = move || if is_copied.get() { t!("programs.copied") } else { t!("programs.copy") };
    let shown = move || if is_copied.get() { Icon::Check } else { Icon::Copy };
    // A press hides a tooltip. This one stays to say that it is done.
    let is_wanted = signal(false);
    let tip = tooltip()
        .open(move || Some(is_wanted.get() || is_copied.get()))
        .on_open_change(move |event: &TooltipEvent| {
            if let TooltipEvent::OpenChange(open, _) = event {
                is_wanted.set(*open);
            }
        })
        .child(hint(word));
    let button = dialogs::button(editor, icon_button_with(tip, shown, word, || true, copy));
    // In the middle of a single line, and as far from the top beside more.
    let corner = view().flex_none().max_h(px(30.0)).justify_center().mr(px(3.0)).child(button);
    let letters = text(move || what.clone()).text_size(SMALL).text_color(TEXT).font_family("Consolas, monospace");
    let paper = view().flex_row().border_1().border_color(LINE).rounded(px(2.0)).bg(PAPER);
    let paper = paper.child(view().flex_1().min_w(px(0.0)).p(px(7.0)).child(letters)).child(corner);
    let all = view().gap(px(3.0));
    match name {
        Some(name) => all.child(label(move || t!(name)).text_size(SMALL).text_color(FAINT)).child(paper),
        None => all.child(paper),
    }
}
