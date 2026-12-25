//! KaniSub on Windows, drawn by nsh's own Direct2D backend.

#![cfg_attr(windows, windows_subsystem = "windows")]

mod font_files;
mod fonts;
mod keys;
mod screen;

use nsh_core::element::Root;
use nsh_platform_windows::{AppOptions, AppSource, run_app, set_ui_sets};

fn main() -> impl std::process::Termination {
    env_logger::init();
    // The window's thread mostly waits; what it does is seen.
    kanisub_ui::platform::work::step_up();
    kanisub_ui::platform::keys::promise();
    use kanisub_ui::platform::fonts::{Finder, find_with};
    find_with(Finder { names: fonts::installed, look_up: font_files::look_up });
    set_ui_sets(vec![nsh_base::registry()]);
    // Test runs keep their settings apart and leave the user's window alone.
    let set = |name| std::env::var_os(name);
    run_app(
        AppSource::Rust(Root::of::<kanisub_ui::App>().translations(kanisub_ui::translations())),
        AppOptions {
            title: kanisub_ui::NAME.to_owned(),
            app_id: kanisub_ui::APP_ID.to_owned(),
            size: (1586, 862),
            components: screen::components(),
            data_dir: set("KANISUB_DATA").map(Into::into),
            background: set("KANISUB_BACKGROUND").is_some(),
            // Logs what each change cost, with RUST_LOG=info.
            trace: set("KANISUB_TRACE").is_some(),
            ..AppOptions::default()
        },
    )
}
