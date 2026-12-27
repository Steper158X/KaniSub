//! The list of what is still wrong: what is in it, going to it, and settling
//! it.

mod common;

use std::{path::Path, sync::Arc, time::Duration};

use common::*;
use nsh_core::platform::Os;
use nsh_testing::{Headless, MemoryStorage};

const HEAD: &str = "[Script Info]
ScriptType: v4.00+
PlayResX: 1920
PlayResY: 1080

[V4+ Styles]
Format: Name, Fontname, Fontsize
Style: Default,Tahoma,60

[Events]
Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text
";

const FAST: &str = "Faaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaast";

/// Of these, a second each and one after the other.
fn script(lines: &[&str]) -> String {
    let line = |(at, text): (usize, &&str)| {
        format!("Dialogue: 0,0:00:{at:02}.00,0:00:{:02}.00,Default,,0,0,0,,{text}\n", at + 1)
    };
    HEAD.to_owned() + &lines.iter().enumerate().map(line).collect::<String>()
}

/// Time for the list, the keyboard and what is found beside the interface.
fn wait(app: &mut Headless) {
    for _ in 0..3 {
        app.settle();
        app.fast_forward(Duration::from_millis(60)).ok();
        std::thread::sleep(Duration::from_millis(40));
    }
    app.settle();
}

fn key(app: &mut Headless, keys: &str) {
    app.press_key(keys).unwrap();
    wait(app);
}

fn see(app: &mut Headless, text: &str) {
    for _ in 0..100 {
        if app.shows(text) {
            return;
        }
        wait(app);
    }
    panic!("{text} never came; on screen: {:?}", app.screen().texts());
}

fn open(app: &mut Headless, file: &Path) {
    app.on_open_dialog(vec![file.to_owned()]).unwrap();
    app.press_key("mod+o").unwrap();
    let said = format!("Opened {}", file.file_name().unwrap().to_str().unwrap());
    soon(app, &said, |app| app.screen().texts().iter().any(|text| text.starts_with(&said)));
    wait(app);
}

/// Puts this in the place of the text of the line.
fn write(app: &mut Headless, text: &str) {
    app.type_text("label:Text of the line", "").unwrap();
    app.press_key("mod+a").unwrap();
    app.type_text("label:Text of the line", text).unwrap();
}

fn limit(app: &mut Headless, number: &str) {
    app.type_text("label:Limit: Too fast to read", "").unwrap();
    app.press_key("mod+a").unwrap();
    app.type_text("label:Limit: Too fast to read", number).unwrap();
}

/// Only as Linux does the engine tell the list of the keys pressed in it.
fn begin(kept: &Arc<MemoryStorage>, data: Option<&Path>) -> Headless {
    let mut app = start_on(Os::Linux, kept, data);
    app.wait_for("File").unwrap();
    app
}

fn active(app: &Headless) -> usize {
    let texts = app.screen().texts();
    let line = texts.iter().find(|text| text.starts_with("Line ") && text.contains("selected")).unwrap();
    line.split(' ').nth(1).unwrap().parse().unwrap()
}

fn lines(app: &Headless) -> usize {
    let texts = app.screen().texts();
    let line = texts.iter().find(|text| text.starts_with("Line ") && text.contains("selected")).unwrap();
    line.split(' ').nth(3).unwrap().trim_matches(|c: char| !c.is_ascii_digit()).parse().unwrap()
}

fn with(name: &str, texts: &[&str]) -> (Folder, Headless) {
    let folder = Folder::new(name);
    let file = folder.file("show.ass", script(texts));
    let mut app = begin(&storage("en"), None);
    open(&mut app, &file);
    (folder, app)
}

