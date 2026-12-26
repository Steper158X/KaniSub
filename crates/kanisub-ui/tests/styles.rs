//! The styles of the script and the stored ones, and the editor of a style,
//! with the keyboard alone where it can do all.

mod common;

use std::{sync::Arc, time::Duration};

use common::{soon, start_on, storage};
use nsh_core::{Point, geometry::px, platform::Os};
use nsh_testing::{Headless, MemoryStorage, TouchAction, TouchPointer};

fn wait(app: &mut Headless) {
    app.settle();
    app.fast_forward(Duration::from_millis(50)).ok();
    std::thread::sleep(Duration::from_millis(100));
    app.settle();
}

fn keys(app: &mut Headless, keys: &[&str]) {
    for key in keys {
        app.press_key(key).unwrap();
        wait(app);
    }
}

fn typed(app: &mut Headless, text: &str) {
    for letter in text.chars() {
        app.press_key(&letter.to_string()).unwrap();
    }
    app.settle();
}

fn press(app: &mut Headless, what: &str) {
    app.press(what).unwrap_or_else(|error| panic!("{what}: {error:?}; {:?}", app.screen().texts()));
    wait(app);
}

/// Three lines, the last of which goes back to a style by its name.
fn fill(app: &mut Headless) {
    let lines = [(1, "one"), (3, "two"), (5, "three{\\rDefault}four")];
    let lines =
        lines.map(|(from, text)| format!("Dialogue: 0,0:00:0{from}.00,0:00:0{}.00,Default,,0,0,0,,{text}\n", from + 1));
    app.set_clipboard(Some(lines.concat()));
    press(app, "Edit");
    press(app, "Paste Lines");
}

fn started(store: &Arc<MemoryStorage>) -> Headless {
    // Only so does the engine tell a list of the keys pressed in it.
    let mut app = start_on(Os::Linux, store, None);
    app.wait_for("File").unwrap();
    fill(&mut app);
    app
}

fn open(app: &mut Headless) {
    press(app, "Subtitle");
    press(app, "Styles Manager…");
    assert!(app.shows("Current script"), "{:?}", app.screen().texts());
}

/// The names in the list with this label, the chosen ones apart.
fn listed(app: &Headless, label: &str) -> (Vec<String>, String) {
    let mut nodes = vec![app.screen().accessibility(None).unwrap().unwrap()];
    while let Some(node) = nodes.pop() {
        if node.label.as_deref() == Some(label) && node.value.is_some() {
            let names = node.children.iter().filter_map(|row| row.label.clone()).collect();
            return (names, node.value.unwrap_or_default());
        }
        nodes.extend(node.children);
    }
    panic!("no list {label}");
}

fn script(app: &Headless) -> Vec<String> {
    listed(app, "Current script").0
}

/// The lines as they are in a file.
fn lines(app: &mut Headless) -> Vec<String> {
    if app.shows("Styles Manager") {
        press(app, "Close");
    }
    for item in ["Edit >> nth=0", "Select All Lines", "Edit >> nth=0", "Copy Lines"] {
        press(app, item);
    }
    app.screen().clipboard().unwrap_or_default().lines().map(str::to_owned).collect()
}

#[test]
fn a_new_style_and_one_undo() {
    let mut app = started(&storage("en"));
    open(&mut app);
    assert_eq!(script(&app), ["Default"]);
    press(&mut app, "New >> nth=1");
    assert!(app.shows("Style Editor"), "{:?}", app.screen().texts());
    // The name has the keyboard.
    keys(&mut app, &["mod+a"]);
    typed(&mut app, "sign");
    keys(&mut app, &["enter"]);
    assert!(!app.shows("Style Editor"));
    assert_eq!(listed(&app, "Current script"), (vec!["Default".to_owned(), "sign".to_owned()], "sign".to_owned()));
    keys(&mut app, &["mod+z"]);
    assert_eq!(script(&app), ["Default"]);
}

/// Opens the editor with the keyboard, which is in the script's list.
fn edit(app: &mut Headless) {
    keys(app, &["enter"]);
    assert!(app.shows("Style Editor"), "{:?}", app.screen().texts());
}

