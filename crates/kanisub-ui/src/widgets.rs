//! The few controls every panel is made of.

use std::time::Duration;

use nsh_base::{SelectEntry, SelectEvent, SelectItem, button, checkbox, radio, select};
use nsh_core::{element::input, prelude::*};

use crate::{
    editor::Editor,
    icons::{Icon, icon},
    theme::*,
};

/// A text in the language the interface has at the time.
pub type Say = fn() -> String;

/// A button showing an icon, named by `label` for tooltips and screen readers.
pub fn icon_button(
    shown: impl Fn() -> Icon + 'static,
    label: impl Fn() -> String + Clone + 'static,
    enabled: impl Fn() -> bool + 'static,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    icon_button_with(hint(label.clone()), shown, label, enabled, on_press)
}

/// The same with a tooltip of its own.
pub fn icon_button_with(
    tip: impl IntoTooltip,
    shown: impl Fn() -> Icon + 'static,
    label: impl Fn() -> String + 'static,
    enabled: impl Fn() -> bool + 'static,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    let enabled = computed(enabled);
    button()
        .on_press(on_press)
        .disabled(move || !enabled.get())
        .accessibility_label(move || Some(SharedString::from(label())))
        .tooltip(tip)
        .size(FIELD)
        .flex_none()
        .items_center()
        .justify_center()
        .rounded(px(3.0))
        .text_color(move || if enabled.get() { TEXT } else { DISABLED })
        .hover(|s| s.bg(HOVER))
        .active(|s| s.bg(PRESSED))
        .focus_visible(|s| s.border_1().border_color(ACCENT))
        .child(dynamic(move || icon(shown())))
}

/// What a dialog that `command` opens is called: without the dots, they stand
/// for what is still to be asked.
pub fn title(command: String) -> String {
    command.trim_end_matches('…').to_owned()
}

/// `button` as it looks when it is switched on.
pub fn pressed(button: impl IntoElement, is_on: impl Fn() -> bool + 'static) -> impl IntoElement {
    view().rounded(px(3.0)).border_1().border_color(move || if is_on() { ACCENT } else { WINDOW }).child(button)
}

pub fn text_button(
    label: impl IntoReactive<SharedString>,
    main: bool,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    text_button_when(label, main, || true, on_press)
}

/// The same with something to do only while it is `enabled`.
pub fn text_button_when(
    label: impl IntoReactive<SharedString>,
    main: bool,
    enabled: impl Fn() -> bool + 'static,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    let enabled = computed(enabled);
    let button = button()
        .on_press(on_press)
        .disabled(move || !enabled.get())
        .opacity(move || if enabled.get() { 1.0_f32 } else { 0.5 })
        .h(px(27.0))
        .min_w(px(76.0))
        .px(px(12.0))
        .items_center()
        .justify_center()
        .rounded(px(3.0))
        .border_1()
        .border_color(if main { ACCENT } else { FIELD_LINE })
        .bg(if main { ACCENT } else { WINDOW })
        .hover(|s| s.opacity(0.88))
        .active(|s| s.opacity(0.75))
        .focus_visible(|s| s.border_color(TEXT));
    button.child(text(label).text_size(px(12.0)).text_color(if main { ON_ACCENT } else { TEXT }))
}

/// A box holding a field, in the look all fields share.
pub fn field() -> View {
    view().h(FIELD).flex_none().flex_row().items_center().border_1().border_color(FIELD_LINE).bg(PAPER).rounded(px(2.0))
}

/// A line of text that is taken when the user leaves the field or presses
/// Enter, and put back when `take` refuses it.
pub fn text_field(
    value: impl Fn() -> String + Copy + 'static,
    label: impl Fn() -> String + 'static,
    take: impl Fn(&str) + Copy + 'static,
) -> Input {
    let draft = signal(None::<String>);
    let done = move || {
        if let Some(text) = draft.get_untracked() {
            draft.set(None);
            if text != untracked(value) {
                take(&text);
            }
        }
    };
    one_line(label)
        .value(move || draft.get().unwrap_or_else(value))
        .on_change(move |text: &str| draft.set(Some(text.to_owned())))
        .on_submit(move |_: &str| done())
        .on_blur(done)
}

