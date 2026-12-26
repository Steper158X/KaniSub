//! The translation view: a script translated by the keyboard alone, and what
//! becomes of its original.

mod common;

use std::{
    fs,
    path::{Path, PathBuf},
    time::Duration,
};

use common::*;
use kanisub_core::Format;
use nsh_testing::Headless;

const FIELD: &str = "label:Translation of the line";

/// `count` lines with tags around and inside of their texts.
fn tagged(count: usize) -> String {
    let mut script = "[Script Info]\nScriptType: v4.00+\n\n[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\n".to_owned();
    for n in 0..count {
        let text = match n % 3 {
            0 => format!("{{\\an8}}Line {n} here"),
            1 => format!("{{\\i1}}Word {n}{{\\i0}} and more"),
            _ => format!("Plain {n}\\Nin two rows"),
        };
        script += &format!("Dialogue: 0,0:00:{:02}.00,0:00:{:02}.90,Default,,0,0,0,,{text}\n", n, n);
    }
    script
}

fn cues(count: usize) -> String {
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

/// To the translation view, with the keyboard in its field.
fn translate(app: &mut Headless) {
    app.press_key("mod+shift+5").unwrap();
    see(app, "Show each line's picture");
    // It gives its field the keyboard a moment later.
    if app.run_for(Duration::from_millis(40)).is_err() {
        std::thread::sleep(Duration::from_millis(60));
    }
    app.settle();
}

fn write(app: &mut Headless, text: &str) {
    app.type_text(FIELD, text).unwrap();
    app.settle();
}

fn key(app: &mut Headless, keys: &str) {
    app.press_key(keys).unwrap();
    app.settle();
}

fn texts(file: &Path) -> Vec<String> {
    let format = Format::of(file.to_str().unwrap()).unwrap();
    let script = format.read(&fs::read_to_string(file).unwrap()).unwrap().document;
    script.iter().map(|(_, line)| line.text.to_string()).collect()
}

fn beside(file: &Path) -> PathBuf {
    let mut path = file.as_os_str().to_owned();
    path.push(".kanisub");
    path.into()
}

/// The originals of the lines of a saved script, found as opening it does.
fn originals(file: &Path) -> Vec<String> {
    let format = Format::of(file.to_str().unwrap()).unwrap();
    let mut script = format.read(&fs::read_to_string(file).unwrap()).unwrap().document;
    let stored = kanisub_core::original::Stored::read(&fs::read_to_string(beside(file)).unwrap()).unwrap();
    stored.attach(&mut script);
    let source = script.source().unwrap();
    script.iter().map(|(_, line)| source.text(&line.origin).to_string()).collect()
}

#[test]
fn twenty_lines_of_ass_by_the_keyboard_alone() {
    let folder = Folder::new("translate-ass");
    let file = folder.file("show.ass", tagged(20));
    let before = texts(&file);
    let mut app = english();
    open(&mut app, &file, "Opened show.ass, lines: 20");
    translate(&mut app);
    see(&mut app, "Translated 0 of 20 (0%)");
    assert!(app.shows("On saving, the original is kept in show.ass.kanisub, beside the subtitles."));
    for n in 0..20 {
        // The second part of every third line comes by itself.
        for part in 0..if n % 3 == 1 { 2 } else { 1 } {
            write(&mut app, &format!("คำแปล {n}.{part}"));
            key(&mut app, "enter");
        }
    }
    see(&mut app, "Translated 20 of 20 (100%)");
    key(&mut app, "mod+s");
    see(&mut app, "Saved show.ass");

    let after = texts(&file);
    for (n, text) in after.iter().enumerate() {
        let expected = match n % 3 {
            0 => format!("{{\\an8}}คำแปล {n}.0"),
            1 => format!("{{\\i1}}คำแปล {n}.0{{\\i0}}คำแปล {n}.1"),
            _ => format!("คำแปล {n}.0"),
        };
        assert_eq!(*text, expected);
    }
    assert_eq!(originals(&file), before);
    // Nothing of it is in the subtitles.
    let saved = fs::read_to_string(&file).unwrap();
    assert!(!saved.contains("Line 0 here") && !saved.contains("KaniSub Translation"));
    drop(app);

    let mut app = english();
    open(&mut app, &file, "Opened show.ass, lines: 20");
    translate(&mut app);
    see(&mut app, "Translated 20 of 20 (100%)");
    assert!(app.shows("The original is kept in show.ass.kanisub, beside the subtitles."));
    assert!(app.shows("คำแปล 0.0") && app.shows("◦Line 0 here"), "{:?}", app.screen().texts());
}

#[test]
fn twenty_lines_of_srt_by_the_keyboard_alone() {
    let folder = Folder::new("translate-srt");
    let file = folder.file("show.srt", cues(20));
    let before = texts(&file);
    let mut app = english();
    open(&mut app, &file, "Opened show.srt, lines: 20");
    translate(&mut app);
    for n in 0..20 {
        write(&mut app, &format!("คำแปล {n}"));
        key(&mut app, "enter");
    }
    key(&mut app, "mod+s");
    see(&mut app, "Saved show.srt");
    assert_eq!(texts(&file), (0..20).map(|n| format!("คำแปล {n}")).collect::<Vec<_>>());
    assert_eq!(originals(&file), before);
    drop(app);

    let mut app = english();
    open(&mut app, &file, "Opened show.srt, lines: 20");
    translate(&mut app);
    see(&mut app, "Translated 20 of 20 (100%)");
    assert!(app.shows("Line 7 here") && app.shows("คำแปล 7"));
}

#[test]
fn the_keys_are_those_of_the_assistant() {
    let folder = Folder::new("translate-keys");
    let file = folder.file("show.ass", tagged(6));
    let mut app = english();
    open(&mut app, &file, "Opened show.ass, lines: 6");
    translate(&mut app);
    // On without a change, and back into the last part of the line before.
    key(&mut app, "pagedown");
    key(&mut app, "pagedown");
    see(&mut app, "Part 2 of 2");
    key(&mut app, "pageup");
    see(&mut app, "Part 1 of 2");
    key(&mut app, "pageup");
    see(&mut app, "Line 1 of 6, selected: 1");
    // The original's text, more of it, a break and a brace.
    key(&mut app, "insert");
    write(&mut app, "{");
    key(&mut app, "shift+enter");
    key(&mut app, "enter");
    // Accepted as it is, so it does not wait.
    see(&mut app, "Translated 1 of 6 (16%)");
    see(&mut app, "Line 2 of 6, selected: 1");
    // Emptied, it has its original back.
    write(&mut app, "x");
    key(&mut app, "backspace");
    key(&mut app, "mod+pagedown");
    see(&mut app, "Part 2 of 2");
    write(&mut app, "ข");
    key(&mut app, "f8");
    see(&mut app, "Part 2 of 2");
    key(&mut app, "mod+pagedown");
    see(&mut app, "Line 3 of 6, selected: 1");
    key(&mut app, "mod+s");
    see(&mut app, "Saved show.ass");
    assert_eq!(texts(&file)[..2], ["{\\an8}Line 0 here\\N", "{\\i1}Word 1{\\i0}ข"]);
}

#[test]
fn undo_goes_back_through_a_translation() {
    let folder = Folder::new("translate-undo");
    let file = folder.file("show.srt", cues(3));
    let mut app = english();
    open(&mut app, &file, "Opened show.srt, lines: 3");
    translate(&mut app);
    write(&mut app, "หนึ่ง");
    key(&mut app, "enter");
    write(&mut app, "สอง");
    see(&mut app, "Translated 2 of 3 (66%)");
    key(&mut app, "mod+z");
    see(&mut app, "Translated 1 of 3 (33%)");
    key(&mut app, "mod+z");
    see(&mut app, "Translated 0 of 3 (0%)");
    key(&mut app, "mod+y");
    see(&mut app, "Translated 1 of 3 (33%)");
}

/// Saved from either view the subtitles are the same, byte for byte.
#[test]
fn the_view_does_not_change_what_is_saved() {
    let folder = Folder::new("translate-same");
    for (name, script) in [("a.ass", tagged(6)), ("a.srt", cues(6))] {
        let saved = [false, true].map(|in_view| {
            let file = folder.file(name, &script);
            let _ = fs::remove_file(beside(&file));
            let mut app = english();
            open(&mut app, &file, &format!("Opened {name}, lines: 6"));
            if in_view {
                translate(&mut app);
            }
            key(&mut app, "mod+delete");
            key(&mut app, "mod+s");
            see(&mut app, &format!("Saved {name}"));
            assert_eq!(beside(&file).exists(), in_view);
            fs::read(&file).unwrap()
        });
        assert_eq!(saved[0], saved[1]);
    }
}

#[test]
fn under_another_name_the_original_goes_along() {
    let folder = Folder::new("translate-name");
    let file = folder.file("show.srt", cues(3));
    let mut app = english();
    open(&mut app, &file, "Opened show.srt, lines: 3");
    translate(&mut app);
    write(&mut app, "หนึ่ง");
    let other = folder.0.join("ไทย.ass");
    app.on_save_dialog(Some(other.clone())).unwrap();
    key(&mut app, "mod+shift+s");
    see(&mut app, "Saved ไทย.ass");
    assert_eq!(originals(&other), ["Line 0 here", "Line 1 here", "Line 2 here"]);
    assert!(!beside(&file).exists());
    assert_eq!(fs::read_to_string(&file).unwrap(), cues(3));
    see(&mut app, "The original is kept in ไทย.ass.kanisub, beside the subtitles.");
}

#[test]
fn a_changed_missing_or_broken_store_holds_up_nothing() {
    let folder = Folder::new("translate-broken");
    let file = folder.file("show.srt", cues(3));
    let mut app = english_without_tabs();
    open(&mut app, &file, "Opened show.srt, lines: 3");
    translate(&mut app);
    write(&mut app, "หนึ่ง");
    key(&mut app, "mod+s");
    see(&mut app, "Saved show.srt");
    let (saved, stored) = (fs::read_to_string(&file).unwrap(), fs::read(beside(&file)).unwrap());

    // Another program changed a text and took out a line.
    fs::write(&file, saved.replace("หนึ่ง", "ศูนย์").replace("Line 1 here", "กลาง")).unwrap();
    open(&mut app, &file, "Opened show.srt, lines: 3");
    assert_eq!(originals(&file), ["Line 0 here", "Line 1 here", "Line 2 here"]);

    for broken in [&stored[..stored.len() - 30], b"", b"\xff\x00nonsense"] {
        fs::write(beside(&file), broken).unwrap();
        open(&mut app, &file, "Opened show.srt. Part of its original could not be read; what was found is shown.");
        key(&mut app, "mod+s");
        see(&mut app, "Saved show.srt");
        assert_eq!(texts(&file).len(), 3);
    }
    fs::remove_file(beside(&file)).unwrap();
    open(&mut app, &file, "Opened show.srt, lines: 3");
    // Where it cannot be written the subtitles are saved all the same.
    fs::remove_file(beside(&file)).ok();
    fs::create_dir(beside(&file)).unwrap();
    write(&mut app, "ใหม่");
    key(&mut app, "mod+s");
    soon(&mut app, "the warning", |app| {
        app.screen().texts().iter().any(|text| text.starts_with("The subtitles are saved, but not the original:"))
    });
    assert!(texts(&file).contains(&"ใหม่".to_owned()));
}

#[test]
fn a_second_file_is_the_original_by_its_times() {
    let folder = Folder::new("translate-second");
    let file = folder.file("thai.srt", cues(3).replace("Line", "แปลแล้ว"));
    let english_file = folder.file("english.srt", cues(2));
    let mut app = english();
    open(&mut app, &file, "Opened thai.srt, lines: 3");
    translate(&mut app);
    app.on_open_dialog(vec![english_file]).unwrap();
    choose(&mut app, &["Tools", "Original", "Take the Original from Another File…"]);
    see(&mut app, "Lines that found their original: 2 of 3");
    see(&mut app, "Line 1 here");
    key(&mut app, "mod+s");
    see(&mut app, "Saved thai.srt");
    assert_eq!(originals(&file), ["Line 0 here", "Line 1 here", ""]);
    // Undone, it is the original it had.
    key(&mut app, "mod+z");
    assert!(!app.shows("Line 1 here"));
}

#[test]
fn a_finished_translation_leaves_only_the_subtitles() {
    let folder = Folder::new("translate-finish");
    let file = folder.file("show.srt", cues(3));
    let mut app = english();
    open(&mut app, &file, "Opened show.srt, lines: 3");
    translate(&mut app);
    write(&mut app, "หนึ่ง");
    key(&mut app, "mod+s");
    see(&mut app, "Saved show.srt");
    choose(&mut app, &["Tools", "Finish the Translation…"]);
    see(&mut app, "Lines not translated yet: 2");
    app.press("Cancel").unwrap();
    app.settle();
    assert!(beside(&file).exists());
    choose(&mut app, &["Tools", "Finish the Translation…", "Finish"]);
    see(&mut app, "The translation is finished");
    assert!(!beside(&file).exists());
    key(&mut app, "mod+s");
    see(&mut app, "Saved show.srt");
    assert!(!beside(&file).exists());
}

/// Translated, and lines of it split, joined, moved, copied and deleted, it is
/// all there again after a crash.
#[test]
fn the_original_comes_back_with_a_recovery_copy() {
    let (scripts, data, next) = (Folder::new("tr-crash"), Folder::new("tr-crash-data"), Folder::new("tr-crash-next"));
    let file = scripts.file("show.srt", cues(5));
    let mut app = start_in(&storage("en"), Some(&data.0));
    see(&mut app, "File");
    open(&mut app, &file, "Opened show.srt, lines: 5");
    translate(&mut app);
    write(&mut app, "หนึ่ง");
    key(&mut app, "alt+down");
    key(&mut app, "mod+delete");
    app.fast_forward(Duration::from_secs(51)).unwrap();
    let recovery = data.0.join("recovery");
    let copies = |ending: &str| {
        let files = fs::read_dir(&recovery).unwrap().map(|file| file.unwrap().path());
        files.filter(|file| file.to_str().unwrap().ends_with(ending)).collect::<Vec<_>>()
    };
    soon(&mut app, "the copy", |_| copies(".AUTOSAVE.ass").len() == 1 && copies("-part").is_empty());
    assert_eq!(copies(".AUTOSAVE.ass.kanisub").len(), 1);
    app.run_for(Duration::from_millis(50)).unwrap();
    soon(&mut app, "the session", |_| {
        copies(".session").iter().any(|file| fs::read_to_string(file).unwrap().contains("AUTOSAVE"))
    });
    fs::create_dir_all(next.0.join("recovery")).unwrap();
    for file in copies("").into_iter().filter(|file| !file.to_str().unwrap().ends_with(".lock")) {
        fs::copy(&file, next.0.join("recovery").join(file.file_name().unwrap())).unwrap();
    }
    drop(app);

    let mut app = start_in(&storage("en"), Some(&next.0));
    see(&mut app, "Restore Unsaved Work?");
    app.press("Restore").unwrap();
    see(&mut app, "Restored show.srt, lines: 4. It is not saved yet.");
    translate(&mut app);
    see(&mut app, "Line 1 here");
    let other = scripts.0.join("other.srt");
    app.on_save_dialog(Some(other.clone())).unwrap();
    key(&mut app, "mod+s");
    see(&mut app, "Saved other.srt");
    assert_eq!(originals(&other), ["Line 1 here", "Line 2 here", "Line 3 here", "Line 4 here"]);
}

#[test]
fn copied_lines_keep_their_original() {
    let folder = Folder::new("translate-copy");
    let file = folder.file("show.srt", cues(2));
    let mut app = english();
    open(&mut app, &file, "Opened show.srt, lines: 2");
    translate(&mut app);
    write(&mut app, "หนึ่ง");
    choose(&mut app, &["Edit", "Copy Lines"]);
    choose(&mut app, &["Edit", "Paste Lines"]);
    app.settle();
    key(&mut app, "mod+s");
    see(&mut app, "Saved show.srt");
    assert_eq!(originals(&file), ["Line 0 here", "Line 0 here", "Line 1 here"]);
}
