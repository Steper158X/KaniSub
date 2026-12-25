//! What the user chose, kept for the next launch.

use nsh_core::{platform::Locale, prelude::*};

use crate::{platform, theme::Theme};

/// The languages of the interface, each with its own name for itself.
pub const LANGUAGES: [(&str, &str); 2] = [("th", "ไทย"), ("en", "English")];

#[derive(Clone, Copy, PartialEq)]
pub struct Settings {
    pub theme: Signal<Theme>,
    pub next_on_commit: Signal<bool>,
    pub hide_tags: Signal<bool>,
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
            next_on_commit: kept("next_on_commit", true),
            hide_tags: kept("hide_tags", true),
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
