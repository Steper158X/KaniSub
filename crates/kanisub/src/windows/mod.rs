//! KaniSub on Windows, drawn by nsh's own Direct2D backend.

mod before;
mod font_files;
mod fonts;
mod keys;
mod screen;

use std::path::Path;

pub use nsh_platform_windows::{AppOptions, AppSource, run_app, set_ui_sets};

pub use self::screen::components;
use kanisub_ui::platform::fonts::Finder;

pub const FINDER: Finder = Finder { names: fonts::installed, look_up: font_files::look_up };

/// What happens before the app starts, unless a test run says where its data
/// is.
pub fn prepare(data: Option<&Path>) {
    let all = std::env::var_os("APPDATA").filter(|path| !path.is_empty());
    if let (None, Some(all)) = (data, all) {
        before::carry_over(&Path::new(&all).join(before::APP_ID), &Path::new(&all).join(kanisub_ui::APP_ID));
    }
}
