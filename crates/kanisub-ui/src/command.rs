//! What the user can ask for, once: menus, the toolbar and the keyboard all
//! read this table.

use kanisub_core::{
    edit::{self, Join, Side, SortBy, Times},
    scenes,
    visual::{Kind, Mode},
};
use nsh_core::prelude::*;

use crate::{
    audio::AudioCommand as Sound,
    check::Checks,
    editor::{Editor, Modal},
    glossary::Term,
    hotkeys::{Stroke, Where},
    icons::Icon,
    layout::Layout,
    platform::updates,
    programs::Review,
    settings::Tags,
    tool::Tool,
    translation::Translate,
    video::{TableKind, VideoCommand as Picture, VisualCommand as Visual},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    New,
    Open,
    /// The open file again, in a charset the user chooses.
    Reopen,
    OpenCopy,
    /// Subtitles inside a video.
    FromVideo,
    Save,
    SaveAs,
    /// Every open file with unsaved changes.
    SaveAll,
    /// What the script says of itself.
    Properties,
    Attachments,
    Fonts,
    CloseTab,
    CloseOthers,
    NextTab,
    PreviousTab,
    /// Of the open file, in the program for files.
    ShowInFolder,
    CopyPath,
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
    /// Of the text being typed: on to the next line, or not.
    CommitLine,
    CommitHere,
    /// What Shift+Enter and Ctrl+Shift+Space type: `\N` and `\h`.
    BreakRow,
    HardSpace,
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
    FindReplace,
    FindNext,
    /// By what is in them.
    SelectLines,
    Shift,
    /// The timing post-processor.
    PostProcess,
    /// Times of syllables from one line to another.
    KanjiTimer,
    Spelling,
    /// Breaks the selected lines that are wider than the picture, or all of
    /// them.
    FitLines,
    FitAll,
    NextWide,
    Styles,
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
    /// In the video, by this many frames.
    Step(i32),
    /// To where the active line starts or ends, or on to the line beside it.
    NextEdge,
    PreviousEdge,
    Jump,
    /// The keyboard goes to the video's slider, and back.
    Slider,
    /// The selected lines start, or end, with the shown frame.
    SnapStart,
    SnapEnd,
    /// They take the times of the scene around that frame.
    SnapScene,
    /// Selects what shows in it.
    SelectVisible,
    /// The selected lines move, so that the active one starts there.
    MoveToFrame,
    Preferences,
    /// The keyboard goes to the menus.
    GoToMenus,
    About,
    CheckForUpdates,
    Audio(Sound),
    Video(Picture),
    /// How the window is laid out.
    Arrange(Layout),
    Translate(Translate),
    Review(Review),
    Term(Term),
    /// What is still wrong.
    Check(Checks),
}

/// How many frames a long step goes.
pub const LONG: i32 = 10;

use Command::*;
use Where::{Always, Everywhere, Grid, System, Text, Translation};

