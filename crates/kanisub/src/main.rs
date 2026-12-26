//! KaniSub for the desktop: the interface of `kanisub-ui` in a window that nsh
//! draws with what the system has, Direct2D on Windows and GTK 4 on Linux.

#![cfg_attr(windows, windows_subsystem = "windows")]

mod carry;
mod data;
#[cfg_attr(windows, path = "windows/mod.rs")]
#[cfg_attr(target_os = "linux", path = "linux/mod.rs")]
mod host;

use data::Data;
use host::{AppOptions, AppSource, run_app, set_ui_sets};
use nsh_core::element::Root;

/// The app under its own id: that, not the one of [`AppOptions`], names the
/// folder nsh keeps its data in.
fn root() -> Root {
    Root::of::<kanisub_ui::App>().translations(kanisub_ui::translations()).app_id(kanisub_ui::APP_ID)
}

fn main() -> impl std::process::Termination {
    env_logger::init();
    // An AI program started this to reach the KaniSub that is open.
    let mut words = std::env::args_os().skip(1);
    if words.next().is_some_and(|word| word == kanisub_ui::mcp::WORD) && words.next().is_none() {
        #[cfg(windows)]
        host::programs::end_when_told();
        kanisub_ui::mcp::Bridge::new(host::programs::find).run(std::io::stdin().lock(), std::io::stdout().lock());
        std::process::exit(0);
    }
    let data = Data::find();
    // GTK, Fontconfig and the graphics drivers would write to the user's.
    #[cfg(target_os = "linux")]
    if let (true, Some(folder)) = (data.is_portable(), &data.folder) {
        // SAFETY: no other thread was started yet.
        unsafe { std::env::set_var("XDG_CACHE_HOME", folder.join("cache")) };
    }
    // The window's thread mostly waits; what it does is seen.
    kanisub_ui::platform::work::step_up();
    kanisub_ui::platform::keys::promise();
    kanisub_ui::platform::fonts::find_with(host::FINDER);
    if let Some(programs) = host::programs::host() {
        kanisub_ui::platform::programs::host_with(programs);
    }
    set_ui_sets(vec![nsh_base::registry()]);
    host::prepare(data.folder.as_deref());
    // Nothing is downloaded, and the folder for that would be the user's.
    let cache = if data.is_portable() { host::CacheOptions::off() } else { host::CacheOptions::default() };
    kanisub_ui::platform::home::tell(data.home);
    let set = |name| std::env::var_os(name);
    run_app(
        AppSource::Rust(root()),
        AppOptions {
            title: kanisub_ui::NAME.to_owned(),
            app_id: kanisub_ui::APP_ID.to_owned(),
            size: (1586, 862),
            components: host::components(),
            data_dir: data.folder,
            cache,
            // Test runs leave the user's window alone.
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
