//! KaniSub's interface. Everything here runs on every nsh target; what
//! differs between machines is behind [`platform`].

mod app;
mod ask;
mod audio;
pub mod bench;
mod command;
mod dialogs;
mod edit_box;
mod editor;
mod fields;
mod find;
mod grid;
mod icons;
mod layout;
mod linked;
mod menu;
pub mod platform;
mod post;
mod recovery;
mod scripts;
mod select;
mod settings;
mod shift;
mod theme;
mod tool;
mod tracks;
mod translation;
mod video;
mod widgets;

use nsh_core::{i18n::Translations, prelude::*};

pub use app::{App, app};

/// The id the app keeps its data under, `nsh.json`'s.
pub const APP_ID: &str = "app.kanisub.editor";
pub const NAME: &str = "KaniSub";

/// What `nsh` reads of this crate when it builds the web target.
#[native_module("kanisub/ui")]
fn native(registry: &mut Registry) {
    registry.register::<App>();
}

const LOCALES: [(&str, &str); 2] =
    [("en", include_str!("../locales/en.json")), ("th", include_str!("../locales/th.json"))];

/// The interface's texts, for hosts built by Cargo. (`nsh` reads the same
/// files itself for the ones it builds.)
pub fn translations() -> Translations {
    let read = |json| serde_json::from_str(json).expect("the locale files are checked by a test");
    Translations::from_map(LOCALES.iter().map(|(tag, json)| ((*tag).to_owned(), read(json))).collect())
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};

    use super::*;

    fn patterns(text: &str) -> BTreeSet<&str> {
        text.split("%{").skip(1).filter_map(|t| t.split('}').next()).collect()
    }

    #[test]
    fn every_language_has_every_text_and_its_arguments() {
        let [en, th] = LOCALES.map(|(_, json)| serde_json::from_str::<BTreeMap<String, String>>(json).unwrap());
        assert_eq!(en.keys().collect::<Vec<_>>(), th.keys().collect::<Vec<_>>());
        for (key, text) in &en {
            assert_eq!(patterns(text), patterns(&th[key]), "{key}");
        }
    }
}
