//! What the user chose, kept for the next launch.

use std::{
    any::Any,
    cell::{Cell, RefCell},
    collections::HashMap,
    fmt::Display,
    ops::Deref,
    rc::Rc,
    str::FromStr,
};

use kanisub_core::tags::Ignore;
use nsh_core::{i18n::available_locales, platform::Locale, prelude::*};

use crate::{
    hotkeys::Hotkeys,
    platform::{self, settings::write},
    preferences::Page,
    theme::{FONT, Theme},
};

/// Values that are kept by the names in their `ALL`.
macro_rules! by_name {
    ($type:ty) => {
        impl std::fmt::Display for $type {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(<$type>::ALL.iter().find(|(value, _)| value == self).map_or("", |(_, name)| name))
            }
        }

        impl std::str::FromStr for $type {
            type Err = ();

            fn from_str(text: &str) -> Result<Self, ()> {
                <$type>::ALL.iter().find(|(_, name)| *name == text).map(|(value, _)| *value).ok_or(())
            }
        }
    };
}
pub(crate) use by_name;

by_name!(Tags);
by_name!(LinkedFiles);
by_name!(OpenIn);

/// How the grid shows override tags.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tags {
    Show,
    /// One sign for each block.
    Sign,
    Hide,
}

impl Tags {
    pub const ALL: [(Tags, &str); 3] = [(Tags::Show, "show"), (Tags::Sign, "sign"), (Tags::Hide, "hide")];

    /// The one after this; the first comes after the last.
    pub fn next(self) -> Self {
        match self {
            Tags::Show => Tags::Sign,
            Tags::Sign => Tags::Hide,
            Tags::Hide => Tags::Show,
        }
    }
}

/// Raised when what is stored under a key means something else than before.
const VERSION: u32 = 1;

/// The least and the most of the numbers.
const LIMITS: [(&str, i64, i64); 19] = [
    ("recent_files", 0, 50),
    ("recent_texts", 0, 50),
    ("row_limit", 1, 999),
    ("cps_warning", 1, 99),
    ("cps_error", 1, 99),
    ("grid_text", 9, 24),
    ("edit_text", 9, 32),
    ("line_length", 100, 60_000),
    ("check_overlap", 0, 10_000),
    ("check_rows", 1, 20),
    ("check_short", 0, 10_000),
    ("video_step", 2, 1000),
    ("visual_shade", 0, 100),
    ("audio_others", 0, 3),
    ("audio_near", 0, 50),
    ("audio_height", 1, 100),
    ("audio_volume", 1, 100),
    ("audio_lead_in", 0, 10_000),
    ("audio_lead_out", 0, 10_000),
];

/// What the number under `key` may be.
pub fn limits(key: &str) -> Option<(i64, i64)> {
    LIMITS.iter().find(|(name, ..)| *name == key).map(|(_, least, most)| (*least, *most))
}

/// A value that is still there at the next launch.
#[derive(Debug)]
pub struct Kept<T: 'static> {
    key: &'static str,
    value: Signal<T>,
    /// What it is until the user changes it.
    first: Signal<T>,
}

impl<T> Clone for Kept<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for Kept<T> {}

impl<T> PartialEq for Kept<T> {
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key
    }
}

impl<T> Deref for Kept<T> {
    type Target = Signal<T>;

    fn deref(&self) -> &Signal<T> {
        &self.value
    }
}

/// A kept value as the text it is stored as.
pub trait Value {
    fn key(&self) -> &'static str;
    fn text(&self) -> String;
    /// Takes `text` over if it is one of its values.
    fn put(&self, text: &str) -> bool;
    fn is_first(&self) -> bool;
    fn reset(&self);
}

/// What `text` says, if it may be under `key`.
fn read<T: FromStr>(key: &str, text: &str) -> Option<T> {
    let fits = |(least, most)| text.parse().is_ok_and(|number: i64| (least..=most).contains(&number));
    text.parse().ok().filter(|_| limits(key).is_none_or(fits))
}

impl<T: Clone + PartialEq + Display + FromStr + 'static> Value for Kept<T> {
    fn key(&self) -> &'static str {
        self.key
    }

    fn text(&self) -> String {
        self.value.with(ToString::to_string)
    }

    fn put(&self, text: &str) -> bool {
        let value = read(self.key, text);
        let is_one = value.is_some();
        value.into_iter().for_each(|value| self.value.set(value));
        is_one
    }

    fn is_first(&self) -> bool {
        self.value.with(|value| self.first.with(|first| value == first))
    }

    fn reset(&self) {
        self.value.set(self.first.get_untracked());
    }
}

