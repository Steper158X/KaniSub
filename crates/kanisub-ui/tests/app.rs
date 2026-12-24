//! The whole interface on nsh's headless engine.

use std::sync::Arc;

use nsh_core::{Size, geometry::px, platform::Os};
use nsh_engine::{EngineConfig, Root};
use nsh_testing::{Headless, MemoryStorage};

fn start(storage: &Arc<MemoryStorage>) -> Headless {
    let root = Root::of::<kanisub_ui::App>().translations(kanisub_ui::translations());
    let mut config = EngineConfig::new(root);
    config.ui_sets = vec![nsh_base::registry()];
    config.viewport = Size { width: px(1586.0), height: px(862.0) };
    config.environment.os = Os::Windows;
    config.storage = Some(storage.clone());
    let mut app = Headless::start(config).expect("the app starts");
    app.first_render().unwrap();
    app
}

fn choose(app: &mut Headless, path: [&str; 3]) {
    for item in path {
        app.press(item).unwrap();
    }
}

/// The locale files' text for `key`.
fn said(language: &str, key: &str) -> String {
    let path = format!("{}/locales/{language}.json", env!("CARGO_MANIFEST_DIR"));
    let texts: std::collections::BTreeMap<String, String> =
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    texts[key].clone()
}

#[test]
fn the_language_changes_at_once_and_is_remembered() {
    let storage = MemoryStorage::new([("language".to_owned(), "en".to_owned())]);
    let mut app = start(&storage);
    app.wait_for("File").unwrap();
    choose(&mut app, ["View", "Language", "ไทย"]);
    app.wait_for(&said("th", "menu.file")).unwrap();
    // Nothing on screen is left in the old language.
    let old =
        ["menu.file", "menu.edit", "grid.start", "grid.text", "audio.placeholder", "video.placeholder", "edit.comment"];
    for key in old {
        assert!(!app.shows(&said("en", key)), "{key} is still in English");
        assert!(app.shows(&said("th", key)), "{key} is not in Thai");
    }
    drop(app);

    let mut app = start(&storage);
    app.wait_for(&said("th", "menu.file")).unwrap();
    choose(&mut app, [&said("th", "menu.view"), &said("th", "menu.language"), "English"]);
    app.wait_for("File").unwrap();
    assert_eq!(storage.entries()["language"], "en");
}

#[test]
fn the_theme_is_remembered() {
    let storage = MemoryStorage::new([("language".to_owned(), "en".to_owned())]);
    let mut app = start(&storage);
    assert!(!storage.entries().contains_key("theme"), "until one is chosen the system's is followed");
    choose(&mut app, ["View", "Theme", "Dark"]);
    assert_eq!(storage.entries()["theme"], "dark");
    drop(app);

    let mut app = start(&storage);
    app.press("View").unwrap();
    app.press("Theme").unwrap();
    app.press("Light").unwrap();
    assert_eq!(storage.entries()["theme"], "light");
}

#[test]
fn closing_the_window_never_loses_changes_silently() {
    let storage = MemoryStorage::new([("language".to_owned(), "en".to_owned())]);
    let folder = std::env::temp_dir().join(format!("kanisub-test-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join("saved.ass");

    let mut app = start(&storage);
    app.press("label:Insert line after (Insert)").unwrap();
    app.press_window_close("main").unwrap();
    app.wait_for("Unsaved changes").unwrap();
    assert!(!app.quit(), "it asks first");

    app.press_key("escape").unwrap();
    assert!(!app.shows("Unsaved changes") && !app.quit(), "Escape goes on editing");

    // No place chosen: nothing is saved, so nothing is closed.
    app.on_save_dialog(None).unwrap();
    app.press_window_close("main").unwrap();
    app.press_key("enter").unwrap();
    app.settle();
    assert!(!app.quit() && !file.exists());

    app.on_save_dialog(Some(file.clone())).unwrap();
    app.press_window_close("main").unwrap();
    app.press_key("enter").unwrap();
    let patience = std::time::Instant::now();
    while !app.quit() {
        assert!(patience.elapsed().as_secs() < 5, "it quits once saved: {} {:?}", file.exists(), app.screen().texts());
        app.next_change(std::time::Duration::from_millis(100)).ok();
    }
    let saved = std::fs::read_to_string(&file).unwrap();
    assert_eq!(saved.matches("Dialogue: ").count(), 2);
    std::fs::remove_dir_all(folder).unwrap();
}
