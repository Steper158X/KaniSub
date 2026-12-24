//! Dialogs. They are drawn in the window over everything else, never as a
//! window of their own, so they work the same in a browser tab.

use kanisub_core::{edit::Field, time};
use nsh_base::dialog;
use nsh_core::prelude::*;

use crate::{
    editor::{Editor, Losing, Modal},
    settings::{LANGUAGES, Settings, choose_language, language},
    theme::{self, *},
    widgets::{choice, field, one_of, text_button, text_field, tick},
};

/// What pasting over can change, in the order it is offered. The place says
/// which bit of the setting it is.
const FIELDS: [(Field, fn() -> String); 11] = [
    (Field::Comment, || t!("edit.comment")),
    (Field::Layer, || t!("sort.layer")),
    (Field::Start, || t!("sort.start")),
    (Field::End, || t!("sort.end")),
    (Field::Style, || t!("grid.style")),
    (Field::Actor, || t!("grid.actor")),
    (Field::MarginLeft, || t!("edit.margin_left")),
    (Field::MarginRight, || t!("edit.margin_right")),
    (Field::MarginVertical, || t!("edit.margin_vertical")),
    (Field::Effect, || t!("grid.effect")),
    (Field::Text, || t!("grid.text")),
];

/// A button beside a dialog's main one, and what it does.
type Choice = (fn() -> String, Box<dyn Fn()>);