#[test]
fn another_name_goes_to_the_lines_and_their_tags() {
    let mut app = started(&storage("en"));
    let before = lines(&mut app);
    open(&mut app);
    edit(&mut app);
    keys(&mut app, &["mod+a"]);
    typed(&mut app, "talk");
    soon(&mut app, "the lines of the style", |app| app.shows("Rename it in its lines too (4)"));
    keys(&mut app, &["enter"]);
    assert_eq!(script(&app), ["talk"]);
    let after = lines(&mut app);
    assert!(after.iter().all(|line| line.contains(",talk,")), "{after:?}");
    assert!(after[2].contains("{\\rtalk}"), "{after:?}");
    keys(&mut app, &["mod+z"]);
    assert_eq!(lines(&mut app), before);
    open(&mut app);
    assert_eq!(script(&app), ["Default"]);
}

#[test]
fn escape_and_a_taken_name_change_nothing() {
    let mut app = started(&storage("en"));
    open(&mut app);
    press(&mut app, "Copy >> nth=1");
    keys(&mut app, &["enter"]);
    assert_eq!(script(&app), ["Default", "Default - Copy"]);
    edit(&mut app);
    keys(&mut app, &["mod+a"]);
    typed(&mut app, "default");
    assert!(app.shows("There is already a style with this name."));
    keys(&mut app, &["enter"]);
    assert!(app.shows("Style Editor"), "it closed with a name that is taken");
    keys(&mut app, &["escape"]);
    assert!(!app.shows("Style Editor"));
    assert_eq!(script(&app), ["Default", "Default - Copy"]);
    // The keyboard is in the list again.
    keys(&mut app, &["home", "shift+end", "delete"]);
    assert_eq!(script(&app), [""; 0]);
    keys(&mut app, &["mod+z", "mod+a", "mod+c"]);
    let rows = app.screen().clipboard().unwrap_or_default().to_owned();
    let names: Vec<_> = rows.lines().filter_map(|row| row.split([':', ',']).nth(1)).map(str::trim).collect();
    assert_eq!(names, ["Default", "Default - Copy"]);
}

#[test]
fn stored_styles_are_there_next_time() {
    let store = storage("en");
    let mut app = started(&store);
    open(&mut app);
    press(&mut app, "New Storage…");
    typed(&mut app, "anime");
    keys(&mut app, &["enter"]);
    assert_eq!(listed(&app, "Storage").0, [""; 0]);
    press(&mut app, "Copy to Storage");
    assert_eq!(listed(&app, "Storage").0, ["Default"]);
    // Again, and it asks first.
    press(&mut app, "Copy to Storage");
    assert!(app.shows("Style Name Collision"));
    keys(&mut app, &["escape"]);
    drop(app);

    let mut app = started(&store);
    open(&mut app);
    assert!(app.shows("anime"));
    assert_eq!(listed(&app, "Storage").0, ["Default"]);
    press(&mut app, "Delete >> nth=0");
    assert!(app.shows("Confirm Delete"), "{:?}", app.screen().texts());
    keys(&mut app, &["enter"]);
    assert_eq!(listed(&app, "Storage").0, [""; 0]);
}

#[test]
fn a_colour_is_typed_in_its_picker() {
    let mut app = started(&storage("en"));
    open(&mut app);
    edit(&mut app);
    press(&mut app, "label:Choose Primary Color");
    app.type_text("label:HTML", "#FF8000").unwrap();
    keys(&mut app, &["enter"]);
    assert!(app.shows("Style Editor"));
    // Escape closes the picker alone.
    keys(&mut app, &["escape"]);
    assert!(app.shows("Style Editor"));
    assert!(!app.shows("HTML"));
    press(&mut app, "OK");
    keys(&mut app, &["mod+c"]);
    let row = app.screen().clipboard().unwrap_or_default().to_owned();
    assert!(row.contains("&H000080FF"), "{row}");
}

#[test]
fn a_press_beside_the_editor_keeps_what_was_typed() {
    let mut app = started(&storage("en"));
    open(&mut app);
    edit(&mut app);
    keys(&mut app, &["mod+a"]);
    typed(&mut app, "sign");
    let corner = Point { x: px(5.0), y: px(5.0) };
    let down = TouchAction::Down { target: "id:behind-dialog".to_owned(), position: Some(corner) };
    app.touch(&[TouchPointer::new(1, vec![down, TouchAction::Up])]).unwrap();
    wait(&mut app);
    assert!(app.shows("Style Editor"));
    press(&mut app, "OK");
    assert_eq!(script(&app), ["sign"]);
}
