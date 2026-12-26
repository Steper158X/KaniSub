//! Karaoke mode as it is used: syllables are split, joined and timed against
//! a sound that goes nowhere.

mod common;

use common::*;
use nsh_core::{Point, geometry::px};
use nsh_testing::{Headless, MemoryStorage, TouchAction, TouchPointer};

const MODE: &str = "Karaoke Mode";

/// These lines, each four seconds from the start of the sound on, with a
/// sound, in karaoke mode. 20 ms is a pixel.
fn singing(name: &str, lines: &[&str], more: &[(&str, &str)]) -> (Folder, Headless) {
    let settings = [("language", "en"), ("grid_tags", "show"), ("hotkeys", KEYS)];
    let settings = settings.iter().chain(more);
    let storage = MemoryStorage::new(settings.map(|(k, v)| ((*k).to_owned(), (*v).to_owned())));
    let (folder, mut app) = with_sound_in(name, &storage);
    let mut script =
        "[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\n".to_owned();
    for (at, text) in lines.iter().enumerate() {
        script += &format!("Dialogue: 0,0:00:0{}.00,0:00:0{}.00,Default,,0,0,0,,{text}\n", at * 4, at * 4 + 4);
    }
    let script = folder.file("song.ass", script);
    drop_file(&mut app, &script);
    app.wait_for(&format!("Opened song.ass, lines: {}", lines.len())).unwrap();
    app.press(MODE).unwrap();
    app.settle();
    (folder, app)
}

/// The test cannot press the keys of the number pad.
const KEYS: &str = r#"{
    "audio time/length/increase": ["y"], "audio time/length/decrease": ["u"],
    "audio time/length/increase/shift": ["shift+y"]
}"#;

const AUTO: &[(&str, &str)] = &[("audio_commit", "true")];

/// The texts of the lines, from the grid.
fn texts(app: &Headless) -> Vec<String> {
    let texts = app.screen().texts();
    let header = texts.iter().rposition(|text| *text == "CPS").expect("the grid has a header");
    texts[header..].iter().filter(|text| text.contains("{\\")).map(ToString::to_string).collect()
}

/// A click on one of the letters in the row, on its left or its right half.
fn cut(app: &mut Headless, letter: &str, x: f32) {
    let at = Point { x: px(x), y: px(8.0) };
    let actions = vec![TouchAction::Down { target: letter.to_owned(), position: Some(at) }, TouchAction::Up];
    app.touch(&[TouchPointer::new(1, actions)]).unwrap();
    app.settle();
}

#[test]
fn a_border_is_dragged_and_is_one_step_to_undo() {
    let line = "{\\k100}ka{\\k100}ra{\\k200}oke";
    let (_folder, mut app) = singing("kara-drag", &[line], AUTO);
    // The first border is at one second.
    drag(&mut app, 50.0, 75.0);
    assert_eq!(texts(&app), ["{\\k150}ka{\\k50}ra{\\k200}oke"]);
    drag(&mut app, 100.0, 90.0);
    assert_eq!(texts(&app), ["{\\k150}ka{\\k30}ra{\\k220}oke"]);
    app.press_key("mod+z").unwrap();
    assert_eq!(texts(&app), ["{\\k150}ka{\\k50}ra{\\k200}oke"]);
    app.press_key("mod+z").unwrap();
    assert_eq!(texts(&app), [line]);
}

#[test]
fn escape_and_cancel_put_everything_back() {
    let line = "{\\k100}ka{\\i1}{\\k100}ra{note}{\\k200}oke";
    let (_folder, mut app) = singing("kara-escape", &[line], &[]);
    let at = |x| Point { x: px(x), y: px(40.0) };
    let actions = vec![
        TouchAction::Down { target: WAVE.to_owned(), position: Some(at(50.0)) },
        TouchAction::Move { position: at(80.0) },
    ];
    let mut pointer = TouchPointer::new(1, actions);
    pointer.actions.push(TouchAction::Up);
    app.touch(&[pointer]).unwrap();
    assert_eq!(texts(&app), [line], "it waits for a commit");
    app.press("Discard Changes to the Syllables").unwrap();
    app.press_key("g").unwrap();
    assert_eq!(texts(&app), [line]);
    cut(&mut app, "e", 1.0);
    app.press("Discard Changes to the Syllables").unwrap();
    assert_eq!(texts(&app), [line]);
}

