//! The spell checker: its panel, and the menu over a word.

mod common;

use std::{sync::Arc, time::Duration};

use common::*;
use nsh_testing::{Headless, MemoryStorage};

const ALL: [&str; 9] = [
    "I see you tomrrow",
    "I see you tomorrow",
    "เราไปโรงเรีนยกัน",
    "เราไปโรงเรียนกัน",
    "Not tomrrow, evryone",
    "Not tomorrow, evryone",
    "Not tomorrow, everyone",
    "Fine",
    "Xqzt",
];

fn wait(app: &mut Headless) {
    app.settle();
    app.fast_forward(Duration::from_millis(50)).ok();
    std::thread::sleep(Duration::from_millis(100));
    app.settle();
}

fn with(store: &Arc<MemoryStorage>, texts: &[&str]) -> Headless {
    let mut app = start(store);
    app.wait_for("File").unwrap();
    let lines: String =
        texts.iter().map(|text| format!("Dialogue: 0,0:00:01.00,0:00:02.00,Default,,0,0,0,,{text}\n")).collect();
    app.set_clipboard(Some(lines));
    choose(&mut app, &["Edit", "Paste lines"]);
    wait(&mut app);
    app
}

fn active(app: &Headless) -> String {
    let texts = app.screen().texts();
    texts.iter().find(|text| text.starts_with("Line ") && text.contains("selected")).unwrap().to_string()
}

fn key(app: &mut Headless, key: &str) {
    app.press_key(key).unwrap();
    wait(app);
}

#[test]
fn goes_through_the_script_with_the_keyboard() {
    let mut app = with(&storage("en"), &["I see you tomrrow", "Fine", "เราไปโรงเรีนยกัน", "Not tomrrow, evryone"]);
    choose(&mut app, &["Subtitle", "Spell checker..."]);
    soon(&mut app, "the first mistake", |app| app.shows("tomrrow") && app.shows("tomorrow"));
    // The field has the keyboard: to the first suggestion, and take it.
    wait(&mut app);
    key(&mut app, "tab");
    key(&mut app, "enter");
    soon(&mut app, "the Thai one", |app| active(app).starts_with("Line 3 of"));
    assert!(app.shows("โรงเรียน"), "{:?}", app.screen().texts());
    app.press("โรงเรียน >> nth=0").unwrap();
    key(&mut app, "enter");
    soon(&mut app, "the last line", |app| active(app).starts_with("Line 4 of"));
    app.press("tomorrow >> nth=0").unwrap();
    app.press("Replace all").unwrap();
    soon(&mut app, "the last word", |app| app.shows("evryone"));
    assert_eq!(grid(&app, &ALL), ["I see you tomorrow", "Fine", "เราไปโรงเรียนกัน", "Not tomorrow, evryone"]);
    app.press("Ignore").unwrap();
    soon(&mut app, "the end", |app| app.shows("The whole script has been checked."));
    key(&mut app, "escape");
    assert!(!app.shows("Misspelled word"));
    // Each is a step.
    key(&mut app, "mod+z");
    assert_eq!(grid(&app, &ALL)[3], "Not tomrrow, evryone");
}

#[test]
fn a_word_is_right_from_then_on() {
    let store = storage("en");
    let mut app = with(&store, &["Xqzt", "Fine"]);
    choose(&mut app, &["Subtitle", "Spell checker..."]);
    soon(&mut app, "the mistake", |app| app.shows("Add “Xqzt” to dictionary"));
    app.press("Add “Xqzt” to dictionary").unwrap();
    soon(&mut app, "the end", |app| app.shows("The whole script has been checked."));
    drop(app);
    let mut app = with(&store, &["Xqzt", "Fine"]);
    choose(&mut app, &["Subtitle", "Spell checker..."]);
    soon(&mut app, "no mistake", |app| app.shows("There are no spelling mistakes in this script."));
}

#[test]
fn the_menu_over_a_word_puts_it_right() {
    let mut app = with(&storage("en"), &["tomrrow"]);
    // Its dictionaries are read after the window came.
    let end = std::time::Instant::now() + Duration::from_secs(10);
    loop {
        app.right_click("label:Text of the line").unwrap();
        wait(&mut app);
        if app.shows("tomorrow") {
            break;
        }
        assert!(std::time::Instant::now() < end, "{:?}", app.screen().texts());
        key(&mut app, "escape");
    }
    assert!(app.shows("Add “tomrrow” to dictionary") && app.shows("Ignore all") && app.shows("Cut"));
    app.press("tomorrow").unwrap();
    wait(&mut app);
    assert_eq!(grid(&app, &["tomrrow", "tomorrow", "Fine"]), ["tomorrow"]);
    key(&mut app, "mod+z");
    assert_eq!(grid(&app, &["tomrrow", "tomorrow", "Fine"]), ["tomrrow"]);
}
