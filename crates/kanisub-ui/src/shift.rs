//! Shifting lines in time, by milliseconds or by frames, with what was shifted
//! before in a list.

use kanisub_core::{
    Edit,
    shift::{self, By, Ends, Which},
    time,
};
use nsh_base::button;
use nsh_core::prelude::*;
use serde_json::{Value, json};

use crate::{
    editor::{Editor, Status},
    fields::{number, time_input},
    platform::settings as store,
    settings::{Settings, kept, once},
    theme::*,
    tool::{Action, Dock, Panel, choices, group, one},
    widgets::{field, live_field, one_of, small_button},
};

const HISTORY: &str = "shift_history";
/// Shifts that are kept.
const MOST_KEPT: usize = 50;

/// A shift that was made.
#[derive(Debug, Clone, PartialEq)]
struct Past {
    /// The name of the file.
    file: String,
    is_by_time: bool,
    /// Milliseconds or frames.
    amount: i32,
    is_backward: bool,
    which: usize,
    ends: usize,
    /// The rows that were selected, counted from one, first and last.
    selected: Vec<(usize, usize)>,
}

impl Past {
    fn write(&self) -> Value {
        json!([self.file, self.is_by_time, self.amount, self.is_backward, self.which, self.ends, self.selected])
    }

    fn read(value: Value) -> Option<Self> {
        let (file, is_by_time, amount, is_backward, which, ends, selected) = serde_json::from_value(value).ok()?;
        Some(Past { file, is_by_time, amount, is_backward, which, ends, selected })
    }

    /// A row of the list.
    fn text(&self) -> String {
        let file = if self.file.is_empty() { t!("file.untitled") } else { self.file.clone() };
        let amount =
            if self.is_by_time { time::format(self.amount) } else { t!("shift.some_frames", count = self.amount) };
        let way = if self.is_backward { t!("shift.back") } else { t!("shift.on") };
        let ends = match self.ends {
            1 => t!("shift.past_start"),
            2 => t!("shift.past_end"),
            _ => t!("shift.past_both"),
        };
        let lines = match self.which {
            1 => {
                let rows = self.selected.iter().map(|(first, last)| match first == last {
                    true => first.to_string(),
                    false => format!("{first}-{last}"),
                });
                t!("shift.past_selected", rows = rows.collect::<Vec<_>>().join(";"))
            }
            2 => t!("shift.past_onward", row = self.selected.first().map_or(1, |rows| rows.0)),
            _ => t!("shift.past_all"),
        };
        format!("{file}, {amount} {way}, {ends}, {lines}")
    }
}

/// What to shift by, kept while the panel is closed.
#[derive(Clone, Copy, PartialEq)]
pub struct Shifting {
    is_by_time: Signal<bool>,
    time: Signal<i32>,
    frames: Signal<i32>,
    is_backward: Signal<bool>,
    which: Signal<usize>,
    ends: Signal<usize>,
    history: Signal<Vec<Past>>,
}

impl Shifting {
    pub fn load() -> Self {
        Shifting {
            is_by_time: *kept("shift_by_time", true),
            time: *kept("shift_time", 0),
            frames: *kept("shift_frames", 0),
            is_backward: *kept("shift_backward", true),
            which: *kept("shift_which", 0),
            ends: *kept("shift_ends", 0),
            history: once(HISTORY, || {
                let past = store::read(HISTORY).and_then(|kept| serde_json::from_str::<Vec<Value>>(&kept).ok());
                signal(past.unwrap_or_default().into_iter().filter_map(Past::read).collect())
            }),
        }
    }

    fn keep(&self) {
        let past = self.history.with_untracked(|past| past.iter().map(Past::write).collect::<Vec<_>>());
        store::write(HISTORY, json!(past).to_string());
    }

    fn load_past(&self, past: &Past) {
        batch(|| {
            if past.is_by_time {
                self.time.set(past.amount)
            } else {
                self.frames.set(past.amount)
            }
            self.is_by_time.set(past.is_by_time);
            self.is_backward.set(past.is_backward);
            self.which.set(past.which);
            self.ends.set(past.ends);
        });
    }
}

