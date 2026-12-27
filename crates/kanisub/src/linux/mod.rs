//! KaniSub on Linux, drawn by nsh's GTK 4 backend.

mod fonts;
pub mod given;
mod keys;
pub mod others;
pub mod programs;
mod screen;
pub mod web;

use std::path::Path;

pub use nsh_platform_linux::{AppOptions, AppSource, CacheOptions, run_app, set_ui_sets};

pub use self::screen::components;
use kanisub_ui::platform::fonts::Finder;

pub const FINDER: Finder = Finder { names: fonts::installed, look_up: fonts::look_up };

/// No earlier version kept data elsewhere. New scripts name a font that is
/// there: few have Tahoma, and each new script would begin with a warning.
pub fn prepare(_: Option<&Path>) {
    if let Some(font) = fonts::for_thai() {
        kanisub_core::ass::write_in(font);
    }
}
