//! That the texts keep the rules of docs/decisions/language.md, as far as a
//! machine can tell: names in title case and all else as sentences, `…` only
//! where something is asked for, and American spelling.

use std::collections::BTreeSet;

use kanisub_core::spelling::Speller;
use nsh_core::prelude::*;
use nsh_testing::Headless;

use crate::language::{NAMES, Texts, everywhere, is_of, texts};

/// These ask for something more before anything is done: in a dialog of their
/// own, a tool, or the window for files. A question whether it is meant is
/// none of that.
const ASKS: &[&str] = &[
    "attachments.attach_font",
    "attachments.attach_graphic",
    "attachments.extract",
    "audio.open",
    "collect.browse",
    "command.attachments",
    "command.check_updates",
    "command.find",
    "command.find_replace",
    "command.fit_all",
    "command.fonts",
    "command.from_video",
    "command.jump",
    "command.kanji_timer",
    "command.open",
    "command.open_copy",
    "command.paste_over",
    "command.post",
    "command.preferences",
    "command.properties",
    "command.reopen",
    "command.save_as",
    "command.select_lines",
    "command.shift",
    "command.spelling",
    "command.styles",
    "glossary.add_to",
    "glossary.choose_file",
    "glossary.edit_entry",
    "glossary.open",
    "glossary.read_table",
    "glossary.waiting",
    "glossary.write_table",
    "keyframes.open",
    "styles.import",
    "styles.new_storage",
    "styles.open_sty",
    "styles.save_sty",
    "timecodes.open",
    "translate.finish",
    "translate.from_file",
    "video.blank",
    "video.open",
    "video.save_fonts",
];

/// Buttons that show a color or a key, and are called what the label beside
/// them says.
const LABELS: &[&str] = &[
    "keys.find",
    "keys.press",
    "preferences.visual_guide",
    "preferences.visual_handle",
    "preferences.visual_line",
    "preferences.visual_over",
    "styles.ground",
];

/// Words on buttons that are called more than that.
const ON_BUTTONS: &[&str] = &["properties.from_video"];

/// Small in a name, unless it begins with them.
const SMALL: &[&str] =
    &["a", "an", "and", "as", "at", "by", "for", "from", "in", "into", "of", "on", "or", "per", "the", "to", "with"];
/// Written either way in a name: a preposition in some, not in others.
const EITHER: &[&str] = &["ms", "over"];

/// Big in a sentence too: names, and what is printed on keys.
const PROPER: &[&str] = &[
    "Aegisub",
    "Alt",
    "Apache",
    "AppImage",
    "ChatGPT",
    "Claude",
    "Code",
    "Copilot",
    "Config",
    "Ctrl",
    "Default",
    "Delete",
    "Desktop",
    "Developer",
    "Enter",
    "English",
    "Esc",
    "FFmpeg",
    "FLAC",
    "Gemini",
    "GitHub",
    "Install",
    "Japanese",
    "KaniSub",
    "Linux",
    "Lucide",
    "LM",
    "MCP",
    "Ogg",
    "OpenType",
    "PageDown",
    "PageUp",
    "Preferences",
    "Program",
    "Shift",
    "Studio",
    "SubRip",
    "SubStation",
    "Tab",
    "Thai",
    "Translation",
    "TrueType",
    "VS",
    "Vorbis",
    "Windows",
    "YCbCr",
    "Zed",
];

/// Words that are right, though the dictionary lacks them. [`PROPER`] are too.
const KNOWN: &[&str] = &[
    "autosaved",
    "charset",
    "codec",
    "keyframe",
    "keyframes",
    "libass",
    "px",
    "romaji",
    "sel",
    "storages",
    "synch",
    "timecode",
    "timecodes",
    "unlink",
];

/// With the arguments taken out.
fn bare(text: &str) -> String {
    let mut parts = text.split("%{");
    let first = parts.next().unwrap_or_default().to_owned();
    parts.fold(first, |said, part| said + "%" + part.split_once('}').map_or("", |(_, rest)| rest))
}

