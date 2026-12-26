//! KaniSub on Windows, drawn by nsh's own Direct2D backend.

#![cfg_attr(windows, windows_subsystem = "windows")]

mod before;
mod font_files;
mod fonts;
mod keys;
mod screen;

use std::path::PathBuf;

use nsh_core::element::Root;
use nsh_platform_windows::{AppOptions, AppSource, run_app, set_ui_sets};

/// The app under its own id: that, not the one of [`AppOptions`], names the
/// folder nsh keeps its data in.
fn root() -> Root {
    Root::of::<kanisub_ui::App>().translations(kanisub_ui::translations()).app_id(kanisub_ui::APP_ID)
}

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
    let data = set("KANISUB_DATA").map(PathBuf::from);
    if let (None, Some(all)) = (&data, set("APPDATA").filter(|path| !path.is_empty()).map(PathBuf::from)) {
        before::carry_over(&all.join(before::APP_ID), &all.join(kanisub_ui::APP_ID));
    }
    run_app(
        AppSource::Rust(root()),
        AppOptions {
            title: kanisub_ui::NAME.to_owned(),
            app_id: kanisub_ui::APP_ID.to_owned(),
            size: (1586, 862),
            components: screen::components(),
            data_dir: data,
            background: set("KANISUB_BACKGROUND").is_some(),
            // Logs what each change cost, with RUST_LOG=info.
            trace: set("KANISUB_TRACE").is_some(),
            ..AppOptions::default()
        },
    )
}

#[cfg(test)]
mod tests {
    use nsh_engine::EngineConfig;
    use nsh_testing::Headless;

    /// As it starts for a user, whose `%APPDATA%` is `support_dir`.
    #[test]
    fn its_data_is_in_a_folder_of_its_own() {
        let all = std::env::temp_dir().join(format!("kanisub-test-data-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&all);
        let mut config = EngineConfig::new(super::root());
        config.ui_sets = vec![nsh_base::registry()];
        config.support_dir = Some(all.clone());
        let mut app = Headless::start(config).unwrap();
        app.first_render().unwrap();
        app.settle();
        drop(app);
        let made: Vec<_> = std::fs::read_dir(&all).unwrap().map(|entry| entry.unwrap().file_name()).collect();
        assert_eq!(made, ["io.github.steper158x.KaniSub"]);
        assert!(all.join("io.github.steper158x.KaniSub/storage.json").exists());
        std::fs::remove_dir_all(&all).unwrap();
    }
}