impl Command {
    /// Each with the name hotkey files have for it, which are those of Aegisub,
    /// in the order of the menus.
    pub const ALL: &[(Command, &str)] = &[
        (New, "subtitle/new"),
        (Open, "subtitle/open"),
        (FromVideo, "subtitle/open/video"),
        (Reopen, "subtitle/open/charset"),
        (OpenCopy, "subtitle/open/autosave"),
        (Save, "subtitle/save"),
        (SaveAs, "subtitle/save/as"),
        (SaveAll, "subtitle/save/all"),
        (Properties, "subtitle/properties"),
        (Attachments, "subtitle/attachment"),
        (Fonts, "tool/font_collector"),
        (ShowInFolder, "subtitle/show_in_folder"),
        (CopyPath, "subtitle/copy_path"),
        (CloseTab, "tab/close"),
        (CloseOthers, "tab/close/others"),
        (NextTab, "tab/next"),
        (PreviousTab, "tab/previous"),
        (Quit, "app/exit"),
        (Undo, "edit/undo"),
        (Redo, "edit/redo"),
        (Cut, "edit/line/cut"),
        (Copy, "edit/line/copy"),
        (Paste, "edit/line/paste"),
        (PasteOver, "edit/line/paste/over"),
        (SelectAll, "subtitle/select/all"),
        (SelectVisible, "subtitle/select/visible"),
        (Find, "subtitle/find"),
        (FindNext, "subtitle/find/next"),
        (FindReplace, "edit/find_replace"),
        (SelectLines, "tool/line/select"),
        (Insert, "subtitle/insert/after"),
        (InsertBefore, "subtitle/insert/before"),
        (InsertAtTime, "subtitle/insert/after/videotime"),
        (InsertBeforeAtTime, "subtitle/insert/before/videotime"),
        (Duplicate, "edit/line/duplicate"),
        (Delete, "edit/line/delete"),
        (MoveUp, "grid/move/up"),
        (MoveDown, "grid/move/down"),
        (Swap, "grid/swap"),
        (SplitKeep, "edit/line/split/preserve"),
        (SplitEstimate, "edit/line/split/estimate"),
        (SplitAtFrame, "edit/line/split/video"),
        (SplitBefore, "edit/line/split/before"),
        (SplitAfter, "edit/line/split/after"),
        (SplitKaraoke, "edit/line/split/by_karaoke"),
        (Join(Join::Texts), "edit/line/join/concatenate"),
        (Join(Join::First), "edit/line/join/keep_first"),
        (Join(Join::Karaoke), "edit/line/join/as_karaoke"),
        (Recombine, "edit/line/recombine"),
        (Sort(SortBy::Start, false), "grid/sort/start"),
        (Sort(SortBy::End, false), "grid/sort/end"),
        (Sort(SortBy::Style, false), "grid/sort/style"),
        (Sort(SortBy::Actor, false), "grid/sort/actor"),
        (Sort(SortBy::Effect, false), "grid/sort/effect"),
        (Sort(SortBy::Layer, false), "grid/sort/layer"),
        (Sort(SortBy::Start, true), "grid/sort/start/selected"),
        (Sort(SortBy::End, true), "grid/sort/end/selected"),
        (Sort(SortBy::Style, true), "grid/sort/style/selected"),
        (Sort(SortBy::Actor, true), "grid/sort/actor/selected"),
        (Sort(SortBy::Effect, true), "grid/sort/effect/selected"),
        (Sort(SortBy::Layer, true), "grid/sort/layer/selected"),
        (PreviousLine, "grid/line/prev"),
        (NextLine, "grid/line/next"),
        (Revert, "edit/revert"),
        (Clear, "edit/clear"),
        (ClearWords, "edit/clear/text"),
        (InsertOriginal, "edit/insert_original"),
        (CommitLine, "grid/line/next/create"),
        (CommitHere, "edit/commit/stay"),
        (BreakRow, "edit/insert/break"),
        (HardSpace, "edit/insert/hard_space"),
        (Bold, "edit/style/bold"),
        (Italic, "edit/style/italic"),
        (Underline, "edit/style/underline"),
        (Strikeout, "edit/style/strikeout"),
        (Shift, "time/shift"),
        (PostProcess, "tool/time/postprocess"),
        (KanjiTimer, "tool/time/kanji"),
        (Spelling, "subtitle/spellcheck"),
        (FitLines, "edit/line/fit"),
        (FitAll, "subtitle/fit"),
        (NextWide, "subtitle/wide/next"),
        (Styles, "tool/style/manager"),
        (MoveToFrame, "time/frame/current"),
        (SnapStart, "time/snap/start_video"),
        (SnapEnd, "time/snap/end_video"),
        (SnapScene, "time/snap/scene"),
        (CloseBefore, "time/continuous/start"),
        (CloseAfter, "time/continuous/end"),
        (Audio(Sound::LeadBoth), "time/lead/both"),
        (Audio(Sound::LeadIn), "time/lead/in"),
        (Audio(Sound::LeadOut), "time/lead/out"),
        (Audio(Sound::Longer), "time/length/increase"),
        (Audio(Sound::Shorter), "time/length/decrease"),
        (Audio(Sound::LongerAll), "time/length/increase/shift"),
        (Audio(Sound::ShorterAll), "time/length/decrease/shift"),
        (Audio(Sound::StartLater), "time/start/increase"),
        (Audio(Sound::StartEarlier), "time/start/decrease"),
        (Audio(Sound::Next), "time/next"),
        (Audio(Sound::Previous), "time/prev"),
        (Audio(Sound::Karaoke), "audio/karaoke"),
        (Audio(Sound::Syllables), "audio/karaoke/syllables"),
        (Audio(Sound::Open), "audio/open"),
        (Audio(Sound::Blank), "audio/open/blank"),
        (Audio(Sound::Noise), "audio/open/noise"),
        (Audio(Sound::Close), "audio/close"),
        (Audio(Sound::Spectrum), "audio/view/spectrum"),
        (Audio(Sound::Waveform), "audio/view/waveform"),
        (Audio(Sound::PlayLine), "audio/play/line"),
        (Audio(Sound::PlaySelection), "audio/play/selection"),
        (Audio(Sound::PlayOrStop), "audio/play/toggle"),
        (Audio(Sound::PlayBefore), "audio/play/selection/before"),
        (Audio(Sound::PlayAfter), "audio/play/selection/after"),
        (Audio(Sound::PlayFirst), "audio/play/selection/begin"),
        (Audio(Sound::PlayLast), "audio/play/selection/end"),
        (Audio(Sound::PlayToEnd), "audio/play/to_end"),
        (Audio(Sound::Stop), "audio/stop"),
        (Audio(Sound::Commit), "audio/commit"),
        (Audio(Sound::CommitNext), "audio/commit/next"),
        (Audio(Sound::CommitDefault), "audio/commit/default"),
        (Audio(Sound::CommitStay), "audio/commit/stay"),
        (Audio(Sound::GoTo), "audio/go_to"),
        (Audio(Sound::GoToStart), "audio/go_to/start"),
        (Audio(Sound::GoToEnd), "audio/go_to/end"),
        (Audio(Sound::ScrollLeft), "audio/scroll/left"),
        (Audio(Sound::ScrollRight), "audio/scroll/right"),
        (Audio(Sound::AutoCommit), "audio/opt/autocommit"),
        (Audio(Sound::AutoNext), "audio/opt/autonext"),
        (Audio(Sound::AutoScroll), "audio/opt/autoscroll"),
        (Audio(Sound::Link), "audio/opt/vertical_link"),
        (Video(Picture::OpenSound), "audio/open/video"),
        (Video(Picture::Open), "video/open"),
        (Video(Picture::Blank), "video/open/dummy"),
        (Video(Picture::Close), "video/close"),
        (Video(Picture::Details), "video/details"),
        (Video(Picture::SaveFonts), "video/fonts/save"),
        (Video(Picture::OpenTable(TableKind::Timecodes)), "timecode/open"),
        (Video(Picture::CloseTable(TableKind::Timecodes)), "timecode/close"),
        (Video(Picture::OpenTable(TableKind::Keyframes)), "keyframe/open"),
        (Video(Picture::CloseTable(TableKind::Keyframes)), "keyframe/close"),
        (Video(Picture::Stop), "video/stop"),
        (Video(Picture::ZoomIn), "video/zoom/in"),
        (Video(Picture::ZoomOut), "video/zoom/out"),
        (Video(Picture::ZoomTo(50)), "video/zoom/50"),
        (Video(Picture::ZoomTo(100)), "video/zoom/100"),
        (Video(Picture::ZoomTo(200)), "video/zoom/200"),
        (Video(Picture::Fit), "video/reset_pan"),
        (Video(Picture::AutoScroll), "video/opt/autoscroll"),
        (Video(Picture::Enlarge), "video/detach"),
        (Video(Picture::Fill), "video/fill"),
        (Video(Picture::Visual(Visual::Take(Kind::Standard))), "video/tool/cross"),
        (Video(Picture::Visual(Visual::Take(Kind::Drag))), "video/tool/drag"),
        (Video(Picture::Visual(Visual::Take(Kind::RotateZ))), "video/tool/rotate/z"),
        (Video(Picture::Visual(Visual::Take(Kind::RotateXy))), "video/tool/rotate/xy"),
        (Video(Picture::Visual(Visual::Take(Kind::Scale))), "video/tool/scale"),
        (Video(Picture::Visual(Visual::Take(Kind::Clip))), "video/tool/clip"),
        (Video(Picture::Visual(Visual::Take(Kind::VectorClip))), "video/tool/vector_clip"),
        (Video(Picture::Visual(Visual::Mode(Mode::Drag))), "video/tool/vclip/drag"),
        (Video(Picture::Visual(Visual::Mode(Mode::Line))), "video/tool/vclip/line"),
        (Video(Picture::Visual(Visual::Mode(Mode::Bicubic))), "video/tool/vclip/bicubic"),
        (Video(Picture::Visual(Visual::Mode(Mode::Convert))), "video/tool/vclip/convert"),
        (Video(Picture::Visual(Visual::Mode(Mode::Insert))), "video/tool/vclip/insert"),
        (Video(Picture::Visual(Visual::Mode(Mode::Remove))), "video/tool/vclip/remove"),
        (Video(Picture::Visual(Visual::Mode(Mode::Freehand))), "video/tool/vclip/freehand"),
        (Video(Picture::Visual(Visual::Mode(Mode::Smooth))), "video/tool/vclip/freehand_smooth"),
        (Video(Picture::Visual(Visual::ToggleMove)), "video/tool/drag/toggle_move"),
        (Video(Picture::Visual(Visual::Keyboard)), "video/tool/keyboard"),
        (Video(Picture::Visual(Visual::Bar)), "video/tool/bar"),
        (Video(Picture::Visual(Visual::CopyPlace)), "video/copy_coordinates"),
        (PlayPause, "video/play"),
        (PlayLine, "video/play/line"),
        (ToStart, "video/jump/start"),
        (ToEnd, "video/jump/end"),
        (Jump, "video/jump"),
        (Step(1), "video/frame/next"),
        (Step(-1), "video/frame/prev"),
        (Step(LONG), "video/frame/next/large"),
        (Step(-LONG), "video/frame/prev/large"),
        (Video(Picture::NextKey), "video/frame/next/keyframe"),
        (Video(Picture::PreviousKey), "video/frame/prev/keyframe"),
        (NextEdge, "video/frame/next/boundary"),
        (PreviousEdge, "video/frame/prev/boundary"),
        (Slider, "video/focus_seek"),
        (CycleTags, "grid/tag/cycle_hiding"),
        (Show(Tags::Show), "grid/tags/show"),
        (Show(Tags::Sign), "grid/tags/simplify"),
        (Show(Tags::Hide), "grid/tags/hide"),
        (Arrange(Layout::Subtitles), "app/display/subs"),
        (Arrange(Layout::Video), "app/display/video_subs"),
        (Arrange(Layout::Audio), "app/display/audio_subs"),
        (Arrange(Layout::Full), "app/display/full"),
        (Arrange(Layout::Translation), "tool/translation_assistant"),
        (Translate(Translate::Commit), "tool/translation_assistant/commit"),
        (Translate(Translate::Preview), "tool/translation_assistant/preview"),
        (Translate(Translate::Next), "tool/translation_assistant/next"),
        (Translate(Translate::Previous), "tool/translation_assistant/prev"),
        (Translate(Translate::Insert), "tool/translation_assistant/insert_original"),
        (Translate(Translate::NextWaiting), "tool/translation_assistant/next/untranslated"),
        (Translate(Translate::FromFile), "tool/translation_assistant/original/open"),
        (Translate(Translate::FromText), "tool/translation_assistant/original/current"),
        (Translate(Translate::Finish), "tool/translation_assistant/finish"),
        (Review(Review::TakeNext), "tool/proposal/take/next"),
        (Review(Review::Take), "tool/proposal/take"),
        (Review(Review::Change), "tool/proposal/change"),
        (Review(Review::ThrowAway), "tool/proposal/throw_away"),
        (Review(Review::Next), "tool/proposal/next"),
        (Review(Review::TakeChosen), "tool/proposal/take/selected"),
        (Review(Review::TakeAll), "tool/proposal/take/all"),
        (Review(Review::ThrowAwayChosen), "tool/proposal/throw_away/selected"),
        (Review(Review::ThrowAwayAll), "tool/proposal/throw_away/all"),
        (Term(Term::Open), "tool/glossary"),
        (Term(Term::Add), "tool/glossary/add"),
        (Term(Term::Insert), "tool/glossary/insert"),
        (Term(Term::Leave), "tool/glossary/leave"),
        (Check(Checks::Open), "tool/check"),
        (Check(Checks::Next), "tool/check/next"),
        (Check(Checks::Previous), "tool/check/prev"),
        (Check(Checks::Fine), "tool/check/fine"),
        (Preferences, "app/options"),
        (GoToMenus, "app/menus"),
        (Video(Picture::Visual(Visual::Help)), "help/video"),
        (Audio(Sound::KaraokeHelp), "help/karaoke"),
        (About, "app/about"),
        (CheckForUpdates, "app/updates"),
    ];

