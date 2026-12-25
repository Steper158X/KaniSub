//! Everything KaniSub asks of the machine it runs on. The rest of the
//! interface calls these and nothing else that differs between targets, so a
//! new target is a new version of these few functions.
//!
//! | Service | Desktop | Web |
//! |---|---|---|
//! | [`files`] | the system's dialogs and paths | the browser's picker and a download |
//! | [`recovery`] | a folder in the app's data | none: a page may not write files |
//! | [`settings`] | nsh's `storage.json` | the browser's local storage, through nsh |
//! | [`clipboard`] | nsh | nsh |
//! | [`fonts`] | installed fonts by name | the same names where the browser finds them |
//! | [`keypad`] | the number pad told from the digits, on Windows | the same keys |
//! | [`media`] | a generated picture and sound; decoders go here | the same |
//! | [`work`] | a thread | in place: the web build has one thread |

pub mod clipboard;
pub mod files;
pub mod fonts;
pub mod keypad;
pub mod media;
pub mod recovery;
pub mod settings;
pub mod work;
