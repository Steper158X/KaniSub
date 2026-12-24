//! The list of lines. Only the rows in view exist, however long the script.

use std::{cell::Cell, rc::Rc};

use kanisub_core::{Selection, Span, tags, time};
use nsh_core::{
    AccessibilityValue, TouchEvent, TouchPhase,
    keymap::{Keystroke, Modifiers},
    prelude::*,
};

use crate::{
    editor::{Editor, Place},
    platform::fonts,
    settings::Settings,
    theme::*,
};

/// What a row shows, made in one go: cells change only when their part does.
#[derive(Clone, PartialEq, Default)]
struct Row {
    number: String,
    layer: String,
    start: String,
    end: String,
    cps: Option<u32>,
    style: SharedString,
    actor: SharedString,
    effect: SharedString,
    text: String,
    comment: bool,
}

/// How a row stands out.
#[derive(Clone, Copy, PartialEq, Default)]
struct State {
    selected: bool,
    active: bool,
    comment: bool,
    in_frame: bool,
    /// Shows at the same time as the active line.
    overlaps: bool,
}

impl State {
    fn background(self) -> AdaptiveColor {
        match self {
            State { selected: true, comment: true, .. } => ROW_SELECTED_COMMENT,
            State { selected: true, .. } => ROW_SELECTED,
            State { in_frame: true, .. } => ROW_IN_FRAME,
            State { comment: true, .. } => ROW_COMMENT,
            _ => PAPER,
        }
    }
}

/// Widths of the columns but the text, which takes the rest. A column none
/// of whose cells has anything is not shown.
#[derive(Clone, Copy, PartialEq)]
struct Columns {
    number: Points,
    layer: Points,
    time: Points,
    cps: Points,
    style: Points,
    actor: Points,
    effect: Points,
}

impl Columns {
    fn of(editor: Editor, size: u32) -> Self {
        let font = format!("{size}px {FONT}");
        let width = |text: &str| measure_text(&font, text) + px(11.0);
        editor.with_document(|d| {
            // The widest names, by letters: measuring 100,000 would take longer
            // than reading the file did.
            let mut widest: [&str; 3] = [""; 3];
            let mut layers = false;
            for (_, line) in d.iter() {
                layers |= line.layer != 0;
                for (widest, text) in widest.iter_mut().zip([&line.style, &line.actor, &line.effect]) {
                    if text.len() > widest.len() {
                        *widest = text;
                    }
                }
            }
            let named = |text: &str, header: String| {
                if text.is_empty() { px(0.0) } else { width(text).max(width(&header)).min(px(220.0)) }
            };
            Columns {
                number: width(&"0".repeat(d.len().to_string().len().max(2))) + px(10.0),
                layer: if layers { width("00") } else { px(0.0) },
                time: width("0:00:00.00"),
                cps: width("CPS").max(width("0000")),
                style: named(widest[0], t!("grid.style")),
                actor: named(widest[1], t!("grid.actor")),
                effect: named(widest[2], t!("grid.effect")),
            }
        })
    }
}

/// `text` as the grid shows it: each `{...}` of override tags as one sign.
fn without_tags(text: &str) -> String {
    let mut shown = String::with_capacity(text.len());
    let mut rest = text;
    while let Some((before, tags)) = rest.split_once('{') {
        let Some((_, after)) = tags.split_once('}') else { break };
        shown.push_str(before);
        shown.push('◦');
        rest = after;
    }
    shown.push_str(rest);
    shown
}

/// `whitespace_nowrap` says more than `truncate` here: nsh measures a text that
/// may wrap a second time, to see how many of its lines fit.
fn cell(content: impl IntoReactive<SharedString>, width: impl IntoReactive<Length>, height: Memo<Points>) -> Text {
    text(content).w(width).flex_none().h(move || height.get()).px(px(5.0)).truncate().whitespace_nowrap()
}