    pub fn label(self) -> String {
        match self {
            New => t!("command.new"),
            Open => t!("command.open"),
            Reopen => t!("command.reopen"),
            OpenCopy => t!("command.open_copy"),
            FromVideo => t!("command.from_video"),
            Save => t!("command.save"),
            SaveAs => t!("command.save_as"),
            Properties => t!("command.properties"),
            Attachments => t!("command.attachments"),
            Fonts => t!("command.fonts"),
            SaveAll => t!("command.save_all"),
            CloseTab => t!("command.close_tab"),
            CloseOthers => t!("command.close_others"),
            NextTab => t!("command.next_tab"),
            PreviousTab => t!("command.previous_tab"),
            ShowInFolder => t!("command.show_in_folder"),
            CopyPath => t!("command.copy_path"),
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
            CommitLine => t!("command.commit_line"),
            CommitHere => t!("command.commit_here"),
            BreakRow => t!("command.break_row"),
            HardSpace => t!("command.hard_space"),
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
            FindReplace => t!("command.find_replace"),
            FindNext => t!("find.next"),
            SelectLines => t!("command.select_lines"),
            Shift => t!("command.shift"),
            PostProcess => t!("command.post"),
            KanjiTimer => t!("command.kanji_timer"),
            Spelling => t!("command.spelling"),
            FitLines => t!("command.fit_lines"),
            FitAll => t!("command.fit_all"),
            NextWide => t!("command.next_wide"),
            Styles => t!("command.styles"),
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
            Step(1) => t!("command.next_frame"),
            Step(-1) => t!("command.previous_frame"),
            Step(by) if by > 0 => t!("command.many_frames_on"),
            Step(_) => t!("command.many_frames_back"),
            NextEdge => t!("command.next_edge"),
            PreviousEdge => t!("command.previous_edge"),
            Jump => t!("command.jump"),
            Slider => t!("command.slider"),
            SnapStart => t!("command.snap_start"),
            SnapEnd => t!("command.snap_end"),
            SnapScene => t!("command.snap_scene"),
            SelectVisible => t!("command.select_visible"),
            MoveToFrame => t!("command.move_to_frame"),
            Preferences => t!("command.preferences"),
            GoToMenus => t!("command.menus"),
            About => t!("command.about"),
            CheckForUpdates => t!("command.check_updates"),
            Audio(command) => command.label(),
            Arrange(Layout::Subtitles) => t!("layout.subtitles"),
            Arrange(Layout::Video) => t!("layout.video"),
            Arrange(Layout::Audio) => t!("layout.audio"),
            Video(command) => command.label(),
            Arrange(Layout::Full) => t!("layout.full"),
            Arrange(Layout::Translation) => t!("layout.translation"),
            Translate(what) => what.label(),
            Review(what) => what.label(),
            Term(what) => what.label(),
            Check(what) => what.label(),
        }
    }

