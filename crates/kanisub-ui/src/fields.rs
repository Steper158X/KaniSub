//! The fields of a line in the edit box. What is typed goes into the selected
//! lines at once, as in Aegisub, and typing on in a field is one step to undo.

use std::{cell::Cell, collections::BTreeSet, sync::Arc};

use kanisub_core::{
    Edit, Line, Span,
    edit::{Field, TimePart},
    time,
    timecodes::{Framerate, Rounding},
};
use nsh_base::{MenuEvent, menu, menu_item};
use nsh_core::{KeyEvent, prelude::*};

use crate::{
    editor::Editor,
    icons::{Icon, icon},
    settings::Settings,
    theme::*,
    widgets::{field, hint, live_field, one_line, popup},
};

/// A part of the active line.
pub fn active<T: PartialEq + 'static>(editor: Editor, part: impl Fn(Span, &Line) -> T + 'static) -> Memo<Option<T>> {
    computed(move || {
        let row = editor.active();
        editor.with_document(|d| Some(part(d.span(row)?, d.line(row)?)))
    })
}

/// `text` with Thai digits as the others: the shifted keys of a Thai keyboard.
fn plain_digits(text: &str) -> String {
    let plain = |c| match c {
        '๐'..='๙' => char::from(b'0' + (c as u32 - '๐' as u32) as u8),
        c => c,
    };
    text.chars().map(plain).collect()
}

/// The number typed, zero for nothing; `None` when it is none.
pub fn number(text: &str) -> Option<i32> {
    let text = plain_digits(text.trim());
    if text.is_empty() { Some(0) } else { text.parse().ok() }
}

/// What typing did to a field of `old` where `selected` was selected, in
/// bytes. All of a time is ASCII.
#[derive(Debug, PartialEq)]
enum Typed {
    /// This text took the place of the selection.
    Inserted(String),
    /// The character before the caret, or after it, or the selection.
    Deleted,
}

fn typed(old: &str, selected: (usize, usize), new: &str) -> Typed {
    let (start, end) = selected;
    let inside = new.strip_prefix(old.get(..start).unwrap_or(old));
    match inside.and_then(|rest| rest.strip_suffix(old.get(end..).unwrap_or(""))) {
        Some(inserted) if !inserted.is_empty() => Typed::Inserted(inserted.to_owned()),
        _ => Typed::Deleted,
    }
}

/// A time as Aegisub's fields take it: digits go over digits, and Backspace
/// only goes back. With `from_start` the caret is before the first digit when
/// the keyboard comes the first time: after the last there is none to go over.
/// `this` becomes the handle of the field, which can have only one.
pub fn time_input(
    label: fn() -> String,
    value: Memo<Option<i32>>,
    take: impl Fn(i32) + Copy + 'static,
    enter: impl Fn() + 'static,
    left: impl Fn() + 'static,
    from_start: bool,
    this: ElementRef,
) -> Input {
    let shown = move || time::format(value.get().unwrap_or(0));
    let held = signal(shown_now(shown));
    effect(move || held.set(shown()));
    let selected = signal((0, 0));
    let is_delete = signal(false);
    let put = move |at: usize| {
        selected.set((at, at));
        spawn(async move {
            held.set(shown_now(shown));
            this.set_selection(at as u32, at as u32);
        });
    };
    let is_new = Cell::new(from_start);
    this.on_focus_in(move || {
        if is_new.replace(false) {
            put(0);
        }
    });
    one_line(label)
        .element_ref(&this)
        .value(held)
        .on_selection_change(move |now: &nsh_core::element::Selection| {
            selected.set((now.start as usize, now.end as usize));
        })
        .on_key_down(move |key: &KeyEvent| is_delete.set(&*key.key == "Delete"))
        .on_change(move |new: &str| {
            let old = shown_now(shown);
            let (start, end) = selected.get_untracked();
            if *new == *old {
                return;
            }
            // The field has this text now. Only one that differs from the
            // last goes to it, so it is told of this one first.
            held.set(new.to_owned());
            let at = match typed(&old, (start, end), new) {
                Typed::Inserted(text) => {
                    let text = plain_digits(&text);
                    let mut keys = text.chars();
                    match (keys.next(), keys.next()) {
                        (Some(key), None) => match time::type_over(&old, start, key) {
                            Some((time, at)) => {
                                if let Some(ms) = time::parse(&time).filter(|_| time != old) {
                                    take(ms);
                                }
                                at
                            }
                            None => start,
                        },
                        // Pasted.
                        _ => {
                            if let Some(ms) = time::parse_any(&text) {
                                take(ms);
                            }
                            shown_now(shown).len()
                        }
                    }
                }
                Typed::Deleted if start == end && !is_delete.get_untracked() => start.saturating_sub(1),
                Typed::Deleted => start,
            };
            put(at);
        })
        .on_submit(move |_: &str| enter())
        .on_blur(left)
}

fn shown_now(shown: impl Fn() -> String) -> String {
    untracked(shown)
}

