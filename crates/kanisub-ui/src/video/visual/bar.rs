//! The buttons of the tools beside the picture, and what is said over it.

use std::time::Duration;

use kanisub_core::visual::Kind;
use nsh_core::prelude::*;

use super::VisualCommand;
use crate::{
    command::Command,
    editor::{Editor, Place},
    theme::*,
    video::{Size, VideoCommand},
    widgets::{icon_button, pressed},
};

/// A button with the line around it, and the gap to the next.
const EACH: f32 = 26.0;

fn button(editor: Editor, what: VisualCommand) -> impl IntoElement {
    let command = Command::Video(VideoCommand::Visual(what));
    // What is off says why.
    let says = move || match what.reason(editor) {
        Some(why) => format!("{} – {why}", command.hint(editor)),
        None => command.hint(editor),
    };
    let press = move || {
        what.run(editor);
        // Its keys are for the picture.
        if what != VisualCommand::Help {
            editor.focus(Place::Video);
        }
    };
    pressed(icon_button(move || what.icon(), says, move || what.enabled(editor), press), move || {
        what.is_on(editor) == Some(true)
    })
}

/// `commands` from top to bottom, in as many columns as `rows` make of them.
fn columns(editor: Editor, commands: &'static [VisualCommand], rows: Memo<usize>) -> impl IntoElement {
    dynamic(move || {
        let mut all = view().flex_row();
        for some in commands.chunks(rows.get()) {
            let mut column = view().gap(px(1.0));
            for what in some {
                column = column.child(button(editor, *what));
            }
            all = all.child(column);
        }
        all
    })
}

const TOOLS: [VisualCommand; 8] = {
    let mut all = [VisualCommand::Help; 8];
    let mut at = 0;
    while at < VisualCommand::TOOLS.len() {
        all[at] = VisualCommand::TOOLS[at];
        at += 1;
    }
    all
};

/// In Aegisub's order, with those of the chosen tool beside them.
pub fn bar(editor: Editor) -> impl IntoElement {
    let visual = editor.video.visual;
    let height = signal(px(0.0));
    let rows = computed(move || (((f32::from(height.get()) - 5.0) / EACH) as usize).clamp(4, 8));
    let is = move |kind: Kind| computed(move || visual.is_on(editor) && visual.kind.get().0 == kind);
    let (is_drag, is_clip) = (is(Kind::Drag), is(Kind::VectorClip));
    view()
        .flex_none()
        .min_h(px(0.0))
        .overflow_hidden()
        .on_layout(move |bounds: &Bounds<Points>| height.set(bounds.size.height))
        .flex_row()
        .p(px(2.0))
        .bg(WINDOW)
        .border_r_1()
        .border_color(LINE)
        .child(columns(editor, &TOOLS, rows))
        .child(when(move || is_drag.get(), move || own(editor, &[VisualCommand::ToggleMove], rows)))
        .child(when(move || is_clip.get(), move || own(editor, &VisualCommand::MODES, rows)))
}

/// The buttons of the chosen tool alone.
fn own(editor: Editor, commands: &'static [VisualCommand], rows: Memo<usize>) -> impl IntoElement {
    view().flex_row().ml(px(2.0)).pl(px(2.0)).border_l_1().border_color(LINE).child(columns(editor, commands, rows))
}

/// What is said over the picture: how to get back from the whole window, and
/// why the chosen tool shows nothing, when its line is not on the picture.
pub fn notes(editor: Editor) -> impl IntoElement {
    let visual = editor.video.visual;
    let lacks = computed(move || {
        let is_idle = visual.is_on(editor) && !editor.playing.get();
        is_idle
            && visual.tool.with(|tool| match tool.kind {
                Kind::Standard => false,
                Kind::Drag => tool.handles.is_empty(),
                _ => tool.active.is_none(),
            })
    });
    let no_line = move || match Command::ToStart.keys(editor) {
        Some(keys) => t!("visual.no_line_keys", keys = keys),
        None => t!("visual.no_line"),
    };
    // The menus are gone while the video has the whole window. The way back
    // is said when that begins, and then leaves the picture free.
    let is_new = signal(false);
    effect(move || {
        let is_whole = editor.video.size.get() == Size::Whole;
        is_new.set(is_whole);
        if is_whole {
            spawn(async move {
                timer(Duration::from_secs(5)).await;
                is_new.set(false);
            });
        }
    });
    let note = |says: Reactive<SharedString>| {
        let says = text(says).text_size(SMALL).text_color(TEXT);
        view().px(px(8.0)).py(px(3.0)).rounded(px(3.0)).bg(RAISED).border_1().border_color(FIELD_LINE).child(says)
    };
    view()
        .absolute()
        .top(px(6.0))
        .left(px(6.0))
        .right(px(6.0))
        .items_center()
        .gap(px(4.0))
        .pointer_events(PointerEvents::None)
        .child(when(move || is_new.get(), move || note((|| t!("video.leave_fill")).into_reactive())))
        .child(when(move || lacks.get(), move || note(no_line.into_reactive())))
}
