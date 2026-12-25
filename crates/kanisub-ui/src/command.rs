//! What the user can ask for, once: menus, the toolbar and the keyboard all
//! read this table.

use kanisub_core::edit::{self, Join, Side, SortBy, Times};
use nsh_core::{
    keymap::When::{self, Always, NotEditing},
    prelude::*,
};

use crate::{
    audio::AudioCommand,
    editor::{Dock, Editor, Modal},
    icons::Icon,
    platform::media,
    settings::{Settings, Tags},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    New,
    Open,
    /// The open file again, in a charset the user chooses.
    Reopen,
    OpenCopy,
    Save,
    SaveAs,
    Quit,
    Undo,
    Redo,
    Insert,
    InsertBefore,
    InsertAtTime,
    InsertBeforeAtTime,
    Duplicate,
    Delete,
    Cut,
    Copy,
    Paste,
    PasteOver,
    SelectAll,
    MoveUp,
    MoveDown,
    Swap,
    /// Of the active line: its text as it was before it was edited.
    Revert,
    Clear,
    /// Leaves the tags.
    ClearWords,
    InsertOriginal,
    Bold,
    Italic,
    Underline,
    Strikeout,
    /// At the caret: both parts keep the times, or share them.
    SplitKeep,
    SplitEstimate,
    SplitAtFrame,
    /// Copies the lines and cuts them at the shown picture.
    SplitBefore,
    SplitAfter,
    SplitKaraoke,
    Join(Join),
    Recombine,
    /// All lines, or only the selected ones.
    Sort(SortBy, bool),
    Find,
    FindNext,
    Shift,
    /// Each selected line starts where the one before it ends, or ends where
    /// the next one starts.
    CloseBefore,
    CloseAfter,
    CycleTags,
    Show(Tags),
    PlayPause,
    PlayLine,
    PreviousLine,
    NextLine,
    ToStart,
    ToEnd,
    Preferences,
    About,
    Audio(AudioCommand),
}

use Command::*;

impl Command {
    /// Those with a keystroke, in the order the preferences list them.
    pub const WITH_KEYS: &[Command] = &[
        New,
        Open,
        Save,
        SaveAs,
        Quit,
        Undo,
        Redo,
        Cut,
        Copy,
        Paste,
        PasteOver,
        SelectAll,
        Find,
        FindNext,
        Insert,
        Delete,
        MoveUp,
        MoveDown,
        SplitBefore,
        SplitAfter,
        PreviousLine,
        NextLine,
        Shift,
        PlayPause,
        PlayLine,
        ToStart,
        ToEnd,
    ];

    pub fn label(self) -> String {
        match self {
            New => t!("command.new"),
            Open => t!("command.open"),
            Reopen => t!("command.reopen"),
            OpenCopy => t!("command.open_copy"),
            Save => t!("command.save"),
            SaveAs => t!("command.save_as"),
            Quit => t!("command.quit"),
            Undo => t!("command.undo"),
            Redo => t!("command.redo"),
            Insert => t!("command.insert"),
            InsertBefore => t!("command.insert_before"),
            InsertAtTime => t!("command.insert_at_time"),
            InsertBeforeAtTime => t!("command.insert_before_at_time"),
            Duplicate => t!("command.duplicate"),
            Delete => t!("command.delete"),
            Cut => t!("command.cut"),
            Copy => t!("command.copy"),
            Paste => t!("command.paste"),
            PasteOver => t!("command.paste_over"),
            SelectAll => t!("command.select_all"),
            MoveUp => t!("command.move_up"),
            MoveDown => t!("command.move_down"),
            Swap => t!("command.swap"),
            Revert => t!("command.revert"),
            Clear => t!("command.clear"),
            ClearWords => t!("command.clear_words"),
            InsertOriginal => t!("command.insert_original"),
            Bold => t!("edit.bold"),
            Italic => t!("edit.italic"),
            Underline => t!("edit.underline"),
            Strikeout => t!("edit.strike"),
            SplitKeep => t!("command.split_keep"),
            SplitEstimate => t!("command.split_estimate"),
            SplitAtFrame => t!("command.split_at_frame"),
            SplitBefore => t!("command.split_before"),
            SplitAfter => t!("command.split_after"),
            SplitKaraoke => t!("command.split_karaoke"),
            Join(Join::Texts) => t!("command.join_texts"),
            Join(Join::First) => t!("command.join_first"),
            Join(Join::Karaoke) => t!("command.join_karaoke"),
            Recombine => t!("command.recombine"),
            Sort(SortBy::Start, _) => t!("sort.start"),
            Sort(SortBy::End, _) => t!("sort.end"),
            Sort(SortBy::Style, _) => t!("sort.style"),
            Sort(SortBy::Actor, _) => t!("sort.actor"),
            Sort(SortBy::Effect, _) => t!("sort.effect"),
            Sort(SortBy::Layer, _) => t!("sort.layer"),
            Find => t!("command.find"),
            FindNext => t!("find.next"),
            Shift => t!("command.shift"),
            CloseBefore => t!("command.close_before"),
            CloseAfter => t!("command.close_after"),
            CycleTags => t!("command.cycle_tags"),
            Show(Tags::Show) => t!("command.show_tags"),
            Show(Tags::Sign) => t!("command.simplify_tags"),
            Show(Tags::Hide) => t!("command.hide_tags"),
            PlayPause => t!("command.play_pause"),
            PlayLine => t!("command.play_line"),
            PreviousLine => t!("command.previous_line"),
            NextLine => t!("command.next_line"),
            ToStart => t!("command.to_start"),
            ToEnd => t!("command.to_end"),
            Preferences => t!("command.preferences"),
            About => t!("command.about"),
            Audio(command) => command.label(),
        }
    }

