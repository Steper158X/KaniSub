//! The settings as the user meets them: found, changed, in effect after a
//! new start, and put back. That each is kept is tested beside their table.

mod common;

use std::sync::Arc;

use common::*;
use nsh_core::AccessibilityRole;
use nsh_testing::{Headless, MemoryStorage};

/// The program as it starts after these were chosen.
fn with(values: &[(&str, &str)]) -> Headless {
    with_folder(values, None)
}

fn with_folder(values: &[(&str, &str)], folder: Option<&Folder>) -> Headless {
    let kept = [("language", "en"), ("blank_video", "?dummy:60:36000:320:180:0:0:0:")];
    let kept = kept.into_iter().filter(|(key, _)| !values.iter().any(|(k, _)| k == key));
    let all = kept.chain(values.iter().copied()).map(|(key, value)| (key.to_owned(), value.to_owned()));
    let storage = MemoryStorage::new(all.collect::<Vec<_>>());
    let mut app = start_in(&storage, folder.map(|folder| folder.0.as_path()));
    wait_for_the_keyboard(&mut app);
    app
}

fn key(app: &mut Headless, keys: &str) {
    app.press_key(keys).unwrap();
    app.settle();
    // What a dialog does on Enter comes a moment later.
    std::thread::sleep(std::time::Duration::from_millis(40));
    app.settle();
}

/// What there is for screen readers.
struct Node {
    role: Option<AccessibilityRole>,
    label: Option<String>,
    value: Option<String>,
}

fn nodes(app: &Headless) -> Vec<Node> {
    let mut waiting = vec![app.screen().accessibility(None).unwrap().unwrap()];
    let mut found = Vec::new();
    while let Some(mut node) = waiting.pop() {
        waiting.append(&mut node.children);
        found.push(Node { role: node.role, label: node.label, value: node.value });
    }
    found
}

fn value(app: &Headless, label: &str) -> String {
    let is_it = |node: &Node| node.label.as_deref() == Some(label) && node.value.is_some();
    nodes(app).into_iter().find(is_it).and_then(|node| node.value).unwrap_or_else(|| panic!("no {label}"))
}

#[test]
fn a_setting_is_found_in_both_languages_and_works_at_once() {
    let storage = storage("en");
    let mut app = start(&storage);
    app.settle();
    key(&mut app, "alt+o");
    // The search has the keyboard.
    for (word, found) in [("เวลาเผื่อ", "Lead-in (ms)"), ("SCREEN readers", "Detailed grid for screen readers")]
    {
        app.type_text("label:Search settings", word).unwrap();
        app.settle();
        assert!(app.shows(found) && !app.shows("Recent files in the menu"), "{:?}", app.screen().texts());
        app.clear("label:Search settings").unwrap();
    }
    app.type_text("label:Search settings", "zzz").unwrap();
    app.settle();
    assert!(app.shows("No setting is called that."));
    app.clear("label:Search settings").unwrap();
    app.type_text("label:Search settings", "toolbar").unwrap();
    app.settle();
    let toolbar = "Insert line after (Insert)";
    let has = |app: &Headless| nodes(app).iter().any(|node| node.label.as_deref() == Some(toolbar));
    assert!(has(&app));
    app.press("label:Show the toolbar").unwrap();
    app.settle();
    assert!(!has(&app) && storage.entries()["toolbar"] == "false");
    // Alone, and all after a question.
    app.press("label:Back to the default").unwrap();
    app.settle();
    assert!(has(&app));
    app.press("label:Show the toolbar").unwrap();
    app.press("Restore Defaults").unwrap();
    app.press("Cancel").unwrap();
    app.settle();
    assert!(!has(&app));
    app.press("Restore Defaults").unwrap();
    app.press("Restore").unwrap();
    app.settle();
    assert!(has(&app));
    key(&mut app, "escape");
    assert!(!app.shows("Restore Defaults"));
}

#[test]
fn a_number_stays_within_its_limits() {
    let mut app = with(&[("preferences_page", "interface")]);
    key(&mut app, "alt+o");
    let field = "label:A row is too long from more characters than";
    for (typed, taken) in [("5000", "999"), ("0", "1"), ("none", "1"), ("37", "37")] {
        app.type_text(field, typed).unwrap();
        app.submit(field).unwrap();
        app.settle();
        assert_eq!(app.screen().input_text(field).unwrap().unwrap(), taken, "{typed}");
    }
}

