//! Everything KaniSub asks of the machine it runs on. The rest of the
//! interface calls these and nothing else that differs between targets, so a
//! new target is a new version of these few functions.
//!
//! | Service | Desktop | Web |
//! |---|---|---|
//! | [`files`] | the system's dialogs and paths | the browser's picker and a download |
//! | [`glossary`] | a file beside the script, shared by windows | the page's memory, for all scripts |
//! | [`home`] | the folder of the app's data | none |
//! | [`recovery`] | a folder in the app's data | none: a page may not write files |
//! | [`others`] | a folder in the app's data that the host watches | none |
//! | [`page`] | nothing | the title on the tab of the browser |
//! | [`preview`] | libass, through `kanisub-media` | none |
//! | [`settings`] | nsh's `storage.json` | the browser's local storage, through nsh |
//! | [`clipboard`] | nsh | nsh |
//! | [`fonts`] | installed fonts by name | the same names where the browser finds them |
//! | [`kept`] | folders in the app's data, a file for each script | none |
//! | [`keys`] | the number pad told from the digits | no number pad |
//! | [`licences`] | a folder beside the program | a page beside the page |
//! | [`media`] | pixels for the host's own component | pixels for an image |
//! | [`programs`] | a named pipe or a socket, from the host | none: AI programs cannot come here |
//! | [`sound`] | `kanisub-media` | nothing yet: sounds cannot be opened |
//! | [`updates`] | a question to GitHub, from the host | none: a page is always the newest |
//! | [`video`] | `kanisub-media` | nothing yet: videos cannot be opened |
//! | [`work`] | a thread | in place: the web build has one thread |

/// Files that are not scripts.
pub fn media_extensions() -> Vec<&'static str> {
    [&video::EXTENSIONS[..], &sound::EXTENSIONS[..]].concat()
}

/// Where what can be made again waits for the next time: with the app's data,
/// and on Linux where backups and cleaners know such files are.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn caches() -> Option<std::path::PathBuf> {
    let data = nsh_core::prelude::data_dir()?;
    let set = |name| std::env::var_os(name).map(std::path::PathBuf::from).filter(|path| path.is_absolute());
    let of = |name, else_in: &str| Some(set(name).or_else(|| Some(set("HOME")?.join(else_in)))?.join(crate::APP_ID));
    // Told to be elsewhere, all of it is there.
    let is_usual = cfg!(target_os = "linux") && of("XDG_DATA_HOME", ".local/share").is_some_and(|usual| usual == data);
    if is_usual { of("XDG_CACHE_HOME", ".cache") } else { Some(data) }
}

pub mod clipboard;
pub mod export;
pub mod files;
pub mod fonts;
#[cfg(not(target_arch = "wasm32"))]
pub mod given;
pub mod glossary;
pub mod home;
pub mod kept;
pub mod keys;
pub mod licences;
pub mod media;
pub mod others;
pub mod page;
pub mod preview;
pub mod programs;
pub mod recovery;
pub mod settings;
pub mod sound;
pub mod updates;
pub mod video;
pub mod widths;
pub mod work;