    pub fn icon(self) -> Option<Icon> {
        Some(match self {
            New => Icon::New,
            Open => Icon::Open,
            Reopen => Icon::Charset,
            OpenCopy => Icon::Recover,
            Save => Icon::Save,
            SaveAs => Icon::SaveAs,
            Undo => Icon::Undo,
            Redo => Icon::Redo,
            Insert | InsertAtTime => Icon::InsertAfter,
            InsertBefore | InsertBeforeAtTime => Icon::InsertBefore,
            Duplicate => Icon::Duplicate,
            Delete => Icon::Delete,
            Cut => Icon::Cut,
            Copy => Icon::Copy,
            Paste => Icon::Paste,
            PasteOver => Icon::PasteOver,
            SelectAll => Icon::SelectAll,
            MoveUp => Icon::MoveUp,
            MoveDown => Icon::MoveDown,
            Swap => Icon::Swap,
            SplitKeep | SplitEstimate | SplitAtFrame | SplitKaraoke => Icon::Split,
            SplitBefore | SplitAfter => Icon::SplitTime,
            Join(Join::Karaoke) => Icon::Karaoke,
            Join(_) => Icon::Join,
            Recombine => Icon::Recombine,
            Sort(SortBy::Start, _) => Icon::SortStart,
            Sort(SortBy::End, _) => Icon::SortEnd,
            Sort(SortBy::Layer, _) => Icon::Layers,
            Sort(..) => Icon::SortName,
            Bold => Icon::Bold,
            Italic => Icon::Italic,
            Underline => Icon::Underline,
            Strikeout => Icon::Strike,
            Find => Icon::Search,
            FindNext => Icon::FindNext,
            Shift => Icon::Clock,
            CloseBefore | CloseAfter => Icon::CloseGaps,
            CycleTags | Show(Tags::Sign) => Icon::Tags,
            Show(Tags::Show) => Icon::Eye,
            Show(Tags::Hide) => Icon::EyeOff,
            PlayPause => Icon::Play,
            Preferences => Icon::Settings,
            PreviousLine => Icon::Previous,
            NextLine => Icon::Next,
            Audio(command) => command.icon(),
            _ => return None,
        })
    }

