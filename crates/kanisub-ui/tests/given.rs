//! Files opened elsewhere, which another KaniSub gives to this one.

mod common;

use std::path::PathBuf;

use common::{programs::*, *};
use kanisub_ui::platform::{
    given::{Host, give, host_with},
    programs::Windows,
};
use nsh_testing::{Headless, MemoryStorage};

/// Gives files as one that was started for them does, while the window goes on.
fn given(app: &mut Headless, files: Vec<PathBuf>) -> bool {
    let giving = std::thread::spawn(move || {
        let mut windows = Windows::new();
        find(&mut windows);
        give(windows, &files, "", |_| {})
    });
    while !giving.is_finished() {
        app.settle();
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    giving.join().unwrap()
}

fn line(text: &str) -> String {
    format!("1\n00:00:01,000 --> 00:00:02,000\n{text}\n\n")
}

#[test]
fn a_file_opened_elsewhere_comes_into_a_tab() {
    let _turn = turn();
    host_with(Host { listen, is_ready: || {}, come_forward: |_| true });
    let folder = Folder::new("given");
    let files: Vec<_> = ["red", "green", "blue"].map(|text| folder.file(&format!("{text}.srt"), line(text))).into();
    let mut app = english();
    // The empty script gives way to the first, as to any.
    assert!(given(&mut app, vec![files[0].clone()]));
    see(&mut app, "Opened red.srt, lines: 1");
    assert!(!app.shows("red.srt"), "one file has no row");
    assert!(given(&mut app, files[1..].to_vec()));
    see(&mut app, "Opened green.srt, lines: 1");
    soon(&mut app, "three tabs", |app| files.iter().all(|file| app.shows(file.file_name().unwrap().to_str().unwrap())));
    // One that is there is shown.
    assert!(given(&mut app, vec![files[0].clone()]));
    see(&mut app, "red.srt is open already");
    assert_eq!(grid(&app, &["red", "green", "blue"]), ["red"]);
    // Who has files in windows of their own gets none.
    key(&mut app, "alt+o");
    app.press("Interface").unwrap();
    app.settle();
    assert_eq!(DOORS.lock().unwrap().len(), 1);
    drop(app);

    let kept = [("language", "en"), ("open_in", "windows")].map(|(key, value)| (key.to_owned(), value.to_owned()));
    DOORS.lock().unwrap().clear();
    let mut app = start(&MemoryStorage::new(kept));
    app.wait_for("File").unwrap();
    assert!(DOORS.lock().unwrap().is_empty());
    assert!(!given(&mut app, vec![files[0].clone()]));
}
