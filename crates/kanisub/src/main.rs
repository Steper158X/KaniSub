//! KaniSub for the desktop: the interface of `kanisub-ui` in a window that nsh
//! draws with what the system has, Direct2D on Windows and GTK 4 on Linux.

#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg_attr(windows, path = "windows/mod.rs")]
#[cfg_attr(target_os = "linux", path = "linux/mod.rs")]
mod host;

use std::path::PathBuf;

use host::{AppOptions, AppSource, run_app, set_ui_sets};
use nsh_core::element::Root;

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
    kanisub_ui::platform::fonts::find_with(host::FINDER);
    set_ui_sets(vec![nsh_base::registry()]);
    // Test runs keep their settings apart and leave the user's window alone.
    let set = |name| std::env::var_os(name);
    let data = set("KANISUB_DATA").map(PathBuf::from);
    host::prepare(data.as_deref());
    run_app(
        AppSource::Rust(root()),
        AppOptions {
            title: kanisub_ui::NAME.to_owned(),
            app_id: kanisub_ui::APP_ID.to_owned(),
            size: (1586, 862),
            components: host::components(),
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