#[test]
fn what_is_corrected_leaves_the_list() {
    let (_folder, mut app) = with("check-leaves", &["Fine", FAST, "a { brace", "Fine"]);
    key(&mut app, "mod+f7");
    see(&mut app, "Findings: 2 (lines: 2)");
    assert!(app.shows("a { is not closed") && app.shows("39 CPS"), "{:?}", app.screen().texts());
    // The one of a graver kind is first in the list.
    key(&mut app, "down");
    key(&mut app, "enter");
    assert_eq!(active(&app), 3);
    // Written in the box while the list is there.
    write(&mut app, "No brace");
    see(&mut app, "Findings: 1 (lines: 1)");
    assert!(!app.shows("a { is not closed"));
    key(&mut app, "mod+z");
    see(&mut app, "Findings: 2 (lines: 2)");
}

#[test]
fn the_keys_go_from_one_to_the_next_while_typing() {
    let (_folder, mut app) = with("check-keys", &["Fine", FAST, "Fine", "a { brace", FAST]);
    // Closed, it opens and leaves the keyboard in the box.
    key(&mut app, "f7");
    see(&mut app, "1 of 3: Too fast to read: 39 CPS");
    assert_eq!(active(&app), 2);
    app.press_key("x").unwrap();
    wait(&mut app);
    assert!(app.screen().texts().iter().any(|text| text.contains('x') && text.contains("Faaa")), "typed in the line");
    key(&mut app, "f7");
    assert_eq!(active(&app), 4);
    // It goes on from the one that is put right.
    write(&mut app, "Good");
    see(&mut app, "Findings: 2 (lines: 2)");
    key(&mut app, "f7");
    assert_eq!(active(&app), 5);
    key(&mut app, "f7");
    assert_eq!(active(&app), 2);
    key(&mut app, "shift+f7");
    assert_eq!(active(&app), 5);
    // From a line the user chose.
    key(&mut app, "mod+up");
    key(&mut app, "mod+up");
    key(&mut app, "f7");
    assert_eq!(active(&app), 5);
}

#[test]
fn delete_in_the_list_takes_no_line() {
    let (_folder, mut app) = with("check-delete", &[FAST, FAST, FAST]);
    key(&mut app, "mod+f7");
    see(&mut app, "Findings: 3 (lines: 3)");
    key(&mut app, "down");
    key(&mut app, "delete");
    see(&mut app, "Findings: 2 (lines: 2)");
    key(&mut app, "delete");
    see(&mut app, "Findings: 1 (lines: 1)");
    assert_eq!(lines(&app), 3);
    // They are there to be seen, and to be taken back.
    app.press("Show those marked as fine: 2").unwrap();
    wait(&mut app);
    app.press("label:Show It as a Finding Again >> nth=0").unwrap();
    see(&mut app, "Findings: 2 (lines: 2)");
    see(&mut app, "Show those marked as fine: 1");
}

#[test]
fn a_mark_is_there_again_and_goes_when_the_line_changes() {
    let folder = Folder::new("check-marks");
    let data = Folder::new("check-marks-data");
    let file = folder.file("show.ass", script(&[FAST, "Fine", FAST]));
    let start = || {
        let mut app = begin(&storage("en"), Some(&data.0));
        open(&mut app, &file);
        key(&mut app, "f7");
        app
    };
    let mut app = start();
    see(&mut app, "Findings: 2 (lines: 2)");
    key(&mut app, "mod+shift+f7");
    see(&mut app, "Findings: 1 (lines: 1)");
    app.fast_forward(Duration::from_secs(2)).ok();
    let written = || std::fs::read_dir(data.0.join("checked")).into_iter().flatten().count() > 0;
    for _ in 0..50 {
        if written() {
            break;
        }
        wait(&mut app);
    }
    assert!(written());
    // The subtitles know nothing of it.
    assert_eq!(std::fs::read_to_string(&file).unwrap(), script(&[FAST, "Fine", FAST]));
    let kept = std::fs::read_dir(data.0.join("checked")).unwrap().next().unwrap().unwrap().path();
    assert!(!std::fs::read_to_string(kept).unwrap().contains("Faaa"));
    drop(app);

    let mut app = start();
    see(&mut app, "Findings: 1 (lines: 1)");
    see(&mut app, "Show those marked as fine: 1");
    while active(&app) > 1 {
        key(&mut app, "mod+up");
    }
    write(&mut app, &FAST.replace('F', "R"));
    see(&mut app, "Findings: 2 (lines: 2)");
}