    /// Its keystrokes, Aegisub's where it has one, and whether each works
    /// while a text is being typed. Menus show the first.
    pub fn shortcuts(self) -> &'static [(&'static str, When)] {
        match self {
            New => &[("mod+n", Always)],
            Open => &[("mod+o", Always)],
            Save => &[("mod+s", Always), ("f2", Always)],
            SaveAs => &[("mod+shift+s", Always)],
            Quit => &[("mod+q", Always)],
            Undo => &[("mod+z", Always)],
            Redo => &[("mod+y", Always)],
            Insert => &[("insert", NotEditing)],
            Delete => &[("mod+delete", Always), ("delete", NotEditing)],
            Cut => &[("mod+x", NotEditing)],
            Copy => &[("mod+c", NotEditing)],
            Paste => &[("mod+v", NotEditing)],
            PasteOver => &[("mod+shift+v", Always)],
            SelectAll => &[("mod+a", NotEditing)],
            MoveUp => &[("alt+up", Always)],
            MoveDown => &[("alt+down", Always)],
            SplitBefore => &[("mod+d", Always)],
            SplitAfter => &[("mod+shift+d", Always)],
            Find => &[("mod+f", Always), ("mod+h", Always)],
            FindNext => &[("f3", Always)],
            Shift => &[("mod+i", Always)],
            PlayPause => &[("mod+p", Always)],
            PlayLine => &[("mod+r", Always)],
            PreviousLine => &[("mod+up", Always)],
            NextLine => &[("mod+down", Always)],
            ToStart => &[("mod+1", Always)],
            ToEnd => &[("mod+2", Always)],
            _ => &[],
        }
    }

    /// The keystroke as it is printed in a menu.
    pub fn keys(self) -> Option<String> {
        if let Audio(command) = self {
            return command.keys().map(str::to_owned);
        }
        let (keys, _) = self.shortcuts().first()?;
        let names = keys.split('+').map(|key| match key {
            "mod" => "Ctrl".to_owned(),
            key => key[..1].to_uppercase() + &key[1..],
        });
        Some(names.collect::<Vec<_>>().join("+"))
    }

    /// Whether there is anything for it to do now.
    pub fn enabled(self, editor: Editor) -> bool {
        let selected = || editor.selection.with(kanisub_core::Selection::len);
        match self {
            Reopen => editor.can_reopen(),
            OpenCopy => editor.keeper.is_on(),
            Undo => editor.can_undo(),
            Redo => editor.can_redo(),
            PreviousLine => editor.active() > 0,
            NextLine => editor.active() + 1 < editor.count(),
            Join(_) | Recombine | Sort(_, true) => selected() > 1,
            Swap => selected() == 2,
            CloseBefore | CloseAfter => editor.selection.with(edit::can_be_continuous),
            Revert => editor.active_line().is_some_and(|(_, line)| editor.original.with(|text| *text != line.text)),
            InsertOriginal => editor.original.with(|text| !text.is_empty()),
            Sort(_, false) => editor.count() > 1,
            // Not when they are at that end already.
            MoveUp => editor.selection.with(|s| s.ranges().last().is_some_and(|rows| rows.end > s.len())),
            MoveDown => {
                let count = editor.count();
                editor.selection.with(|s| s.ranges().first().is_some_and(|rows| rows.start + s.len() < count))
            }
            SplitKaraoke => {
                let is_sung =
                    |(_, line): (_, &kanisub_core::Line)| line.text.contains("\\k") || line.text.contains("\\K");
                editor
                    .selection
                    .with(|s| editor.with_document(|d| s.ranges().iter().any(|rows| d.rows(rows.clone()).any(is_sung))))
            }
            FindNext => editor.needle.find.with(|text| !text.is_empty()),
            Audio(command) => command.enabled(editor),
            _ => true,
        }
    }

    pub fn run(self, editor: Editor) {
        if !untracked(|| self.enabled(editor)) {
            return;
        }
        let time = editor.time.get_untracked();
        match self {
            New => editor.start_new(),
            Open => editor.open(),
            Reopen => editor.reopen(),
            OpenCopy => editor.open_copy(),
            Save => editor.save(false),
            SaveAs => editor.save(true),
            Quit => editor.quit(),
            Undo => editor.undo(),
            Redo => editor.redo(),
            Insert => editor.run(|d, s| edit::insert(d, s, Side::After, edit::DURATION)),
            InsertBefore => editor.run(|d, s| edit::insert(d, s, Side::Before, edit::DURATION)),
            InsertAtTime => editor.run(move |d, s| edit::insert_at(d, s, Side::After, time, edit::DURATION)),
            InsertBeforeAtTime => editor.run(move |d, s| edit::insert_at(d, s, Side::Before, time, edit::DURATION)),
            Duplicate => editor.run(edit::duplicate),
            Delete => editor.run(edit::delete),
            Cut => {
                editor.copy();
                editor.run(edit::delete);
            }
            Copy => editor.copy(),
            Paste => editor.paste(),
            PasteOver => editor.modal.set(Some(Modal::PasteOver)),
            SelectAll => {
                let count = editor.document().len();
                editor.select(|s| s.select_all(count));
            }
            MoveUp => editor.run(|d, s| edit::shift_rows(d, s, Side::Before)),
            MoveDown => editor.run(|d, s| edit::shift_rows(d, s, Side::After)),
            Swap => editor.run(edit::swap),
            Revert => editor.revert(),
            Clear => editor.clear(),
            ClearWords => editor.clear_words(),
            InsertOriginal => editor.insert_original(),
            Bold => editor.toggle_tag("b"),
            Italic => editor.toggle_tag("i"),
            Underline => editor.toggle_tag("u"),
            Strikeout => editor.toggle_tag("s"),
            SplitKeep | SplitEstimate | SplitAtFrame => {
                let at = editor.caret();
                editor.run(move |d, s| {
                    let rate = media::framerate();
                    let times = match self {
                        SplitKeep => Times::Keep,
                        SplitEstimate => Times::Estimate,
                        _ => Times::Frame(&rate, media::frame_at(time)),
                    };
                    edit::split(d, s, at, times);
                });
            }
            SplitBefore | SplitAfter => {
                let side = if self == SplitBefore { Side::Before } else { Side::After };
                editor.run(move |d, s| edit::split_at_frame(d, s, side, &media::framerate(), media::frame_at(time)));
            }
            SplitKaraoke => editor.run(edit::split_karaoke),
            Join(how) => editor.run(move |d, s| edit::join(d, s, how)),
            Recombine => editor.run(edit::recombine),
            Sort(by, only_selected) => editor.run(move |d, s| edit::sort(d, s, by, only_selected)),
            Find => editor.find.update(|f| *f = Some(f.unwrap_or(Dock::Right))),
            FindNext => editor.find_next(),
            Shift => editor.modal.set(Some(Modal::Shift)),
            CloseBefore => editor.run_times(|d, s| edit::make_continuous(d, s, Side::Before)),
            CloseAfter => editor.run_times(|d, s| edit::make_continuous(d, s, Side::After)),
            CycleTags => editor.settings.tags.update(|tags| *tags = tags.next()),
            Show(tags) => editor.settings.tags.set(tags),
            PlayPause => editor.play_pause(),
            PlayLine => editor.play_line(),
            PreviousLine => editor.go_to(editor.selection.with_untracked(|s| s.active()) - 1),
            NextLine => editor.go_to(editor.selection.with_untracked(|s| s.active()) + 1),
            ToStart | ToEnd => {
                if let Some((span, _)) = untracked(|| editor.active_line()) {
                    editor.seek(if self == ToStart { span.start } else { span.end });
                }
            }
            Preferences => editor.modal.set(Some(Modal::Preferences)),
            About => editor.modal.set(Some(Modal::About)),
            Audio(command) => command.run(editor),
        }
    }
}

/// Binds the keyboard. Keys do nothing behind an open dialog.
pub fn bind(editor: Editor) {
    // nsh keeps Ctrl+Q for itself; it asks `on_quit_request` first.
    for &command in Command::WITH_KEYS.iter().filter(|command| **command != Quit) {
        for &(keys, when) in command.shortcuts() {
            let options = KeyOptions {
                when,
                repeat: matches!(command, Undo | Redo | PreviousLine | NextLine | MoveUp | MoveDown | FindNext),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_keystroke_does_two_things() {
        let mut keys: Vec<_> = Command::WITH_KEYS.iter().flat_map(|c| c.shortcuts()).map(|(keys, _)| keys).collect();
        let count = keys.len();
        keys.sort();
        keys.dedup();
        assert_eq!(keys.len(), count);
        assert!(Command::WITH_KEYS.iter().all(|command| command.keys().is_some()));
    }
}