/// A dialog's frame: title, contents that scroll when the window is too low
/// for them, buttons: `ok`, then the others. Escape closes it; Enter does
/// `ok`.
fn frame(
    editor: Editor,
    title: impl Fn() -> String + Clone + 'static,
    width: f32,
    contents: impl IntoElement,
    ok: (fn() -> String, impl Fn() + Clone + 'static),
    others: Vec<Choice>,
) -> impl IntoElement {
    let close = move || editor.modal.set(None);
    let (ok_label, ok) = ok;
    let enter = ok.clone();
    // Enter on a button presses that button; anywhere else it is `ok`.
    on_key_with("enter", KeyOptions { when: nsh_core::keymap::When::Always, ..KeyOptions::default() }, move |_| {
        let ok = enter.clone();
        // A field takes what was typed when it loses the keyboard.
        dismiss_keyboard();
        spawn(async move {
            next_frame().await;
            ok();
        });
    });
    let mut buttons = view()
        .flex_none()
        .flex_row()
        .justify_end()
        .gap(px(8.0))
        .p(px(12.0))
        .border_t_1()
        .border_color(LINE)
        .child(text_button(ok_label, true, ok));
    for (label, run) in others {
        buttons = buttons.child(text_button(label, false, run));
    }
    dialog()
        .animation(ModalAnimation::None)
        .label(title.clone())
        .close_on_backdrop_press(false)
        .on_cancel(close)
        .flex_1()
        .child(view().absolute().inset_0().bg(SCRIM).opacity(0.45))
        .child(
            view()
                .m(auto())
                .w(px(width))
                .max_h(relative(0.94))
                .flex_shrink(1.0)
                .bg(theme::WINDOW)
                .border_1()
                .border_color(FIELD_LINE)
                .rounded(px(5.0))
                .shadow_lg()
                .font_family(crate::platform::fonts::interface())
                .child(
                    text(title)
                        .flex_none()
                        .px(px(14.0))
                        .py(px(10.0))
                        .text_size(px(13.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(TEXT)
                        .border_b_1()
                        .border_color(LINE),
                )
                .child(scroll().flex_shrink(1.0).flex_grow(0.0).child(view().p(px(14.0)).gap(px(12.0)).child(contents)))
                .child(buttons),
        )
}

fn cancel(editor: Editor) -> Choice {
    (|| t!("dialog.cancel"), Box::new(move || editor.modal.set(None)))
}

fn label(content: impl IntoReactive<SharedString>) -> Text {
    text(content).text_size(px(12.0)).text_color(TEXT)
}

fn setting(name: fn() -> String, control: impl IntoElement) -> impl IntoElement {
    view().flex_row().items_center().justify_between().gap(px(12.0)).child(label(name).flex_1()).child(control)
}

fn section(name: fn() -> String) -> impl IntoElement {
    label(name).font_weight(FontWeight::BOLD).pb(px(4.0)).border_b_1().border_color(LINE)
}

fn shift(editor: Editor) -> impl IntoElement {
    let by = signal(1000);
    let later = signal(true);
    let all = signal(editor.selection.with_untracked(|s| s.len() < 2));
    let side = move |label: fn() -> String, value: bool, of: Signal<bool>| {
        one_of(label, move || of.get() == value, move || of.set(value))
    };
    let contents = view()
        .gap(px(12.0))
        .child(setting(
            || t!("shift.by"),
            field().w(px(110.0)).child(
                text_field(
                    move || time::format(by.get()),
                    || t!("shift.by"),
                    move |text| {
                        if let Some(ms) = time::parse(text) {
                            by.set(ms);
                        }
                    },
                )
                .auto_focus(true),
            ),
        ))
        .child(view().flex_row().gap(px(20.0)).child(side(|| t!("shift.later"), true, later)).child(side(
            || t!("shift.earlier"),
            false,
            later,
        )))
        .child(view().flex_row().gap(px(20.0)).child(side(|| t!("shift.all"), true, all)).child(side(
            || t!("shift.selected"),
            false,
            all,
        )));
    let ok = move || {
        let by = by.get_untracked();
        editor.shift(if later.get_untracked() { by } else { -by }, all.get_untracked());
        editor.modal.set(None);
    };
    frame(editor, || t!("command.shift"), 380.0, contents, (|| t!("shift.ok"), ok), vec![cancel(editor)])
}

fn paste_over(editor: Editor, settings: Settings) -> impl IntoElement {
    let chosen = settings.paste_over;
    let bits = |fields: &[Field]| {
        FIELDS.iter().enumerate().filter(|(_, (f, _))| fields.contains(f)).map(|(n, _)| 1 << n).sum::<u32>()
    };
    let all = (1 << FIELDS.len()) - 1;
    let mut ticks = view().gap(px(8.0));
    for (n, (_, name)) in FIELDS.iter().enumerate() {
        let on = move || chosen.get() & 1 << n != 0;
        ticks = ticks.child(tick(*name, on, move |_| chosen.update(|c| *c ^= 1 << n)));
    }
    let quick = move |name: fn() -> String, bits: u32| text_button(name, false, move || chosen.set(bits));
    let contents = view().gap(px(12.0)).child(label(|| t!("paste_over.what"))).child(ticks).child(
        view()
            .flex_row()
            .gap(px(6.0))
            .child(quick(|| t!("paste_over.all"), all))
            .child(quick(|| t!("paste_over.none"), 0))
            .child(quick(|| t!("paste_over.times"), bits(&[Field::Start, Field::End])))
            .child(quick(|| t!("grid.text"), bits(&[Field::Text]))),
    );
    let ok = move || {
        let chosen = chosen.get_untracked();
        let fields = FIELDS.iter().enumerate().filter(|(n, _)| chosen & 1 << n != 0);
        editor.modal.set(None);
        editor.paste_over(fields.map(|(_, (field, _))| *field).collect());
    };
    frame(editor, || t!("command.paste_over"), 400.0, contents, (|| t!("paste_over.ok"), ok), vec![cancel(editor)])
}

fn whole(value: Signal<u32>, name: fn() -> String, least: u32, most: u32) -> impl IntoElement {
    setting(
        name,
        field().w(px(70.0)).child(text_field(
            move || value.get().to_string(),
            name,
            move |text| {
                if let Ok(new) = text.trim().parse::<u32>() {
                    value.set(new.clamp(least, most));
                }
            },
        )),
    )
}

fn preferences(editor: Editor, settings: Settings) -> impl IntoElement {
    let flag = |name: fn() -> String, value: Signal<bool>| tick(name, move || value.get(), move |on| value.set(on));
    let theme_name = |theme: Theme| match theme {
        Theme::System => t!("theme.system"),
        Theme::Light => t!("theme.light"),
        Theme::Dark => t!("theme.dark"),
    };
    let mut contents = view()
        .gap(px(11.0))
        .child(section(|| t!("preferences.interface")))
        .child(setting(
            || t!("menu.language"),
            choice(
                || LANGUAGES.iter().map(|(tag, name)| ((*tag).to_owned(), (*name).to_owned())).collect(),
                || language().to_owned(),
                || t!("menu.language"),
                px(180.0),
                |tag| {
                    if let Some((tag, _)) = LANGUAGES.iter().find(|(t, _)| *t == tag) {
                        choose_language(tag);
                    }
                },
            ),
        ))
        .child(setting(
            || t!("menu.theme"),
            choice(
                move || Theme::ALL.iter().map(|(theme, name)| ((*name).to_owned(), theme_name(*theme))).collect(),
                move || settings.theme.get().name().to_owned(),
                || t!("menu.theme"),
                px(180.0),
                move |name| settings.choose_theme(Theme::parse(name).unwrap_or(Theme::System)),
            ),
        ))
        .child(section(|| t!("preferences.grid")))
        .child(whole(settings.grid_text, || t!("preferences.grid_text"), 9, 20))
        .child(whole(settings.cps_warning, || t!("preferences.cps_warning"), 1, 99))
        .child(whole(settings.cps_error, || t!("preferences.cps_error"), 1, 99))
        .child(flag(|| t!("preferences.hide_tags"), settings.hide_tags))
        .child(section(|| t!("preferences.editing")))
        .child(flag(|| t!("preferences.next_on_commit"), settings.next_on_commit));
    if nsh_core::element::is_desktop() && !cfg!(target_arch = "wasm32") {
        contents = contents.child(flag(|| t!("preferences.global_play_key"), settings.global_play_key));
    }
    contents = contents.child(section(|| t!("preferences.keys")));
    for command in crate::command::Command::WITH_KEYS.iter().copied() {
        if let Some(keys) = command.keys() {
            contents = contents.child(
                view()
                    .flex_row()
                    .justify_between()
                    .child(label(move || command.label()))
                    .child(label(keys).text_color(FAINT)),
            );
        }
    }
    let ok = move || editor.modal.set(None);
    frame(editor, || t!("command.preferences"), 460.0, contents, (|| t!("dialog.close"), ok), Vec::new())
}

fn about(editor: Editor) -> impl IntoElement {
    let contents = view()
        .gap(px(8.0))
        .child(label(format!("{} {}", crate::NAME, env!("CARGO_PKG_VERSION"))).font_weight(FontWeight::BOLD))
        .child(label(|| t!("about.what")))
        .child(label(|| t!("about.licence")).text_color(FAINT))
        .child(label(|| t!("about.icons")).text_color(FAINT));
    let ok = move || editor.modal.set(None);
    frame(editor, || t!("command.about"), 380.0, contents, (|| t!("dialog.close"), ok), Vec::new())
}

fn discard(editor: Editor, losing: Losing) -> impl IntoElement {
    let save = move || {
        editor.modal.set(None);
        editor.save_and_leave(losing);
    };
    let lose = move || {
        editor.modal.set(None);
        editor.lose(losing);
    };
    let others: Vec<Choice> = vec![(|| t!("discard.ok"), Box::new(lose)), cancel(editor)];
    frame(editor, || t!("discard.title"), 420.0, label(|| t!("discard.text")), (|| t!("command.save"), save), others)
}

pub fn dialogs(editor: Editor, settings: Settings) -> impl IntoElement {
    // The keyboard goes back to where it was. nsh does this itself on macOS
    // and Linux only.
    let open = computed(move || editor.modal.with(Option::is_some));
    let was_open = std::cell::Cell::new(false);
    effect(move || {
        let open = open.get();
        if was_open.replace(open) && !open {
            let place = editor.last_place.get_untracked();
            spawn(async move {
                next_frame().await;
                editor.focus(place);
            });
        }
    });
    dynamic(move || {
        editor.modal.get().map(|modal| match modal {
            Modal::Shift => shift(editor).into_element(),
            Modal::PasteOver => paste_over(editor, settings).into_element(),
            Modal::Preferences => preferences(editor, settings).into_element(),
            Modal::About => about(editor).into_element(),
            Modal::Discard(losing) => discard(editor, losing).into_element(),
        })
    })
}
