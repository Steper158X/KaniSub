//! The row of tabs, from the second file on. All tabs are as wide as each
//! other. Those there is no room for are in the list at the end of the row,
//! which has all of them.

use std::{cell::Cell, rc::Rc};

use kanisub_core::glossary::naming;
use nsh_base::{MenuEvent, menu, menu_item};
use nsh_core::{
    AccessibilityRole, AccessibilityState, Bounds, TouchEvent, TouchPhase, element::ReadSignal, overlay::Align,
    prelude::*,
};

use super::Window;
use crate::{
    editor::Editor,
    icons::{Icon, icon},
    menu::{follow_menu, plain_row, with_tab_menu},
    theme::*,
    widgets::{hint, popup},
};

/// The least a tab takes, where its name still says something, and the most.
const LEAST: f32 = 116.0;
const MOST: f32 = 210.0;
/// The button of the list.
const LIST: f32 = 62.0;
/// The cross at the end of a tab.
const CROSS: f32 = 22.0;

/// How many tabs there is room for, and how wide each is.
fn room(width: f32, count: usize) -> (usize, f32) {
    let count = count.max(1);
    if width <= 0.0 || count as f32 * LEAST <= width {
        let share = if width <= 0.0 { MOST } else { width / count as f32 };
        return (count, share.min(MOST));
    }
    let left = (width - LIST).max(LEAST);
    let fit = ((left / LEAST) as usize).clamp(1, count);
    (fit, (left / fit as f32).min(MOST))
}

/// Which tab is the first in view, so that `current` is: as few move as can.
fn first_of(before: usize, current: usize, fit: usize, count: usize) -> usize {
    let most = count.saturating_sub(fit);
    let least = (current + 1).saturating_sub(fit);
    before.clamp(least, current).min(most)
}

impl Editor {
    /// What its tab is called.
    pub(crate) fn tab_name(self) -> String {
        if let Some(coming) = self.coming.get() {
            return coming;
        }
        let name = self.file_name();
        if name.is_empty() { t!("file.untitled") } else { name }
    }

    /// The same with what its marks say, for screen readers.
    fn spoken_name(self) -> String {
        let mut said = self.tab_name();
        if self.coming.with(Option::is_some) {
            said = format!("{said}, {}", t!("tabs.loading"));
        } else if self.dirty.get() {
            said = format!("{said}, {}", t!("tabs.unsaved"));
        }
        if self.waits() {
            said = format!("{said}, {}", t!("tabs.waits"));
        }
        said
    }

    /// Something wants to be looked at here: proposals, or a question.
    fn waits(self) -> bool {
        self.programs.waiting.get() > 0 || (!self.is_in_view() && self.modal.with(Option::is_some))
    }
}

/// A name as long as this is not cut in two.
const SHORT: usize = 16;
/// What stays of each part, however long the other is.
const BEGINNING: f32 = 26.0;
const NUMBER: f32 = 50.0;

/// The name in two parts: the first gives way sooner, so that the number of
/// the episode, which the second begins with, is seen in the narrowest tab.
/// The group in front is left out, which is the same for all of a series. It
/// depends on nothing but the name: no tab changes when another one comes.
fn parts(name: &str) -> (&str, &str) {
    if name.chars().count() <= SHORT {
        return ("", name);
    }
    let (first, second) = name.split_at(naming::telling(name));
    let after_group = first.strip_prefix('[').and_then(|rest| rest.split_once(']')).map(|(_, rest)| rest.trim());
    let is_name = |rest: &&str| rest.chars().any(char::is_alphabetic);
    (after_group.filter(is_name).unwrap_or(first).trim_end(), second)
}

fn name_of(editor: Editor) -> impl IntoElement {
    let first = move || parts(&editor.tab_name()).0.to_owned();
    let second = move || parts(&editor.tab_name()).1.to_owned();
    let color = move || if editor.coming.with(Option::is_some) { FAINT } else { TEXT };
    let is_cut = computed(move || !first().is_empty());
    view()
        .flex_1()
        .min_w(px(0.0))
        .flex_row()
        .items_center()
        .child(when(
            move || is_cut.get(),
            move || {
                text(first)
                    .text_size(SMALL)
                    .flex_shrink(2.0)
                    .min_w(px(BEGINNING))
                    .mr(px(3.0))
                    .truncate()
                    .text_color(color)
            },
        ))
        .child(text(second).text_size(SMALL).flex_shrink(1.0).min_w(px(NUMBER)).truncate().text_color(color))
}

