//! The whole interface on nsh's headless engine.

mod common;

use common::*;
use nsh_testing::{Headless, MemoryStorage};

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
    choose(&mut app, &["View", "Language", "ไทย"]);
    app.wait_for(&said("th", "menu.file")).unwrap();
    // Nothing on screen is left in the old language.
    let old = ["menu.file", "menu.edit", "grid.start", "grid.text", "audio.empty", "video.empty", "edit.comment"];
    for key in old {
        assert!(!app.shows(&said("en", key)), "{key} is still in English");
        assert!(app.shows(&said("th", key)), "{key} is not in Thai");
    }
    drop(app);

    let mut app = start(&storage);
    app.wait_for(&said("th", "menu.file")).unwrap();
    choose(&mut app, &[&said("th", "menu.view"), &said("th", "menu.language"), "English"]);
    app.wait_for("File").unwrap();
    assert_eq!(storage.entries()["language"], "en");
    // The system speaks English here; its language is followed as it changes.
    choose(&mut app, &["View", "Language", "ไทย"]);
    app.settle();
    choose(&mut app, &[&said("th", "menu.view"), &said("th", "menu.language"), &said("th", "language.system")]);
    app.wait_for("File").unwrap();
    app.set_environment("Thai", |environment| {
        let thai = nsh_core::platform::Locale::parse("th").unwrap();
        environment.locale = thai;
        environment.locale_settings.languages = nsh_core::platform::Languages::one(thai);
    })
    .unwrap();
    app.wait_for(&said("th", "menu.file")).unwrap();
}

#[test]
fn the_theme_is_remembered() {
    let storage = MemoryStorage::new([("language".to_owned(), "en".to_owned())]);
    let mut app = start(&storage);
    assert!(!storage.entries().contains_key("theme"), "until one is chosen the system's is followed");
    choose(&mut app, &["View", "Theme", "Dark"]);
    assert_eq!(storage.entries()["theme"], "dark");
    drop(app);

    let mut app = start(&storage);
    app.press("View").unwrap();
    app.press("Theme").unwrap();
    app.press("Light").unwrap();
    assert_eq!(storage.entries()["theme"], "light");
}

/// A copy of `rows` (`start|text`) as the clipboard has lines.
fn lines(rows: &[&str]) -> String {
    let line = |row: &&str| {
        let (start, text) = row.split_once('|').unwrap();
        format!("Dialogue: 0,0:00:0{start}.00,0:00:0{start}.50,Default,,0,0,0,,{text}\n")
    };
    rows.iter().map(line).collect()
}

/// The row that says `text`: the last of those, the edit box is above.
fn selector(app: &Headless, text: &str) -> String {
    let count = app.screen().texts().iter().filter(|shown| **shown == text).count();
    format!("text:{text} >> nth={}", count.saturating_sub(1))
}

/// The left button on a row. Rows listen to touches and are no buttons.
fn click(app: &mut Headless, row: &str) {
    app.drag(&selector(app, row), Default::default(), nsh_testing::DragOptions::default()).unwrap();
}

