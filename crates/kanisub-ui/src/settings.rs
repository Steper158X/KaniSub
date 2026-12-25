//! What the user chose, kept for the next launch.

use nsh_core::{i18n::available_locales, platform::Locale, prelude::*};

use crate::{layout::Arrangement, platform, theme::Theme};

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

#[derive(Clone, Copy, PartialEq)]
pub struct Settings {
    /// The language chosen, or none for the user's own.
    pub language: Signal<Option<Locale>>,
    pub theme: Signal<Theme>,
    pub panels: Arrangement,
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
        let language = signal(platform::settings::read("language").and_then(|tag| Locale::parse(&tag)));
        set_locale(language.get_untracked());
        let theme = signal(platform::settings::read("theme").and_then(|t| Theme::parse(&t)).unwrap_or(Theme::System));
        theme.get_untracked().show();
        Settings {
            language,
            theme,
            panels: Arrangement::load(),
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

    /// Shows the interface in the language `tag`, or in the user's own.
    pub fn choose_language(&self, tag: Option<&str>) {
        let language = tag.and_then(Locale::parse);
        self.language.set(language);
        set_locale(language);
        platform::settings::write("language", tag.unwrap_or_default().to_owned());
    }

    /// Whether `tag` is the language chosen.
    pub fn is_language(&self, tag: Option<&str>) -> bool {
        self.language.get().map(|language| language.to_string()).as_deref() == tag
    }
}

/// The languages there are, each with its own name for itself.
pub fn languages() -> Vec<(String, String)> {
    let named = |tag: String| {
        let name = t!("language.name", locale = tag);
        (tag, name)
    };
    available_locales().into_iter().map(named).collect()
}