/// A line with `text`, typed.
fn typed(values: &[(&str, &str)], text: &str) -> Headless {
    let mut app = with(values);
    app.type_text("label:Text of the line", text).unwrap();
    app.settle();
    app
}

#[test]
fn what_was_chosen_is_in_effect_after_a_start() {
    // The grid.
    let app = typed(&[("grid_tags", "hide")], r"{\b1}one");
    assert!(grid(&app, &["one", "◦one"]) == ["one"]);
    let speed = |values: &[(&str, &str)]| {
        let app = typed(values, "a, b.");
        let texts = app.screen().texts();
        let header = texts.iter().rposition(|text| *text == "CPS").unwrap();
        texts[header..].iter().skip_while(|text| **text != "0:00:05.00").nth(1).unwrap().to_string()
    };
    assert_ne!(speed(&[]), speed(&[("count_spaces", "true"), ("count_punctuation", "true")]));
    for (detailed, rows) in [("false", 0), ("true", 1)] {
        let app = with(&[("detailed_grid", detailed)]);
        let found = nodes(&app).iter().filter(|node| node.role == Some(AccessibilityRole::Row)).count();
        assert_eq!(found, rows, "detailed: {detailed}");
    }
    // Editing.
    let mut app = typed(&[("next_on_commit", "false"), ("soft_break", "true")], "one");
    key(&mut app, "shift+enter");
    key(&mut app, "enter");
    assert_eq!(grid(&app, &["one\\n", "2"]), ["one\\n"]);
    let mut app = with(&[("line_length", "7000")]);
    key(&mut app, "enter");
    assert!(app.shows("0:00:12.00"), "{:?}", app.screen().texts());
    assert!(with(&[("show_original", "true")]).shows("Revert"));
    // The video.
    let mut app = with(&[("video_step", "60")]);
    open_blank_video(&mut app);
    key(&mut app, "alt+right");
    assert_eq!(value(&app, "Position in the video"), "0:00:01.00, 60");
    // The menu.
    let recent = |most: &str| {
        let mut app = with(&[("recent_files", most), ("recent", r#"["C:/a.ass","C:/b.ass","C:/c.ass"]"#)]);
        choose(&mut app, &["File", "Recent files"]);
        app.settle();
        ["C:/a.ass", "C:/b.ass", "C:/c.ass"].into_iter().filter(|file| app.shows(file)).count()
    };
    assert_eq!([recent("2"), recent("16")], [2, 3]);
    // What was looked for.
    let recent = |most: &str| {
        let mut app = with(&[("recent_texts", most), ("find_recent", r#"["looked-a","looked-b","looked-c"]"#)]);
        key(&mut app, "ctrl+f");
        if app.press("label:Used before").is_err() {
            return 0;
        }
        app.settle();
        ["looked-a", "looked-b", "looked-c"].into_iter().filter(|text| app.shows(text)).count()
    };
    assert_eq!([recent("0"), recent("2"), recent("16")], [0, 2, 3]);
}

/// The file is there, whatever is in it.
#[test]
fn what_a_newer_or_broken_file_said_is_kept_beside() {
    let copy = |name: &str, values: &[(&str, &str)]| {
        let folder = Folder::new(name);
        let mut app = with_folder(values, Some(&folder));
        let file = folder.0.join("settings-old.json");
        for _ in 0..200 {
            app.settle();
            if std::fs::metadata(&file).is_ok_and(|file| file.len() > 0) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let told = app.screen().texts().iter().any(|text| text.contains("settings-old.json"));
        (std::fs::read_to_string(&file).ok(), told)
    };
    let (kept, told) = copy("newer", &[("settings_version", "9"), ("row_limit", "50")]);
    assert!(told && kept.unwrap().contains(r#""row_limit":"50""#));
    let (kept, told) = copy("broken", &[("cps_error", "fast")]);
    assert!(told && kept.unwrap().contains(r#""cps_error":"fast""#));
    assert_eq!(copy("whole", &[("cps_error", "31")]), (None, false));
}

#[test]
fn a_copy_is_made_once() {
    let storage = MemoryStorage::new([("cps_error".to_owned(), "fast".to_owned())]);
    drop(start(&storage));
    let storage: Arc<MemoryStorage> = storage;
    assert_eq!(storage.entries().get("cps_error"), None);
    assert_eq!(storage.entries()["settings_version"], "1");
}