fn row(
    editor: Editor,
    settings: Settings,
    columns: Memo<Columns>,
    height: Memo<Points>,
    active_span: Memo<Span>,
    at: Position,
) -> impl IntoElement {
    // An edit asks every row whether it is the one: comparing the line is
    // cheaper than making what the row shows.
    let own = computed(move || {
        let index = at.index();
        editor.with_document(|d| d.span(index).zip(d.line(index).cloned()))
    });
    let data = computed(move || {
        own.with(|own| {
            let Some((span, line)) = own else { return Row::default() };
            let span = *span;
            Row {
                number: (at.index() + 1).to_string(),
                layer: line.layer.to_string(),
                start: time::format(span.start),
                end: time::format(span.end),
                cps: tags::cps(&line.text, span.duration(), tags::Ignore::ALL),
                style: line.style.to_string().into(),
                actor: line.actor.to_string().into(),
                effect: line.effect.to_string().into(),
                text: if settings.hide_tags.get() { without_tags(&line.text) } else { line.text.to_string() },
                comment: line.comment,
            }
        })
    });
    let state = computed(move || {
        let index = at.index();
        let (selected, active) = editor.selection.with(|s| (s.contains(index), s.active()));
        let (now, other) = (editor.time.get(), active_span.get());
        own.with(|own| {
            let Some((span, line)) = own else { return State::default() };
            State {
                selected,
                active: index == active,
                comment: line.comment,
                in_frame: !line.comment && span.start <= now && now < span.end,
                overlaps: index != active && !line.comment && span.start < other.end && other.start < span.end,
            }
        })
    });
    let ink = move || if state.with(|s| s.overlaps) { ERROR } else { TEXT };
    let line = move |part: fn(&Row) -> String, width: fn(&Columns) -> Points| {
        cell(move || data.with(part), move || columns.with(width), height)
    };
    let time_cell = move |part: fn(&Row) -> String| {
        line(part, |c| c.time).text_color(ink).style_when(move || state.with(|s| s.overlaps), |s| s.underline())
    };
    view()
        .h(move || height.get())
        .flex_row()
        .bg(move || state.get().background())
        .text_color(TEXT)
        .text_size(move || px(settings.grid_text.get() as f32))
        .line_height(move || height.get())
        .style_when(move || state.with(|s| s.comment), |s| s.italic())
        .border_b_1()
        .border_color(LINE)
        .child(
            // The number, with a mark while the line is in the picture.
            view()
                .flex_row()
                .flex_none()
                .bg(GRID_NUMBERS)
                .border_r_1()
                .border_color(LINE)
                .child(
                    view()
                        .w(px(4.0))
                        .h_full()
                        .bg(move || if state.with(|s| s.in_frame) { ACCENT } else { GRID_NUMBERS }),
                )
                .child(
                    line(|r| r.number.clone(), |c| c.number - px(4.0))
                        .text_right()
                        .text_color(move || if state.with(|s| s.selected) { TEXT } else { FAINT })
                        .style_when(move || state.with(|s| s.selected), |s| s.font_weight(FontWeight::BOLD)),
                ),
        )
        .child(when(
            move || columns.with(|c| c.layer > px(0.0)),
            move || line(|r| r.layer.clone(), |c| c.layer).text_right(),
        ))
        .child(time_cell(|r| r.start.clone()))
        .child(time_cell(|r| r.end.clone()))
        .child(
            line(|r| r.cps.map(|c| c.to_string()).unwrap_or_default(), |c| c.cps)
                .text_right()
                .text_color(move || match data.with(|r| r.cps) {
                    Some(cps) if cps >= settings.cps_error.get() => ERROR,
                    Some(cps) if cps >= settings.cps_warning.get() => WARNING,
                    _ => TEXT,
                })
                .style_when(
                    move || data.with(|r| r.cps).is_some_and(|c| c >= settings.cps_error.get()),
                    |s| s.font_weight(FontWeight::BOLD),
                ),
        )
        .child(line(|r| r.style.to_string(), |c| c.style))
        .child(when(move || columns.with(|c| c.actor > px(0.0)), move || line(|r| r.actor.to_string(), |c| c.actor)))
        .child(when(move || columns.with(|c| c.effect > px(0.0)), move || line(|r| r.effect.to_string(), |c| c.effect)))
        .child(
            text(move || data.with(|r| r.text.clone()))
                .flex_1()
                .min_w(px(0.0))
                .h(move || height.get())
                .px(px(5.0))
                .truncate()
                .whitespace_nowrap(),
        )
        .child(when(
            move || state.with(|s| s.active),
            || view().absolute().inset_0().border_1().border_color(ACCENT).pointer_events(PointerEvents::None),
        ))
}

