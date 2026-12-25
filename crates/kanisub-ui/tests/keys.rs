//! What keys do in each panel, on nsh's headless engine.

use nsh_core::{Size, geometry::px, platform::Os};
use nsh_engine::{EngineConfig, Root};
use nsh_testing::{DragOptions, Headless, MemoryStorage};

/// An app of three lines, at 1, 4 and 7 seconds.
fn app() -> Headless {
    let root = Root::of::<kanisub_ui::App>().translations(kanisub_ui::translations());
    let mut config = EngineConfig::new(root);
    config.ui_sets = vec![nsh_base::registry()];
    config.viewport = Size { width: px(1586.0), height: px(862.0) };
    config.environment.os = Os::Windows;
    config.storage = Some(MemoryStorage::new([("language".to_owned(), "en".to_owned())]));
    let mut app = Headless::start(config).expect("the app starts");
    app.first_render().unwrap();
    app.wait_for("File").unwrap();
    let lines = [(1, 3, "one"), (4, 6, "two"), (7, 9, "three")];
    let lines =
        lines.map(|(from, to, text)| format!("Dialogue: 0,0:00:0{from}.00,0:00:0{to}.00,Default,,0,0,0,,{text}\n"));
    app.set_clipboard(Some(lines.concat()));
    app.press("Edit").unwrap();
    app.press("Paste lines").unwrap();
    wait(&mut app);
    app
}

/// A press on a row, which gives the grid the keyboard.
fn click(app: &mut Headless, text: &str) {
    let count = app.screen().texts().iter().filter(|shown| **shown == text).count();
    let row = format!("text:{text} >> nth={}", count - 1);
    app.drag(&row, Default::default(), DragOptions::default()).unwrap();
    app.settle();
}

/// The time of the picture, from the start and the end of the active line.
fn time(app: &Headless) -> String {
    let texts = app.screen().texts();
    texts.iter().find(|text| text.ends_with(" ms")).unwrap_or_else(|| panic!("no time in {texts:?}")).to_string()
}

/// Presses `keys` and says what is shown then.
fn after(app: &mut Headless, keys: &str) -> String {
    app.press_key(keys).unwrap();
    app.settle();
    time(app)
}

/// Waits as long as it takes a dialog to come or to go.
fn wait(app: &mut Headless) {
    app.settle();
    app.fast_forward(std::time::Duration::from_millis(50)).ok();
    std::thread::sleep(std::time::Duration::from_millis(40));
    app.settle();
}

#[test]
fn arrows_move_the_picture_in_the_grid() {
    let mut app = app();
    click(&mut app, "two");
    assert_eq!(after(&mut app, "ctrl+1"), "+0 ms; -2000 ms");
    assert_eq!(after(&mut app, "right"), "+17 ms; -1983 ms");
    assert_eq!(after(&mut app, "alt+right"), "+183 ms; -1817 ms");
    assert_eq!(after(&mut app, "alt+left"), "+17 ms; -1983 ms");
    assert_eq!(after(&mut app, "left"), "+0 ms; -2000 ms");
    // Edges: the end of this line, the start of the next, back again.
    assert_eq!(after(&mut app, "ctrl+right"), "+1983 ms; -17 ms");
    assert_eq!(after(&mut app, "ctrl+right"), "+0 ms; -2000 ms");
    assert!(app.shows("Line 3 of 4, selected: 1"));
    assert_eq!(after(&mut app, "ctrl+left"), "+1983 ms; -17 ms");
    assert!(app.shows("Line 2 of 4, selected: 1"));
}

#[test]
fn the_grid_passes_keys_on_to_the_audio_display() {
    let mut app = app();
    // Letters are the text's while it is typed.
    after(&mut app, "ctrl+f13");
    after(&mut app, "x");
    assert!(app.shows("Line 2 of 4, selected: 1"));
    click(&mut app, "three");
    after(&mut app, "z");
    assert!(app.shows("Line 2 of 4, selected: 1"));
    after(&mut app, "x");
    assert!(app.shows("Line 3 of 4, selected: 1"));
}

#[test]
fn arrows_are_the_texts_in_the_edit_box() {
    let mut app = app();
    let shown = after(&mut app, "ctrl+1");
    for keys in ["right", "left", "alt+right", "ctrl+right"] {
        assert_eq!(after(&mut app, keys), shown, "{keys}");
    }
    // The number pad with Ctrl works there too: a frame on, a line on.
    assert_ne!(after(&mut app, "ctrl+f16"), shown);
    after(&mut app, "ctrl+f13");
    assert!(app.shows("Line 2 of 4, selected: 1"));
    after(&mut app, "ctrl+up");
    assert!(app.shows("Line 1 of 4, selected: 1"));
}

#[test]
fn the_slider_takes_the_keyboard_and_gives_it_back() {
    let mut app = app();
    app.type_text("label:Duration", "").unwrap();
    let shown = after(&mut app, "ctrl+1");
    after(&mut app, "ctrl+space");
    assert_ne!(after(&mut app, "right"), shown);
    assert_eq!(after(&mut app, "left"), shown);
    after(&mut app, "ctrl+space");
    assert_eq!(after(&mut app, "right"), shown);
}

#[test]
fn lines_take_their_times_from_the_picture() {
    let mut app = app();
    click(&mut app, "two");
    after(&mut app, "ctrl+1");
    after(&mut app, "alt+right");
    // A line starts and ends half a frame away from the picture's own time.
    assert_eq!(after(&mut app, "ctrl+3"), "+8 ms; -1833 ms");
    after(&mut app, "ctrl+z");
    assert_eq!(after(&mut app, "ctrl+4"), "+167 ms; -8 ms");
    after(&mut app, "ctrl+z");
    assert_eq!(after(&mut app, "ctrl+6"), "+8 ms; -1992 ms");
}

#[test]
fn a_dialog_goes_to_a_frame() {
    let mut app = app();
    click(&mut app, "two");
    after(&mut app, "ctrl+g");
    wait(&mut app);
    app.type_text("label:Frame", "300").unwrap();
    app.press_key("enter").unwrap();
    wait(&mut app);
    assert_eq!(time(&app), "+1000 ms; -1000 ms");
    after(&mut app, "alt+o");
    assert!(app.shows("Preferences"));
}