impl<T: Clone + PartialEq + Display + FromStr + 'static> Kept<T> {
    /// Holds in every window that is open, at once.
    pub fn in_all_windows(self) -> Self {
        let known = Rc::new(RefCell::new(self.text()));
        let heard = known.clone();
        let tell = platform::others::follow(self.key, move |text| {
            heard.borrow_mut().clone_from(&text);
            self.put(&text);
        });
        effect(move || {
            let text = self.text();
            if *known.borrow() != text {
                known.borrow_mut().clone_from(&text);
                tell(text);
            }
        });
        self
    }
}

thread_local! {
    /// The keys of stored values that could not be read.
    static UNREAD: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
}

/// What there is once in a window, whichever tab asks for it first.
#[derive(Clone)]
struct Shared {
    /// It lives as long as the window, not as long as that tab.
    owner: Owner,
    all: Rc<RefCell<HashMap<&'static str, Box<dyn Any>>>>,
}

/// From here on there is one window, with one of each thing made by [`once`].
pub fn begin() {
    provide_context(Shared { owner: Owner::current(), all: Rc::default() });
}

/// The one thing of this name that the window has; `make` makes it for whoever
/// is first. Everything else that belongs to an open file is its tab's own.
pub fn once<T: Copy + 'static>(name: &'static str, make: impl FnOnce() -> T) -> T {
    let Some(Shared { owner, all }) = use_context::<Shared>() else { return make() };
    if let Some(there) = all.borrow().get(name) {
        return *there.downcast_ref().expect("a name is of one thing");
    }
    let made = owner.run(make);
    all.borrow_mut().insert(name, Box::new(made));
    made
}

/// The value kept under `key`. It is the user's choice, so there is one for
/// all tabs of the window.
pub fn kept<T: Clone + PartialEq + Display + FromStr + 'static>(key: &'static str, first: T) -> Kept<T> {
    once(key, || read_kept(key, first))
}

fn read_kept<T: Clone + PartialEq + Display + FromStr + 'static>(key: &'static str, first: T) -> Kept<T> {
    let stored = platform::settings::read(key);
    let value = stored.as_ref().and_then(|text| read(key, text));
    if stored.is_some() && value.is_none() {
        log::warn!("the setting {key} cannot be {stored:?}");
        UNREAD.with_borrow_mut(|unread| unread.push(key));
    }
    let kept = Kept { key, value: signal(value.unwrap_or_else(|| first.clone())), first: signal(first) };
    let is_start = Cell::new(true);
    effect(move || {
        let text = kept.text();
        if !is_start.replace(false) {
            write(key, text);
        }
    });
    kept
}

/// Called once all were read. If some could not be, or were written by a newer
/// KaniSub and may mean something else, a copy of all stays beside them; this
/// one goes on with what it understands. Whether that was so.
pub fn look_after() -> bool {
    let version = platform::settings::read("settings_version");
    let is_newer = version.as_ref().and_then(|text| text.parse::<u32>().ok()).is_some_and(|version| version > VERSION);
    let unread = UNREAD.take();
    let is_other = is_newer || !unread.is_empty();
    if is_other {
        platform::settings::keep_copy();
        unread.into_iter().for_each(platform::settings::forget);
    }
    if version != Some(VERSION.to_string()) {
        write("settings_version", VERSION.to_string());
    }
    is_other
}

