//! A list in a dialog to choose from with the pointer or the keyboard, one
//! row or several.

use std::{cell::Cell, rc::Rc};

use kanisub_core::Selection;
use nsh_core::{
    AccessibilityValue,
    element::Memo,
    keymap::{Keystroke, When},
    prelude::*,
};

use crate::{
    grid::{go, press},
    theme::*,
};

const ROW: Points = px(22.0);

/// What a list shows and does.
#[derive(Clone)]
pub struct Rows {
    pub name: fn() -> String,
    pub count: Memo<usize>,
    pub chosen: Signal<Selection>,
    /// What is in a row, and what is said of it.
    pub shown: Rc<dyn Fn(usize) -> View>,
    pub spoken: Rc<dyn Fn(usize) -> String>,
    /// For Enter and two clicks. Enter is the dialog's where there is none.
    pub open: Option<Rc<dyn Fn(usize)>>,
    pub delete: Option<Rc<dyn Fn()>>,
}

/// `place` is what takes the keyboard.
pub fn rows(of: Rows, place: ElementRef) -> View {
    let Rows { name, count, chosen, shown, spoken, open, delete } = of;
    let has_keyboard = signal(false);
    let (rows_view, seen) = (element_ref(), Rc::new(Cell::new((px(0.0), px(0.0)))));
    let (laid_out, scrolled, page) = (seen.clone(), seen.clone(), seen.clone());
    effect(move || {
        let top = ROW * chosen.with(Selection::active).min(count.get().saturating_sub(1)) as f32;
        let (offset, height) = seen.get();
        if top < offset {
            rows_view.scroll_to_offset(top, false);
        } else if height > px(0.0) && top + ROW > offset + height {
            rows_view.scroll_to_offset(top + ROW - height, false);
        }
    });
    let (say, opened) = (spoken.clone(), open.clone());
    let items = list(count, move |at| {
        let is_on = move || chosen.with(|chosen| chosen.contains(at.index()));
        let (shown, say, open) = (shown.clone(), say.clone(), opened.clone());
        view()
            .h(ROW)
            .px(px(8.0))
            .flex_row()
            .items_center()
            .gap(px(8.0))
            .bg(move || if is_on() { ROW_SELECTED } else { PAPER })
            .role(AccessibilityRole::Option)
            .focusable(false)
            .label(move || SharedString::from(say(at.index())))
            .accessibility_state(move || AccessibilityState { selected: is_on(), ..AccessibilityState::default() })
            .on_press(move |event: &PressEvent| {
                place.focus();
                chosen.update(|chosen| press(chosen, at.index(), event.modifiers));
                if let Some(open) = open.as_ref().filter(|_| event.clicks == 2) {
                    open(at.index());
                }
            })
            .child(dynamic(move || shown(at.index()).flex_1().min_w(px(0.0))))
    })
    .element_ref(&rows_view)
    .estimated_item_size(ROW)
    .on_layout(move |bounds: &Bounds<Points>| laid_out.set((laid_out.get().0, bounds.size.height)))
    .on_scroll(move |event: &ScrollEvent| scrolled.set((event.offset.y, scrolled.get().1)))
    .flex_1();
    let moves = ["up", "down", "pageup", "pagedown", "home", "end"];
    let moves = moves.iter().flat_map(|key| ["", "shift+", "ctrl+"].map(|held| format!("{held}{key}")));
    let moves = moves.chain(open.is_some().then(|| "enter".to_owned()));
    let keys = moves.filter_map(|key| Keystroke::parse(&key, os()).ok());
    // These are the grid's otherwise.
    effect(move || {
        if !has_keyboard.get() {
            return;
        }
        let options = || KeyOptions { when: When::Always, over_focused: true.into(), ..KeyOptions::default() };
        on_key_with("mod+a", options(), move |_| chosen.update(|chosen| chosen.select_all(count.get_untracked())));
        if let Some(delete) = delete.clone() {
            on_key_with("delete", options(), move |_| delete());
        }
    });
    let chosen_rows = move || chosen.with(|chosen| chosen.ranges().iter().cloned().flatten().collect::<Vec<_>>());
    view()
        .element_ref(&place)
        .focusable(true)
        .capture_keys(KeyCapture::keys(keys))
        .on_focus(move || has_keyboard.set(true))
        .on_blur(move || has_keyboard.set(false))
        .on_key_down(move |event: &KeyEvent| {
            let (count, row) = (count.get_untracked(), chosen.with_untracked(Selection::active));
            let rows = (page.get().1 / ROW).floor().max(2.0) as usize - 1;
            let to = match event.key.as_str() {
                "ArrowUp" => row.saturating_sub(1),
                "ArrowDown" => row + 1,
                "PageUp" => row.saturating_sub(rows),
                "PageDown" => row + rows,
                "Home" => 0,
                "End" => count,
                "Enter" => return open.iter().filter(|_| row < count).for_each(|open| open(row)),
                _ => return,
            };
            chosen.update(|chosen| go(chosen, to.min(count.saturating_sub(1)), event.modifiers));
        })
        .role(AccessibilityRole::Listbox)
        .label(name)
        .accessibility_value(move || {
            // Hundreds of names say nothing.
            let rows = chosen_rows().into_iter().filter(|row| *row < count.get()).take(5);
            AccessibilityValue {
                text: Some(rows.map(|row| spoken(row)).collect::<Vec<_>>().join("; ").into()),
                ..AccessibilityValue::default()
            }
        })
        .border_1()
        .border_color(move || if has_keyboard.get() { ACCENT } else { FIELD_LINE })
        .bg(PAPER)
        .child(items)
}

/// The rows chosen in a list of so many.
pub fn chosen_of(chosen: Signal<Selection>, count: usize) -> Vec<usize> {
    let ranges = chosen.with_untracked(|chosen| chosen.ranges().to_vec());
    ranges.into_iter().flatten().filter(|row| *row < count).collect()
}
