//! The warning about lines that are wider than the picture, and the commands
//! that break them.

mod common;

use std::{sync::Arc, time::Duration};

use common::*;
use nsh_testing::{Headless, MemoryStorage};

const THAI: &str = "ถ้าเธอยังไม่ยอมบอกความจริงกับฉันตอนนี้เราก็คงไม่มีทางช่วยเพื่อนของเธอออกมาจากที่นั่นได้ทันเวลา";
const BROKEN: &str = "ถ้าเธอยังไม่ยอมบอกความจริงกับฉันตอนนี้เราก็คง\\Nไม่มีทางช่วยเพื่อนของเธอออกมาจากที่นั่นได้ทันเวลา";
const BADGE: &str = "Too wide";

fn wait(app: &mut Headless) {
    app.settle();
    app.fast_forward(Duration::from_millis(50)).ok();
    std::thread::sleep(Duration::from_millis(100));
    app.settle();
}

fn with(store: &Arc<MemoryStorage>, texts: &[&str]) -> Headless {
    let mut app = start(store);
    app.wait_for("File").unwrap();
    app.fast_forward(Duration::from_millis(400)).ok();
    if cfg!(target_os = "linux") {
        // The texts were made for Tahoma, whose letters are larger.
        let mut script = kanisub_core::ass::template();
        let mut style = script.styles().remove(0);
        style.size = 88.0;
        script.set_style(0, &style);
        let folder = Folder::new(&format!("wide-style-{:?}", std::thread::current().id()));
        app.on_open_dialog(vec![folder.file("larger.ass", kanisub_core::ass::write(&script))]).unwrap();
        app.press_key("mod+o").unwrap();
        soon(&mut app, "the style", |app| {
            app.shows("larger.ass") || app.screen().texts().iter().any(|t| t.starts_with("Opened"))
        });
        wait(&mut app);
    }
    let lines: String =
        texts.iter().map(|text| format!("Dialogue: 0,0:00:01.00,0:00:02.00,Default,,0,0,0,,{text}\n")).collect();
    app.set_clipboard(Some(lines));
    choose(&mut app, &["Edit", "Paste Lines"]);
    wait(&mut app);
    app
}

fn key(app: &mut Headless, key: &str) {
    app.press_key(key).unwrap();
    wait(app);
}

/// How many signs there are: one for each row, and one at the edit box.
fn signs(app: &Headless) -> usize {
    app.screen().texts().iter().filter(|text| **text == BADGE).count()
}

fn active(app: &Headless) -> String {
    let texts = app.screen().texts();
    texts.iter().find(|text| text.starts_with("Line ") && text.contains("selected")).unwrap().to_string()
}

#[test]
fn one_key_breaks_the_line_and_one_undo_gives_it_back() {
    let mut app = with(&storage("en"), &["Fine", THAI, "Fine", THAI]);
    soon(&mut app, "two signs", |app| signs(app) >= 2);
    let is_at = |app: &Headless, row: usize| active(app).starts_with(&format!("Line {row} of"));
    // From the first line to each in turn, and around.
    while !is_at(&app, 1) {
        key(&mut app, "mod+up");
    }
    assert_eq!(signs(&app), 2);
    key(&mut app, "f4");
    assert!(is_at(&app, 2), "{}", active(&app));
    assert_eq!(signs(&app), 3, "the edit box says it too");
    key(&mut app, "f4");
    assert!(is_at(&app, 4), "{}", active(&app));
    key(&mut app, "f4");
    assert!(is_at(&app, 2), "{}", active(&app));

    key(&mut app, "mod+shift+enter");
    soon(&mut app, "the broken line", |app| app.shows("Lines broken so that they fit: 1"));
    let of = [THAI, BROKEN, "Fine"];
    assert_eq!(grid(&app, &of), ["Fine", BROKEN, "Fine", THAI]);
    soon(&mut app, "one sign less", |app| signs(app) == 1);
    key(&mut app, "mod+z");
    assert_eq!(grid(&app, &of), ["Fine", THAI, "Fine", THAI]);
}

#[test]
fn the_dialog_says_how_many_lines_change() {
    let long = THAI.repeat(3);
    let mut app = with(&storage("en"), &["Fine", THAI, &long, THAI]);
    choose(&mut app, &["Subtitle", "Too-Wide Lines", "Break All Too-Wide Lines…"]);
    soon(&mut app, "the count", |app| app.shows("Lines that will be broken with \\N between words: 2"));
    assert!(app.shows("Break these too"), "{:?}", app.screen().texts());
    app.press("Break").unwrap();
    let of = [THAI, BROKEN, "Fine", &long];
    soon(&mut app, "the broken lines", |app| grid(app, &of) == ["Fine", BROKEN, &long, BROKEN]);
    assert!(app.shows("Lines broken so that they fit: 2. Still too wide: 1."), "{:?}", app.screen().texts());
    key(&mut app, "mod+z");
    assert_eq!(grid(&app, &of), ["Fine", THAI, &long, THAI]);
}

#[test]
fn nothing_is_marked_when_the_user_does_not_want_it() {
    let store = MemoryStorage::new([("language", "en"), ("warn_wide", "false")].map(|(k, v)| (k.into(), v.into())));
    let mut app = with(&store, &[THAI]);
    for _ in 0..5 {
        wait(&mut app);
        assert_eq!(signs(&app), 0);
    }
}

#[test]
fn a_file_without_styles_has_a_sign_only_when_no_player_can_fit_it() {
    let folder = Folder::new("wide");
    // The first runs out of the picture in the style of KaniSub alone.
    let text =
        format!("1\n00:00:01,000 --> 00:00:02,000\n{THAI}\n\n2\n00:00:03,000 --> 00:00:04,000\n{}\n", THAI.repeat(3));
    let file = folder.file("lines.srt", text);
    let mut app = start(&storage("en"));
    app.wait_for("File").unwrap();
    app.fast_forward(Duration::from_millis(400)).ok();
    app.drop_files("CPS", vec![format!("file:///{}", file.display().to_string().replace('\\', "/"))]).unwrap();
    soon(&mut app, "the sign", |app| signs(app) > 0);
    assert_eq!(signs(&app), 1);
}
