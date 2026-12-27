//! KaniSub for the desktop: the interface of `kanisub-ui` in a window that nsh
//! draws with what the system has, Direct2D on Windows and GTK 4 on Linux.

#![cfg_attr(windows, windows_subsystem = "windows")]

mod carry;
mod data;
#[cfg_attr(windows, path = "windows/mod.rs")]
#[cfg_attr(target_os = "linux", path = "linux/mod.rs")]
mod host;
mod updates;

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
    // Files for a KaniSub that is open already.
    let files: Vec<_> = std::env::args_os().skip(1).filter_map(|file| std::path::absolute(file).ok()).collect();
    if host::given::give(&files) {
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
    if let Some(others) = host::given::host() {
        kanisub_ui::platform::given::host_with(others);
    }
    kanisub_ui::platform::others::watch_with(host::others::watch);
    if let Some(updates) = updates::host() {
        kanisub_ui::platform::updates::host_with(updates);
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

    /// Two windows with the same data, as two programs have it.
    #[test]
    fn a_switch_for_all_windows_is_one() {
        use std::time::{Duration, Instant};
        kanisub_ui::platform::others::watch_with(super::host::others::watch);
        let data = std::env::temp_dir().join(format!("kanisub-test-windows-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&data);
        // What each keeps is its own here: only what is told can come over.
        let kept = [0, 1].map(|_| nsh_testing::MemoryStorage::new([("language".to_owned(), "en".to_owned())]));
        let mut windows = kept.clone().map(|kept| {
            let mut config = EngineConfig::new(super::root());
            config.ui_sets = vec![nsh_base::registry()];
            config.data_dir = Some(data.clone());
            config.environment.os = nsh_core::platform::Os::Windows;
            config.storage = Some(kept);
            let mut app = Headless::start(config).unwrap();
            app.first_render().unwrap();
            app.settle();
            app.press_key("alt+o").unwrap();
            app.wait_for("Interface").unwrap();
            app.press("Interface").unwrap();
            app.settle();
            app
        });
        let name = "label:Use a glossary while translating";
        // From the first to the second, and back.
        for (from, to) in [(0, false), (1, true), (0, false)] {
            windows[from].press(name).unwrap();
            let start = Instant::now();
            while kept.iter().any(|kept| kept.entries().get("glossary") != Some(&to.to_string())) {
                assert!(start.elapsed() < Duration::from_secs(10), "it never came to be {to}");
                std::thread::sleep(Duration::from_millis(5));
                windows.iter_mut().for_each(|app| _ = app.settle());
            }
        }
        drop(windows);
        let _ = std::fs::remove_dir_all(&data);
    }
}
