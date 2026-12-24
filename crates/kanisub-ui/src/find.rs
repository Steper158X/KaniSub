//! Find and replace: a panel in the window that stays open while the user
//! goes on working.

use nsh_core::{element::input, prelude::*};

use crate::{
    editor::{Dock, Editor},
    icons::Icon,
    platform::fonts,
    theme::*,
    widgets::{field, icon_button, text_button, tick},
};

fn live(value: Signal<String>, name: fn() -> String) -> Input {
    input()
        .value(value)
        .on_change(move |text: &str| value.set(text.to_owned()))
        .placeholder(name)
        .placeholder_color(move || now(FAINT))
        .label(name)
        .h_full()
        .flex_1()
        .px(px(4.0))
        .text_size(px(12.0))
        .text_color(move || now(TEXT))
        .caret_color(move || now(TEXT))
        .selection_color(move || now(TEXT_SELECTED))
}

/// The panel, in the shape its side of the window gives it.
pub fn find_panel(editor: Editor, dock: Dock) -> impl IntoElement {
    let needle = use_context::<Needle>().expect("the app provides the search");
    let (find, with, case) = (needle.find, needle.with, needle.match_case);
    let next = move || editor.find_next(&find.get_untracked(), case.get_untracked());
    let other = if dock == Dock::Right { Dock::Bottom } else { Dock::Right };
    let head = view()
        .flex_row()
        .items_center()
        .child(text(|| t!("command.find")).flex_1().text_size(px(12.0)).font_weight(FontWeight::BOLD).text_color(TEXT))
        .child(icon_button(
            move || if other == Dock::Right { Icon::Right } else { Icon::Bottom },
            move || if other == Dock::Right { t!("find.right") } else { t!("find.bottom") },
            || true,
            move || editor.find.set(Some(other)),
        ))
        .child(icon_button(|| Icon::Close, || t!("dialog.close"), || true, move || editor.find.set(None)));
    let fields = view()
        .gap(px(6.0))
        .flex_1()
        .child(
            field().h(px(26.0)).child(
                live(find, || t!("find.find"))
                    .auto_focus(true)
                    .submit_behavior(SubmitBehavior::Submit)
                    .on_submit(move |_: &str| next()),
            ),
        )
        .child(field().h(px(26.0)).child(live(with, || t!("find.with"))));
    let actions = view()
        .gap(px(6.0))
        .child(tick(|| t!("find.match_case"), move || case.get(), move |on| case.set(on)))
        .child(text_button(|| t!("find.next"), true, next))
        .child(text_button(
            || t!("find.replace_all"),
            false,
            move || {
                editor.replace_all(&find.get_untracked(), &with.get_untracked(), case.get_untracked());
            },
        ));
    let panel =
        view().bg(WINDOW).border_color(LINE).p(px(8.0)).gap(px(8.0)).flex_none().font_family(fonts::interface());
    match dock {
        Dock::Right => panel.w(px(240.0)).border_l_1().child(head).child(fields.flex_none()).child(actions),
        Dock::Bottom => panel
            .border_t_1()
            .child(head)
            .child(view().flex_row().gap(px(10.0)).child(fields).child(actions.flex_row().items_center())),
    }
}

/// What is looked for, kept while the panel is moved or closed.
#[derive(Clone, Copy, PartialEq)]
pub struct Needle {
    find: Signal<String>,
    with: Signal<String>,
    match_case: Signal<bool>,
}

impl Needle {
    pub fn new() -> Self {
        Needle { find: signal(String::new()), with: signal(String::new()), match_case: signal(false) }
    }
}
