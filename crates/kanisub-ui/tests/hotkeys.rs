//! The list of the hotkeys as the user meets it, with the keyboard only.

mod common;

use std::sync::{Arc, Mutex, MutexGuard};

use common::*;
use kanisub_ui::platform::keys::{ask, press, promise};
use nsh_testing::{Headless, MemoryStorage};

/// The keys of the host are one for all windows of a program.
fn alone() -> MutexGuard<'static, ()> {
    static ONE: Mutex<()> = Mutex::new(());
    promise();
    let one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    ask(false);
    one
}

fn begin(values: &[(&str, &str)]) -> (Arc<MemoryStorage>, Headless) {
    let first = [("language", "en"), ("blank_video", "?dummy:60:36000:320:180:0:0:0:"), ("preferences_page", "keys")];
    let all = first.iter().chain(values).map(|(key, value)| ((*key).to_owned(), (*value).to_owned()));
    let storage = MemoryStorage::new(all.collect::<Vec<_>>());
    let mut app = start_on(nsh_core::platform::Os::Linux, &storage, None);
    app.settle();
    (storage, app)
}

fn key(app: &mut Headless, keys: &str) {
    app.press_key(keys).unwrap();
    rest(app);
}

/// A key the host tells of.
fn host(app: &mut Headless, keys: &str) -> bool {
    let is_taken = press(keys, false);
    rest(app);
    is_taken
}

fn rest(app: &mut Headless) {
    app.settle();
    // What a dialog does on Enter comes a moment later.
    std::thread::sleep(std::time::Duration::from_millis(40));
    app.settle();
}

/// The labels of what is there, and the values.
fn said(app: &Headless) -> Vec<(String, String)> {
    let mut waiting = vec![app.screen().accessibility(None).unwrap().unwrap()];
    let mut found = Vec::new();
    while let Some(mut node) = waiting.pop() {
        waiting.append(&mut node.children);
        found.push((node.label.unwrap_or_default(), node.value.unwrap_or_default()));
    }
    found
}

/// What the list says of the chosen command.
fn chosen(app: &Headless) -> String {
    said(app).into_iter().find(|(label, value)| label == "Hotkeys" && !value.is_empty()).unwrap().1
}

/// Opens the settings and goes to the first command called `words`, all by
/// the keyboard.
fn find(app: &mut Headless, words: &str) {
    key(app, "alt+o");
    app.type_text("label:Search settings", words).unwrap();
    rest(app);
    for _ in 0..12 {
        key(app, "tab");
        if !app.shows("Choose a command to give it a key.") {
            return;
        }
    }
    panic!("the list never had the keyboard");
}

fn has(app: &Headless, label: &str) -> bool {
    said(app).iter().any(|(one, _)| one == label)
}

#[test]
fn a_key_is_changed_taken_away_and_put_back_by_the_keyboard() {
    let _alone = alone();
    let (storage, mut app) = begin(&[]);
    assert!(has(&app, "New subtitles (Ctrl+N)"), "{:?}", said(&app));
    find(&mut app, "new subtitles");
    assert!(chosen(&app).starts_with("New subtitles, Ctrl+N"), "{}", chosen(&app));
    // Enter asks for a key; what is pressed does nothing else.
    key(&mut app, "enter");
    key(&mut app, "mod+j");
    assert!(app.shows("Ctrl+J"), "{:?}", app.screen().texts());
    // To the place, then to the button.
    key(&mut app, "tab");
    key(&mut app, "tab");
    key(&mut app, "enter");
    assert_eq!(chosen(&app), "New subtitles, Ctrl+J, Everywhere");
    // At once in the tooltips, behind the dialog too.
    assert!(has(&app, "New subtitles (Ctrl+J)"));
    assert!(storage.entries()["hotkeys"].contains("mod+j"));
    // Away with it.
    key(&mut app, "delete");
    assert_eq!(chosen(&app), "New subtitles, no key, Everywhere");
    assert!(has(&app, "New subtitles"));
    app.press("label:Back to the default").unwrap();
    rest(&mut app);
    assert_eq!(chosen(&app), "New subtitles, Ctrl+N, Everywhere");
    assert_eq!(storage.entries()["hotkeys"], "{}");
    key(&mut app, "escape");
    assert!(!app.shows("Close"));
}