impl Editor {
    /// Without a video there are no frames to shift by.
    fn shifts_by_time(&self) -> bool {
        self.shifting.is_by_time.get() || !self.video.has_rate()
    }

    fn rows_to_shift(&self) -> Vec<std::ops::Range<usize>> {
        let which = Which::EACH.get(self.shifting.which.get()).copied().unwrap_or_default();
        let count = self.count();
        self.selection.with(|selection| which.rows(selection.ranges(), count))
    }

    /// For measuring.
    pub(crate) fn shift_by_frames(self, frames: i32) {
        self.shifting.is_by_time.set(false);
        self.shifting.frames.set(frames);
        self.shift_lines();
    }

    fn shift_lines(self) {
        let shifting = self.shifting;
        let (is_by_time, rows) = untracked(|| (self.shifts_by_time(), self.rows_to_shift()));
        let amount = if is_by_time { shifting.time } else { shifting.frames }.get_untracked();
        self.close_tool();
        if is_by_time && amount == 0 {
            return;
        }
        let is_backward = shifting.is_backward.get_untracked();
        let by = if is_backward { -amount } else { amount };
        let ends = Ends::EACH.get(shifting.ends.get_untracked()).copied().unwrap_or_default();
        let rate = untracked(|| self.video.rate());
        self.seal();
        self.edit(Edit::Times, |document| {
            shift::shift(document, &rows, ends, if is_by_time { By::Time(by) } else { By::Frames(by, &rate) });
        });
        self.status.set(Status::Replaced(rows.iter().map(ExactSizeIterator::len).sum()));
        let past = Past {
            file: untracked(|| self.file_name()),
            is_by_time,
            amount,
            is_backward,
            which: shifting.which.get_untracked(),
            ends: shifting.ends.get_untracked(),
            selected: self
                .selection
                .with_untracked(|selection| selection.ranges().iter().map(|rows| (rows.start + 1, rows.end)).collect()),
        };
        shifting.history.update(|history| {
            history.insert(0, past);
            history.truncate(MOST_KEPT);
        });
        shifting.keep();
    }
}

/// A shift of the list. A press loads it.
fn past_row(shifting: Shifting, past: Past) -> impl IntoElement {
    let (shown, name) = (past.clone(), past.clone());
    button()
        .on_press(move || shifting.load_past(&past))
        .accessibility_label(move || Some(SharedString::from(name.text())))
        .w_full()
        .px(px(5.0))
        .py(px(3.0))
        .hover(|s| s.bg(HOVER))
        .focus_visible(|s| s.bg(HOVER))
        .child(text(move || shown.text()).text_size(SMALL).text_color(TEXT))
}

