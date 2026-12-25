//! Lucide's icons (ISC, `assets/icons/LICENSE`), drawn as SVG in the colour
//! of the text around them.

use nsh_core::{element::ImageSrc, prelude::*};

macro_rules! icons {
    ($($name:ident = $file:literal),* $(,)?) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum Icon { $($name),* }

        impl Icon {
            pub fn markup(self) -> &'static str {
                match self { $(Icon::$name => include_str!(concat!("../assets/icons/", $file, ".svg"))),* }
            }
        }
    };
}

icons! {
    New = "file-plus", Open = "folder-open", Save = "save", Undo = "undo-2", Redo = "redo-2",
    Clock = "clock", Search = "search", Settings = "settings", Play = "play", Pause = "pause",
    Previous = "skip-back", Next = "skip-forward", Bold = "bold", Italic = "italic",
    Underline = "underline", Strike = "strikethrough", Check = "check", ZoomIn = "zoom-in",
    ZoomOut = "zoom-out", Close = "x", Right = "panel-right", Bottom = "panel-bottom",
    Down = "chevron-down", Duplicate = "copy-plus", Delete = "trash-2",
    MoveUp = "move-up", MoveDown = "move-down", Split = "split", SplitTime = "square-split-horizontal",
    Join = "merge", Karaoke = "music", Recombine = "combine", PasteOver = "clipboard-list",
    Paste = "clipboard-paste", Copy = "copy", Cut = "scissors", Swap = "arrow-down-up",
    SortStart = "arrow-down-narrow-wide", SortEnd = "arrow-down-wide-narrow", SortName = "arrow-down-a-z",
    Layers = "layers", InsertAfter = "between-horizontal-end", InsertBefore = "between-horizontal-start",
    SaveAs = "save-all", Recent = "history", Recover = "file-clock", Charset = "file-type", FindNext = "text-search", SelectAll = "list-checks",
    CloseGaps = "unfold-horizontal", Tags = "braces", Eye = "eye", EyeOff = "eye-off",
}

pub fn icon(icon: Icon) -> impl IntoElement {
    svg(ImageSrc::svg_markup(icon.markup())).size(px(16.0))
}