/// Save has two keys. Without one of them it is still the chosen command.
#[test]
fn the_choice_stays_with_the_command() {
    let _alone = alone();
    let (_, mut app) = begin(&[]);
    find(&mut app, "save subtitles");
    key(&mut app, "home");
    assert_eq!(chosen(&app), "Save subtitles, Ctrl+S, Everywhere");
    key(&mut app, "delete");
    assert_eq!(chosen(&app), "Save subtitles, F2, Everywhere");
    app.press("label:Back to the default").unwrap();
    rest(&mut app);
    assert_eq!(chosen(&app), "Save subtitles, Ctrl+S, Everywhere");
}

#[test]
fn a_key_that_is_used_already_names_the_other_command() {
    let _alone = alone();
    let (_storage, mut app) = begin(&[]);
    find(&mut app, "about");
    key(&mut app, "enter");
    key(&mut app, "mod+n");
    let warning = "Ctrl+N is already used here by “New subtitles”, which would lose it.";
    assert!(app.shows(warning), "{:?}", app.screen().texts());
    // Escape takes it back, and a second one closes the dialog.
    key(&mut app, "escape");
    assert!(!app.shows(warning));
    key(&mut app, "enter");
    key(&mut app, "mod+n");
    app.press("Add").unwrap();
    rest(&mut app);
    assert!(chosen(&app).contains("Ctrl+N"), "{}", chosen(&app));
    key(&mut app, "escape");
    // It does what it is for now.
    key(&mut app, "mod+n");
    assert!(app.shows("Close"), "{:?}", app.screen().texts());
    key(&mut app, "escape");
    // All back, after a question.
    key(&mut app, "alt+o");
    app.press("Restore Default Keys").unwrap();
    app.press("Restore").unwrap();
    rest(&mut app);
    assert!(has(&app, "New subtitles (Ctrl+N)"));
}

#[test]
fn commands_are_found_by_pressing_their_key() {
    let _alone = alone();
    let (_storage, mut app) = begin(&[]);
    key(&mut app, "alt+o");
    app.press("label:Find by key").unwrap();
    rest(&mut app);
    key(&mut app, "mod+shift+d");
    assert!(app.shows("Ctrl+Shift+D") && !app.shows("Ctrl+N"), "{:?}", app.screen().texts());
    // Of the number pad too, which the host tells of.
    assert!(host(&mut app, "mod+num2"));
    assert!(app.shows("Ctrl+Num 2") && !app.shows("Ctrl+Shift+D"), "{:?}", app.screen().texts());
    app.press("label:Show all commands").unwrap();
    rest(&mut app);
    assert!(app.shows("Ctrl+N"));
}

#[test]
fn the_number_pad_and_ctrl_q_are_the_users_too() {
    let _alone = alone();
    let kept = r#"{"everywhere grid/line/next":[],"everywhere app/about":["mod+num2"],"everywhere app/exit":[]}"#;
    let (_storage, mut app) = begin(&[("hotkeys", kept)]);
    assert!(host(&mut app, "mod+num2") && app.shows("Close"), "{:?}", app.screen().texts());
    key(&mut app, "escape");
    // Nothing takes a key without a command for another one.
    assert!(host(&mut app, "mod+q") && host(&mut app, "mod+num7"));
    // Digits are typed as long as there is nothing to time to.
    assert!(!host(&mut app, "num5"));
    drop(app);
    let (_storage, mut app) = begin(&[]);
    assert!(!host(&mut app, "mod+q"));
    open_blank_video(&mut app);
    let shown = |app: &Headless| app.screen().input_text("label:Number of the frame").unwrap().map(str::to_owned);
    let before = shown(&app);
    assert!(host(&mut app, "mod+num6") && shown(&app) != before);
}