/// A time of the selected lines, or its frame.
pub fn time_field(editor: Editor, settings: Settings, label: fn() -> String, part: TimePart) -> impl IntoElement {
    let ms = active(editor, move |span, _| match part {
        TimePart::Start => span.start,
        TimePart::End => span.end,
        TimePart::Duration => span.duration(),
    });
    let frame = active(editor, move |span, _| frames(&editor.video.rate(), span, part));
    let take = move |value| editor.retime(part, value);
    field().w(px(74.0)).tooltip(hint(label)).child(dynamic(move || {
        if editor.by_frame.get() {
            let frame = move || frame.get().unwrap_or(0).to_string();
            line_field(editor, settings, frame, label, move |text| {
                if let Some(value) = number(text).filter(|value| *value >= 0) {
                    take(value);
                }
            })
            .into_element()
        } else {
            let enter = move || editor.commit(settings.next_on_commit.get_untracked());
            time_input(label, ms, take, enter, move || editor.seal(), false, element_ref()).into_element()
        }
    }))
}

/// The first or the last frame a line shows in, or how many.
pub fn frames(rate: &Framerate, span: Span, part: TimePart) -> i32 {
    let start = rate.frame_at(span.start, Rounding::Start);
    let end = rate.frame_at(span.end, Rounding::End);
    match part {
        TimePart::Start => start,
        TimePart::End => end,
        TimePart::Duration => end - start + 1,
    }
}

/// A field of the line: Enter goes on as from its text.
fn line_field(
    editor: Editor,
    settings: Settings,
    value: impl Fn() -> String + Copy + 'static,
    label: fn() -> String,
    take: impl Fn(&str) + Copy + 'static,
) -> Input {
    let commit = move || editor.commit(settings.next_on_commit.get_untracked());
    live_field(value, label, take, commit, move || editor.seal())
}

pub fn number_field(
    editor: Editor,
    settings: Settings,
    label: fn() -> String,
    width: f32,
    part: Field,
    get: fn(&Line) -> i32,
    set: fn(&mut Line, i32),
) -> impl IntoElement {
    let shown = active(editor, move |_, line| get(line).to_string());
    let take = move |text: &str| {
        if let Some(value) = number(text) {
            editor.change_lines(Edit::Filling(part), |line| set(line, value));
        }
    };
    let shown = move || shown.get().unwrap_or_default();
    field().w(px(width)).tooltip(hint(label)).child(line_field(editor, settings, shown, label, take))
}

/// The actor or the effect, with the names the script has in a list.
pub fn name_field(
    editor: Editor,
    settings: Settings,
    label: fn() -> String,
    used: fn() -> String,
    part: Field,
    get: fn(&Line) -> &Arc<str>,
    set: fn(&mut Line, Arc<str>),
) -> impl IntoElement {
    let shown = active(editor, move |_, line| get(line).to_string());
    let put = move |text: &str| {
        // The fields of a line are separated by commas in the file.
        let text: Arc<str> = text.replace(',', ";").into();
        editor.change_lines(Edit::Filling(part), |line| set(line, text.clone()));
    };
    let input = line_field(editor, settings, move || shown.get().unwrap_or_default(), label, put)
        .placeholder(label)
        .placeholder_color(move || now(FAINT));
    let names = signal(Vec::<Arc<str>>::new());
    let list = menu()
        .popup_style(|s| popup(s).min_w(px(140.0)))
        .on_open_change(move |event: &MenuEvent| {
            // Looked up only now: it reads every line.
            if let MenuEvent::OpenChange(true, _) = event {
                names.set(
                    editor
                        .document()
                        .iter()
                        .map(|(_, line)| get(line))
                        .filter(|n| !n.is_empty())
                        .cloned()
                        .collect::<BTreeSet<_>>()
                        .into_iter()
                        .collect(),
                );
            }
        })
        .trigger(
            view()
                .w(px(18.0))
                .h_full()
                .items_center()
                .justify_center()
                .text_color(FAINT)
                .hover(|s| s.bg(HOVER))
                .label(move || SharedString::from(used()))
                .child(icon(Icon::Down)),
        )
        .child(dynamic(move || {
            let mut items = view();
            for name in names.get() {
                let choose = {
                    let name = name.clone();
                    move || {
                        editor.seal();
                        put(&name);
                        editor.seal();
                    }
                };
                items = items.child(
                    menu_item()
                        .on_select(choose)
                        .focus(|s| s.bg(HOVER))
                        .child(text(name.to_string()).text_size(SMALL).text_color(TEXT).px(px(8.0)).py(px(4.0))),
                );
            }
            scroll().max_h(px(320.0)).child(items)
        }));
    field().flex_1().min_w(px(80.0)).child(input).child(list)
}

#[cfg(test)]
mod tests {
    use super::{Typed, number, typed};

    #[test]
    fn tells_typing_from_deleting() {
        let old = "0:00:01.00";
        let inserted = |text: &str| Typed::Inserted(text.to_owned());
        assert_eq!(typed(old, (0, 0), "50:00:01.00"), inserted("5"));
        assert_eq!(typed(old, (0, 10), "5"), inserted("5"));
        assert_eq!(typed(old, (10, 10), "0:00:01.007"), inserted("7"));
        assert_eq!(typed(old, (3, 3), "0:0:01.00"), Typed::Deleted);
        assert_eq!(typed(old, (0, 10), ""), Typed::Deleted);
    }

    #[test]
    fn numbers_in_both_digits() {
        assert_eq!([" 12", "", "๑๒", "-5", "1x", "-"].map(number), [Some(12), Some(0), Some(12), Some(-5), None, None]);
    }
}
