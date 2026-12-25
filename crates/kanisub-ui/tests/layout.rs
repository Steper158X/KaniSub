//! The layouts of the window, and what of them is remembered.

mod common;

use std::path::Path;

use common::*;
use nsh_core::{Point, Size, geometry::px};
use nsh_testing::{Headless, MemoryStorage, TouchAction, TouchPointer};

const VIDEO: &str = "No video is open. Open one, or time against a blank video.";
const AUDIO: &str = "No audio is open. Open an audio file, or a video for its sound.";
const TOP: &str = "Height of the panels over the lines. Double-click to reset";

fn script(count: usize) -> String {
    (0..count).map(|n| format!("{}\n00:00:{n:02},000 --> 00:00:{n:02},900\nLine {n} here\n\n", n + 1)).collect()
}

fn see(app: &mut Headless, text: &str) {
    soon(app, text, |app| app.shows(text));
}

fn open(app: &mut Headless, file: &Path, says: &str) {
    app.on_open_dialog(vec![file.to_owned()]).unwrap();
    app.press_key("mod+o").unwrap();
    see(app, says);
    app.settle();
}

/// Whether the picture, the sound and the original show.
fn panels(app: &mut Headless, keys: &str) -> (bool, bool, bool) {
    app.press_key(keys).unwrap();
    app.settle();
    shown(app)
}

fn shown(app: &Headless) -> (bool, bool, bool) {
    (app.shows(VIDEO), app.shows(AUDIO), app.shows("Show each line's picture"))
}

#[test]
fn each_layout_has_its_panels() {
    let mut app = english();
    assert_eq!(shown(&app), (true, true, false));
    assert_eq!(panels(&mut app, "mod+shift+1"), (false, false, false));
    assert_eq!(panels(&mut app, "mod+shift+2"), (true, false, false));
    assert_eq!(panels(&mut app, "mod+shift+3"), (false, true, false));
    assert_eq!(panels(&mut app, "mod+shift+4"), (true, true, false));
    assert_eq!(panels(&mut app, "mod+shift+5"), (true, false, true));
    choose(&mut app, &["View", "Subtitles Only"]);
    app.settle();
    assert_eq!(shown(&app), (false, false, false));
}

#[test]
fn a_file_opens_as_it_was_left_and_a_new_one_as_the_last() {
    let folder = Folder::new("layouts");
    let (one, two, three) =
        (folder.file("one.srt", script(5)), folder.file("two.srt", script(4)), folder.file("three.srt", script(3)));
    let storage = storage("en");
    let mut app = start(&storage);
    open(&mut app, &one, "Opened one.srt, lines: 5");
    panels(&mut app, "mod+shift+1");
    for _ in 0..3 {
        app.press_key("mod+down").unwrap();
    }
    see(&mut app, "Line 4 of 5, selected: 1");
    open(&mut app, &two, "Opened two.srt, lines: 4");
    assert_eq!(shown(&app), (false, false, false), "a file not seen yet has the last layout");
    see(&mut app, "Line 1 of 4, selected: 1");
    panels(&mut app, "mod+shift+3");
    open(&mut app, &one, "Opened one.srt, lines: 5");
    assert_eq!(shown(&app), (false, false, false));
    see(&mut app, "Line 4 of 5, selected: 1");
    drop(app);

    let mut app = start(&storage);
    see(&mut app, "File");
    assert_eq!(shown(&app), (false, true, false), "the layout chosen last");
    open(&mut app, &one, "Opened one.srt, lines: 5");
    assert_eq!(shown(&app), (false, false, false));
    open(&mut app, &three, "Opened three.srt, lines: 3");
    assert_eq!(shown(&app), (false, true, false));
    // A file that became shorter.
    std::fs::write(&one, script(2)).unwrap();
    open(&mut app, &one, "Opened one.srt, lines: 2");
    see(&mut app, "Line 2 of 2, selected: 1");
}

fn drag(app: &mut Headless, edge: &str, by: f32) {
    let at = |y| Point { x: px(200.0), y: px(y) };
    let steps = (1..=5).map(|n| TouchAction::Move { position: at(2.0 + by * n as f32 / 5.0) });
    let actions = [TouchAction::Down { target: edge.to_owned(), position: Some(at(2.0)) }].into_iter();
    app.touch(&[TouchPointer::new(1, actions.chain(steps).chain([TouchAction::Up]).collect())]).unwrap();
    app.settle();
}

