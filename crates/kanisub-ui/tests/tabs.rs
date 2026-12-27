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

// --- Nothing of one tab is left in another ---

const EDIT: &str = "label:Text of the line";

fn key(app: &mut Headless, keys: &str) {
    app.press_key(keys).unwrap();
    app.settle();
}

/// The rows of the grid and which line is chosen: all that editing changes.
fn seen(app: &Headless) -> Vec<String> {
    let texts = app.screen().texts();
    let header = texts.iter().rposition(|text| *text == "CPS").expect("the grid has a header");
    let line = texts.iter().find(|text| text.starts_with("Line ") && text.contains(" of "));
    let rows = texts[header..].iter().filter(|text| !text.starts_with("Opened ") && !text.starts_with("Saved "));
    line.into_iter().chain(rows).map(ToString::to_string).collect()
}

/// Numbers that look random and are the same each time.
struct Dice(u64);

impl Dice {
    fn next(&mut self, below: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % below
    }
}

/// One of the things users do to a script.
fn edit(app: &mut Headless, what: u64, word: u64) {
    match what {
        0 => key(app, "mod+delete"),
        1 | 2 => key(app, "mod+z"),
        3 => key(app, "mod+y"),
        4 | 5 => key(app, "mod+down"),
        6 => key(app, "mod+up"),
        7 => {
            choose(app, &["Duplicate Lines"]);
            app.settle();
        }
        _ => {
            app.type_text(EDIT, &format!("w{word} ")).unwrap();
            app.settle();
        }
    }
}

#[test]
fn random_edits_in_random_tabs_are_as_in_windows_of_their_own() {
    let folder = Folder::new("tabs-random");
    let texts = [&["a1", "a2", "a3", "a4"][..], &["b1", "b2"], &["c1", "c2", "c3", "c4", "c5", "c6"]];
    let names = ["a.srt", "b.srt", "c.srt"];
    for (name, lines) in names.iter().zip(texts) {
        folder.file(name, script(lines));
        folder.file(&format!("alone-{name}"), script(lines));
    }
    let mut together = english();
    let mut alone = Vec::new();
    for (name, lines) in names.iter().zip(texts) {
        open(&mut together, &[&folder.0.join(name)]);
        see(&mut together, &format!("Opened {name}, lines: {}", lines.len()));
        let mut app = english();
        open(&mut app, &[&folder.0.join(format!("alone-{name}"))]);
        see(&mut app, &format!("Opened alone-{name}, lines: {}", lines.len()));
        alone.push(app);
    }
    let mut dice = Dice(0x5eed_cafe);
    let mut at = 2;
    for step in 0..70 {
        let to = dice.next(3) as usize;
        while at != to {
            key(&mut together, "mod+tab");
            at = (at + 1) % 3;
        }
        assert_eq!(seen(&together), seen(&alone[at]), "step {step}: {} as it was left", names[at]);
        for _ in 0..=dice.next(3) {
            let (what, word) = (dice.next(11), dice.next(100));
            edit(&mut together, what, word);
            edit(&mut alone[at], what, word);
            assert_eq!(seen(&together), seen(&alone[at]), "step {step}: {what} in {}", names[at]);
        }
    }
    choose(&mut together, &["File", "Save All"]);
    let read = |name: &str| std::fs::read_to_string(folder.0.join(name)).unwrap();
    for (name, app) in names.iter().zip(&mut alone) {
        key(app, "mod+s");
        soon(app, "the file alone", |app| app.screen().texts().iter().any(|text| text.starts_with("Saved")));
        soon(&mut together, "the same file", |_| read(name) == read(&format!("alone-{name}")));
    }
}

/// A file of the tests of `kanisub-media`.
fn sample(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../kanisub-media/tests/data").join(name)
}

const NO_VIDEO: &str = "No video is open. Open one, or time against a blank video.";