    /// The menu it is in, where its label says too little without it.
    pub fn group(self) -> Option<String> {
        match self {
            Sort(_, false) => Some(t!("menu.sort_all")),
            Sort(_, true) => Some(t!("menu.sort_selected")),
            Join(_) => Some(t!("menu.join")),
            Arrange(_) => Some(t!("menu.view")),
            Video(Picture::Fit | Picture::ZoomTo(_)) => Some(t!("menu.zoom")),
            _ => None,
        }
    }

    /// Its name where no menu stands around it.
    pub fn full_name(self) -> String {
        let label = self.label();
        self.group().map_or_else(|| label.clone(), |group| format!("{group} › {label}"))
    }

    pub fn icon(self) -> Icon {
        match self {
            New => Icon::New,
            Open => Icon::Open,
            Reopen => Icon::Charset,
            OpenCopy => Icon::Recover,
            FromVideo => Icon::Subtitles,
            Save => Icon::Save,
            SaveAs => Icon::SaveAs,
            SaveAll => Icon::SaveAs,
            CloseTab | CloseOthers => Icon::Close,
            NextTab => Icon::ArrowRight,
            PreviousTab => Icon::ArrowLeft,
            ShowInFolder => Icon::Open,
            CopyPath => Icon::Copy,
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
            CommitLine => Icon::CommitNext,
            CommitHere => Icon::CommitStay,
            BreakRow => Icon::Break,
            HardSpace => Icon::Space,
            Bold => Icon::Bold,
            Italic => Icon::Italic,
            Underline => Icon::Underline,
            Strikeout => Icon::Strike,
            Find => Icon::Search,
            FindReplace => Icon::Replace,
            FindNext => Icon::FindNext,
            SelectLines => Icon::Filter,
            Shift => Icon::Shift,
            PostProcess => Icon::Wand,
            KanjiTimer => Icon::Languages,
            Spelling => Icon::Spelling,
            FitLines | FitAll => Icon::Break,
            NextWide => Icon::Warning,
            Styles => Icon::Styles,
            Properties => Icon::Properties,
            Attachments => Icon::Attachments,
            Fonts => Icon::Fonts,
            CloseBefore | CloseAfter => Icon::CloseGaps,
            CycleTags | Show(Tags::Sign) => Icon::Tags,
            Show(Tags::Show) => Icon::Eye,
            Show(Tags::Hide) => Icon::EyeOff,
            PlayPause => Icon::Play,
            Preferences => Icon::Settings,
            GoToMenus => Icon::Menu,
            About => Icon::Info,
            CheckForUpdates => Icon::Update,
            Quit => Icon::Quit,
            PreviousLine => Icon::Previous,
            NextLine => Icon::Next,
            Revert => Icon::History,
            Clear | ClearWords => Icon::Erase,
            InsertOriginal => Icon::Quote,
            PlayLine => Icon::PlayLine,
            ToStart => Icon::VideoToStart,
            ToEnd => Icon::VideoToEnd,
            Step(1) => Icon::FrameNext,
            Step(-1) => Icon::FrameBack,
            Step(by) if by > 0 => Icon::Forward,
            Step(_) => Icon::Rewind,
            NextEdge => Icon::EdgeNext,
            PreviousEdge => Icon::EdgeBack,
            Jump => Icon::Locate,
            Slider => Icon::Slider,
            SnapStart => Icon::SnapStart,
            SnapEnd => Icon::SnapEnd,
            SnapScene => Icon::Scene,
            SelectVisible => Icon::Visible,
            MoveToFrame => Icon::ToFrame,
            Audio(command) => command.icon(),
            Arrange(Layout::Subtitles) => Icon::Subtitles,
            Arrange(Layout::Video) => Icon::Film,
            Arrange(Layout::Audio) => Icon::Sound,
            Arrange(Layout::Full) => Icon::Everything,
            Video(command) => command.icon(),
            Arrange(Layout::Translation) => Icon::Translate,
            Translate(what) => what.icon(),
            Review(what) => what.icon(),
            Term(what) => what.icon(),
            Check(what) => what.icon(),
        }
    }

