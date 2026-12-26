//! The Kanji Timer as it is used, without a sound.

mod common;

use common::*;
use nsh_testing::{Headless, MemoryStorage};

const SCRIPT: &str = "[V4+ Styles]
Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding
Style: Romaji,Arial,20,&H00FFFFFF,&H000000FF,&H00000000,&H00000000,0,0,0,0,100,100,0,0,1,2,2,2,10,10,10,1
Style: Kanji,Arial,20,&H00FFFFFF,&H000000FF,&H00000000,&H00000000,0,0,0,0,100,100,0,0,1,2,2,2,10,10,10,1

[Events]
Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text
Dialogue: 0,0:00:01.00,0:00:03.00,Romaji,,0,0,0,,{\\k50}ko{\\k50}no {\\k100}yoru
Dialogue: 0,0:00:01.00,0:00:03.00,Kanji,,0,0,0,,この夜
Dialogue: 0,0:00:04.00,0:00:06.00,Romaji,,0,0,0,,{\\k80}ha{\\k120}na
Dialogue: 0,0:00:04.00,0:00:06.00,Kanji,,0,0,0,,{\\an8}はな
";
const FIRST: &str = "{\\k50}こ{\\k50}の{\\k100}夜";

/// The app with the dialog open over the script.
fn timing(name: &str) -> (Folder, Headless) {
    timing_of(name, SCRIPT)
}

fn timing_of(name: &str, script: &str) -> (Folder, Headless) {
    let folder = Folder::new(name);
    let settings = [("language", "en"), ("grid_tags", "show")];
    let storage = MemoryStorage::new(settings.map(|(k, v)| (k.to_owned(), v.to_owned())));
    let mut app = start(&storage);
    app.wait_for("File").unwrap();
    let script = folder.file("song.ass", script);
    drop_file(&mut app, &script);
    app.wait_for("Opened song.ass, lines: 4").unwrap();
    choose(&mut app, &["Timing", "Kanji Timer..."]);
    app.settle();
    (folder, app)
}

fn styles(app: &mut Headless, source: &str, destination: &str) {
    for (which, style) in [("Style of the source", source), ("Style of the destination", destination)] {
        app.press(which).unwrap();
        app.settle();
        app.press(style).unwrap();
        app.settle();
    }
    app.press("Start").unwrap();
    app.settle();
}

fn keys(app: &mut Headless, keys: &[&str]) {
    for key in keys {
        app.press_key(key).unwrap();
        app.settle();
    }
}

fn shows(app: &Headless, text: &str) -> bool {
    app.screen().texts().contains(&text)
}

#[test]
fn lines_are_linked_with_the_keyboard_and_written_as_one_step() {
    let (_folder, mut app) = timing("kanji-keys");
    styles(&mut app, "Romaji", "Kanji");
    assert!(app.shows("From line 1 to line 2"));
    // Kana are found, and the last kanji is for the rest.
    keys(&mut app, &["enter", "enter", "enter"]);
    assert!(app.shows("From line 1 to line 2"), "linked, not accepted");
    keys(&mut app, &["enter"]);
    assert!(app.shows("From line 3 to line 4"));
    assert!(app.shows("Lines to write: 1"));
    keys(&mut app, &["enter", "enter", "enter"]);
    assert!(app.shows("There are no more lines of these styles."));
    assert!(!shows(&app, FIRST), "nothing is written before it closes");
    app.press("Write and Close").unwrap();
    app.settle();
    assert!(shows(&app, FIRST), "{:?}", app.screen().texts());
    assert!(shows(&app, "{\\k80}{\\an8}は{\\k120}な"), "{:?}", app.screen().texts());
    app.press_key("mod+z").unwrap();
    app.settle();
    assert!(shows(&app, "この夜") && shows(&app, "{\\an8}はな"));
}

#[test]
fn it_says_what_is_missing() {
    let (_folder, mut app) = timing("kanji-faults");
    app.press("Start").unwrap();
    app.settle();
    assert!(app.shows("Choose the styles of the source and the destination first."));
    styles(&mut app, "Kanji", "Kanji");
    assert!(app.shows("The source and the destination must have different styles."));
    styles(&mut app, "Romaji", "Kanji");
    app.press("Accept Line").unwrap();
    app.settle();
    assert!(app.shows("Link all of the source first."));
}

#[test]
fn escape_writes_what_was_accepted_and_cancel_does_not() {
    for (is_kept, leave) in [(true, None), (false, Some("Cancel"))] {
        let (_folder, mut app) = timing("kanji-leave");
        styles(&mut app, "Romaji", "Kanji");
        keys(&mut app, &["enter", "enter", "enter", "enter"]);
        match leave {
            Some(button) => app.press(button).unwrap(),
            None => app.press_key("escape").unwrap(),
        }
        app.settle();
        assert!(!app.shows("Write and Close"));
        assert_eq!(shows(&app, FIRST), is_kept);
    }
}

#[test]
fn links_and_lines_are_taken_back() {
    let (_folder, mut app) = timing("kanji-back");
    styles(&mut app, "Romaji", "Kanji");
    // By hand: two syllables for one character, then all of it again.
    keys(&mut app, &["up", "enter", "backspace", "down", "enter", "enter", "enter", "enter"]);
    assert!(app.shows("Lines to write: 1"));
    app.press("Go Back a Line").unwrap();
    app.settle();
    assert!(app.shows("Lines to write: 0") && app.shows("From line 1 to line 2"));
    app.press("Skip Source Line").unwrap();
    app.settle();
    assert!(app.shows("From line 3 to line 2"));
}

#[test]
fn enter_accepts_when_only_text_is_left() {
    let script = SCRIPT.replace("{\\k50}ko{\\k50}no {\\k100}yoru", "{\\k200}saku").replace("この夜", "咲く");
    let (_folder, mut app) = timing_of("kanji-left", &script);
    styles(&mut app, "Romaji", "Kanji");
    keys(&mut app, &["enter", "enter"]);
    assert!(app.shows("From line 3 to line 4"));
    keys(&mut app, &["escape"]);
    assert!(shows(&app, "{\\k200}咲く"), "{:?}", app.screen().texts());
}

/// Pressing a list leaves the keyboard with the lines, whose keys are not for
/// them while it is open.
#[test]
fn a_list_of_styles_has_its_keys() {
    let (_folder, mut app) = timing("kanji-list");
    styles(&mut app, "Romaji", "Kanji");
    keys(&mut app, &["enter"]);
    app.press("Style of the source").unwrap();
    app.settle();
    keys(&mut app, &["end", "enter"]);
    app.press("Start").unwrap();
    app.settle();
    assert!(app.shows("The source and the destination must have different styles."), "{:?}", app.screen().texts());
}