/// The signs before a name: unsaved changes, and that something waits.
fn marks(editor: Editor) -> View {
    let is_unsaved = move || editor.dirty.get() && editor.coming.with(Option::is_none);
    view()
        .flex_none()
        .flex_row()
        .items_center()
        .gap(px(4.0))
        .child(when(is_unsaved, || view().test_id("unsaved").size(px(7.0)).rounded(px(4.0)).bg(ACCENT)))
        .child(when(move || editor.waits(), || view().test_id("waits").text_color(ACCENT).child(icon(Icon::Program))))
}

pub fn row(window: Window) -> impl IntoElement {
    let width = signal(0.0_f32);
    let first = signal(0_usize);
    let count = computed(move || window.tabs.with(Vec::len));
    let current = computed(move || {
        let current = window.current.get();
        window.tabs.with(|tabs| tabs.iter().position(|tab| tab.editor.tab == current)).unwrap_or_default()
    });
    let fits = computed(move || room(width.get(), count.get()));
    effect(move || {
        let ((fit, _), now, count) = (fits.get(), current.get(), count.get());
        let before = first.get_untracked();
        let to = first_of(before, now, fit, count);
        if to != before {
            first.set(to);
        }
    });
    let shown = move || {
        let ((fit, _), first) = (fits.get(), first.get());
        window.editors().into_iter().skip(first).take(fit).collect::<Vec<_>>()
    };
    let wide = computed(move || fits.get().1);
    // In one there is no room for.
    let waits_unseen = computed(move || {
        let ((fit, _), first) = (fits.get(), first.get());
        window.editors().iter().enumerate().any(|(at, editor)| !(first..first + fit).contains(&at) && editor.waits())
    });
    let place =
        move |editor: ReadSignal<Editor>, _: ReadSignal<usize>| tab(window, editor.get_untracked(), wide, first);
    view()
        .h(px(25.0))
        .flex_none()
        .flex_row()
        .items_end()
        .bg(WINDOW)
        .border_b_1()
        .border_color(LINE)
        .role(AccessibilityRole::Tablist)
        .label(|| t!("tabs.name"))
        .on_layout(move |bounds: &Bounds<Points>| {
            let now = f32::from(bounds.size.width);
            if (now - width.get_untracked()).abs() > 0.5 {
                width.set(now);
            }
        })
        .child(each(shown, |editor: &Editor| editor.tab, place))
        .child(view().flex_1())
        .child(when(move || fits.get().0 < count.get(), move || all(window, count, waits_unseen)))
}

fn tab(window: Window, editor: Editor, wide: Memo<f32>, first: Signal<usize>) -> impl IntoElement {
    let is_current = move || editor.is_in_view();
    // Where the row begins, while the tab is dragged.
    let start = Rc::new(Cell::new(None::<f32>));
    let place = move || {
        let place = untracked(|| editor.file.with(|file| file.place.as_ref().and_then(|place| place.key())));
        place.unwrap_or_else(|| untracked(|| editor.tab_name()))
    };
    let drag = move |touch: &TouchEvent| {
        let Some(point) = touch.points.iter().find(|point| point.changed) else { return };
        let (at, size) = (f32::from(point.page.x), wide.get_untracked());
        match touch.phase {
            TouchPhase::Start => {
                let inside = f32::from(point.location.x);
                // The cross has a press of its own.
                if inside > size - CROSS || !window.show(editor) {
                    return;
                }
                let place = window.editors_now().iter().position(|one| *one == editor).unwrap_or_default();
                let shown = place.saturating_sub(first.get_untracked());
                start.set(Some(at - inside - shown as f32 * size));
            }
            TouchPhase::Move => {
                let Some(start) = start.get() else { return };
                let to = first.get_untracked() + ((at - start) / size).max(0.0) as usize;
                let to = to.min(window.editors_now().len().saturating_sub(1));
                if window.editors_now().get(to) != Some(&editor) {
                    window.put(editor, to);
                }
            }
            _ => start.set(None),
        }
    };
    let cross = view()
        .size(px(16.0))
        .flex_none()
        .items_center()
        .justify_center()
        .rounded(px(3.0))
        .text_color(FAINT)
        .hover(|s| s.bg(HOVER))
        .role(AccessibilityRole::Button)
        .label(move || t!("tabs.close", name = editor.tab_name()))
        .on_press(move |_: &()| window.close(vec![editor]))
        .child(icon(Icon::Close));
    let inside = view()
        .test_id("tab")
        .h(px(24.0))
        .w(move || px(wide.get()))
        .flex_none()
        .flex_row()
        .items_center()
        .gap(px(5.0))
        .pl(px(9.0))
        .pr(px(4.0))
        .border_r_1()
        .border_color(LINE)
        .border_t_1()
        .bg(move || if is_current() { PAPER } else { WINDOW })
        .hover(move |s| if editor.is_in_view_now() { s } else { s.bg(HOVER) })
        .role(AccessibilityRole::Tab)
        .label(move || editor.spoken_name())
        .accessibility_state(move || AccessibilityState { selected: is_current(), ..AccessibilityState::default() })
        .tooltip(hint(place))
        .on_touch(drag)
        .on_mouse_up(move |mouse: &MouseEvent| {
            if mouse.button == Some(MouseButton::Middle) {
                window.close(vec![editor]);
            }
        })
        .child(marks(editor))
        .child(name_of(editor))
        .child(cross);
    // Which one it is, seen from far.
    let line = view()
        .absolute()
        .top_0()
        .left_0()
        .right_0()
        .h(px(2.0))
        .bg(move || if is_current() { ACCENT } else { LINE })
        .style_when(move || !is_current(), |s| s.hidden());
    view().child(with_tab_menu(editor, inside.child(line)))
}

