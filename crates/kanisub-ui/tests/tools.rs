//! The panels of finding, choosing lines, shifting and the timing
//! post-processor, with the keyboard alone.

mod common;

use common::{english, grid, open_blank_video, soon, start, storage, wait_for_the_keyboard};
use nsh_core::Command;
use nsh_testing::Headless;

const ALL: [&str; 5] = ["one", "two", "one more", "uno", "uno more"];

/// An app of three lines, a second long, a second apart.
fn app() -> Headless {
    let mut app = english();
    fill(&mut app);
    app
}

fn fill(app: &mut Headless) {
    let lines = [(1, "one"), (3, "two"), (5, "one more")];
    let lines =
        lines.map(|(from, text)| format!("Dialogue: 0,0:00:0{from}.00,0:00:0{}.00,Default,,0,0,0,,{text}\n", from + 1));
    app.set_clipboard(Some(lines.concat()));
    app.press("Edit").unwrap();
    app.press("Paste Lines").unwrap();
    wait(app);
}

/// Waits as long as it takes a panel to come and the keyboard to go to it.
fn wait(app: &mut Headless) {
    app.settle();
    app.fast_forward(std::time::Duration::from_millis(50)).ok();
    std::thread::sleep(std::time::Duration::from_millis(100));
    app.settle();
}

fn keys(app: &mut Headless, keys: &[&str]) {
    for key in keys {
        app.press_key(key).unwrap();
        wait(app);
    }
}

/// Types with whatever has the keyboard.
fn typed(app: &mut Headless, text: &str) {
    for letter in text.chars() {
        app.press_key(&letter.to_string()).unwrap();
        app.settle();
    }
}

fn active(app: &Headless) -> String {
    let texts = app.screen().texts();
    texts.iter().find(|text| text.starts_with("Line ") && text.contains("selected")).unwrap().to_string()
}

#[test]
fn finds_and_replaces_with_the_keyboard_and_undoes_it_at_once() {
    let mut app = app();
    keys(&mut app, &["mod+h"]);
    assert!(app.shows("Find and Replace"));
    typed(&mut app, "one");
    keys(&mut app, &["enter"]);
    soon(&mut app, "a match", |app| active(app).starts_with("Line 1 of"));
    keys(&mut app, &["enter"]);
    soon(&mut app, "the next match", |app| active(app).starts_with("Line 3 of"));
    // Round the end, with the panel closed.
    keys(&mut app, &["escape"]);
    assert!(!app.shows("Find and Replace"));
    keys(&mut app, &["f3"]);
    soon(&mut app, "the first again", |app| active(app).starts_with("Line 1 of"));
    // The keyboard is back in the text, and what was found is selected there.
    app.type_text("label:Text of the line", "uno").unwrap();
    app.settle();
    assert_eq!(grid(&app, &ALL), ["uno", "two", "one more"]);
    keys(&mut app, &["mod+z"]);

    keys(&mut app, &["mod+h", "tab", "tab"]);
    typed(&mut app, "uno");
    app.press("Replace All").unwrap();
    soon(&mut app, "the replacements", |app| app.shows("Matches replaced: 2"));
    assert_eq!(grid(&app, &ALL), ["uno", "two", "uno more"]);
    keys(&mut app, &["mod+z"]);
    assert_eq!(grid(&app, &ALL), ["one", "two", "one more"]);
}

#[test]
fn a_broken_expression_says_so() {
    let mut app = app();
    keys(&mut app, &["mod+f"]);
    app.press("Use regular expressions").unwrap();
    app.type_text("label:Find", "(one").unwrap();
    app.settle();
    let says = |app: &Headless| app.screen().texts().iter().any(|text| text.starts_with("This is not a regular"));
    assert!(says(&app), "{:?}", app.screen().texts());
}

