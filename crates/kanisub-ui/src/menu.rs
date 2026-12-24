//! The menu bar and the toolbar.
//!
//! The menu bar is drawn by the app rather than by Windows: the system's own
//! has no dark version, nsh's GPUI target has none to give, and a browser
//! tab has none either. One bar serves all three.

use nsh_base::{menu, menu_item, menu_separator, submenu};
use nsh_core::prelude::*;

use crate::{
    command::Command::{self, *},
    editor::Editor,
    icons::{Icon, icon},
    settings::{LANGUAGES, Settings, choose_language, language},
    theme::{self, *},
    widgets::{divider, icon_button, popup},
};

/// The menus, a `None` for a line between groups.
const FILE: &[Option<Command>] = &[Some(New), Some(Open), Some(Save), Some(SaveAs), None, Some(Quit)];
const EDIT: &[Option<Command>] =
    &[Some(Undo), Some(Redo), None, Some(Cut), Some(Copy), Some(Paste), Some(SelectAll), None, Some(Find)];
const SUBTITLE: &[Option<Command>] =
    &[Some(Insert), Some(Duplicate), Some(Delete), None, Some(PreviousLine), Some(NextLine)];
const TIMING: &[Option<Command>] = &[Some(Shift)];
const VIDEO_MENU: &[Option<Command>] = &[Some(PlayPause), Some(PlayLine), None, Some(ToStart), Some(ToEnd)];
const TOOLS: &[Option<Command>] = &[Some(Preferences)];
const HELP: &[Option<Command>] = &[Some(About)];

const TOOLBAR: &[Option<Command>] = &[
    Some(New),
    Some(Open),
    Some(Save),
    None,
    Some(Undo),
    Some(Redo),
    None,
    Some(Insert),
    Some(Duplicate),
    Some(Delete),
    None,
    Some(Shift),
    Some(Find),
    None,
    Some(Preferences),
];

/// The inside of an item: what is before the label, the label, the keys.
fn line(before: AnyElement, label: impl IntoReactive<SharedString>, after: AnyElement, enabled: Memo<bool>) -> View {
    view()
        .h(px(24.0))
        .px(px(8.0))
        .gap(px(8.0))
        .flex_row()
        .items_center()
        .text_color(move || if enabled.get() { TEXT } else { DISABLED })
        .child(view().size(px(16.0)).child(before))
        .child(text(label).text_size(px(12.0)).flex_1().mr(px(24.0)))
        .child(after)
}

fn item(editor: Editor, command: Command) -> impl IntoElement {
    let enabled = computed(move || command.enabled(editor));
    let before = command.icon().map_or_else(|| view().into_element(), |i| icon(i).into_element());
    let keys = text(command.keys().unwrap_or_default()).text_size(SMALL).text_color(FAINT).into_element();
    menu_item()
        .disabled(move || !enabled.get())
        .on_select(move || command.run(editor))
        .focus(|s| s.bg(HOVER))
        .child(line(before, move || command.label(), keys, enabled))
}

/// An item of a group only one of which is chosen.
fn option(
    label: impl IntoReactive<SharedString>,
    chosen: impl Fn() -> bool + Clone + 'static,
    choose: impl Fn() + 'static,
) -> impl IntoElement {
    let always = computed(|| true);
    let mark = when(chosen.clone(), || icon(Icon::Check)).into_element();
    menu_item().checked(move || Some(chosen())).on_select(choose).focus(|s| s.bg(HOVER)).child(line(
        mark,
        label,
        view().into_element(),
        always,
    ))
}

fn separator() -> impl IntoElement {
    menu_separator().h(px(1.0)).my(px(3.0)).bg(LINE)
}

fn title(label: impl IntoReactive<SharedString>) -> View {
    view()
        .h(px(20.0))
        .px(px(7.0))
        .items_center()
        .justify_center()
        .rounded(px(3.0))
        .hover(|s| s.bg(HOVER))
        .child(text(label).text_size(px(12.0)).text_color(TEXT))
}

fn commands(
    editor: Editor,
    label: impl IntoReactive<SharedString>,
    items: &'static [Option<Command>],
) -> impl IntoElement {
    let mut menu = menu().popup_style(|s| popup(s).min_w(px(230.0))).trigger(title(label));
    for command in items {
        menu = match command {
            Some(command) => menu.child(item(editor, *command)),
            None => menu.child(separator()),
        };
    }
    menu
}

fn nested(label: impl IntoReactive<SharedString>) -> View {
    let next = view().text_color(FAINT).child(text("›").text_size(px(14.0))).into_element();
    line(view().into_element(), label, next, computed(|| true)).hover(|s| s.bg(HOVER))
}

fn view_menu(settings: Settings) -> impl IntoElement {
    let mut themes = submenu().trigger(nested(move || t!("menu.theme")));
    for (theme, _) in Theme::ALL {
        let label = move || match theme {
            Theme::System => t!("theme.system"),
            Theme::Light => t!("theme.light"),
            Theme::Dark => t!("theme.dark"),
        };
        themes =
            themes.child(option(label, move || settings.theme.get() == theme, move || settings.choose_theme(theme)));
    }
    let mut languages = submenu().trigger(nested(move || t!("menu.language")));
    for (tag, name) in LANGUAGES {
        languages = languages.child(option(name.to_owned(), move || language() == tag, move || choose_language(tag)));
    }
    menu()
        .popup_style(|s| popup(s).min_w(px(200.0)))
        .trigger(title(move || t!("menu.view")))
        .child(themes)
        .child(languages)
}

pub fn menu_bar(editor: Editor, settings: Settings) -> impl IntoElement {
    view()
        .h(px(22.0))
        .flex_none()
        .flex_row()
        .items_center()
        .px(px(2.0))
        .bg(theme::WINDOW)
        .child(commands(editor, move || t!("menu.file"), FILE))
        .child(commands(editor, move || t!("menu.edit"), EDIT))
        .child(commands(editor, move || t!("menu.subtitle"), SUBTITLE))
        .child(commands(editor, move || t!("menu.timing"), TIMING))
        .child(commands(editor, move || t!("menu.video"), VIDEO_MENU))
        .child(view_menu(settings))
        .child(commands(editor, move || t!("menu.tools"), TOOLS))
        .child(commands(editor, move || t!("menu.help"), HELP))
}

pub fn toolbar(editor: Editor) -> impl IntoElement {
    let mut bar = view()
        .h(px(27.0))
        .flex_none()
        .flex_row()
        .items_center()
        .px(px(3.0))
        .gap(px(1.0))
        .bg(theme::WINDOW)
        .border_b_1()
        .border_color(LINE);
    for command in TOOLBAR {
        bar = match command {
            Some(command) => {
                let command = *command;
                let label = move || match command.keys() {
                    Some(keys) => format!("{} ({keys})", command.label()),
                    None => command.label(),
                };
                bar.child(icon_button(
                    move || command.icon().unwrap_or(Icon::Settings),
                    label,
                    move || command.enabled(editor),
                    move || command.run(editor),
                ))
            }
            None => bar.child(divider()),
        };
    }
    bar
}
