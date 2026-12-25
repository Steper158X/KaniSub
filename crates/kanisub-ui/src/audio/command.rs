//! What the user can ask of sounds and of the times of lines, and the keys
//! for it while the audio display has the keyboard.

use kanisub_core::timing::End;
use kanisub_media::Made;
use nsh_core::prelude::*;

use super::BESIDE;
use crate::{
    editor::{Editor, Status},
    icons::Icon,
    platform::{files, sound, work},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioCommand {
    Open,
    Blank,
    Noise,
    Close,
    PlayLine,
    /// What plays ends where the line does, also when that is moved meanwhile.
    PlaySelection,
    PlayOrStop,
    PlayBefore,
    PlayAfter,
    PlayFirst,
    PlayLast,
    PlayToEnd,
    Stop,
    /// On to the next line too, if the user has it so.
    Commit,
    CommitDefault,
    CommitNext,
    CommitStay,
    GoTo,
    GoToStart,
    GoToEnd,
    ScrollLeft,
    ScrollRight,
    AutoScroll,
    AutoCommit,
    AutoNext,
    Spectrum,
    Waveform,
    Link,
    LeadIn,
    LeadOut,
    LeadBoth,
    Longer,
    Shorter,
    StartLater,
    StartEarlier,
}

use AudioCommand::*;

impl AudioCommand {
    pub fn label(self) -> String {
        match self {
            Open => t!("audio.open"),
            Blank => t!("audio.blank"),
            Noise => t!("audio.noise"),
            Close => t!("audio.close"),
            PlayLine => t!("audio.play_line"),
            PlaySelection => t!("audio.play_selection"),
            PlayOrStop => t!("audio.play_or_stop"),
            PlayBefore => t!("audio.play_before"),
            PlayAfter => t!("audio.play_after"),
            PlayFirst => t!("audio.play_first"),
            PlayLast => t!("audio.play_last"),
            PlayToEnd => t!("audio.play_to_end"),
            Stop => t!("audio.stop"),
            Commit => t!("audio.commit"),
            CommitDefault => t!("audio.commit_default"),
            CommitNext => t!("audio.commit_next"),
            CommitStay => t!("audio.commit_stay"),
            GoTo => t!("audio.go_to"),
            GoToStart => t!("audio.go_to_start"),
            GoToEnd => t!("audio.go_to_end"),
            ScrollLeft => t!("audio.scroll_left"),
            ScrollRight => t!("audio.scroll_right"),
            AutoScroll => t!("audio.auto_scroll"),
            AutoCommit => t!("audio.auto_commit"),
            AutoNext => t!("audio.auto_next"),
            Spectrum => t!("audio.spectrum"),
            Waveform => t!("audio.waveform"),
            Link => t!("audio.link"),
            LeadIn => t!("audio.lead_in"),
            LeadOut => t!("audio.lead_out"),
            LeadBoth => t!("audio.lead_both"),
            Longer => t!("audio.longer"),
            Shorter => t!("audio.shorter"),
            StartLater => t!("audio.start_later"),
            StartEarlier => t!("audio.start_earlier"),
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            Open => Icon::AudioOpen,
            Blank => Icon::AudioBlank,
            Noise | Waveform => Icon::Waveform,
            Close => Icon::AudioClose,
            PlayLine => Icon::PlayLine,
            PlaySelection => Icon::PlaySelection,
            PlayOrStop => Icon::PlayOrStop,
            PlayBefore => Icon::PlayBefore,
            PlayAfter => Icon::PlayAfter,
            PlayFirst => Icon::PlayFirst,
            PlayLast => Icon::PlayLast,
            PlayToEnd => Icon::PlayToEnd,
            Stop => Icon::Stop,
            Commit => Icon::Check,
            CommitDefault => Icon::CommitDefault,
            CommitNext => Icon::CommitNext,
            CommitStay => Icon::CommitStay,
            GoTo => Icon::GoTo,
            GoToStart => Icon::GoToStart,
            GoToEnd => Icon::GoToEnd,
            ScrollLeft => Icon::ScrollLeft,
            ScrollRight => Icon::ScrollRight,
            AutoScroll => Icon::AutoScroll,
            AutoCommit => Icon::AutoCommit,
            AutoNext => Icon::AutoNext,
            Spectrum => Icon::Spectrum,
            Link => Icon::Link,
            LeadIn => Icon::LeadIn,
            LeadOut => Icon::LeadOut,
            LeadBoth => Icon::LeadBoth,
            Longer => Icon::Longer,
            Shorter => Icon::Shorter,
            StartLater => Icon::StartLater,
            StartEarlier => Icon::StartEarlier,
        }
    }

    /// Aegisub's key for it while the audio display has the keyboard.
    pub fn keys(self) -> Option<&'static str> {
        Some(match self {
            Commit => "G",
            CommitDefault => "Shift+G",
            PlayLine => "R",
            PlaySelection => "S",
            PlayAfter => "W",
            PlayBefore => "Q",
            PlayFirst => "E",
            PlayLast => "D",
            PlayToEnd => "T",
            PlayOrStop => "B",
            ScrollLeft => "A",
            ScrollRight => "F",
            Stop => "H",
            LeadIn => "C",
            LeadOut => "V",
            Shorter => "Num -",
            Longer => "Num +",
            StartEarlier => "Num 4",
            StartLater => "Num 6",
            _ => return None,
        })
    }

    /// Whether it is on, for one that is switched.
    pub fn is_on(self, editor: Editor) -> Option<bool> {
        let options = editor.audio.options;
        Some(match self {
            AutoScroll => options.scroll.get(),
            AutoCommit => options.commit.get(),
            AutoNext => options.next.get(),
            Spectrum => options.spectrum.get(),
            Waveform => !options.spectrum.get(),
            Link => options.link.get(),
            _ => return None,
        })
    }

    pub fn enabled(self, editor: Editor) -> bool {
        match self {
            Open | Blank | Noise => sound::HERE,
            AutoScroll | AutoCommit | AutoNext | Spectrum | Waveform | Link => true,
            Stop => editor.audio.played.with(Option::is_some) || editor.playing.get(),
            _ => editor.audio.is_open(),
        }
    }

    /// Whether holding its key down goes on with it.
    fn repeats(self) -> bool {
        matches!(self, ScrollLeft | ScrollRight | Longer | Shorter | StartLater | StartEarlier)
    }

    pub fn run(self, editor: Editor) {
        if !untracked(|| self.enabled(editor)) {
            return;
        }
        let audio = editor.audio;
        let options = audio.options;
        let toggle = |option: Signal<bool>| option.update(|on| *on = !*on);
        let line = audio.timing.with_untracked(|timing| timing.active()).map(|(_, span)| span);
        let play = |part: fn(kanisub_core::Span) -> std::ops::Range<i32>, follows| {
            if let Some(span) = line {
                audio.play(editor, part(span), follows);
            }
        };
        let near = |ms: Option<i32>| {
            if let Some(ms) = ms {
                audio.sight.update(|sight| *sight = sight.around(ms));
            }
        };
        match self {
            Open => work::start(async move {
                let kinds = vec![(t!("audio.files"), sound::EXTENSIONS.to_vec())];
                match files::pick(kinds).await {
                    Ok(Some(place)) => audio.open(editor, place, None),
                    Ok(None) => {}
                    Err(error) => editor.status.set(Status::Failed(error)),
                }
            }),
            Blank => audio.open_made(Made::Blank),
            Noise => audio.open_made(Made::Noise),
            Close => audio.close(),
            PlayLine => play(|span| span.start..span.end, false),
            PlaySelection => play(|span| span.start..span.end, true),
            PlayOrStop if untracked(|| Stop.enabled(editor)) => Stop.run(editor),
            PlayOrStop => play(|span| span.start..span.end, true),
            PlayBefore => play(|span| span.start - BESIDE..span.start, false),
            PlayAfter => play(|span| span.end..span.end + BESIDE, false),
            PlayFirst => play(|span| span.start..span.end.min(span.start + BESIDE), false),
            PlayLast => play(|span| span.start.max(span.end - BESIDE)..span.end, false),
            PlayToEnd => play(|span| span.start..i32::MAX, false),
            Stop => {
                editor.playing.set(false);
                audio.stop();
            }
            Commit => audio.commit(editor, options.next.get_untracked(), false),
            CommitDefault => audio.commit(editor, true, true),
            CommitNext => audio.commit(editor, true, false),
            CommitStay => audio.commit(editor, false, false),
            GoTo => {
                if let Some(span) = line {
                    audio.sight.update(|sight| *sight = sight.showing(span.start, span.end));
                }
            }
            GoToStart => near(line.map(|span| span.start)),
            GoToEnd => near(line.map(|span| span.end)),
            ScrollLeft | ScrollRight => audio.sight.update(|sight| {
                let by = (128.0 * sight.density) as i64;
                *sight = sight.by(if self == ScrollLeft { -by } else { by });
            }),
            AutoScroll => toggle(options.scroll),
            AutoCommit => toggle(options.commit),
            AutoNext => toggle(options.next),
            Spectrum => toggle(options.spectrum),
            Waveform => options.spectrum.set(false),
            Link => toggle(options.link),
            LeadIn => audio.lead(editor, End::Start),
            LeadOut => audio.lead(editor, End::End),
            LeadBoth => {
                audio.lead(editor, End::Start);
                audio.lead(editor, End::End);
            }
            Longer => audio.nudge(editor, End::End, 10),
            Shorter => audio.nudge(editor, End::End, -10),
            StartLater => audio.nudge(editor, End::Start, 10),
            StartEarlier => audio.nudge(editor, End::Start, -10),
        }
    }
}