fn field(app: &Headless, label: &str) -> String {
    app.screen().input_text(&format!("label:{label}")).unwrap().unwrap_or_default().to_owned()
}

#[test]
fn a_video_and_its_place_stay_with_their_tab() {
    const FRAME: &str = "Number of the frame";
    quiet();
    let (_folder, _, _, mut app) = two("tabs-video");
    drop_file(&mut app, &sample("variable.mkv"));
    soon(&mut app, "the video", |app| !app.shows(NO_VIDEO) && !app.shows("Opening variable.mkv"));
    std::thread::sleep(std::time::Duration::from_millis(300));
    key(&mut app, "ctrl+space");
    key(&mut app, "alt+right");
    key(&mut app, "right");
    let frame = field(&app, FRAME);
    assert_eq!(frame, "11");
    for _ in 0..3 {
        key(&mut app, "mod+tab");
        assert!(app.shows(NO_VIDEO), "the video stayed in view");
        key(&mut app, "mod+tab");
        assert!(!app.shows(NO_VIDEO));
        assert_eq!(field(&app, FRAME), frame);
    }
    // The keyboard is where it was too, and the video can be moved again.
    std::thread::sleep(std::time::Duration::from_millis(300));
    app.settle();
    let failed = |app: &Headless| app.screen().texts().iter().any(|text| text.starts_with("Could not open"));
    assert!(!failed(&app), "{:?}", app.screen().texts());
    key(&mut app, "right");
    assert_eq!(field(&app, FRAME), "12");
    // Left while it opens, it is there when the user comes back.
    key(&mut app, "mod+tab");
    drop_file(&mut app, &sample("h264.mp4"));
    key(&mut app, "mod+tab");
    assert_eq!(field(&app, FRAME), "12");
    std::thread::sleep(std::time::Duration::from_millis(300));
    app.settle();
    assert_eq!(field(&app, FRAME), "12");
    key(&mut app, "mod+tab");
    soon(&mut app, "the other video", |app| !app.shows(NO_VIDEO));
    std::thread::sleep(std::time::Duration::from_millis(200));
    app.settle();
    assert!(!failed(&app), "{:?}", app.screen().texts());
    assert_eq!(field(&app, FRAME), "0");
}

#[test]
fn a_half_typed_line_and_the_view_are_as_they_were_left() {
    let (_folder, _, _, mut app) = two("tabs-half");
    app.type_text(EDIT, "half a li").unwrap();
    app.settle();
    let left = field(&app, "Text of the line");
    choose(&mut app, &["Edit", "Find…"]);
    app.settle();
    key(&mut app, "mod+tab");
    assert_eq!(field(&app, "Text of the line"), "one");
    // The tool is the window's and is about the tab in view.
    assert!(app.shows("Find"), "{:?}", app.screen().texts());
    key(&mut app, "mod+tab");
    assert_eq!(field(&app, "Text of the line"), left);
    assert!(left.contains("half a li"));
}

#[test]
fn lines_copied_in_one_tab_go_into_another() {
    let (_folder, _, _, mut app) = two("tabs-copy");
    // From the text to the lines.
    app.type_text(EDIT, "").unwrap();
    key(&mut app, "escape");
    key(&mut app, "mod+c");
    key(&mut app, "mod+tab");
    app.type_text(EDIT, "").unwrap();
    key(&mut app, "escape");
    key(&mut app, "mod+v");
    soon(&mut app, "the line", |app| grid(app, &ALL).contains(&"red".to_owned()));
    assert_eq!(grid(&app, &ALL).len(), 4);
}

// --- Opening ---