pub fn panel(editor: Editor, _settings: Settings) -> AnyElement {
    let shifting = editor.shifting;
    let is_by_time = move || editor.shifts_by_time();
    let by = |name: fn() -> String, on: Memo<bool>, choose: Box<dyn Fn()>, input: Input| {
        view()
            .flex_row()
            .items_center()
            .justify_between()
            .child(one_of(name, move || on.get(), choose))
            .child(field().w(px(110.0)).child(input))
    };
    let (time_place, frames_place) = (element_ref(), element_ref());
    let time_shown = computed(move || Some(shifting.time.get()));
    let time_field = time_input(
        || t!("shift.time"),
        time_shown,
        move |ms| {
            shifting.time.set(ms);
            shifting.is_by_time.set(true);
        },
        || {},
        || {},
        // The keyboard comes here at once, not where the user put the caret.
        true,
        time_place,
    )
    .auto_focus(untracked(is_by_time));
    let frames = move || shifting.frames.get().to_string();
    let take_frames = move |text: &str| {
        if let Some(count) = number(text) {
            // Less than zero is the other way.
            if count < 0 {
                shifting.is_backward.update(|back| *back = !*back);
            }
            shifting.frames.set(count.saturating_abs());
            shifting.is_by_time.set(false);
        }
    };
    let frames_field = live_field(frames, || t!("shift.frames"), take_frames, || {}, || {})
        .auto_focus(!untracked(is_by_time))
        .element_ref(&frames_place);
    let has_frames = computed(move || editor.video.has_rate());
    let amounts = view()
        .gap(px(6.0))
        .child(by(
            || t!("shift.time"),
            computed(is_by_time),
            Box::new(move || shifting.is_by_time.set(true)),
            time_field,
        ))
        .child(view().style_when(move || !has_frames.get(), |s| s.hidden()).child(by(
            || t!("shift.frames"),
            computed(move || !is_by_time()),
            Box::new(move || shifting.is_by_time.set(false)),
            frames_field,
        )))
        .child(
            choices()
                .child(one_of(
                    || t!("shift.forward"),
                    move || !shifting.is_backward.get(),
                    move || shifting.is_backward.set(false),
                ))
                .child(one_of(
                    || t!("shift.backward"),
                    move || shifting.is_backward.get(),
                    move || shifting.is_backward.set(true),
                )),
        );
    let list = |names: [fn() -> String; 3], of: Signal<usize>| {
        let mut all = view().gap(px(5.0));
        for (at, name) in names.into_iter().enumerate() {
            all = all.child(one(name, of, at));
        }
        all
    };
    let which = [|| t!("find.all_rows"), || t!("find.selected_rows"), || t!("shift.onward")];
    let ends = [|| t!("shift.both"), || t!("shift.start"), || t!("shift.end")];
    let count = computed(move || {
        let is_nothing = is_by_time() && shifting.time.get() == 0;
        if is_nothing { 0 } else { editor.rows_to_shift().iter().map(ExactSizeIterator::len).sum::<usize>() }
    });
    let past = dynamic(move || {
        let mut rows = view().py(px(2.0));
        for past in shifting.history.get() {
            rows = rows.child(past_row(shifting, past));
        }
        rows
    });
    let has_past = move || shifting.history.with(|history| !history.is_empty());
    let clear = small_button(
        || t!("shift.clear"),
        has_past,
        move || {
            shifting.history.set(Vec::new());
            shifting.keep();
        },
    );
    let history = view()
        .gap(px(5.0))
        .child(
            view()
                .h(px(110.0))
                .border_1()
                .border_color(FIELD_LINE)
                .bg(PAPER)
                .rounded(px(2.0))
                .child(scroll().child(past)),
        )
        .child(view().flex_row().child(clear));
    let contents = view()
        .gap(px(10.0))
        .child(group(|| t!("shift.by"), amounts))
        .child(group(|| t!("shift.which"), list(which, shifting.which)))
        .child(group(|| t!("shift.ends"), list(ends, shifting.ends)))
        .child(text(move || t!("shift.count", lines = count.get())).text_size(SMALL).text_color(TEXT))
        .child(group(|| t!("shift.history"), history));
    let ok = move || editor.shift_lines();
    Panel {
        title: Box::new(|| t!("command.shift")),
        dock: Dock::Right,
        width: 270.0,
        more: None,
        contents: contents.into_element(),
        fills: false,
        first: Some(if untracked(is_by_time) { time_place } else { frames_place }),
        enter: Some(Box::new(ok)),
        actions: vec![
            Action::new(|| t!("dialog.ok"), ok),
            Action::new(|| t!("dialog.cancel"), move || editor.close_tool()),
        ],
    }
    .show(editor)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn past_shifts_are_kept() {
        let past = Past {
            file: "ตอนที่ 1.ass".to_owned(),
            is_by_time: false,
            amount: 3,
            is_backward: true,
            which: 1,
            ends: 2,
            selected: vec![(1, 3), (5, 5)],
        };
        assert_eq!(Past::read(past.write()), Some(past));
        assert_eq!(Past::read(json!(["x"])), None);
    }
}