#[derive(Clone, Copy, PartialEq)]
pub struct Settings {
    /// The tag of the language chosen, or nothing for the user's own.
    pub language: Kept<String>,
    pub theme: Kept<Theme>,
    pub toolbar: Kept<bool>,
    /// The page of the settings that was open last.
    pub page: Kept<Page>,
    /// What to do with the files a script names.
    pub linked_files: Kept<LinkedFiles>,
    /// Where another file opens.
    pub open_in: Kept<OpenIn>,
    /// How many files the menu remembers.
    pub recent_files: Kept<u32>,
    /// How many texts each field for searching remembers.
    pub recent_texts: Kept<u32>,
    /// The picture and the sound of each line come with it while translating.
    pub see_line: Kept<bool>,
    pub hear_line: Kept<bool>,
    pub next_on_commit: Kept<bool>,
    /// Shift+Enter breaks a row with `\n` instead of `\N`.
    pub soft_break: Kept<bool>,
    /// The tags in the edit box have colours.
    pub colour_tags: Kept<bool>,
    pub edit_font: Kept<String>,
    pub edit_text: Kept<u32>,
    /// How long a new line is, in milliseconds.
    pub line_length: Kept<i32>,
    /// How the grid shows override tags.
    pub tags: Kept<Tags>,
    /// The columns of the grid the user hid, a bit for each.
    pub hidden_columns: Kept<u32>,
    /// The same while translating, which needs the room for two texts.
    pub hidden_in_translation: Kept<u32>,
    /// Shows the text a line had before it was edited.
    pub show_original: Kept<bool>,
    /// Rows with more characters are too long.
    pub row_limit: Kept<u32>,
    pub cps_warning: Kept<u32>,
    pub cps_error: Kept<u32>,
    /// What counts as a character, for both.
    pub count_spaces: Kept<bool>,
    pub count_punctuation: Kept<bool>,
    pub grid_font: Kept<String>,
    pub grid_text: Kept<u32>,
    /// Rows that show in the picture stand out.
    pub mark_in_frame: Kept<bool>,
    /// A press on a row gives the grid the keyboard.
    pub grid_takes_keyboard: Kept<bool>,
    /// The rows and cells are there for screen readers, not only the active
    /// line.
    pub detailed_grid: Kept<bool>,
    pub global_play_key: Kept<bool>,
    /// What the user changed of the keys.
    pub hotkeys: Kept<Hotkeys>,
    /// The fields pasting over changes, a bit for each.
    pub paste_over: Kept<u32>,
    /// How a plain text was imported last.
    pub import_actor: Kept<String>,
    pub import_comment: Kept<String>,
    pub import_blank: Kept<bool>,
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

/// Where a file opens while another is open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpenIn {
    /// In a tab of the same window.
    Tabs,
    /// In place of the other, or from outside in a window of its own.
    Windows,
}

impl OpenIn {
    pub const ALL: [(OpenIn, &str); 2] = [(OpenIn::Tabs, "tabs"), (OpenIn::Windows, "windows")];
}

impl Settings {
    /// Reads them and shows the interface in the language and the theme
    /// chosen.
    pub fn load() -> Self {
        let settings = Settings {
            language: kept("language", String::new()),
            theme: kept("theme", Theme::System),
            toolbar: kept("toolbar", true),
            page: kept("preferences_page", Page::General),
            linked_files: kept("linked_files", LinkedFiles::Ask),
            open_in: kept("open_in", OpenIn::Tabs),
            recent_files: kept("recent_files", 16),
            recent_texts: kept("recent_texts", 16),
            see_line: kept("see_line", true),
            hear_line: kept("hear_line", false),
            next_on_commit: kept("next_on_commit", true),
            soft_break: kept("soft_break", false),
            colour_tags: kept("colour_tags", true),
            edit_font: kept("edit_font", FONT.to_owned()),
            edit_text: kept("edit_text", 14),
            line_length: kept("line_length", kanisub_core::edit::DURATION),
            tags: kept("grid_tags", Tags::Sign),
            hidden_columns: kept("hidden_columns", 0),
            // Number, start, reading speed and actor stay.
            hidden_in_translation: kept("hidden_in_translation", !0b0101_0101 & 0x7ff),
            show_original: kept("show_original", false),
            row_limit: kept("row_limit", 40),
            cps_warning: kept("cps_warning", 15),
            cps_error: kept("cps_error", 30),
            count_spaces: kept("count_spaces", false),
            count_punctuation: kept("count_punctuation", false),
            grid_font: kept("grid_font", FONT.to_owned()),
            grid_text: kept("grid_text", 11),
            mark_in_frame: kept("mark_in_frame", true),
            grid_takes_keyboard: kept("grid_takes_keyboard", true),
            detailed_grid: kept("detailed_grid", false),
            global_play_key: kept("global_play_key", false),
            hotkeys: kept("hotkeys", Hotkeys::default()),
            // The text.
            paste_over: kept("paste_over", 1 << 10),
            import_actor: kept("import_actor", ":".to_owned()),
            import_comment: kept("import_comment", "#".to_owned()),
            import_blank: kept("import_blank", false),
        };
        effect(move || set_locale(settings.language.with(|tag| Locale::parse(tag))));
        effect(move || settings.theme.get().show());
        settings
    }

    /// What does not count in the length of a row and in reading speeds.
    pub fn ignored(&self) -> Ignore {
        Ignore { whitespace: !self.count_spaces.get(), punctuation: !self.count_punctuation.get(), blocks: true }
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