#[test]
fn chooses_lines_by_their_text() {
    let mut app = app();
    // The menus are there for the keyboard too.
    for key in ["f10", "right", "right", "left"] {
        app.clear_commands();
        app.press_key(key).unwrap();
        wait_for_the_keyboard(&mut app);
    }
    keys(&mut app, &["enter"]);
    soon(&mut app, "the menu", |app| app.shows("Paste over Lines…"));
    keys(&mut app, &["escape", "escape"]);
    app.press("Edit").unwrap();
    app.press("Select Lines…").unwrap();
    wait(&mut app);
    typed(&mut app, "ONE");
    app.press("Apply").unwrap();
    soon(&mut app, "the selection", |app| app.shows("Lines selected: 2"));
    assert!(active(&app).ends_with("selected: 2"));
    app.press("Subtract from selection").unwrap();
    app.press("Exact match").unwrap();
    app.press("OK").unwrap();
    soon(&mut app, "one less", |app| app.shows("Lines removed from the selection: 1"));
    assert!(active(&app).ends_with("selected: 1"));
    assert!(!app.shows("Select Lines"));
}

#[test]
fn shifts_and_remembers_it() {
    let store = storage("en");
    let mut app = start(&store);
    app.wait_for("File").unwrap();
    fill(&mut app);
    app.clear_commands();
    keys(&mut app, &["mod+i"]);
    assert!(app.shows("Lines that will change: 0"));
    // Digits go over digits, from the first one on.
    let is_there = |app: &Headless| app.screen().sent(&Command::SetSelection { start: 0, end: 0 });
    soon(&mut app, "the caret at the first digit", is_there);
    typed(&mut app, "0000150");
    app.settle();
    let shown = app
        .screen()
        .texts()
        .iter()
        .filter(|text| text.starts_with("Lines that will"))
        .map(ToString::to_string)
        .collect::<Vec<_>>();
    assert_ne!(shown, ["Lines that will change: 0"]);
    app.press("Forward").unwrap();
    keys(&mut app, &["enter"]);
    assert!(app.shows("0:00:02.50"), "{:?}", app.screen().texts());
    assert!(!app.shows("Shift Times"));
    keys(&mut app, &["mod+z"]);
    assert!(app.shows("0:00:03.00") && !app.shows("0:00:02.50"));

    // Cancel changes nothing; what was shifted before is in the list.
    keys(&mut app, &["mod+i"]);
    assert!(app.shows("Untitled, 0:00:01.50 forward, s+e, all"), "{:?}", app.screen().texts());
    app.press("Cancel").unwrap();
    wait(&mut app);
    assert!(app.shows("0:00:03.00") && !app.shows("Shift Times"));
    assert!(store.entries()["shift_history"].contains("1500"));
}

#[test]
fn the_post_processor_says_what_it_will_do() {
    let mut app = app();
    app.press("Timing").unwrap();
    wait(&mut app);
    app.press("text:Timing Post-Processor…").unwrap();
    soon(&mut app, "the number of lines", |app| {
        app.screen().texts().iter().any(|text| text.starts_with("Lines that will change: ") && !text.ends_with(" 0"))
    });
    soon(&mut app, "the keyboard", |app| {
        let first = app.screen().id("label:Add lead-in").unwrap();
        app.screen()
            .commands()
            .iter()
            .rfind(|(_, command)| *command == Command::Focus)
            .is_some_and(|(at, _)| *at == first)
    });
    keys(&mut app, &["enter"]);
    soon(&mut app, "the new times", |app| app.shows("0:00:00.90") && app.shows("0:00:02.35"));
    keys(&mut app, &["mod+z"]);
    assert!(app.shows("0:00:01.00") && !app.shows("0:00:00.90"));
}

#[test]
fn frames_can_be_shifted_by_with_a_video() {
    let mut app = english();
    open_blank_video(&mut app);
    wait(&mut app);
    keys(&mut app, &["ctrl+space"]);
    fill(&mut app);
    keys(&mut app, &["mod+i"]);
    app.type_text("label:Frames", "60").unwrap();
    app.press("Forward").unwrap();
    app.press("OK").unwrap();
    wait(&mut app);
    // From the frames they were in, a second on.
    assert!(app.shows("0:00:01.99"), "{:?}", app.screen().texts());
}
