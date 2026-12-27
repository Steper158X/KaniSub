//! KaniSub on Windows, drawn by nsh's own Direct2D backend.

mod font_files;
mod fonts;
pub mod given;
mod keys;
pub mod others;
pub mod programs;
mod screen;
pub mod web;

use std::path::Path;

pub use nsh_platform_windows::{AppOptions, AppSource, CacheOptions, run_app, set_ui_sets};

pub use self::screen::components;
use crate::carry::{What, carry_over};
use kanisub_ui::platform::fonts::Finder;

pub const FINDER: Finder = Finder { names: fonts::installed, look_up: font_files::look_up };

/// The id until 2026-12-26, before 0.1.0 was given out: only we tried it then.
/// docs/decisions/data-folder.md says when this can go.
const OLD_ID: &str = "app.kanisub.editor";

/// What happens before the app starts, for an installed one: neither a
/// portable one nor a test run takes over the data of the old id.
pub fn prepare(data: Option<&Path>) {
    let all = std::env::var_os("APPDATA").filter(|path| !path.is_empty());
    if let (None, Some(all)) = (data, all) {
        let all = Path::new(&all);
        carry_over(&all.join(OLD_ID), &all.join(kanisub_ui::APP_ID), What { settings: true, caches: true });
    }
}