/// What a key does.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Does {
    Audio(AudioCommand),
    Next,
    Previous,
}

impl Does {
    fn run(self, editor: Editor, is_repeat: bool) {
        use crate::command::Command;
        match self {
            Does::Audio(command) if is_repeat && !command.repeats() => {}
            Does::Audio(command) => command.run(editor),
            Does::Next => Command::NextLine.run(editor),
            Does::Previous => Command::PreviousLine.run(editor),
        }
    }
}

/// Aegisub's keys on the number pad, which work wherever the keyboard is.
fn on_number_pad(code: &str) -> Option<Does> {
    Some(match code {
        "NumpadEnter" => Does::Audio(Commit),
        "Numpad5" => Does::Audio(PlaySelection),
        "Numpad3" => Does::Audio(PlayAfter),
        "Numpad1" => Does::Audio(PlayBefore),
        "Numpad8" => Does::Audio(Stop),
        "Numpad7" => Does::Audio(Shorter),
        "Numpad9" => Does::Audio(Longer),
        "Numpad4" => Does::Audio(StartEarlier),
        "Numpad6" => Does::Audio(StartLater),
        "Numpad2" => Does::Next,
        "Numpad0" => Does::Previous,
        _ => return None,
    })
}

/// Aegisub's keys while the audio display has the keyboard. A letter is the
/// key it is printed on when the keyboard types another script: with Thai on
/// they are the same keys.
fn on_display(key: &KeyEvent) -> Option<Does> {
    let modifiers = key.modifiers;
    if modifiers.ctrl || modifiers.alt || modifiers.cmd {
        return None;
    }
    let mut letters = key.key.chars();
    let letter = match (letters.next(), letters.next()) {
        (Some(letter), None) if letter.is_ascii_alphabetic() => Some(letter),
        _ => key.code.strip_prefix("Key").and_then(|name| name.chars().next()),
    };
    let does = match (letter.map(|l| l.to_ascii_lowercase()), &*key.code, &*key.key) {
        (Some('g'), ..) if modifiers.shift => Does::Audio(CommitDefault),
        (None, "NumpadAdd", _) => Does::Audio(Longer),
        (None, "NumpadSubtract", _) => Does::Audio(Shorter),
        _ if modifiers.shift => return None,
        (Some(letter), ..) => match letter {
            'g' => Does::Audio(Commit),
            'r' => Does::Audio(PlayLine),
            's' => Does::Audio(PlaySelection),
            'w' => Does::Audio(PlayAfter),
            'q' => Does::Audio(PlayBefore),
            'e' => Does::Audio(PlayFirst),
            'd' => Does::Audio(PlayLast),
            't' => Does::Audio(PlayToEnd),
            'b' => Does::Audio(PlayOrStop),
            'a' => Does::Audio(ScrollLeft),
            'f' => Does::Audio(ScrollRight),
            'h' => Does::Audio(Stop),
            'c' => Does::Audio(LeadIn),
            'v' => Does::Audio(LeadOut),
            'x' => Does::Next,
            'z' => Does::Previous,
            _ => return None,
        },
        (None, code, name) => match (on_number_pad(code), name) {
            (Some(does), _) => does,
            (None, "Enter") => Does::Audio(Commit),
            (None, " ") => Does::Audio(PlaySelection),
            (None, "ArrowRight") => Does::Next,
            (None, "ArrowLeft") => Does::Previous,
            _ => return None,
        },
    };
    Some(does)
}