#[test]
fn syllables_are_split_and_joined_with_the_mouse() {
    let (_folder, mut app) = singing("kara-split", &["{\\k200}kara{\\k200}oe"], &[]);
    // Before the r, and what was split has a time for each letter.
    cut(&mut app, "r", 1.0);
    assert_eq!(texts(&app), ["{\\k200}kara{\\k200}oe"], "it waits");
    app.press("Accept the Syllables").unwrap();
    assert_eq!(texts(&app), ["{\\k100}ka{\\k100}ra{\\k200}oe"]);
    app.press_key("mod+z").unwrap();
    assert_eq!(texts(&app), ["{\\k200}kara{\\k200}oe"]);
}

#[test]
fn the_row_works_with_the_keyboard_alone() {
    let (_folder, mut app) = singing("kara-keys", &["{\\k200}ka{\\k200}ra"], &[]);
    click(&mut app, 20.0);
    app.press_key("k").unwrap();
    app.settle();
    // After the k, then the second syllable goes to the first.
    app.press_key("right").unwrap();
    app.press_key("enter").unwrap();
    app.press_key("end").unwrap();
    app.press_key("delete").unwrap();
    app.press_key("escape").unwrap();
    app.settle();
    app.press_key("g").unwrap();
    assert_eq!(texts(&app), ["{\\k100}k{\\k300}ara"]);
}

#[test]
fn keys_go_through_syllables_and_lines_and_change_their_length() {
    let lines = ["{\\k100}ka{\\k300}ra", "{\\k100}o{\\k100}ke{\\k200}yo"];
    let (_folder, mut app) = singing("kara-step", &lines, AUTO);
    click(&mut app, 20.0);
    app.press_key("y").unwrap();
    app.press_key("y").unwrap();
    // On to the next line and to its second syllable, then back.
    for key in ["right", "right", "x", "shift+y", "left", "left", "left", "u"] {
        app.press_key(key).unwrap();
    }
    assert_eq!(texts(&app), ["{\\k101}ka{\\k299}ra", "{\\k100}o{\\k101}ke{\\k199}yo"]);
    // There is no next line to go to, and none is made.
    for _ in 0..9 {
        app.press_key("right").unwrap();
    }
    app.press_key("g").unwrap();
    assert_eq!(texts(&app).len(), 2);
}

#[test]
fn a_commit_goes_on_to_the_next_line() {
    let lines = ["{\\k100}ka{\\k300}ra", "{\\k100}o{\\k300}ke"];
    let (_folder, mut app) = singing("kara-commit", &lines, &[]);
    drag(&mut app, 50.0, 75.0);
    app.press_key("g").unwrap();
    app.press_key("y").unwrap();
    app.press_key("g").unwrap();
    assert_eq!(texts(&app), ["{\\k150}ka{\\k250}ra", "{\\k101}o{\\k299}ke"]);
}

#[test]
fn a_tag_is_chosen_for_all() {
    let (_folder, mut app) = singing("kara-tag", &["{\\k100}ka{\\K300}ra"], &[]);
    app.press("\\k").unwrap();
    app.settle();
    app.press("\\kf – from left to right").unwrap();
    app.settle();
    assert_eq!(texts(&app), ["{\\kf100}ka{\\kf300}ra"]);
}

#[test]
fn thai_is_split_only_when_asked() {
    let line = "{\\k400}ฉันรักเธอ";
    let (_folder, mut app) = singing("kara-thai", &[line], &[]);
    app.press("Split into Syllables by Language (Thai Syllables, Kana)").unwrap();
    assert_eq!(texts(&app), [line]);
    app.press("Accept the Syllables").unwrap();
    assert_eq!(texts(&app), ["{\\k133}ฉัน{\\k134}รัก{\\k133}เธอ"]);
}

#[test]
fn without_a_sound_the_menu_says_why() {
    quiet();
    let mut app = english();
    app.press("Audio").unwrap();
    app.settle();
    app.wait_for("Karaoke Mode – open an audio file first").unwrap();
}