/// A field whose text is taken as it is typed. It shows what was typed while
/// the user stays, even if `take` made something else of it.
pub fn live_field(
    value: impl Fn() -> String + Copy + 'static,
    label: impl Fn() -> String + 'static,
    take: impl Fn(&str) + Copy + 'static,
    enter: impl Fn() + 'static,
    left: impl Fn() + 'static,
) -> Input {
    // What was typed, and the value that gave.
    let draft = signal(None::<(String, String)>);
    let shown = move || {
        let value = value();
        match draft.get() {
            Some((typed, of)) if of == value => typed,
            _ => value,
        }
    };
    one_line(label)
        .value(shown)
        .on_change(move |text: &str| {
            batch(|| {
                take(text);
                draft.set(Some((text.to_owned(), untracked(value))));
            });
        })
        .on_submit(move |_: &str| {
            draft.set(None);
            enter();
        })
        .on_blur(move || {
            draft.set(None);
            left();
        })
}

/// The look of a one-line field inside [`field`].
pub fn one_line(label: impl Fn() -> String + 'static) -> Input {
    input()
        .select_text_on_focus(true)
        .label(label)
        .h_full()
        .flex_1()
        .min_w(px(0.0))
        .px(px(4.0))
        .text_size(SMALL)
        .text_color(move || now(TEXT))
        .selection_color(move || now(TEXT_SELECTED))
        .caret_color(move || now(TEXT))
}

/// A button with a word on it, as high as a field.
pub fn small_button(
    label: impl Fn() -> String + Clone + 'static,
    enabled: impl Fn() -> bool + 'static,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    named_button(label.clone(), label, enabled, on_press)
}

/// The same, called `name` where the word on it is not enough.
pub fn named_button(
    label: impl Fn() -> String + 'static,
    name: impl Fn() -> String + 'static,
    enabled: impl Fn() -> bool + 'static,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    let enabled = computed(enabled);
    button()
        .accessibility_label(move || Some(SharedString::from(name())))
        .on_press(on_press)
        .disabled(move || !enabled.get())
        .h(FIELD)
        .px(px(8.0))
        .items_center()
        .justify_center()
        .rounded(px(3.0))
        .border_1()
        .border_color(FIELD_LINE)
        .hover(|s| s.bg(HOVER))
        .active(|s| s.bg(PRESSED))
        .focus_visible(|s| s.border_color(ACCENT))
        .child(text(label).text_size(SMALL).text_color(move || if enabled.get() { TEXT } else { DISABLED }))
}

pub fn tick(
    label: impl Fn() -> String + Clone + 'static,
    on: impl Fn() -> bool + Copy + 'static,
    set: impl Fn(bool) + 'static,
) -> impl IntoElement {
    tick_of(label.clone(), on, set, text(label).text_size(SMALL).text_color(TEXT))
}

/// The same with more than a text `about` it; `label` is for screen readers.
pub fn tick_of(
    label: impl Fn() -> String + 'static,
    on: impl Fn() -> bool + Copy + 'static,
    set: impl Fn(bool) + 'static,
    about: impl IntoElement,
) -> impl IntoElement {
    checkbox()
        .checked(on)
        .on_change(move |next: &bool| set(*next))
        .accessibility_label(move || Some(SharedString::from(label())))
        .flex_row()
        .items_center()
        .gap(px(5.0))
        .rounded(px(2.0))
        .focus_visible(|s| s.bg(HOVER))
        .indicator_style(move |s| {
            s.size(px(14.0))
                .items_center()
                .justify_center()
                .rounded(px(2.0))
                .border_1()
                .border_color(FIELD_LINE)
                .bg(PAPER)
                .checked(|s| s.bg(ACCENT).border_color(ACCENT))
        })
        .indicator(
            view()
                .text_color(ON_ACCENT)
                .child(when(on, || svg(nsh_core::element::ImageSrc::svg_markup(Icon::Check.markup())).size(px(12.0)))),
        )
        .child(about)
}