/// A key went down while the audio display has the keyboard.
pub(super) fn key_down(editor: Editor, key: &KeyEvent) {
    if editor.modal.with_untracked(Option::is_none)
        && let Some(does) = on_display(key)
    {
        does.run(editor, key.repeat);
    }
}

/// Does what the number pad asks for wherever the keyboard is, where the host
/// can tell its keys from the digits above the letters.
pub fn listen(editor: Editor) {
    use crate::platform::keys;
    // Digits are typed in dialogs and in the find panel.
    effect(move || {
        keys::take(editor.audio.is_open() && editor.modal.with(Option::is_none) && editor.find.get().is_none());
    });
    spawn(async move {
        loop {
            let (code, is_repeat) = keys::next().await;
            if let Some(does) = on_number_pad(code) {
                does.run(editor, is_repeat);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pressed(key: &str, code: &str, shift: bool) -> Option<Does> {
        let mut event = KeyEvent::default();
        (event.key, event.code) = (key.to_owned().into(), code.to_owned().into());
        event.modifiers.shift = shift;
        on_display(&event)
    }

    #[test]
    fn keys_are_aegisubs_on_any_keyboard() {
        assert_eq!(pressed("s", "KeyS", false), Some(Does::Audio(PlaySelection)));
        assert_eq!(pressed("ห", "KeyS", false), Some(Does::Audio(PlaySelection)));
        // Where a French keyboard has its A.
        assert_eq!(pressed("a", "KeyQ", false), Some(Does::Audio(ScrollLeft)));
        assert_eq!(pressed("G", "KeyG", true), Some(Does::Audio(CommitDefault)));
        assert_eq!(pressed("S", "KeyS", true), None);
        assert_eq!(pressed("Enter", "NumpadEnter", false), Some(Does::Audio(Commit)));
        assert_eq!(pressed("5", "Numpad5", false), Some(Does::Audio(PlaySelection)));
        assert_eq!(pressed("5", "Digit5", false), None);
        assert_eq!(pressed("+", "NumpadAdd", true), Some(Does::Audio(Longer)));
        assert_eq!(pressed("ArrowRight", "ArrowRight", false), Some(Does::Next));
    }
}