#[test]
fn line_commands_work_from_menus_keys_and_the_right_button() {
    let mut app = english();
    let all = ["one", "two", "three", "one two", "{\\k50}one{\\k50}two", "◦one◦two"];
    let now = |app: &mut Headless, rows: &[&str]| {
        app.settle();
        assert_eq!(grid(app, &all), rows);
    };
    app.set_clipboard(Some(lines(&["3|three", "1|one", "2|two"])));
    choose(&mut app, &["Edit", "Paste Lines"]);
    app.wait_for("three").unwrap();
    now(&mut app, &["three", "one", "two"]);
    choose(&mut app, &["Subtitle", "Sort All Lines", "Start Time"]);
    now(&mut app, &["one", "two", "three"]);

    // Two lines can be swapped, but these are three.
    app.press("Subtitle").unwrap();
    assert!(app.press("Swap Lines").is_err());
    app.press_key("escape").unwrap();

    // The right button takes the row under it when it is not selected.
    click(&mut app, "one");
    app.right_click(&selector(&app, "three")).unwrap();
    app.press("Duplicate Lines").unwrap();
    now(&mut app, &["one", "two", "three", "three"]);
    app.press_key("mod+delete").unwrap();
    now(&mut app, &["one", "two", "three"]);

    click(&mut app, "two");
    app.press_key("alt+up").unwrap();
    now(&mut app, &["two", "one", "three"]);
    app.press_key("alt+down").unwrap();
    now(&mut app, &["one", "two", "three"]);

    // Joined, and apart again.
    click(&mut app, "one");
    app.hold_keys("shift", true).unwrap();
    click(&mut app, "two");
    app.hold_keys("shift", false).unwrap();
    app.right_click(&selector(&app, "one")).unwrap();
    app.press("Join Lines").unwrap();
    app.press("As Karaoke").unwrap();
    now(&mut app, &["◦one◦two", "three"]);
    choose(&mut app, &["Subtitle", "Split Lines", "Split Lines by Karaoke"]);
    now(&mut app, &["one", "two", "three"]);
    app.press_key("mod+z").unwrap();
    app.press_key("mod+z").unwrap();
    now(&mut app, &["one", "two", "three"]);

    // Only the text is pasted over unless more is chosen.
    app.set_clipboard(Some(lines(&["9|three"])));
    click(&mut app, "one");
    app.press_key("mod+shift+v").unwrap();
    app.press("Paste").unwrap();
    app.wait_for("Lines changed: 1").unwrap();
    now(&mut app, &["three", "two", "three"]);
    assert!(!app.shows("0:00:09.00"));
}

#[test]
fn a_line_splits_at_the_caret() {
    let mut app = english();
    app.set_clipboard(Some(lines(&["1|น้ำใจ two"])));
    choose(&mut app, &["Edit", "Paste Lines"]);
    app.wait_for("text:น้ำใจ two").unwrap();
    app.settle();
    app.press_key("end").unwrap();
    for _ in 0..3 {
        app.press_key("left").unwrap();
    }
    choose(&mut app, &["Subtitle", "Split Lines", "Split at Cursor (Preserve Times)"]);
    app.settle();
    assert_eq!(grid(&app, &["น้ำใจ", "two", "น้ำใจ two"]), ["น้ำใจ", "two"], "{:?}", app.screen().texts());
}

#[test]
fn closing_the_window_never_loses_changes_silently() {
    let storage = MemoryStorage::new([("language".to_owned(), "en".to_owned())]);
    let folder = std::env::temp_dir().join(format!("kanisub-test-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join("saved.ass");

    let mut app = start(&storage);
    app.press("label:Insert Line After (Insert)").unwrap();
    app.press_window_close("main").unwrap();
    app.wait_for("Unsaved Changes").unwrap();
    assert!(!app.quit(), "it asks first");

    app.press_key("escape").unwrap();
    assert!(!app.shows("Unsaved Changes") && !app.quit(), "Escape goes on editing");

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

#[test]
fn the_keyboard_goes_back_to_the_work() {
    let mut app = english();
    app.press("Comment").unwrap();
    app.settle();
    let mut typed = String::new();
    let mut types = |app: &mut Headless, letter: &str, after: &str| {
        app.fast_forward(std::time::Duration::from_millis(50)).ok();
        std::thread::sleep(std::time::Duration::from_millis(40));
        app.settle();
        app.press_char(letter).unwrap();
        app.settle();
        typed.push_str(letter);
        assert!(app.shows(&typed), "{after}: {:?}", app.screen().texts());
    };
    app.press("File").unwrap();
    app.press_key("escape").unwrap();
    types(&mut app, "a", "a menu");
    choose(&mut app, &["Help", "About KaniSub"]);
    app.press_key("escape").unwrap();
    types(&mut app, "b", "a dialog");
}
