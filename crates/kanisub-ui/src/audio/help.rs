//! How karaoke is timed, in a dialog.

use nsh_core::prelude::*;

use super::AudioCommand;
use crate::{
    command::Command,
    dialogs::{frame, label},
    editor::Editor,
    icons::{Icon, icon},
    theme::*,
};

type Say = fn() -> String;

/// The steps in the order they are done, each with a picture of its button.
const STEPS: [(Icon, Say, Say); 6] = [
    (Icon::Sing, || t!("karaoke.mode"), || t!("karaoke.help_mode")),
    (Icon::Split, || t!("karaoke.help_split"), || t!("karaoke.help_split_how")),
    (Icon::Syllables, || t!("karaoke.help_language"), || t!("karaoke.help_language_how")),
    (Icon::Shift, || t!("karaoke.help_time"), || t!("karaoke.help_time_how")),
    (Icon::Check, || t!("karaoke.help_accept"), || t!("karaoke.help_accept_how")),
    (Icon::Languages, || t!("command.kanji_timer"), || t!("karaoke.help_kanji")),
];

/// The keys as they are set now.
const KEYS: [AudioCommand; 11] = [
    AudioCommand::Next,
    AudioCommand::Previous,
    AudioCommand::PlaySelection,
    AudioCommand::PlayLine,
    AudioCommand::Longer,
    AudioCommand::Shorter,
    AudioCommand::LongerAll,
    AudioCommand::ShorterAll,
    AudioCommand::Commit,
    AudioCommand::CommitStay,
    AudioCommand::Syllables,
];

pub fn help(editor: Editor) -> impl IntoElement {
    let bold = |says: Say| label(says).font_weight(FontWeight::BOLD);
    let mut contents = view().gap(px(10.0));
    for (picture, name, says) in STEPS {
        contents = contents.child(
            view().flex_row().gap(px(10.0)).child(view().flex_none().text_color(TEXT).child(icon(picture))).child(
                view().flex_1().min_w(px(0.0)).gap(px(2.0)).child(bold(name)).child(label(says).line_height(px(18.0))),
            ),
        );
    }
    contents = contents.child(bold(|| t!("karaoke.help_keys")));
    for command in KEYS {
        let keys = move || Command::Audio(command).keys(editor).unwrap_or_else(|| "–".to_owned());
        contents = contents.child(
            view()
                .flex_row()
                .gap(px(10.0))
                .child(label(keys).w(px(110.0)).flex_none())
                .child(label(move || command.label()).flex_1()),
        );
    }
    contents = contents.child(label(|| t!("karaoke.help_row")).line_height(px(18.0)));
    let ok = move || editor.modal.set(None);
    frame(editor, || t!("karaoke.help"), 560.0, contents, (|| t!("dialog.close"), ok), Vec::new())
}
