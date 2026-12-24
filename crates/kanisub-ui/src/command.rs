//! What the user can ask for, once: menus, the toolbar and the keyboard all
//! read this table.

use nsh_core::{keymap::When, prelude::*};

use crate::{
    editor::{Dock, Editor, Losing, Modal},
    icons::Icon,
    settings::Settings,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    New,
    Open,
    Save,
    SaveAs,
    Quit,
    Undo,
    Redo,
    Insert,
    Duplicate,
    Delete,
    Cut,
    Copy,
    Paste,
    SelectAll,
    Find,
    Shift,
    PlayPause,
    PlayLine,
    PreviousLine,
    NextLine,
    ToStart,
    ToEnd,
    Preferences,
    About,
}

impl Command {
    pub const ALL: [Command; 24] = [
        Command::New,
        Command::Open,
        Command::Save,
        Command::SaveAs,
        Command::Quit,
        Command::Undo,
        Command::Redo,
        Command::Insert,
        Command::Duplicate,
        Command::Delete,
        Command::Cut,
        Command::Copy,
        Command::Paste,
        Command::SelectAll,
        Command::Find,
        Command::Shift,
        Command::PlayPause,
        Command::PlayLine,
        Command::PreviousLine,
        Command::NextLine,
        Command::ToStart,
        Command::ToEnd,
        Command::Preferences,
        Command::About,
    ];

    pub fn label(self) -> String {
        match self {
            Command::New => t!("command.new"),
            Command::Open => t!("command.open"),
            Command::Save => t!("command.save"),
            Command::SaveAs => t!("command.save_as"),
            Command::Quit => t!("command.quit"),
            Command::Undo => t!("command.undo"),
            Command::Redo => t!("command.redo"),
            Command::Insert => t!("command.insert"),
            Command::Duplicate => t!("command.duplicate"),
            Command::Delete => t!("command.delete"),
            Command::Cut => t!("command.cut"),
            Command::Copy => t!("command.copy"),
            Command::Paste => t!("command.paste"),
            Command::SelectAll => t!("command.select_all"),
            Command::Find => t!("command.find"),
            Command::Shift => t!("command.shift"),
            Command::PlayPause => t!("command.play_pause"),
            Command::PlayLine => t!("command.play_line"),
            Command::PreviousLine => t!("command.previous_line"),
            Command::NextLine => t!("command.next_line"),
            Command::ToStart => t!("command.to_start"),
            Command::ToEnd => t!("command.to_end"),
            Command::Preferences => t!("command.preferences"),
            Command::About => t!("command.about"),
        }
    }

    pub fn icon(self) -> Option<Icon> {
        Some(match self {
            Command::New => Icon::New,
            Command::Open => Icon::Open,
            Command::Save => Icon::Save,
            Command::Undo => Icon::Undo,
            Command::Redo => Icon::Redo,
            Command::Insert => Icon::Add,
            Command::Duplicate => Icon::Duplicate,
            Command::Delete => Icon::Delete,
            Command::Find => Icon::Search,
            Command::Shift => Icon::Clock,
            Command::PlayPause => Icon::Play,
            Command::Preferences => Icon::Settings,
            Command::PreviousLine => Icon::Previous,
            Command::NextLine => Icon::Next,
            _ => return None,
        })
    }

    /// The keystroke, and whether it works while a text is being typed.
    pub fn shortcut(self) -> Option<(&'static str, When)> {
        Some(match self {
            Command::New => ("mod+n", When::Always),
            Command::Open => ("mod+o", When::Always),
            Command::Save => ("mod+s", When::Always),
            Command::SaveAs => ("mod+shift+s", When::Always),
            Command::Quit => ("mod+q", When::Always),
            Command::Undo => ("mod+z", When::Always),
            Command::Redo => ("mod+y", When::Always),
            Command::Insert => ("insert", When::NotEditing),
            Command::Duplicate => ("mod+d", When::Always),
            Command::Delete => ("delete", When::NotEditing),
            Command::Cut => ("mod+x", When::NotEditing),
            Command::Copy => ("mod+c", When::NotEditing),
            Command::Paste => ("mod+v", When::NotEditing),
            Command::SelectAll => ("mod+a", When::NotEditing),
            Command::Find => ("mod+f", When::Always),
            Command::Shift => ("mod+i", When::Always),
            Command::PlayPause => ("mod+p", When::Always),
            Command::PlayLine => ("mod+r", When::Always),
            Command::PreviousLine => ("mod+up", When::Always),
            Command::NextLine => ("mod+down", When::Always),
            Command::ToStart => ("mod+1", When::Always),
            Command::ToEnd => ("mod+2", When::Always),
            _ => return None,
        })
    }

