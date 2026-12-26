//! Several files in one window.

mod common;

use std::path::PathBuf;

use common::*;
use nsh_testing::Headless;

/// A script with these lines, a second each.
fn script(lines: &[&str]) -> String {
    let cue =
        |(n, line): (usize, &&str)| format!("{}\n00:00:{:02},000 --> 00:00:{:02},500\n{line}\n\n", n + 1, n + 1, n + 1);
    lines.iter().enumerate().map(cue).collect()
}

fn see(app: &mut Headless, text: &str) {
    soon(app, text, |app| app.shows(text));
}

fn open(app: &mut Headless, files: &[&PathBuf]) {
    app.on_open_dialog(files.iter().map(|file| (*file).clone()).collect()).unwrap();
    app.press_key("mod+o").unwrap();
}

/// The files `first.srt` and `second.srt`, each in a tab, the second in view.
fn two(name: &str) -> (Folder, PathBuf, PathBuf, Headless) {
    let folder = Folder::new(name);
    let first = folder.file("first.srt", script(&["one", "two", "three"]));
    let second = folder.file("second.srt", script(&["red", "green"]));
    let mut app = english();
    open(&mut app, &[&first]);
    see(&mut app, "Opened first.srt, lines: 3");
    open(&mut app, &[&second]);
    see(&mut app, "Opened second.srt, lines: 2");
    (folder, first, second, app)
}

const ALL: [&str; 5] = ["one", "two", "three", "red", "green"];

#[test]
fn each_tab_keeps_its_own_lines_and_undo() {
    let (_folder, _, _, mut app) = two("tabs-undo");
    assert_eq!(grid(&app, &ALL), ["red", "green"]);
    app.press_key("mod+delete").unwrap();
    app.settle();
    assert_eq!(grid(&app, &ALL), ["green"]);

    app.press_key("mod+tab").unwrap();
    app.settle();
    assert_eq!(grid(&app, &ALL), ["one", "two", "three"]);
    // Nothing was done here: there is nothing to undo.
    app.press_key("mod+z").unwrap();
    app.settle();
    assert_eq!(grid(&app, &ALL), ["one", "two", "three"]);
    app.press_key("mod+down").unwrap();
    app.press_key("mod+delete").unwrap();
    app.settle();
    assert_eq!(grid(&app, &ALL), ["one", "three"]);

    app.press_key("mod+shift+tab").unwrap();
    app.settle();
    assert_eq!(grid(&app, &ALL), ["green"]);
    app.press_key("mod+z").unwrap();
    app.settle();
    assert_eq!(grid(&app, &ALL), ["red", "green"]);
    app.press_key("mod+tab").unwrap();
    app.settle();
    assert_eq!(grid(&app, &ALL), ["one", "three"]);
}

#[test]
fn one_file_has_no_row_of_tabs() {
    let folder = Folder::new("tabs-one");
    let first = folder.file("first.srt", script(&["one"]));
    let mut app = english();
    assert!(!app.shows("Untitled"));
    open(&mut app, &[&first]);
    see(&mut app, "Opened first.srt, lines: 1");
    assert!(!app.shows("first.srt"), "{:?}", app.screen().texts());
    // The empty script gave way; the next gets a tab.
    app.press_key("mod+n").unwrap();
    app.settle();
    assert!(app.shows("first.srt") && app.shows("Untitled"));
    // A second New has nothing to do.
    app.press_key("mod+n").unwrap();
    app.settle();
    assert_eq!(app.screen().texts().iter().filter(|text| **text == "Untitled").count(), 1);
}

#[test]
fn a_tab_with_unsaved_work_asks_before_it_closes() {
    let (_folder, _, second, mut app) = two("tabs-close");
    app.press_key("mod+delete").unwrap();
    app.settle();
    app.press_key("mod+w").unwrap();
    see(&mut app, "Unsaved Changes");
    // No other tab can be chosen meanwhile.
    app.press_key("mod+tab").unwrap();
    app.settle();
    assert!(app.shows("Unsaved Changes"));
    app.press("Cancel").unwrap();
    app.settle();
    assert_eq!(grid(&app, &ALL), ["green"]);

    app.press_key("mod+w").unwrap();
    see(&mut app, "Unsaved Changes");
    app.press("Save Subtitles").unwrap();
    soon(&mut app, "the other tab", |app| grid(app, &ALL) == ["one", "two", "three"]);
    assert!(!std::fs::read_to_string(second).unwrap().contains("red"));
    assert!(!app.shows("first.srt"), "one file has no row");

    // The last one gives way to an empty script.
    app.press_key("mod+w").unwrap();
    app.settle();
    assert!(grid(&app, &ALL).is_empty());
}
