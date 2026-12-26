//! Timing lines against a sound, as the user does it. Nothing is played: the
//! sound goes nowhere here.

mod common;

use common::*;
use nsh_testing::Headless;

#[test]
fn a_line_is_timed_with_clicks_and_a_key() {
    let (_folder, mut app) = with_sound("timing");
    // 20 ms a pixel at first.
    click(&mut app, 100.0);
    assert_eq!(times(&app), ["0:00:00.00", "0:00:05.00"], "it waits for a commit");
    app.press_key("g").unwrap();
    // A new line of three seconds came after the last one.
    assert_eq!(times(&app), ["0:00:02.00", "0:00:05.00", "0:00:05.00", "0:00:08.00"]);
    // The right button moves the end: to the middle here.
    app.right_click(WAVE).unwrap();
    app.press_key("g").unwrap();
    let rows = times(&app);
    assert!(rows[2] == "0:00:05.00" && *rows[3] > *"0:00:08.00", "{rows:?}");
    // One step back for each commit, and the line that came with it.
    app.press_key("z").unwrap();
    app.press_key("mod+z").unwrap();
    app.press_key("mod+z").unwrap();
    assert_eq!(times(&app)[..4], ["0:00:02.00", "0:00:05.00", "0:00:05.00", "0:00:08.00"]);
}

#[test]
fn a_mark_is_dragged_and_keys_add_time_around_the_line() {
    let (_folder, mut app) = with_sound("drag");
    click(&mut app, 100.0);
    drag(&mut app, 102.0, 150.0);
    // Lead-in and lead-out.
    app.press_key("c").unwrap();
    app.press_key("v").unwrap();
    choose(&mut app, &["Audio", "Go to the Next Line on Commit"]);
    app.press_key("g").unwrap();
    assert_eq!(times(&app), ["0:00:02.90", "0:00:05.35"], "{:?}", app.screen().texts());
}

#[test]
fn with_auto_commit_every_move_is_in_the_script_at_once() {
    let (_folder, mut app) = with_sound("auto");
    choose(&mut app, &["Audio", "Commit Changes at Once"]);
    click(&mut app, 100.0);
    assert_eq!(times(&app), ["0:00:02.00", "0:00:05.00"]);
    drag(&mut app, 100.0, 150.0);
    assert_eq!(times(&app), ["0:00:03.00", "0:00:05.00"]);
}

#[test]
fn a_file_without_sound_says_so_and_nothing_else_changes() {
    quiet();
    let folder = Folder::new("no-sound");
    let mut app = english();
    let broken = folder.file("broken.wav", "not a sound");
    drop_file(&mut app, &broken);
    soon(&mut app, "the reason", |app| app.screen().texts().iter().any(|t| t.contains("broken.wav")));
    assert_eq!(times(&app), ["0:00:00.00", "0:00:05.00"]);
}

#[test]
fn the_lines_of_a_script_opened_later_are_timed() {
    let (folder, mut app) = with_sound("later");
    let script =
        folder.file("two.srt", "1\n00:00:01,000 --> 00:00:02,000\none\n\n2\n00:00:03,000 --> 00:00:04,000\ntwo\n");
    drop_file(&mut app, &script);
    app.wait_for("Opened two.srt, lines: 2").unwrap();
    // Near the start of the first line, which goes along.
    drag(&mut app, 52.0, 60.0);
    app.press_key("g").unwrap();
    assert_eq!(times(&app), ["0:00:01.20", "0:00:02.00", "0:00:03.00", "0:00:04.00"]);
}

#[test]
fn the_time_under_the_pointer_is_told() {
    let (_folder, mut app) = with_sound("pointer");
    let labels = |app: &Headless| app.screen().texts().iter().filter(|t| t.starts_with("0:")).count();
    let before = labels(&app);
    app.hover(WAVE).unwrap();
    assert_eq!(labels(&app), before + 1, "{:?}", app.screen().texts());
}
