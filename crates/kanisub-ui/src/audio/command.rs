//! What the user can ask of sounds and of the times of lines.

use kanisub_core::timing::End;
use kanisub_media::Made;
use nsh_core::prelude::*;

use super::BESIDE;
use crate::{
    command::Command,
    editor::{Editor, Modal, Status},
    hotkeys::Where,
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
    /// The syllables after the current one move too.
    LongerAll,
    ShorterAll,
    /// The next line, or the next syllable while those are timed.
    Next,
    Previous,
    /// Karaoke mode.
    Karaoke,
    /// The keyboard goes to the row where syllables are split.
    Syllables,
    KaraokeHelp,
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
            LongerAll => t!("audio.longer_all"),
            ShorterAll => t!("audio.shorter_all"),
            Next => t!("audio.next"),
            Previous => t!("audio.previous"),
            Karaoke => t!("karaoke.mode"),
            Syllables => t!("karaoke.to_row"),
            KaraokeHelp => t!("karaoke.help"),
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
            Longer | LongerAll => Icon::Longer,
            Shorter | ShorterAll => Icon::Shorter,
            Next => Icon::Next,
            Previous => Icon::Previous,
            Karaoke => Icon::Sing,
            Syllables => Icon::Split,
            KaraokeHelp => Icon::Help,
            StartLater => Icon::StartLater,
            StartEarlier => Icon::StartEarlier,
        }
    }

    /// Aegisub's keys. Those of the number pad work wherever the keyboard is.
    pub fn shortcuts(self) -> &'static [(&'static str, Where)] {
        use Where::{Always, Audio, Translation};
        match self {
            Commit => &[("g", Audio), ("enter", Audio), ("numenter", Always)],
            CommitDefault => &[("shift+g", Audio)],
            PlayLine => &[("r", Audio)],
            PlaySelection => &[("s", Audio), ("space", Audio), ("num5", Always), ("end", Translation)],
            PlayAfter => &[("w", Audio), ("num3", Always)],
            PlayBefore => &[("q", Audio), ("num1", Always)],
            PlayFirst => &[("e", Audio)],
            PlayLast => &[("d", Audio)],
            PlayToEnd => &[("t", Audio)],
            PlayOrStop => &[("b", Audio)],
            ScrollLeft => &[("a", Audio)],
            ScrollRight => &[("f", Audio)],
            Stop => &[("h", Audio), ("num8", Always)],
            LeadIn => &[("c", Audio)],
            LeadOut => &[("v", Audio)],
            Shorter => &[("numsubtract", Audio), ("num7", Always)],
            Longer => &[("numadd", Audio), ("num9", Always)],
            StartEarlier => &[("num4", Always)],
            StartLater => &[("num6", Always)],
            LongerAll => &[("shift+numadd", Audio)],
            ShorterAll => &[("shift+numsubtract", Audio)],
            Next => &[("num2", Always), ("x", Audio), ("right", Audio)],
            Previous => &[("num0", Always), ("z", Audio), ("left", Audio)],
            // Aegisub has no key for it.
            Syllables => &[("k", Audio)],
            _ => &[],
        }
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
            Karaoke => editor.audio.sings(),
            _ => return None,
        })
    }

    pub fn enabled(self, editor: Editor) -> bool {
        match self {
            Open | Blank | Noise => sound::HERE,
            AutoScroll | AutoCommit | AutoNext | Spectrum | Waveform | Link | KaraokeHelp => true,
            Stop => editor.audio.played.with(Option::is_some) || editor.playing.get(),
            Next if !editor.audio.sings() => Command::NextLine.enabled(editor),
            Previous if !editor.audio.sings() => Command::PreviousLine.enabled(editor),
            Syllables => editor.audio.sings(),
            _ => editor.audio.is_open(),
        }
    }

    pub fn run(self, editor: Editor) {
        if !untracked(|| self.enabled(editor)) {
            return;
        }
        let audio = editor.audio;
        let options = audio.options;
        let toggle = |option: crate::settings::Kept<bool>| option.update(|on| *on = !*on);
        let line = untracked(|| audio.line());
        // Of the syllable while those are timed.
        let part = untracked(|| audio.part());
        let play = |of: fn(kanisub_core::Span) -> std::ops::Range<i32>, follows| {
            if let Some(span) = part {
                audio.play(editor, of(span), follows);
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
                    Err(error) => editor.status.set(Status::Failed(error.into())),
                }
            }),
            Blank => audio.open_made(editor, Made::Blank),
            Noise => audio.open_made(editor, Made::Noise),
            Close => audio.close(),
            PlayLine => {
                if let Some(span) = line {
                    audio.play(editor, span.start..span.end, false);
                }
            }
            PlaySelection => play(|span| span.start..span.end, true),
            PlayOrStop if untracked(|| Stop.enabled(editor)) => Stop.run(editor),
            PlayOrStop => play(|span| span.start..span.end, true),
            PlayBefore => play(|span| span.start - BESIDE..span.start, false),
            PlayAfter => play(|span| span.end..span.end + BESIDE, false),
            PlayFirst => play(|span| span.start..span.end.min(span.start + BESIDE), false),
            PlayLast => play(|span| span.start.max(span.end - BESIDE)..span.end, false),
            PlayToEnd => play(|span| span.start..i32::MAX, false),
            Stop => editor.stop_playing(),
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
            Longer => audio.nudge(editor, End::End, 10, false),
            Shorter => audio.nudge(editor, End::End, -10, false),
            LongerAll => audio.nudge(editor, End::End, 10, true),
            ShorterAll => audio.nudge(editor, End::End, -10, true),
            StartLater => audio.nudge(editor, End::Start, 10, false),
            StartEarlier => audio.nudge(editor, End::Start, -10, false),
            Next | Previous if audio.sings_now() => audio.step_syllable(editor, self == Previous),
            Next => Command::NextLine.run(editor),
            Previous => Command::PreviousLine.run(editor),
            Karaoke => audio.toggle_karaoke(editor),
            Syllables => audio.syllables_view.focus(),
            KaraokeHelp => editor.modal.set(Some(Modal::KaraokeHelp)),
        }
    }
}