/// A word without the signs around it, if it is one.
fn word(raw: &str) -> Option<&str> {
    let word = raw.trim_start_matches(['(', '“', '"']).trim_end_matches(|c: char| !c.is_alphanumeric());
    word.starts_with(|c: char| c.is_ascii_alphabetic()).then_some(word)
}

fn is_big(word: &str) -> bool {
    word.starts_with(char::is_uppercase)
}

/// The words that are not as title case has them, and how it would.
fn not_title(text: &str) -> Vec<String> {
    let text = bare(text);
    // What follows explains the name.
    let name = text.split(" – ").next().unwrap_or_default();
    let last = name.split_whitespace().count() - 1;
    let mut wrong = Vec::new();
    for (at, raw) in name.split_whitespace().enumerate() {
        for (part, raw) in raw.split('-').enumerate() {
            let Some(word) = word(raw) else { continue };
            let small = word.to_lowercase();
            let mut wants_big = at == 0 || part > 0 || !SMALL.contains(&&*small);
            // “Zoom In”, but “Save as…”.
            if EITHER.contains(&&*small) || (at == last && at > 0) {
                wants_big = is_big(word);
            }
            if wants_big != is_big(word) {
                let right = if wants_big { small[..1].to_uppercase() + &small[1..] } else { small };
                wrong.push(format!("“{word}” should be “{right}”"));
            }
        }
    }
    wrong
}

/// The words with a big letter that a sentence does not have.
fn not_sentence(text: &str) -> Vec<String> {
    let text = bare(text);
    let mut wrong = Vec::new();
    let mut begins = true;
    for raw in text.split_whitespace() {
        let quoted = raw.starts_with('“');
        if let Some(word) = word(raw) {
            // UPPERCASE, X, and keys like Ctrl+S.
            let is_sign = !word.chars().any(char::is_lowercase) || word.contains(['+', '\\']);
            let is_proper = word.split('-').next().is_some_and(|word| PROPER.contains(&word));
            if is_big(word) && !begins && !quoted && !is_sign && !is_proper {
                wrong.push(format!("“{word}” should be “{}”", word.to_lowercase()));
            }
        }
        begins = raw.ends_with(['.', ':', '?', '!', '–']);
    }
    wrong
}

/// What is on the screen: what buttons, menus, tabs and dialogs are called,
/// and all else.
#[derive(Default)]
struct Seen {
    names: BTreeSet<String>,
    titles: BTreeSet<String>,
    others: BTreeSet<String>,
}

impl Seen {
    fn look(&mut self, app: &Headless) {
        use AccessibilityRole::{Button, Dialog, Tab};
        self.others.extend(app.screen().texts().into_iter().map(str::to_owned));
        let mut nodes = vec![app.screen().accessibility(None).unwrap().unwrap()];
        while let Some(node) = nodes.pop() {
            match node.role {
                Some(Dialog) => {
                    self.titles.insert(node.name);
                }
                Some(Button | Tab) => {
                    self.names.insert(node.name);
                }
                _ => self.others.extend([node.label, node.description].into_iter().flatten()),
            }
            nodes.extend(node.children);
        }
    }
}

/// The texts that `said` may be, with the keystroke behind it or without.
fn keys_of(said: &str, texts: &Texts) -> Vec<String> {
    let of = |said: &str| {
        let is_it = |text: &str| bare(text).chars().any(char::is_alphabetic) && is_of(said, text);
        texts.iter().filter(|(_, text)| is_it(text)).map(|(key, _)| key.clone()).collect::<Vec<_>>()
    };
    let without = [Some(said), said.split_once(" – ").map(|(name, _)| name)];
    let without =
        without.into_iter().flatten().flat_map(|said| [Some(said), said.rsplit_once(" (").map(|(name, _)| name)]);
    without.flatten().map(of).find(|keys| !keys.is_empty()).unwrap_or_default()
}