fn header(columns: Memo<Columns>, height: Memo<Points>, settings: Settings) -> impl IntoElement {
    let title =
        move |label: fn() -> String, width: fn(&Columns) -> Points| cell(label, move || columns.with(width), height);
    view()
        .h(move || height.get())
        .flex_none()
        .flex_row()
        .bg(GRID_HEADER)
        .text_color(TEXT)
        .text_size(move || px(settings.grid_text.get() as f32))
        .line_height(move || height.get())
        .border_t_1()
        .border_b_1()
        .border_color(LINE)
        .child(title(|| "#".to_owned(), |c| c.number + px(1.0)).text_right())
        .child(when(move || columns.with(|c| c.layer > px(0.0)), move || title(|| t!("grid.layer"), |c| c.layer)))
        .child(title(|| t!("grid.start"), |c| c.time))
        .child(title(|| t!("grid.end"), |c| c.time))
        .child(title(|| t!("grid.cps"), |c| c.cps))
        .child(title(|| t!("grid.style"), |c| c.style))
        .child(when(move || columns.with(|c| c.actor > px(0.0)), move || title(|| t!("grid.actor"), |c| c.actor)))
        .child(when(move || columns.with(|c| c.effect > px(0.0)), move || title(|| t!("grid.effect"), |c| c.effect)))
        .child(cell(|| t!("grid.text"), px(200.0), height))
}

/// A press on row `row` with these keys held.
fn press(selection: &mut Selection, row: usize, keys: Modifiers) {
    match keys {
        Modifiers { shift: true, .. } => selection.extend_to(row),
        Modifiers { ctrl: true, .. } => selection.toggle(row),
        _ => *selection = Selection::at(row),
    }
}

/// The active line as a screen reader says it.
fn spoken(editor: Editor) -> String {
    let Some((span, line)) = editor.active_line() else { return String::new() };
    let row = editor.active() + 1;
    format!("{row}, {} – {}, {}", time::format(span.start), time::format(span.end), without_tags(&line.text))
}

