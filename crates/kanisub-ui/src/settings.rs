//! What the user chose, kept for the next launch.

use nsh_core::{platform::Locale, prelude::*};

use crate::{platform, theme::Theme};

/// The languages of the interface, each with its own name for itself.
pub const LANGUAGES: [(&str, &str); 2] = [("th", "ไทย"), ("en", "English")];

/// How the grid shows override tags.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tags {
    Show,
    /// One sign for each block.
    Sign,
    Hide,
}

impl Tags {
    const ALL: [(Tags, &str); 3] = [(Tags::Show, "show"), (Tags::Sign, "sign"), (Tags::Hide, "hide")];

    /// In the order Aegisub goes through them.
    pub fn next(self) -> Self {
        match self {
            Tags::Show => Tags::Sign,
            Tags::Sign => Tags::Hide,
            Tags::Hide => Tags::Show,
        }
    }
}

impl std::fmt::Display for Tags {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(Tags::ALL.iter().find(|(tags, _)| tags == self).map_or("", |(_, name)| name))
    }
}

impl std::str::FromStr for Tags {
    type Err = ();

    fn from_str(text: &str) -> Result<Self, ()> {
        Tags::ALL.iter().find(|(_, name)| *name == text).map(|(tags, _)| *tags).ok_or(())
    }
}

/// How the main window is laid out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layout {
    Full,
    /// The original and the translation of each line, side by side.
    Translation,
}

impl Layout {
    pub const ALL: [(Layout, &str); 2] = [(Layout::Full, "full"), (Layout::Translation, "translation")];
}

impl std::fmt::Display for Layout {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(Layout::ALL.iter().find(|(layout, _)| layout == self).map_or("", |(_, name)| name))
    }
}

impl std::str::FromStr for Layout {
    type Err = ();

    fn from_str(text: &str) -> Result<Self, ()> {
        Layout::ALL.iter().find(|(_, name)| *name == text).map(|(layout, _)| *layout).ok_or(())
    }
}

#[derive(Clone, Copy, PartialEq)]
pub struct Settings {
    pub theme: Signal<Theme>,
    pub layout: Signal<Layout>,
    /// What to do with the files a script names.
    pub linked_files: Signal<LinkedFiles>,
    /// The picture and the sound of each line come with it while translating.
    pub see_line: Signal<bool>,
    pub hear_line: Signal<bool>,
    pub next_on_commit: Signal<bool>,
    /// How the grid shows override tags.
    pub tags: Signal<Tags>,
    /// The columns of the grid the user hid, a bit for each.
    pub hidden_columns: Signal<u32>,
    /// The same while translating, which needs the room for two texts.
    pub hidden_in_translation: Signal<u32>,
    /// Shows the text a line had before it was edited.
    pub show_original: Signal<bool>,
    /// Rows with more characters are too long.
    pub row_limit: Signal<u32>,
    pub global_play_key: Signal<bool>,
    pub cps_warning: Signal<u32>,
    pub cps_error: Signal<u32>,
    pub grid_text: Signal<u32>,
    /// The fields pasting over changes, a bit for each.
    pub paste_over: Signal<u32>,
    /// How a plain text was imported last.
    pub import_actor: Signal<String>,
    pub import_comment: Signal<String>,
    pub import_blank: Signal<bool>,
}

/// Whether the video, the sound and the others that a script was last worked
/// on with open together with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkedFiles {
    Ask,
    Always,
    Never,
}

impl LinkedFiles {
    pub const ALL: [(LinkedFiles, &str); 3] =
        [(LinkedFiles::Ask, "ask"), (LinkedFiles::Always, "always"), (LinkedFiles::Never, "never")];
}

impl std::fmt::Display for LinkedFiles {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(LinkedFiles::ALL.iter().find(|(what, _)| what == self).map_or("", |(_, name)| name))
    }
}

impl std::str::FromStr for LinkedFiles {
    type Err = ();

    fn from_str(text: &str) -> Result<Self, ()> {
        LinkedFiles::ALL.iter().find(|(_, name)| *name == text).map(|(what, _)| *what).ok_or(())
    }
}

/// A value kept under `key`.
pub fn kept<T: PartialEq + ToString + std::str::FromStr + 'static>(key: &'static str, default: T) -> Signal<T> {
    let value = platform::settings::read(key).and_then(|v| v.parse().ok()).unwrap_or(default);
    let value = signal(value);
    let first = std::cell::Cell::new(true);
    effect(move || {
        let text = value.with(ToString::to_string);
        if !first.replace(false) {
            platform::settings::write(key, text);
        }
    });
    value
}

impl Settings {
    /// Reads them and shows the interface in the language chosen last.
    /// Without one it follows the user's own; so does the theme.
    pub fn load() -> Self {
        if let Some(language) = platform::settings::read("language") {
            set_locale(Locale::parse(&language));
        }
        let theme = signal(platform::settings::read("theme").and_then(|t| Theme::parse(&t)).unwrap_or(Theme::System));
        theme.get_untracked().show();
        Settings {
            theme,
            layout: kept("layout", Layout::Full),
            linked_files: kept("linked_files", LinkedFiles::Ask),
            see_line: kept("see_line", true),
            hear_line: kept("hear_line", false),
            next_on_commit: kept("next_on_commit", true),
            tags: kept("grid_tags", Tags::Sign),
            hidden_columns: kept("hidden_columns", 0),
            // Number, start, reading speed and actor stay.
            hidden_in_translation: kept("hidden_in_translation", !0b0101_0101 & 0x7ff),
            show_original: kept("show_original", false),
            row_limit: kept("row_limit", 40),
            global_play_key: kept("global_play_key", false),
            cps_warning: kept("cps_warning", 15),
            cps_error: kept("cps_error", 30),
            grid_text: kept("grid_text", 11),
            // The text.
            paste_over: kept("paste_over", 1 << 10),
            import_actor: kept("import_actor", ":".to_owned()),
            import_comment: kept("import_comment", "#".to_owned()),
            import_blank: kept("import_blank", false),
        }
    }

    pub fn choose_theme(&self, theme: Theme) {
        self.theme.set(theme);
        theme.show();
        platform::settings::write("theme", theme.name().to_owned());
    }
}

pub fn choose_language(tag: &str) {
    set_locale(Locale::parse(tag));
    platform::settings::write("language", tag.to_owned());
}

/// The language showing: the first of ours the shown locale belongs to.
pub fn language() -> &'static str {
    let shown = locale();
    LANGUAGES.iter().find(|(tag, _)| shown.as_str().split('-').next() == Some(tag)).map_or("en", |(tag, _)| tag)
}