/// One of a few choices that are all in view.
pub fn one_of(
    label: impl Fn() -> String + Clone + 'static,
    on: impl Fn() -> bool + Copy + 'static,
    choose: impl Fn() + 'static,
) -> impl IntoElement {
    let dot = view().size(px(6.0)).rounded_full().bg(ACCENT);
    radio()
        .checked(on)
        .on_change(move |_: &bool| choose())
        .accessibility_label({
            let label = label.clone();
            move || Some(SharedString::from(label()))
        })
        .flex_row()
        .items_center()
        .gap(px(5.0))
        .rounded(px(2.0))
        .focus_visible(|s| s.bg(HOVER))
        .child(
            view()
                .size(px(14.0))
                .items_center()
                .justify_center()
                .rounded_full()
                .border_1()
                .border_color(move || if on() { ACCENT } else { FIELD_LINE })
                .bg(PAPER)
                .child(dot.opacity(move || if on() { 1.0_f32 } else { 0.0 })),
        )
        .child(text(label).text_size(SMALL).text_color(TEXT))
}

/// A choice out of a list. Enter opens it but in a dialog, where it does what
/// the main button does; Space and the arrows open it there.
pub fn choice(
    items: impl Fn() -> Vec<(String, String)> + Clone + 'static,
    value: impl Fn() -> String + Clone + 'static,
    label: impl Fn() -> String + 'static,
    width: Points,
    choose: impl Fn(&str) + 'static,
) -> impl IntoElement {
    let (shown, names) = (value.clone(), items.clone());
    let title = move || {
        let value = value();
        names().into_iter().find(|(v, _)| *v == value).map_or(value, |(_, title)| title)
    };
    let (place, has_keyboard, is_open) = (element_ref(), signal(false), signal(false));
    place.on_focus_in(move || has_keyboard.set(true));
    place.on_focus_out(move || has_keyboard.set(false));
    if let Some(editor) = use_context::<Editor>() {
        let state = computed(move || match is_open.get() {
            true => Some(true),
            false => has_keyboard.get().then_some(false),
        });
        effect(move || {
            let now = state.get();
            if now == Some(true) {
                return editor.on_choice.set(now);
            }
            // The press of Enter that chose and closed it is not for the dialog.
            spawn(async move {
                timer(Duration::from_millis(20)).await;
                if state.get_untracked() == now {
                    editor.on_choice.set(now);
                }
            });
        });
        cleanup(move || editor.on_choice.set(None));
    }
    let list = select()
        .items(move || items().into_iter().map(|(v, t)| SelectItem::new(v, t)).collect::<Vec<_>>())
        .value(move || Some(SharedString::from(shown())))
        .on_change(move |next: &Option<SharedString>| {
            if let Some(next) = next {
                choose(next);
            }
        })
        .accessibility_label(move || Some(SharedString::from(label())))
        .popup_style(popup)
        .trigger(
            field()
                .w(width)
                .px(px(5.0))
                .justify_between()
                .text_color(TEXT)
                .hover(|s| s.border_color(ACCENT))
                .child(text(title).text_size(SMALL).truncate().flex_1())
                .child(svg(nsh_core::element::ImageSrc::svg_markup(Icon::Down.markup())).size(px(12.0))),
        )
        .item_class("focus:bg-accent selected:font-bold")
        .render_item(|item: &SelectEntry| {
            text(item.title.clone()).text_size(SMALL).text_color(TEXT).px(px(8.0)).py(px(4.0))
        })
        .on_open_change(move |event: &SelectEvent| {
            if let SelectEvent::OpenChange(open, _) = event {
                is_open.set(*open);
            }
        });
    view().element_ref(&place).child(list)
}

/// The look of menus and lists over the window.
pub fn popup<S: Styled>(style: S) -> S {
    style.bg(RAISED).border_1().border_color(FIELD_LINE).rounded(px(3.0)).py(px(3.0)).shadow_md()
}

/// What a control says when the pointer rests on it.
pub fn hint(label: impl Fn() -> String + 'static) -> View {
    popup(view()).px(px(7.0)).child(text(label).text_size(SMALL).text_color(TEXT))
}

/// A thin upright line between groups of buttons.
pub fn divider() -> impl IntoElement {
    view().w(px(1.0)).h(px(16.0)).mx(px(3.0)).bg(LINE)
}
