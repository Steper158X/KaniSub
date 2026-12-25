//! The grid on nsh's headless engine.

use nsh_core::{Size, geometry::px, platform::Os};
use nsh_engine::{EngineConfig, Root};
use nsh_testing::{Headless, MemoryStorage};

/// An app of these lines, each its fields from the layer on.
fn with_lines(lines: &[&str]) -> Headless {
    let root = Root::of::<kanisub_ui::App>().translations(kanisub_ui::translations());
    let mut config = EngineConfig::new(root);
    config.ui_sets = vec![nsh_base::registry()];
    config.viewport = Size { width: px(1586.0), height: px(862.0) };
    config.environment.os = Os::Windows;
    config.storage = Some(MemoryStorage::new([("language".to_owned(), "en".to_owned())]));
    let mut app = Headless::start(config).expect("the app starts");
    app.first_render().unwrap();
    app.wait_for("File").unwrap();
    app.set_clipboard(Some(lines.iter().map(|line| format!("Dialogue: {line}\n")).collect()));
    app.press("Edit").unwrap();
    app.press("Paste lines").unwrap();
    app.settle();
    app
}

const THREE: [&str; 3] = [
    "0,0:00:01.00,0:00:03.00,Default,,0,0,0,,{\\i1}one",
    "0,0:00:04.00,0:00:06.00,Default,,0,0,0,,two",
    "0,0:00:07.00,0:00:09.00,Default,,0,0,0,,three",
];

/// A press on the row that says `text`, with these keys held.
fn click(app: &mut Headless, text: &str, keys: &str) {
    let count = app.screen().texts().iter().filter(|shown| **shown == text).count();
    let row = format!("text:{text} >> nth={}", count - 1);
    if !keys.is_empty() {
        app.hold_keys(keys, true).unwrap();
    }
    app.drag(&row, Default::default(), nsh_testing::DragOptions::default()).unwrap();
    if !keys.is_empty() {
        app.hold_keys(keys, false).unwrap();
    }
    app.settle();
}

/// The titles of the columns.
fn titles(app: &Headless) -> Vec<String> {
    let texts = app.screen().texts();
    let from = texts.iter().rposition(|text| *text == "#").unwrap_or_else(|| panic!("no header in {texts:?}"));
    let to = from + texts[from..].iter().position(|text| *text == "Text").unwrap();
    texts[from..to].iter().map(ToString::to_string).collect()
}

#[test]
fn a_press_selects_as_the_keys_held_say() {
    let mut app = with_lines(&THREE);
    let mut check = |row, keys, said: &str| {
        click(&mut app, row, keys);
        assert!(app.shows(said), "{row} {keys}: {:?}", app.screen().texts().last());
    };
    check("two", "", "Line 2 of 4, selected: 1");
    check("three", "ctrl", "Line 3 of 4, selected: 2");
    check("two", "ctrl", "Line 2 of 4, selected: 1");
    check("◦one", "alt", "Line 1 of 4, selected: 1");
    check("three", "shift", "Line 3 of 4, selected: 3");
}

#[test]
fn columns_come_with_what_they_hold_and_go_when_hidden() {
    let mut app = with_lines(&THREE);
    assert_eq!(titles(&app), ["#", "Start", "End", "CPS", "Style"]);
    click(&mut app, "two", "");
    app.type_text("label:Actor", "Ann").unwrap();
    app.type_text("label:Left margin", "7").unwrap();
    app.settle();
    assert_eq!(titles(&app), ["#", "Start", "End", "CPS", "Style", "Actor", "Left"]);
    app.right_click("text:CPS").unwrap();
    app.settle();
    app.press("Characters per second").unwrap();
    app.settle();
    assert_eq!(titles(&app), ["#", "Start", "End", "Style", "Actor", "Left"]);
    app.right_click("text:Style").unwrap();
    app.settle();
    app.press("Characters per second").unwrap();
    app.settle();
    assert!(titles(&app).contains(&"CPS".to_owned()));
}

#[test]
fn tags_show_in_the_way_chosen() {
    let mut app = with_lines(&THREE);
    let shows = |app: &Headless, text: &str| app.screen().texts().contains(&text);
    assert!(shows(&app, "◦one"));
    app.press("label:Change how tags show").unwrap();
    app.settle();
    assert!(shows(&app, "one"));
    app.press("label:Change how tags show").unwrap();
    app.settle();
    assert!(shows(&app, "{\\i1}one"));
    app.press("View").unwrap();
    app.press("Show tags as a sign").unwrap();
    app.settle();
    assert!(shows(&app, "◦one"));
}

#[test]
fn gaps_between_lines_close() {
    let mut app = with_lines(&THREE);
    app.press("Timing").unwrap();
    app.press("Close gaps between lines").unwrap();
    app.settle();
    app.press("Move ends to the next line").unwrap();
    app.settle();
    let texts = app.screen().texts();
    let ends = texts.iter().filter(|text| ["0:00:04.00", "0:00:07.00"].contains(*text)).count();
    assert_eq!(ends, 4, "each once as an end and once as a start: {texts:?}");
}

#[test]
fn times_show_as_frames_in_every_row() {
    let mut app = with_lines(&THREE);
    app.press("Frame").unwrap();
    app.settle();
    let texts = app.screen().texts();
    assert!(texts.contains(&"60") && texts.contains(&"240"), "{texts:?}");
}
