//! Lucide's icons (ISC, `assets/icons/LICENSE`), drawn as SVG in the colour
//! of the text around them, and a few of KaniSub's in the same style.

use nsh_core::{element::ImageSrc, prelude::*};

macro_rules! icons {
    ($($name:ident = $file:literal),* $(,)?) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum Icon { $($name),* }

        impl Icon {
            #[cfg(test)]
            pub const ALL: &[(Icon, &str)] = &[$((Icon::$name, $file)),*];

            pub fn markup(self) -> &'static str {
                match self { $(Icon::$name => include_str!(concat!("../assets/icons/", $file, ".svg"))),* }
            }
        }
    };
}

icons! {
    New = "file-plus", Open = "folder-open", Save = "save", Undo = "undo-2", Redo = "redo-2",
    ArrowRight = "arrow-right", ArrowLeft = "arrow-left",
    Search = "search", Settings = "settings", Play = "play", Pause = "pause",
    Previous = "skip-back", Next = "skip-forward", Bold = "bold", Italic = "italic",
    Underline = "underline", Strike = "strikethrough", Check = "check",
    Close = "x", Right = "panel-right", Bottom = "panel-bottom",
    Down = "chevron-down", Duplicate = "copy-plus", Delete = "trash-2",
    MoveUp = "move-up", MoveDown = "move-down", Split = "split", SplitTime = "square-split-horizontal",
    Join = "merge", Karaoke = "music", Sing = "mic-vocal", Syllables = "whole-word", Languages = "languages", Recombine = "combine", PasteOver = "clipboard-list", ToCheck = "clipboard-check",
    Paste = "clipboard-paste", Copy = "copy", Cut = "scissors", Swap = "arrow-down-up",
    SortStart = "arrow-down-narrow-wide", SortEnd = "arrow-down-wide-narrow", SortName = "arrow-down-a-z",
    Layers = "layers", InsertAfter = "between-horizontal-end", InsertBefore = "between-horizontal-start",
    SaveAs = "save-all", Recover = "file-clock", Charset = "file-type", FindNext = "text-search", Replace = "replace", Filter = "list-filter",
    Shift = "clock-plus", Wand = "wand-sparkles", Menu = "menu", Properties = "file-cog", SelectAll = "list-checks",
    FrameNext = "step-forward", FrameBack = "step-back", EdgeNext = "chevron-last",
    EdgeBack = "chevron-first", Forward = "fast-forward", Rewind = "rewind", Locate = "locate", Slider = "text-cursor-input",
    ToFrame = "clock-arrow-right", History = "history", Erase = "eraser", Quote = "text-quote", Quit = "log-out", Info = "info",
    // Our own, where Lucide has none.
    SnapStart = "snap-start", SnapEnd = "snap-end", VideoToStart = "video-to-start", VideoToEnd = "video-to-end",
    AudioOpen = "file-audio", AudioClose = "file-x", AudioBlank = "volume-x", Waveform = "audio-waveform",
    Spectrum = "chart-no-axes-column", PlayLine = "list-video", PlaySelection = "square-play",
    PlayOrStop = "circle-play", Stop = "square", PlayToEnd = "list-end", CommitDefault = "check-check",
    CommitNext = "corner-down-left", CommitStay = "circle-check", GoTo = "locate-fixed",
    GoToStart = "arrow-left-to-line", GoToEnd = "arrow-right-to-line", ScrollLeft = "chevrons-left",
    ScrollRight = "chevrons-right", AutoScroll = "scan-line", AutoCommit = "badge-check", AutoNext = "step-forward",
    Subtitles = "captions", Sound = "audio-lines", Everything = "layout-dashboard",
    Link = "link", LeadBoth = "move-horizontal", Longer = "plus", Shorter = "minus", StartLater = "chevron-right",
    StartEarlier = "chevron-left",
    // KaniSub's own.
    LeadIn = "lead-in", LeadOut = "lead-out", PlayBefore = "play-before", PlayAfter = "play-after",
    PlayFirst = "play-first", PlayLast = "play-last",
    Film = "film", FolderDown = "folder-down", Attachments = "paperclip", Fonts = "folder-search", Monitor = "monitor", VideoFile = "file-video", Follow = "link-2", Focus = "focus",
    ZoomIn = "zoom-in", ZoomOut = "zoom-out", Expand = "expand", Fullscreen = "fullscreen", Warning = "triangle-alert",
    Translate = "book-a", ArrowDown = "arrow-down", ArrowUp = "arrow-up", ToDo = "list-todo",
    Program = "plug", FileInput = "file-input", Flag = "flag",
    Spelling = "spell-check", AddWord = "book-plus", RemoveWord = "book-minus", Glossary = "book-open-text",
    Styles = "swatch-book", Edit = "pencil", Pick = "pipette", ToTop = "arrow-up-to-line", ToBottom = "arrow-down-to-line",
    Import = "import",
    Break = "wrap-text", Space = "space", Keyframes = "key-round", Timecodes = "timer", TimecodesClose = "timer-off", Scene = "clapperboard",
    Visible = "scan-eye",
    Crosshair = "crosshair", Move = "move", RotateZ = "rotate-cw", RotateXy = "rotate-3d", Scale = "scaling",
    Crop = "crop", Spline = "spline", Pointer = "mouse-pointer-2", Slash = "slash", PointAdd = "circle-plus",
    PointRemove = "circle-minus", Brush = "brush", Route = "route", Keyboard = "keyboard",
    BarLeft = "panel-left", Help = "circle-question-mark",
    Update = "circle-arrow-up",
    CloseGaps = "unfold-horizontal", Tags = "braces", Eye = "eye", EyeOff = "eye-off",
}

/// KaniSub's own icon, in its own colours.
pub fn logo(size: f32) -> impl IntoElement {
    svg(ImageSrc::svg_markup(include_str!("../assets/logo/kanisub.svg"))).size(px(size)).flex_shrink(0.0)
}

pub fn icon(icon: Icon) -> impl IntoElement {
    svg(ImageSrc::svg_markup(icon.markup())).size(px(16.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each file is the drawing it is named after: Lucide's, or one of ours.
    #[test]
    fn every_icon_is_what_its_name_says() {
        for (icon, name) in Icon::ALL {
            let markup = icon.markup();
            let is = |maker: &str| markup.contains(&format!("{maker}-{name}\""));
            assert!(is("lucide") || is("kanisub"), "{name}");
            assert!(markup.contains("viewBox=\"0 0 24 24\"") && markup.contains("stroke=\"currentColor\""), "{name}");
        }
    }
}