    /// Its keystrokes, and where each works. Menus show the first. `num2` is a key of the number pad.
    pub fn shortcuts(self) -> &'static [(&'static str, Where)] {
        match self {
            New => &[("mod+n", Everywhere)],
            Open => &[("mod+o", Everywhere)],
            Save => &[("mod+s", Everywhere), ("f2", Everywhere)],
            SaveAs => &[("mod+shift+s", Everywhere)],
            // A browser keeps these for its own tabs.
            CloseTab => &[("mod+w", Everywhere), ("mod+f4", Everywhere)],
            NextTab => &[("mod+tab", Everywhere), ("mod+alt+pagedown", Everywhere)],
            PreviousTab => &[("mod+shift+tab", Everywhere), ("mod+alt+pageup", Everywhere)],
            Quit => &[("mod+q", Everywhere)],
            Undo => &[("mod+z", Everywhere)],
            Redo => &[("mod+y", Everywhere)],
            Insert => &[("insert", Everywhere)],
            Delete => &[("mod+delete", Everywhere), ("delete", Everywhere)],
            Cut => &[("mod+x", Everywhere)],
            Copy => &[("mod+c", Everywhere)],
            Paste => &[("mod+v", Everywhere)],
            PasteOver => &[("mod+shift+v", Everywhere)],
            SelectAll => &[("mod+a", Everywhere)],
            MoveUp => &[("alt+up", Everywhere)],
            MoveDown => &[("alt+down", Everywhere)],
            SplitBefore => &[("mod+d", Everywhere)],
            SplitAfter => &[("mod+shift+d", Everywhere)],
            Find => &[("mod+f", Everywhere)],
            FindReplace => &[("mod+h", Everywhere)],
            FindNext => &[("f3", Everywhere)],
            Shift => &[("mod+i", Everywhere)],
            PlayPause => &[("mod+p", Everywhere), ("mod+alt+p", System)],
            PlayLine => &[("mod+r", Everywhere), ("home", Translation)],
            PreviousLine => &[("mod+up", Everywhere), ("mod+num8", Everywhere)],
            NextLine => &[("mod+down", Everywhere), ("mod+num2", Everywhere)],
            ToStart => &[("mod+1", Everywhere)],
            ToEnd => &[("mod+2", Everywhere)],
            Step(1) => &[("mod+num6", Everywhere), ("right", Grid), ("right", Where::Slider)],
            Step(-1) => &[("mod+num4", Everywhere), ("left", Grid), ("left", Where::Slider)],
            Step(LONG) => &[("alt+right", Grid), ("alt+right", Where::Slider)],
            Step(_) => &[("alt+left", Grid), ("alt+left", Where::Slider)],
            NextEdge => &[("mod+right", Grid), ("mod+right", Where::Slider)],
            PreviousEdge => &[("mod+left", Grid), ("mod+left", Where::Slider)],
            Jump => &[("mod+g", Everywhere)],
            Slider => &[("mod+space", Everywhere)],
            SnapStart => &[("mod+3", Everywhere)],
            SnapEnd => &[("mod+4", Everywhere)],
            SnapScene => &[("mod+5", Everywhere)],
            MoveToFrame => &[("mod+6", Everywhere)],
            Preferences => &[("alt+o", Everywhere)],
            GoToMenus => &[("f10", Everywhere)],
            CommitLine => &[("enter", Text), ("numenter", Text)],
            CommitHere => &[("mod+enter", Text)],
            BreakRow => &[("shift+enter", Text)],
            HardSpace => &[("mod+shift+space", Text)],
            // For lines that are too wide.
            FitLines => &[("mod+shift+enter", Everywhere)],
            NextWide => &[("f4", Everywhere)],
            Arrange(Layout::Subtitles) => &[("mod+shift+1", Everywhere)],
            Arrange(Layout::Video) => &[("mod+shift+2", Everywhere)],
            Arrange(Layout::Audio) => &[("mod+shift+3", Everywhere)],
            Arrange(Layout::Full) => &[("mod+shift+4", Everywhere)],
            Arrange(Layout::Translation) => &[("mod+shift+5", Everywhere)],
            Translate(what) => match what {
                Translate::Commit => &[("enter", Translation), ("numenter", Translation)],
                Translate::Preview => &[("f8", Translation)],
                Translate::Next => &[("pagedown", Translation)],
                Translate::Previous => &[("pageup", Translation)],
                Translate::Insert => &[("insert", Translation)],
                Translate::NextWaiting => &[("mod+pagedown", Translation)],
                Translate::FromFile | Translate::FromText | Translate::Finish => &[],
            },
            Review(what) => what.shortcuts(),
            Term(what) => what.shortcuts(),
            Check(what) => what.shortcuts(),
            Audio(command) => command.shortcuts(),
            Video(command) => command.shortcuts(),
            _ => &[],
        }
    }

    /// The keystroke as it is printed in a menu.
    pub fn keys(self, editor: Editor) -> Option<String> {
        const ORDER: [Where; 8] = [Everywhere, Where::Audio, Grid, Where::Slider, Text, Translation, Always, System];
        editor.keys.table().main(self, &ORDER).map(Stroke::label)
    }

    /// The same while a line is translated, where some have a key of their
    /// own.
    pub fn keys_in_translation(self, editor: Editor) -> Option<String> {
        let own = editor.keys.table().main(self, &[Translation]).map(Stroke::label);
        own.or_else(|| self.keys(editor))
    }

    /// Its name with the keystroke, for tooltips.
    pub fn hint(self, editor: Editor) -> String {
        with_keys(self.label(), self.keys(editor))
    }

    /// Whether holding its key down goes on with it.
    pub fn repeats(self) -> bool {
        matches!(
            self,
            Undo | Redo
                | PreviousLine
                | NextLine
                | NextTab
                | PreviousTab
                | MoveUp
                | MoveDown
                | FindNext
                | NextWide
                | Step(_)
                | NextEdge
                | PreviousEdge
                | Video(Picture::ZoomIn | Picture::ZoomOut | Picture::NextKey | Picture::PreviousKey)
                | Audio(
                    Sound::ScrollLeft
                        | Sound::ScrollRight
                        | Sound::Longer
                        | Sound::Shorter
                        | Sound::StartLater
                        | Sound::StartEarlier
                        | Sound::LongerAll
                        | Sound::ShorterAll
                        | Sound::Next
                        | Sound::Previous
                )
                | Translate(Translate::Next | Translate::Previous)
                | Check(Checks::Next | Checks::Previous)
        )
    }

    /// Whether this KaniSub has it at all.
    pub fn is_here(self) -> bool {
        match self {
            CheckForUpdates => updates::are_possible(),
            // No page may close its own tab.
            Quit => !cfg!(target_arch = "wasm32"),
            _ => true,
        }
    }

    /// Whether there is anything for it to do now.
    pub fn enabled(self, editor: Editor) -> bool {
        let selected = || editor.selection.with(kanisub_core::Selection::len);
        match self {
            Reopen => editor.can_reopen(),
            OpenCopy => editor.keeper.is_on(),
            SaveAll => editor.window.is_any_unsaved(),
            // The only one gives way to an empty script.
            CloseTab => editor.window.has_tabs() || !editor.is_untouched(),
            CloseOthers | NextTab | PreviousTab => editor.window.has_tabs(),
            ShowInFolder | CopyPath => editor.file.with(|file| file.place.is_some()),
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
            FitLines => editor.wide.can_tell(),
            FitAll | NextWide => editor.wide.warns.get() && editor.wide.can_tell(),
            Command::Slider => editor.video.is_open() && editor.panels.layout.get().has_video(),
            // Frames are a video's.
            InsertAtTime | InsertBeforeAtTime | SplitAtFrame | SplitBefore | SplitAfter | PlayPause | PlayLine
            | ToStart | ToEnd | Step(_) | NextEdge | PreviousEdge | Jump | SnapStart | SnapEnd | SelectVisible
            | MoveToFrame => editor.video.is_open(),
            SnapScene => editor.video.is_open() && !editor.video.keyframes().is_empty(),
            Audio(command) => command.enabled(editor),
            Video(command) => command.enabled(editor),
            Translate(what) => what.enabled(editor),
            Review(what) => what.enabled(editor),
            Term(what) => what.enabled(editor),
            Check(what) => what.enabled(editor),
            _ => true,
        }
    }

    /// Why it is off, for one that says so.
    pub fn reason(self, editor: Editor) -> Option<String> {
        match self {
            Video(Picture::Visual(what)) => what.reason(editor),
            Audio(command) => command.reason(editor),
            _ => None,
        }
    }

    /// Whether it is on, for one that is switched.
    pub fn is_on(self, editor: Editor) -> Option<bool> {
        match self {
            Audio(command) => command.is_on(editor),
            Video(command) => command.is_on(editor),
            _ => None,
        }
    }

    pub fn run(self, editor: Editor) {
        if !untracked(|| self.enabled(editor)) {
            return;
        }
        let time = editor.time.get_untracked();
        let (rate, frame) = untracked(|| (editor.video.rate(), editor.video.frame_at(time)));
        let here = untracked(|| editor.video.span_of(frame));
        let length = editor.settings.line_length.get_untracked();
        let long = editor.video.step.get_untracked() as i32;
        match self {
            New => editor.start_new(),
            Open => editor.open(),
            FromVideo => editor.open_from_video(),
            Reopen => editor.reopen(),
            OpenCopy => editor.open_copy(),
            Save => editor.save(false),
            SaveAs => editor.save(true),
            SaveAll => editor.window.save_all(),
            CloseTab => editor.window.close(vec![editor]),
            CloseOthers => editor.window.close_others(editor),
            NextTab => editor.window.step(1),
            PreviousTab => editor.window.step(-1),
            ShowInFolder => editor.show_in_folder(),
            CopyPath => editor.copy_path(),
            Quit => editor.window.quit(),
            Undo => editor.undo(),
            Redo => editor.redo(),
            Insert => editor.run(move |d, s| edit::insert(d, s, Side::After, length)),
            InsertBefore => editor.run(move |d, s| edit::insert(d, s, Side::Before, length)),
            InsertAtTime => editor.run(move |d, s| edit::insert_at(d, s, Side::After, time, length)),
            InsertBeforeAtTime => editor.run(move |d, s| edit::insert_at(d, s, Side::Before, time, length)),
            Duplicate => editor.run(edit::duplicate),
            Delete => editor.run(edit::delete),
            Cut => {
                editor.copy();
                editor.run(edit::delete);
            }
            Copy => editor.copy(),
            Paste => editor.paste(),
            PasteOver => editor.modal.set(Some(Modal::PasteOver)),
            KanjiTimer => editor.modal.set(Some(Modal::Kanji)),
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
                    let times = match self {
                        SplitKeep => Times::Keep,
                        SplitEstimate => Times::Estimate,
                        _ => Times::Frame(&rate, frame),
                    };
                    edit::split(d, s, at, times);
                });
            }
            SplitBefore | SplitAfter => {
                let side = if self == SplitBefore { Side::Before } else { Side::After };
                editor.run(move |d, s| edit::split_at_frame(d, s, side, &rate, frame));
            }
            SplitKaraoke => editor.run(edit::split_karaoke),
            Join(how) => editor.run(move |d, s| edit::join(d, s, how)),
            Recombine => editor.run(edit::recombine),
            Sort(by, only_selected) => editor.run(move |d, s| edit::sort(d, s, by, only_selected)),
            Find | FindReplace => {
                editor.finding.replaces.set(self == FindReplace);
                editor.open_tool(Tool::Find);
            }
            FindNext => editor.find_next(),
            SelectLines => editor.open_tool(Tool::Select),
            Shift => editor.open_tool(Tool::Shift),
            PostProcess => editor.open_tool(Tool::Post),
            Spelling => editor.check_spelling(),
            FitLines => editor.fit_lines(),
            FitAll => editor.modal.set(Some(Modal::Fit)),
            NextWide => editor.next_wide(),
            Styles => editor.open_tool(Tool::Styles),
            Properties => editor.modal.set(Some(Modal::Properties)),
            Attachments => editor.show_attachments(),
            Fonts => editor.show_collector(),
            CloseBefore => editor.run_times(|d, s| edit::make_continuous(d, s, Side::Before)),
            CloseAfter => editor.run_times(|d, s| edit::make_continuous(d, s, Side::After)),
            CycleTags => editor.settings.tags.update(|tags| *tags = tags.next()),
            Show(tags) => editor.settings.tags.set(tags),
            PlayPause => editor.play_pause(),
            PlayLine => editor.play_line(),
            PreviousLine => editor.go_to(editor.selection.with_untracked(|s| s.active()) - 1),
            NextLine => editor.go_to(editor.selection.with_untracked(|s| s.active()) + 1),
            ToStart | ToEnd => {
                if let Some((first, last)) = editor.active_frames() {
                    editor.seek_frame(if self == ToStart { first } else { last });
                }
            }
            // Single frames are for a picture that stands.
            Step(1 | -1) if editor.playing.get_untracked() => {}
            Step(LONG) => editor.seek_frame(frame.saturating_add(long)),
            Step(by @ (1 | -1)) => editor.seek_frame(frame.saturating_add(by)),
            Step(_) => editor.seek_frame(frame.saturating_sub(long)),
            NextEdge => editor.seek_edge(Side::After),
            PreviousEdge => editor.seek_edge(Side::Before),
            Jump => editor.modal.set(Some(Modal::Jump)),
            Slider => editor.toggle_slider(),
            SnapStart => editor.run_times(|d, s| edit::snap(d, s, Side::Before, here)),
            SnapEnd => editor.run_times(|d, s| edit::snap(d, s, Side::After, here)),
            SnapScene => {
                let (keys, last) = untracked(|| (editor.video.keyframes(), editor.video.last_frame()));
                let span = scenes::span_of(&rate, scenes::scene(&keys, frame, last + 1));
                editor.run_times(|d, s| edit::set_times(d, s, span));
            }
            SelectVisible => {
                editor.stop_playing();
                if let Some(visible) = editor.with_document_now(|d| scenes::visible(d, &rate, frame)) {
                    editor.video.stays.set(true);
                    editor.select(|s| *s = visible);
                }
            }
            MoveToFrame => {
                if let Some((span, _)) = untracked(|| editor.active_line()) {
                    editor.shift(here.start - span.start, false);
                }
            }
            CommitLine => editor.commit(editor.settings.next_on_commit.get_untracked()),
            CommitHere => editor.commit(false),
            BreakRow => editor.insert_text(if editor.settings.soft_break.get_untracked() { "\\n" } else { "\\N" }),
            HardSpace => editor.insert_text("\\h"),
            Preferences => editor.modal.set(Some(Modal::Preferences)),
            GoToMenus => editor.menus_asked.update(|asked| *asked += 1),
            About => editor.modal.set(Some(Modal::About)),
            CheckForUpdates => editor.updates.look(editor),
            Audio(command) => command.run(editor),
            Video(command) => command.run(editor),
            Arrange(layout) => editor.choose_layout(layout),
            Translate(what) => what.run(editor),
            Review(what) => what.run(editor),
            Term(what) => what.run(editor),
            Check(what) => what.run(editor),
        }
    }
}

