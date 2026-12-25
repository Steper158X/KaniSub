//! Everything KaniSub asks of the machine it runs on. The rest of the
//! interface calls these and nothing else that differs between targets, so a
//! new target is a new version of these few functions.
//!
//! | Service | Desktop | Web |
//! |---|---|---|
//! | [`files`] | the system's dialogs and paths | the browser's picker and a download |
//! | [`recovery`] | a folder in the app's data | none: a page may not write files |
//! | [`preview`] | libass, through `kanisub-media` | none |
//! | [`settings`] | nsh's `storage.json` | the browser's local storage, through nsh |
//! | [`clipboard`] | nsh | nsh |
//! | [`fonts`] | installed fonts by name | the same names where the browser finds them |
//! | [`keys`] | the number pad told from the digits, on Windows | no number pad |
//! | [`media`] | pixels for the host's own component | pixels for an image |
//! | [`sound`] | `kanisub-media` | nothing yet: sounds cannot be opened |
//! | [`video`] | `kanisub-media` | nothing yet: videos cannot be opened |
//! | [`work`] | a thread | in place: the web build has one thread |

/// Files that are not scripts.
pub fn media_extensions() -> Vec<&'static str> {
    [&video::EXTENSIONS[..], &sound::EXTENSIONS[..]].concat()
}

pub mod clipboard;
pub mod export;
pub mod files;
pub mod fonts;
pub mod keys;
pub mod media;
pub mod preview;
pub mod recovery;
pub mod settings;
pub mod sound;
pub mod video;
pub mod widths;
pub mod work;