/// The list of all tabs.
fn all(window: Window, count: Memo<usize>, waits: Memo<bool>) -> impl IntoElement {
    let button = view()
        .h(px(22.0))
        .w(px(LIST - 4.0))
        .mx(px(2.0))
        .flex_none()
        .flex_row()
        .items_center()
        .justify_center()
        .gap(px(3.0))
        .rounded(px(3.0))
        .text_color(TEXT)
        .hover(|s| s.bg(HOVER))
        .focus_visible(|s| s.bg(HOVER))
        .tooltip(hint(|| t!("tabs.all")))
        .child(text(move || count.get().to_string()).text_size(SMALL))
        .child(when(move || waits.get(), || view().test_id("waits").text_color(ACCENT).child(icon(Icon::Program))))
        // Whatever else it says, it opens.
        .child(view().test_id("opens").child(icon(Icon::Down)));
    // The keyboard goes to the tab that is in view when it closes.
    let follow = follow_menu(window.editor_now());
    menu()
        .align(Align::End)
        .popup_style(|s| popup(s).min_w(px(230.0)))
        .on_open_change(move |event: &MenuEvent| {
            if let MenuEvent::OpenChange(open, _) = event {
                follow(*open);
            }
        })
        .trigger(button)
        .child(dynamic(move || {
            window.editors().into_iter().fold(view(), |all, editor| {
                let name = move || format!("{}{}", if editor.dirty.get() { "* " } else { "" }, editor.tab_name());
                let mark = editor.is_in_view().then_some(Icon::Check).or(editor.waits().then_some(Icon::Program));
                all.child(
                    menu_item()
                        .on_select(move || {
                            window.show(editor);
                        })
                        .focus(|s| s.bg(HOVER))
                        .child(plain_row(mark, name.into_reactive(), true)),
                )
            })
        }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tabs_share_the_row_and_the_rest_is_in_the_list() {
        assert_eq!(room(1586.0, 2), (2, MOST));
        assert_eq!(room(1200.0, 10), (10, 120.0));
        let (fit, wide) = room(1000.0, 30);
        assert_eq!(fit, 8);
        assert!(wide >= LEAST && fit as f32 * wide + LIST <= 1000.0);
        // Before it is laid out, and in a window hardly there.
        assert_eq!(room(0.0, 3), (3, MOST));
        assert_eq!(room(50.0, 3).0, 1);
    }

    #[test]
    fn a_long_name_is_cut_before_its_number() {
        assert_eq!(parts("Frieren - 03.ass"), ("", "Frieren - 03.ass"));
        let name = "[Group] A Long Series Name - 03 (1080p).ass";
        assert_eq!(parts(name), ("A Long Series Name -", "03 (1080p).ass"));
        assert_eq!(parts("[Group][A Series][03].ass"), ("[A Series][", "03].ass"));
        assert_eq!(parts("[A Long Group] 03 (1080p).ass"), ("[A Long Group]", "03 (1080p).ass"));
        assert_eq!(parts("subtitles_of_something.ass"), ("subtitles_of_", "something.ass"));
    }

    #[test]
    fn the_tab_in_view_is_in_the_row() {
        assert_eq!(first_of(0, 9, 4, 10), 6);
        assert_eq!(first_of(6, 7, 4, 10), 6);
        assert_eq!(first_of(6, 2, 4, 10), 2);
        // Some were closed: the row stays full.
        assert_eq!(first_of(6, 4, 4, 5), 1);
        assert_eq!(first_of(3, 0, 5, 2), 0);
    }
}