/// `label` with the keys for it, if there are some.
pub fn with_keys(label: String, keys: Option<String>) -> String {
    match keys {
        Some(keys) => format!("{label} ({keys})"),
        None => label,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_name_is_used_twice() {
        let mut names: Vec<_> = Command::ALL.iter().map(|(_, name)| name).collect();
        let mut commands: Vec<_> = Command::ALL.iter().map(|(command, _)| format!("{command:?}")).collect();
        let count = names.len();
        names.sort();
        names.dedup();
        commands.sort();
        commands.dedup();
        assert_eq!((names.len(), commands.len()), (count, count));
    }

    /// The keys of the first release, by the names of the commands.
    /// Those of the audio display are the audio display's.
    #[test]
    fn the_keys_are_the_familiar_ones() {
        for (name, keys) in [
            ("app/exit", "mod+q"),
            ("app/options", "alt+o"),
            ("edit/find_replace", "mod+h"),
            ("edit/line/copy", "mod+c"),
            ("edit/line/cut", "mod+x"),
            ("edit/line/delete", "mod+delete"),
            ("edit/line/paste", "mod+v"),
            ("edit/line/paste/over", "mod+shift+v"),
            ("edit/line/split/after", "mod+shift+d"),
            ("edit/line/split/before", "mod+d"),
            ("edit/redo", "mod+y"),
            ("edit/undo", "mod+z"),
            ("grid/line/next", "mod+num2"),
            ("grid/line/prev", "mod+num8"),
            ("grid/move/down", "alt+down"),
            ("grid/move/up", "alt+up"),
            ("subtitle/find", "mod+f"),
            ("subtitle/find/next", "f3"),
            ("subtitle/new", "mod+n"),
            ("subtitle/open", "mod+o"),
            ("subtitle/save", "mod+s"),
            ("subtitle/save", "f2"),
            ("subtitle/save/as", "mod+shift+s"),
            ("subtitle/select/all", "mod+a"),
            ("time/frame/current", "mod+6"),
            ("time/shift", "mod+i"),
            ("time/snap/end_video", "mod+4"),
            ("time/snap/start_video", "mod+3"),
            ("tool/translation_assistant/commit", "enter"),
            ("tool/translation_assistant/insert_original", "insert"),
            ("tool/translation_assistant/next", "pagedown"),
            ("tool/translation_assistant/prev", "pageup"),
            ("tool/translation_assistant/preview", "f8"),
            ("audio/play/selection", "end"),
            ("video/play/line", "home"),
            ("video/focus_seek", "mod+space"),
            ("video/frame/next", "mod+num6"),
            ("video/frame/prev", "mod+num4"),
            ("video/frame/next", "right"),
            ("video/frame/prev", "left"),
            ("video/frame/next/boundary", "mod+right"),
            ("video/frame/prev/boundary", "mod+left"),
            ("video/frame/next/large", "alt+right"),
            ("video/frame/prev/large", "alt+left"),
            ("video/jump", "mod+g"),
            ("video/jump/end", "mod+2"),
            ("video/jump/start", "mod+1"),
            ("video/play", "mod+p"),
            ("video/zoom/in", "mod+numadd"),
            ("video/zoom/out", "mod+numsubtract"),
            ("video/tool/cross", "a"),
            ("video/tool/drag", "s"),
            ("video/tool/rotate/z", "d"),
            ("video/tool/rotate/xy", "f"),
            ("video/tool/scale", "g"),
            ("video/tool/clip", "h"),
            ("video/tool/vector_clip", "j"),
        ] {
            let command = Command::ALL.iter().find(|(_, of)| *of == name).unwrap_or_else(|| panic!("no {name}")).0;
            assert!(command.shortcuts().iter().any(|(of, _)| *of == keys), "{name}: {keys}");
        }
    }
}