#[test]
fn several_files_open_at_once_and_none_twice() {
    let folder = Folder::new("tabs-several");
    let files: Vec<_> =
        (1..=4).map(|n| folder.file(&format!("ep {n}.srt"), script(&["one", "two"][..n % 2 + 1]))).collect();
    let mut app = english();
    open(&mut app, &files.iter().collect::<Vec<_>>());
    see(&mut app, "Opened ep 1.srt, lines: 2");
    let tabs = |app: &Headless| {
        app.screen().texts().iter().filter(|text| text.starts_with("ep ") && text.ends_with(".srt")).count()
    };
    soon(&mut app, "all four", |app| tabs(app) == 4);
    // The first is in view. One that is there is shown.
    open(&mut app, &[&files[2]]);
    see(&mut app, "ep 3.srt is open already");
    assert_eq!(tabs(&app), 4);
    key(&mut app, "mod+shift+tab");
    see(&mut app, "Opened ep 2.srt, lines: 1");
    // A file that is no script leaves no tab behind.
    let broken = folder.file("broken.ass", [0_u8; 40]);
    open(&mut app, &[&broken]);
    for _ in 0..20 {
        app.settle();
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(tabs(&app) == 4, "{:?}", app.screen().texts());
}

// --- Closing ---

fn unsaved(app: &mut Headless) {
    key(app, "mod+delete");
}

#[test]
fn the_window_names_all_unsaved_files_and_saves_those_ticked() {
    let (_folder, first, second, mut app) = two("tabs-quit");
    let before = std::fs::read_to_string(&first).unwrap();
    unsaved(&mut app);
    key(&mut app, "mod+tab");
    unsaved(&mut app);
    choose(&mut app, &["File", "Close Other Tabs"]);
    see(&mut app, "Unsaved Changes");
    app.press("Cancel").unwrap();
    app.settle();
    assert!(app.shows("first.srt") && app.shows("second.srt"));

    choose(&mut app, &["File", "Exit"]);
    see(&mut app, "Save All");
    app.press("Cancel").unwrap();
    app.settle();
    choose(&mut app, &["File", "Exit"]);
    see(&mut app, "Save All");
    // Without the first.
    app.press("first.srt").unwrap();
    app.settle();
    app.press("Save Ticked").unwrap();
    soon(&mut app, "the second file", |_| !std::fs::read_to_string(&second).unwrap().contains("red"));
    assert_eq!(std::fs::read_to_string(&first).unwrap(), before);
}

#[test]
fn what_is_thrown_away_is_not_written() {
    let (_folder, _, second, mut app) = two("tabs-discard");
    let before = std::fs::read_to_string(&second).unwrap();
    unsaved(&mut app);
    key(&mut app, "mod+tab");
    choose(&mut app, &["File", "Close Other Tabs"]);
    see(&mut app, "Unsaved Changes");
    app.press("Do Not Save").unwrap();
    soon(&mut app, "one file", |app| row(app).is_empty());
    assert_eq!(grid(&app, &ALL), ["one", "two", "three"]);
    assert_eq!(std::fs::read_to_string(&second).unwrap(), before);
}

#[test]
fn what_cannot_be_saved_closes_nothing() {
    let (folder, first, second, mut app) = two("tabs-failed");
    unsaved(&mut app);
    key(&mut app, "mod+tab");
    unsaved(&mut app);
    // A folder is in the way of the first.
    std::fs::remove_file(&first).unwrap();
    std::fs::create_dir(&first).unwrap();
    folder.file("first.srt/in the way", "x");
    choose(&mut app, &["File", "Exit"]);
    see(&mut app, "Save All");
    app.press("Save All").unwrap();
    for _ in 0..60 {
        app.settle();
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(app.shows("first.srt") && app.shows("second.srt"), "{:?}", app.screen().texts());
    // Its lines are still there, and it is the one in view.
    if app.shows("Cancel") {
        app.press("Cancel").unwrap();
        app.settle();
    }
    assert_eq!(grid(&app, &ALL), ["two", "three"]);
    drop(second);
}

#[test]
fn a_file_saves_where_it_is_while_another_is_in_view() {
    let (_folder, first, second, mut app) = two("tabs-saving");
    let before = std::fs::read_to_string(&first).unwrap();
    unsaved(&mut app);
    app.press_key("mod+s").unwrap();
    app.press_key("mod+tab").unwrap();
    soon(&mut app, "the file", |_| !std::fs::read_to_string(&second).unwrap().contains("red"));
    app.settle();
    assert_eq!(std::fs::read_to_string(&first).unwrap(), before);
    assert_eq!(grid(&app, &ALL), ["one", "two", "three"]);
    // Closing one that is being written waits for it.
    unsaved(&mut app);
    app.press_key("mod+s").unwrap();
    app.press_key("mod+w").unwrap();
    soon(&mut app, "only the second", |app| grid(app, &ALL) == ["green"]);
    assert!(!std::fs::read_to_string(&first).unwrap().contains("one"));
}

#[test]
fn closing_the_others_leaves_one() {
    let (folder, _, _, mut app) = two("tabs-others");
    let third = folder.file("third.srt", script(&["blue"]));
    open(&mut app, &[&third]);
    see(&mut app, "Opened third.srt, lines: 1");
    choose(&mut app, &["File", "Close Other Tabs"]);
    soon(&mut app, "one file", |app| !app.shows("first.srt") && !app.shows("second.srt"));
    assert_eq!(grid(&app, &["blue"]), ["blue"]);
    key(&mut app, "mod+tab");
    assert_eq!(grid(&app, &["blue"]), ["blue"]);
}

// --- The row ---

/// The names in the row, from the left.
fn row(app: &Headless) -> Vec<String> {
    app.screen().match_texts("id:tab").unwrap()
}

#[test]
fn tabs_are_dragged_into_another_order() {
    let (folder, _, _, mut app) = two("tabs-drag");
    let third = folder.file("third.srt", script(&["blue"]));
    open(&mut app, &[&third]);
    see(&mut app, "Opened third.srt, lines: 1");
    assert_eq!(row(&app), ["first.srt", "second.srt", "third.srt"]);
    let at = |x: f32| nsh_core::Point { x: nsh_core::geometry::px(x), y: nsh_core::geometry::px(10.0) };
    let hold = |to: f32| {
        vec![nsh_testing::TouchPointer::new(
            1,
            vec![
                nsh_testing::TouchAction::Down { target: "label:third.srt".to_owned(), position: Some(at(40.0)) },
                nsh_testing::TouchAction::Move { position: at(to / 2.0) },
                nsh_testing::TouchAction::Move { position: at(to) },
                nsh_testing::TouchAction::Up,
            ],
        )]
    };
    app.touch(&hold(-390.0)).unwrap();
    app.settle();
    assert_eq!(row(&app), ["third.srt", "first.srt", "second.srt"]);
    // It is the one in view, and the next is the next in the row.
    assert_eq!(grid(&app, &["blue"]), ["blue"]);
    key(&mut app, "mod+tab");
    assert_eq!(grid(&app, &ALL), ["one", "two", "three"]);
}

#[test]
fn a_file_closed_while_it_opens_is_gone() {
    let (folder, _, _, mut app) = two("tabs-loading");
    let long = folder.file("long.srt", script(&["blue"; 50]).repeat(400));
    for _ in 0..3 {
        app.on_open_dialog(vec![long.clone()]).unwrap();
        app.press_key("mod+o").unwrap();
        app.settle();
        // Whether it is there already or on its way.
        app.press_key("mod+w").unwrap();
        for _ in 0..30 {
            app.settle();
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        if app.shows("long.srt") {
            key(&mut app, "mod+w");
        }
        soon(&mut app, "the others alone", |app| row(app) == ["first.srt", "second.srt"]);
    }
    assert!(!grid(&app, &ALL).is_empty());
    // Left while it opens, it is there when the user comes back.
    app.on_open_dialog(vec![long]).unwrap();
    app.press_key("mod+o").unwrap();
    app.settle();
    key(&mut app, "mod+tab");
    assert_eq!(grid(&app, &ALL).first().map(String::as_str), Some("one"));
    std::thread::sleep(std::time::Duration::from_millis(300));
    app.settle();
    assert_eq!(grid(&app, &ALL).first().map(String::as_str), Some("one"));
    key(&mut app, "mod+shift+tab");
    soon(&mut app, "all its lines", |app| app.shows("Line 1 of 20000, selected: 1"));
}

#[test]
fn many_tabs_have_a_list() {
    let folder = Folder::new("tabs-many");
    let files: Vec<_> = (1..=20).map(|n| folder.file(&format!("ep {n:02}.srt"), script(&["one"]))).collect();
    let mut app = english();
    open(&mut app, &files.iter().collect::<Vec<_>>());
    soon(&mut app, "the list", |app| app.shows("20"));
    let shown = row(&app);
    assert!(shown.len() < 20 && shown[0] == "ep 01.srt", "{shown:?}");
    // The one in view is always in the row.
    key(&mut app, "mod+shift+tab");
    soon(&mut app, "the last", |app| row(app).last().is_some_and(|name| name == "ep 20.srt"));
    app.press("20").unwrap();
    app.settle();
    app.press("ep 02.srt").unwrap();
    app.settle();
    assert_eq!(row(&app)[0], "ep 02.srt");
    see(&mut app, "Opened ep 02.srt, lines: 1");
}

/// A file that is read once something is put into it, as from a slow drive.
#[cfg(unix)]
fn slow(file: &std::path::Path) {
    let _ = std::fs::remove_file(file);
    assert!(std::process::Command::new("mkfifo").arg(file).status().unwrap().success());
}

/// A file can take long to come from a slow drive. What was begun in the empty
/// script meanwhile does not go without a question.
#[cfg(unix)]
#[test]
fn what_is_written_while_a_file_is_read_is_asked_about() {
    let folder = Folder::new("tabs-slow");
    let slow = folder.0.join("slow.srt");
    self::slow(&slow);
    let mut app = english();
    open(&mut app, &[&slow]);
    see(&mut app, "Opening slow.srt");
    app.type_text(EDIT, "mine").unwrap();
    app.settle();
    std::fs::write(&slow, script(&["one"])).unwrap();
    see(&mut app, "Unsaved Changes");
    app.press("Cancel").unwrap();
    app.settle();
    assert_eq!(grid(&app, &["mine", "one"]), ["mine"]);
}

/// Saving several files takes a while on a slow drive, and nothing stops the
/// user from going on in one that is saved already.
#[cfg(unix)]
#[test]
fn what_is_written_while_the_window_closes_is_asked_about() {
    let (folder, data) = (Folder::new("tabs-late"), Folder::new("tabs-late-data"));
    let first = folder.file("first.srt", script(&["one", "two", "three"]));
    let second = folder.file("second.srt", script(&["red", "green"]));
    let mut app = start_in(&storage("en"), Some(&data.0));
    app.wait_for("File").unwrap();
    open(&mut app, &[&first]);
    see(&mut app, "Opened first.srt, lines: 3");
    unsaved(&mut app);
    open(&mut app, &[&second]);
    see(&mut app, "Opened second.srt, lines: 2");
    unsaved(&mut app);
    key(&mut app, "mod+tab");
    // What is there is looked at before it is written over.
    slow(&second);
    app.press_window_close("main").unwrap();
    see(&mut app, "Save All");
    app.press("Save All").unwrap();
    soon(&mut app, "the first file", |_| !std::fs::read_to_string(&first).unwrap().contains("one"));
    app.settle();
    unsaved(&mut app);
    assert_eq!(grid(&app, &ALL), ["three"]);
    std::fs::write(&second, script(&["red", "green"])).unwrap();
    see(&mut app, "Unsaved Changes");
    app.press("Cancel").unwrap();
    app.settle();
    assert_eq!(grid(&app, &ALL), ["three"]);
}