    /// The keystroke as it is printed in a menu.
    pub fn keys(self) -> Option<String> {
        let (keys, _) = self.shortcut()?;
        let names = keys.split('+').map(|key| match key {
            "mod" => "Ctrl".to_owned(),
            key => key[..1].to_uppercase() + &key[1..],
        });
        Some(names.collect::<Vec<_>>().join("+"))
    }

    pub fn enabled(self, editor: Editor) -> bool {
        match self {
            Command::Undo => editor.can_undo(),
            Command::Redo => editor.can_redo(),
            Command::PreviousLine => editor.active() > 0,
            Command::NextLine => editor.active() + 1 < editor.count(),
            _ => true,
        }
    }

    pub fn run(self, editor: Editor) {
        if !untracked(|| self.enabled(editor)) {
            return;
        }
        match self {
            Command::New => editor.leave(Losing::New),
            Command::Open => editor.leave(Losing::Open),
            Command::Save => editor.save(false),
            Command::SaveAs => editor.save(true),
            Command::Quit => editor.leave(Losing::Quit),
            Command::Undo => editor.undo(),
            Command::Redo => editor.redo(),
            Command::Insert => editor.insert_after(),
            Command::Duplicate => editor.duplicate(),
            Command::Delete => editor.delete(),
            Command::Cut => {
                editor.copy();
                editor.delete();
            }
            Command::Copy => editor.copy(),
            Command::Paste => editor.paste(),
            Command::SelectAll => {
                let count = editor.document().len();
                editor.select(|s| s.select_all(count));
            }
            Command::Find => editor.find.update(|f| *f = Some(f.unwrap_or(Dock::Right))),
            Command::Shift => editor.modal.set(Some(Modal::Shift)),
            Command::PlayPause => editor.play_pause(),
            Command::PlayLine => editor.play_line(),
            Command::PreviousLine => editor.go_to(editor.selection.with_untracked(|s| s.active()) - 1),
            Command::NextLine => editor.go_to(editor.selection.with_untracked(|s| s.active()) + 1),
            Command::ToStart | Command::ToEnd => {
                if let Some((span, _)) = untracked(|| editor.active_line()) {
                    editor.seek(if self == Command::ToStart { span.start } else { span.end });
                }
            }
            Command::Preferences => editor.modal.set(Some(Modal::Preferences)),
            Command::About => editor.modal.set(Some(Modal::About)),
        }
    }
}

/// Binds the keyboard. Keys do nothing behind an open dialog.
pub fn bind(editor: Editor) {
    for command in Command::ALL {
        // nsh keeps Ctrl+Q for itself; it asks `on_quit_request` first.
        let Some((keys, when)) = command.shortcut().filter(|_| command != Command::Quit) else { continue };
        let options = KeyOptions {
            when,
            repeat: matches!(command, Command::Undo | Command::Redo | Command::PreviousLine | Command::NextLine),
            // The text field has an undo of its own; the script's includes it.
            over_focused: true.into(),
            ..KeyOptions::default()
        };
        on_key_with(keys, options, move |_| {
            if editor.modal.with_untracked(Option::is_none) {
                command.run(editor);
            }
        });
    }
}

/// Plays and pauses from any program, while the user wants that.
pub fn bind_everywhere(editor: Editor, settings: Settings) {
    effect(move || {
        if settings.global_play_key.get() {
            let free = nsh_core::element::desktop::register_global_shortcut("ctrl+alt+p", move || editor.play_pause());
            spawn(async move {
                let free = free.await;
                log::info!("global play key registered: {free}");
                if !free {
                    editor.status.set(crate::editor::Status::KeyTaken);
                }
            });
        }
    });
}