pub fn grid(editor: Editor, settings: Settings) -> impl IntoElement {
    let columns = computed(move || {
        editor.opened.get();
        let _ = locale();
        let size = settings.grid_text.get();
        untracked(|| Columns::of(editor, size))
    });
    let height = computed(move || px((settings.grid_text.get() as f32 * 1.7).round()));
    let active_span = computed(move || {
        let row = editor.active();
        editor.with_document(|d| d.span(row)).unwrap_or_default()
    });
    let list_ref = editor.rows_view;

    // Keeps the active line in view.
    let seen = Rc::new(Cell::new((px(0.0), px(0.0))));
    let shown = seen.clone();
    effect(move || {
        let (row, height) = (editor.active() as f32, height.get());
        let _ = editor.opened.get();
        let (offset, size) = shown.get();
        let top = height * row;
        if top < offset {
            list_ref.scroll_to_offset(top, false);
        } else if size > px(0.0) && top + height > offset + size {
            list_ref.scroll_to_offset(top + height - size, false);
        }
    });

    // Dragging over rows selects them. The rows are all as high, so the way
    // the pointer went says which one it is over.
    let drag = Rc::new(Cell::new(None::<(usize, Points)>));
    let last_press = Rc::new(Cell::new(None::<(usize, std::time::Duration)>));
    let (page, laid_out) = (seen.clone(), seen.clone());
    let count = computed(move || editor.count());

    let rows = list(count, move |at| {
        let (drag, last_press) = (drag.clone(), last_press.clone());
        view()
            .on_touch(move |touch: &TouchEvent| {
                let Some(point) = touch.points.iter().find(|p| p.changed) else { return };
                let index = at.index();
                match touch.phase {
                    TouchPhase::Start => {
                        editor.grid.focus();
                        drag.set(Some((index, point.page.y - point.location.y)));
                        editor.select(|s| press(s, index, touch.modifiers));
                        let now = std::time::Duration::from_secs_f64(touch.timestamp.max(0.0) / 1000.0);
                        let twice = last_press
                            .replace(Some((index, now)))
                            .is_some_and(|(row, before)| row == index && now.saturating_sub(before).as_millis() < 400);
                        if twice && let Some((span, _)) = untracked(|| editor.active_line()) {
                            editor.seek(span.start);
                        }
                    }
                    TouchPhase::Move => {
                        let Some((from, top)) = drag.get() else { return };
                        let rows = ((point.page.y - top) / height.get_untracked()).floor() as isize;
                        let to = from.saturating_add_signed(rows).min(count.get_untracked().saturating_sub(1));
                        if editor.selection.with_untracked(|s| s.active()) != to {
                            editor.select(|s| s.extend_to(to));
                        }
                    }
                    _ => drag.set(None),
                }
            })
            // The menu that opens is about the row under the pointer.
            .on_mouse_up(move |mouse: &MouseEvent| {
                let index = at.index();
                if mouse.button == Some(MouseButton::Right) && !editor.selection.with_untracked(|s| s.contains(index)) {
                    editor.select(|s| *s = Selection::at(index));
                }
            })
            .child(row(editor, settings, columns, height, active_span, at))
    })
    .element_ref(&list_ref)
    .estimated_item_size(height.get_untracked())
    // A browser tells of no scrolling before the first.
    .on_layout(move |bounds: &Bounds<Points>| laid_out.set((laid_out.get().0, bounds.size.height)))
    .on_scroll(move |event: &ScrollEvent| seen.set((event.offset.y, event.size.height)))
    .flex_1();

    let moves = ["up", "down", "pageup", "pagedown", "home", "end"];
    let keys = moves.iter().flat_map(|k| [(*k).to_owned(), format!("shift+{k}")]);
    let keys = keys.filter_map(|k| Keystroke::parse(&k, os()).ok());
    view()
        .element_ref(&editor.grid)
        .focusable(true)
        .capture_keys(KeyCapture::keys(keys))
        .on_focus(move || editor.last_place.set(Place::Grid))
        .on_key_down(move |event: &KeyEvent| {
            let count = count.get_untracked();
            let row = editor.selection.with_untracked(|s| s.active());
            let rows = (page.get().1 / height.get_untracked()).floor().max(1.0) as usize;
            let to = match event.key.as_str() {
                "ArrowUp" => row.saturating_sub(1),
                "ArrowDown" => row + 1,
                "PageUp" => row.saturating_sub(rows),
                "PageDown" => row + rows,
                "Home" => 0,
                "End" => count,
                "Enter" => return editor.focus(Place::Text),
                _ => return,
            };
            if event.modifiers.ctrl {
                return;
            }
            let to = to.min(count.saturating_sub(1));
            editor.select(|s| if event.modifiers.shift { s.extend_to(to) } else { *s = Selection::at(to) });
        })
        .label(|| t!("grid.name"))
        // One control that says the active line. As views of their own the
        // cells would each tell every listening program that they changed, which
        // took longer than drawing them: 7 of 12 ms for a page.
        .accessibility_value(move || AccessibilityValue {
            text: Some(spoken(editor).into()),
            ..AccessibilityValue::default()
        })
        .flex_1()
        .min_h(px(60.0))
        .bg(PAPER)
        .font_family(fonts::interface())
        .child(header(columns, height, settings))
        .child(rows.accessibility_elements_hidden(true))
}

#[cfg(test)]
mod tests {
    use super::without_tags;

    #[test]
    fn tags_show_as_one_sign() {
        assert_eq!(without_tags(r"{\i1}ที่นี่{\i0} ok"), "◦ที่นี่◦ ok");
        assert_eq!(without_tags("open { brace"), "open { brace");
    }
}