#[test]
fn texts_keep_the_rules_of_wording() {
    let mut seen = Seen::default();
    everywhere("en", &mut |app, _| seen.look(app));
    let (english, thai) = (texts("en"), texts("th"));
    let mut names: BTreeSet<String> = seen.names.iter().flat_map(|said| keys_of(said, &english)).collect();
    // A title may be the name of its command without the dots.
    for title in &seen.titles {
        names.extend(keys_of(title, &english));
        names.extend(keys_of(&format!("{title}…"), &english));
    }
    for name in NAMES.get().unwrap() {
        names.extend(keys_of(name, &english));
        names.extend(keys_of(name, &thai));
    }
    names.extend(ON_BUTTONS.iter().map(|key| (*key).to_owned()));
    names.retain(|key| !LABELS.contains(&&**key));
    assert!(names.contains("command.save") && names.contains("menu.join") && names.contains("discard.title"));
    let others: BTreeSet<String> = seen.others.iter().flat_map(|said| keys_of(said, &english)).collect();

    let mut speller = Speller::with_english();
    for word in PROPER {
        speller.add(word);
    }
    let mut broken = Vec::new();
    for (key, text) in &english {
        let (title, sentence) = (not_title(text), not_sentence(text));
        if names.contains(key) {
            if !title.is_empty() {
                let what = "names a command, a button, a menu or a dialog, so it is in Title Case";
                broken.push(format!("{key} (en) “{text}” {what}: {}", title.join(", ")));
            }
        } else if others.contains(key) || LABELS.contains(&&**key) {
            if !sentence.is_empty() {
                let what = "is a label, a choice or a message, so only its first word is big";
                let or = "If one of these is a name, add it to PROPER in wording.rs, and put “ ” around what a button or a menu is called";
                broken.push(format!("{key} (en) “{text}” {what}: {}. {or}", sentence.join(", ")));
            }
        } else if !title.is_empty() && !sentence.is_empty() {
            let what = "is neither: Title Case is for commands, buttons, menus and titles of dialogs";
            let (title, sentence) = (title.join(", "), sentence.join(", "));
            broken.push(format!("{key} (en) “{text}” {what} ({title}), all else is a sentence ({sentence})"));
        }
        // Without tags, names of files, and the sample of a font.
        let said = bare(text);
        let is_word = |raw: &&str| !raw.contains('\\') && !raw.trim_end_matches(['.', ')']).contains('.');
        let said = said.split_whitespace().filter(is_word).collect::<Vec<_>>().join(" ");
        let said = if key == "styles.sample" { "" } else { &*said };
        for wrong in speller.misspellings(said) {
            let what = "is not in the American dictionary";
            let word = &said[wrong];
            if KNOWN.contains(&&*word.to_lowercase()) {
                continue;
            }
            broken.push(format!("{key} (en) “{text}”: “{word}” {what}. If it is right, add it to KNOWN in wording.rs"));
        }
    }
    for (language, texts) in [("en", &english), ("th", &thai)] {
        for (key, text) in texts {
            let what = if text.contains("...") {
                "has three dots, the sign for that is “…”"
            } else if text.trim_end_matches('…').contains('…') || text.ends_with("……") {
                "has “…” in the middle, it stands once at the end"
            } else if text.ends_with('…') && !ASKS.contains(&&**key) {
                "ends with “…”, which is only for what opens a dialog or asks for more. If this does, add it to ASKS in \
                 wording.rs"
            } else if !text.ends_with('…') && ASKS.contains(&&**key) {
                "opens a dialog or asks for more, so it ends with “…”, in every language"
            } else {
                continue;
            };
            broken.push(format!("{key} ({language}) “{text}” {what}"));
        }
    }
    for title in seen.titles.iter().filter(|title| title.ends_with(['.', '…'])) {
        broken.push(format!("the dialog “{title}” has dots in its title: they are for the command that opens it"));
    }
    let unknown: Vec<_> =
        ASKS.iter().chain(LABELS).chain(ON_BUTTONS).filter(|key| !english.contains_key(**key)).collect();
    assert!(unknown.is_empty(), "no text has the keys {unknown:?} that wording.rs names");
    assert!(broken.is_empty(), "{} texts break a rule of wording:\n{}", broken.len(), broken.join("\n"));
}
