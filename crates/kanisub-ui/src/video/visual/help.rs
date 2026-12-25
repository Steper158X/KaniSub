//! How the tools on the picture work, in a dialog.

use nsh_core::prelude::*;

use super::VisualCommand;
use crate::{
    command::Command,
    dialogs::{frame, label},
    editor::Editor,
    icons::icon,
    theme::*,
    video::VideoCommand,
};

type Say = fn() -> String;

/// For each tool, in the order of the buttons.
const TOOLS: [Say; 7] = [
    || t!("visual.help_standard"),
    || t!("visual.help_drag"),
    || t!("visual.help_rotate_z"),
    || t!("visual.help_rotate_xy"),
    || t!("visual.help_scale"),
    || t!("visual.help_clip"),
    || t!("visual.help_vector_clip"),
];

const KEYS: [Say; 4] =
    [|| t!("visual.help_arrows"), || t!("visual.help_next"), || t!("visual.help_do"), || t!("visual.help_leave")];

pub fn help(editor: Editor) -> impl IntoElement {
    let heading = |says: Say| label(says).font_weight(FontWeight::BOLD);
    let mut contents = view().gap(px(10.0)).child(label(|| t!("visual.help_all")));
    for (what, says) in VisualCommand::TOOLS.into_iter().zip(TOOLS) {
        let name = move || Command::Video(VideoCommand::Visual(what)).hint(editor);
        contents = contents.child(
            view().flex_row().gap(px(10.0)).child(view().flex_none().text_color(TEXT).child(icon(what.icon()))).child(
                view()
                    .flex_1()
                    .min_w(px(0.0))
                    .gap(px(2.0))
                    .child(label(name).font_weight(FontWeight::BOLD))
                    .child(label(says).line_height(px(18.0))),
            ),
        );
    }
    let keys = move || {
        let keys = Command::Video(VideoCommand::Visual(VisualCommand::Keyboard)).keys(editor);
        t!("visual.help_keyboard", keys = keys.unwrap_or_else(|| "Shift+Tab".to_owned()))
    };
    contents = contents.child(heading(|| t!("visual.keyboard"))).child(label(keys).line_height(px(18.0)));
    for says in KEYS {
        contents = contents.child(label(says).line_height(px(18.0)));
    }
    let ok = move || editor.modal.set(None);
    frame(editor, || t!("visual.help"), 560.0, contents, (|| t!("dialog.close"), ok), Vec::new())
}