/// Where an edge is from the top of the window.
fn top_of(app: &Headless, edge: &str) -> f32 {
    f32::from(app.screen().layout(&format!("label:{edge}")).unwrap().expect("it shows").bounds.origin.y)
}

#[test]
fn an_edge_moves_with_the_pointer_and_stays() {
    let folder = Folder::new("edges");
    let file = folder.file("long.srt", script(59));
    let storage = storage("en");
    let mut app = start(&storage);
    open(&mut app, &file, "Opened long.srt, lines: 59");
    let first = top_of(&app, TOP);
    drag(&mut app, TOP, 100.0);
    assert!((top_of(&app, TOP) - first - 100.0).abs() < 2.0);
    // Not so far that no line is left, nor so far that a field is cut off.
    drag(&mut app, TOP, 5000.0);
    let lowest = top_of(&app, TOP);
    assert!(lowest < 862.0 - 100.0 && lowest > first, "{lowest}");
    drag(&mut app, TOP, -5000.0);
    let highest = top_of(&app, TOP);
    assert!(highest > 300.0 && highest < first, "{highest}");
    drop(app);
    let mut app = start(&storage);
    open(&mut app, &file, "Opened long.srt, lines: 59");
    assert!((top_of(&app, TOP) - highest).abs() < 1.0);
    // Pressed twice it is where it was first.
    drag(&mut app, TOP, 0.0);
    drag(&mut app, TOP, 0.0);
    assert!((top_of(&app, TOP) - first).abs() < 1.0);
}

#[test]
fn whatever_was_kept_the_window_is_usable() {
    for (key, kept) in [
        ("layout", "none"),
        ("sizes", "[[\"full\",9.0,-3.0,0.0]]"),
        ("sizes", "[[\"full\",null]]"),
        ("views", "{\"a\":1}"),
        ("sizes", ""),
    ] {
        let storage = MemoryStorage::new([("language", "en"), (key, kept)].map(|(k, v)| (k.to_owned(), v.to_owned())));
        let mut app = start(&storage);
        see(&mut app, "File");
        assert_eq!(shown(&app), (true, true, false), "{key} {kept}");
    }
}

/// 1280 × 720 less the frame of the window, and the same at 200 % on a screen
/// of 1920 × 1080, where 960 × 540 are left.
#[test]
fn nothing_is_cut_off_in_a_small_window() {
    let mut app = english();
    for (width, height) in [(1920.0, 1000.0), (1264.0, 681.0), (944.0, 501.0)] {
        app.set_viewport(Size { width: px(width), height: px(height) }).unwrap();
        for (keys, field) in [
            ("mod+shift+1", "Text of the line"),
            ("mod+shift+2", "Text of the line"),
            ("mod+shift+3", "Text of the line"),
            ("mod+shift+4", "Text of the line"),
            ("mod+shift+5", "Translation of the line"),
        ] {
            app.press_key(keys).unwrap();
            app.settle();
            let field = app.screen().layout(&format!("label:{field}")).unwrap().expect("the field shows").bounds;
            let bottom = f32::from(field.origin.y + field.size.height);
            let edge = top_of(&app, TOP);
            // What is labelled is the first row of its text.
            assert!(
                bottom + 8.0 <= edge,
                "{keys} at {width} × {height}: the field ends at {bottom}, the panel at {edge}"
            );
            assert!(height - edge >= 110.0, "{keys} at {width} × {height}: the lines begin at {edge}");
        }
    }
}

#[test]
fn a_video_brings_its_panel_and_leaves_with_its_size() {
    let mut app = english();
    panels(&mut app, "mod+shift+1");
    choose(&mut app, &["Video", "Blank Video…"]);
    app.press("Open").unwrap();
    app.settle();
    assert!(app.screen().layout("label:Position in the video").unwrap().is_some());
    assert!(!app.shows(AUDIO));
    choose(&mut app, &["Video", "Video Fills the Window (Esc to leave)"]);
    app.settle();
    app.press_key("mod+shift+1").unwrap();
    app.settle();
    assert!(app.shows("Comment"), "a layout without a video is never hidden by it");
}
