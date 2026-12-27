//! KaniSub's interface. Everything here runs on every nsh target; what
//! differs between machines is behind [`platform`].

mod app;
mod ask;
mod attachments;
mod audio;
pub mod bench;
mod carried;
mod check;
mod collector;
mod colours;
mod command;
mod dialogs;
mod edit_box;
mod editor;
mod fields;
mod find;
mod glossary;
mod grid;
mod hotkey_list;
mod hotkeys;
mod icons;
mod kanji;
#[cfg(test)]
mod language;
mod layout;
mod linked;
mod menu;
pub mod platform;
mod post;
mod preferences;
mod programs;
mod properties;
mod recovery;
mod rows;
mod scripts;
mod select;
mod settings;
mod shift;
mod spelling;
mod style_editor;
mod styles;
mod tabs;
mod theme;
mod tool;
mod tracks;
mod translation;
mod updates;
mod video;
mod wide;
mod widgets;
#[cfg(test)]
mod wording;

use nsh_core::{i18n::Translations, prelude::*};

pub use app::{App, app};
#[cfg(not(target_arch = "wasm32"))]
pub use programs::mcp;

/// The id the app keeps its data under, `nsh.json`'s. Written exactly so:
/// docs/decisions/app-id.md.
pub const APP_ID: &str = "io.github.steper158x.KaniSub";
pub const NAME: &str = "KaniSub";

/// What `nsh` reads of this crate when it builds the web target.
#[native_module("kanisub/ui")]
fn native(registry: &mut Registry) {
    registry.register::<App>();
}

/// The files of `locales` by their names, gathered by `build.rs`.
const LOCALES: &[(&str, &str)] = include!(concat!(env!("OUT_DIR"), "/locales.rs"));

/// The interface's texts, for hosts built by Cargo. (`nsh` reads the same
/// files itself for the ones it builds.)
pub fn translations() -> Translations {
    let read = |json| serde_json::from_str(json).expect("the locale files are checked by a test");
    Translations::from_map(LOCALES.iter().map(|(tag, json)| ((*tag).to_owned(), read(json))).collect())
}

#[cfg(test)]
mod tests {
    use std::{
        collections::{BTreeMap, BTreeSet},
        fs,
        path::Path,
    };

    use super::*;

    type Texts = BTreeMap<String, String>;

    fn texts() -> Vec<(&'static str, Texts)> {
        LOCALES.iter().map(|(tag, json)| (*tag, serde_json::from_str(json).unwrap())).collect()
    }

    fn patterns(text: &str) -> BTreeSet<&str> {
        text.split("%{").skip(1).filter_map(|t| t.split('}').next()).collect()
    }

    /// What stands in quotes in the sources, tests left out, and which of it
    /// `t!` is asked for.
    fn quoted(folder: &Path, found: &mut BTreeSet<String>, asked: &mut BTreeSet<String>) {
        for path in fs::read_dir(folder).unwrap().map(|file| file.unwrap().path()) {
            if path.ends_with("language.rs") || path.ends_with("wording.rs") {
                continue;
            } else if path.is_dir() {
                quoted(&path, found, asked);
            } else {
                let source = fs::read_to_string(path).unwrap().replace("\r\n", "\n").replace("(t!(", "( t!(");
                let source = source.split("#[cfg(test)]\nmod tests").next().unwrap_or_default();
                found.extend(source.split('"').map(str::to_owned));
                let after = source.split(" t!(").skip(1).filter_map(|after| after.trim_start().strip_prefix('"'));
                asked.extend(after.filter_map(|key| key.split('"').next()).map(str::to_owned));
            }
        }
    }

    #[test]
    fn every_language_has_every_text_and_its_arguments() {
        let texts = texts();
        let (_, english) = texts.iter().find(|(tag, _)| *tag == "en").expect("English is what others fall back to");
        for (tag, own) in &texts {
            let missing: Vec<_> = english.keys().filter(|key| !own.contains_key(*key)).collect();
            let unknown: Vec<_> = own.keys().filter(|key| !english.contains_key(*key)).collect();
            assert!(missing.is_empty() && unknown.is_empty(), "{tag} lacks {missing:?} and alone has {unknown:?}");
            for (key, text) in english {
                assert_eq!(patterns(text), patterns(&own[key]), "{key} in {tag}");
                assert!(!own[key].trim().is_empty(), "{key} in {tag} is empty");
            }
        }
    }

    /// A key is always written out in the sources, never put together, so
    /// that this can tell.
    #[test]
    fn every_text_is_used_and_every_used_one_is_there() {
        let (mut found, mut asked) = (BTreeSet::new(), BTreeSet::new());
        quoted(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut found, &mut asked);
        let known = texts().remove(0).1;
        let unused: Vec<_> = known.keys().filter(|key| !found.contains(*key)).collect();
        assert!(unused.is_empty(), "nothing shows {unused:?}");
        let lost: Vec<_> = asked.iter().filter(|key| !known.contains_key(*key)).collect();
        assert!(lost.is_empty(), "no language has {lost:?}");
    }

    /// Neither `nsh`, the installer nor the packages for Linux read the sources.
    #[test]
    fn the_id_is_the_same_wherever_it_is_written() {
        let here = Path::new(env!("CARGO_MANIFEST_DIR"));
        let (flatpak, entry, about) = (
            format!("../../tools/linux/{APP_ID}.json"),
            format!("../../tools/linux/share/{APP_ID}.desktop"),
            format!("../../tools/linux/share/{APP_ID}.metainfo.xml"),
        );
        let written = [
            ("nsh.json", format!("\"id\": \"{APP_ID}\"")),
            ("../../tools/win/setup.iss", format!("#define AppUserModel \"{APP_ID}\"\n")),
            ("../../tools/win/thai.isl", format!("%APPDATA%\\{APP_ID}%n")),
            ("../../tools/linux/release.sh", format!("\nid={APP_ID}\n")),
            ("../../tools/linux/kanisub.spec", format!("/{APP_ID}.desktop\n")),
            (flatpak.as_str(), format!("\"id\": \"{APP_ID}\"")),
            (entry.as_str(), format!("\nIcon={APP_ID}\n")),
            (entry.as_str(), format!("\nStartupWMClass={APP_ID}\n")),
            (about.as_str(), format!("<id>{APP_ID}</id>")),
            (about.as_str(), format!(">{APP_ID}.desktop</launchable>")),
        ];
        for (file, line) in written {
            let text = fs::read_to_string(here.join(file)).unwrap().replace("\r\n", "\n");
            assert!(text.contains(&line), "{file} has another id");
        }
    }

    /// The same key twice in a file: the later one wins without a word.
    #[test]
    fn no_text_is_there_twice() {
        for (tag, json) in LOCALES {
            let keys = json.split("\": \"").count() - 1;
            assert_eq!(keys, serde_json::from_str::<Texts>(json).unwrap().len(), "{tag}");
        }
    }
}