#[test]
fn kinds_are_switched_off_and_limits_changed_in_the_list() {
    let (_folder, mut app) = with("check-kinds", &[FAST, "one\\Ntwo\\Nthree", "Fine"]);
    key(&mut app, "mod+f7");
    see(&mut app, "Findings: 2 (lines: 2)");
    app.press("label:Too many rows").unwrap();
    see(&mut app, "Findings: 1 (lines: 1)");
    limit(&mut app, "60");
    see(&mut app, "Nothing was found.");
    // It says what that is worth.
    see(&mut app, "Too many rows: switched off");
    see(&mut app, "Not as in the glossary: the original is not known");
    limit(&mut app, "20");
    see(&mut app, "Findings: 1 (lines: 1)");
}

#[test]
fn the_list_is_of_the_tab_in_view() {
    let (folder, mut app) = with("check-tabs", &[FAST, FAST]);
    let other = folder.file("other.ass", script(&["Fine", "a { brace", "Fine"]));
    key(&mut app, "mod+f7");
    see(&mut app, "Findings: 2 (lines: 2)");
    open(&mut app, &other);
    see(&mut app, "Findings: 1 (lines: 1)");
    assert!(app.shows("a { is not closed"));
    key(&mut app, "mod+tab");
    see(&mut app, "Findings: 2 (lines: 2)");
    // The keyboard is with the lines there and not in the list.
    app.press_key("x").unwrap();
    wait(&mut app);
    assert!(app.screen().texts().iter().any(|text| text.contains('x') && text.contains("Faaa")));
    // And straight on, while the other is still being looked at.
    app.press_key("mod+tab").unwrap();
    app.press_key("mod+tab").unwrap();
    app.press_key("mod+tab").unwrap();
    see(&mut app, "Findings: 1 (lines: 1)");
    key(&mut app, "f7");
    assert_eq!(active(&app), 2);
}

#[test]
fn many_lines_with_many_findings() {
    let folder = Folder::new("check-many");
    let line = |at: usize| {
        let time = |ms: usize| {
            format!("{}:{:02}:{:02}.{:02}", ms / 3_600_000, ms / 60_000 % 60, ms / 1000 % 60, ms % 1000 / 10)
        };
        let text = if at.is_multiple_of(4) { FAST } else { "Fine" };
        format!("Dialogue: 0,{},{},Default,,0,0,0,,{text}\n", time(at * 1000), time(at * 1000 + 1000))
    };
    let file = folder.file("show.ass", HEAD.to_owned() + &(0..20_000).map(line).collect::<String>());
    let mut app = begin(&storage("en"), None);
    open(&mut app, &file);
    key(&mut app, "mod+f7");
    see(&mut app, "Findings: 5000 (lines: 5000)");
    key(&mut app, "end");
    key(&mut app, "enter");
    assert_eq!(active(&app), 19_997);
    // Goes on while others go.
    app.press_key("f7").unwrap();
    write(&mut app, "Short");
    app.press_key("f7").unwrap();
    see(&mut app, "Findings: 4999 (lines: 4999)");
    assert_eq!(active(&app), 5);
}

/// What a window of the first launch keeps.
#[test]
fn the_glossary_is_asked_only_while_it_is_on() {
    let kept: Arc<MemoryStorage> = storage("en");
    let folder = Folder::new("check-glossary");
    let file = folder.file("show.ass", script(&["Fine"]));
    let mut app = begin(&kept, None);
    open(&mut app, &file);
    key(&mut app, "mod+f7");
    see(&mut app, "Not as in the glossary: the original is not known");
    app.press("label:Not as in the glossary").unwrap();
    see(&mut app, "Not as in the glossary: switched off");
    assert_eq!(
        kept.entries().into_iter().find(|(key, _)| key == "glossary").map(|(_, value)| value),
        Some("false".into())
    );
}
