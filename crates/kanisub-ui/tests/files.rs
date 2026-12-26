//! Opening and saving files through the interface.

mod common;

use std::path::Path;

use common::*;
use nsh_testing::Headless;

/// Two cues of a Thai SRT file.
const THAI: &str =
    "1\r\n00:00:01,000 --> 00:00:02,000\r\nน้ำใจที่ให้กัน\r\n\r\n2\r\n00:00:03,000 --> 00:00:04,000\r\nไม่เคยหมดไป\r\n";

fn windows_874(text: &str) -> Vec<u8> {
    let thai = |c: char| if c.is_ascii() { c as u8 } else { (c as u32 - 0x0E00 + 0xA0) as u8 };
    text.chars().map(thai).collect()
}

fn open(app: &mut Headless, file: &Path) {
    app.on_open_dialog(vec![file.to_owned()]).unwrap();
    app.press_key("mod+o").unwrap();
}

fn uri(file: &Path) -> String {
    format!("file:///{}", file.to_str().unwrap().replace('\\', "/"))
}

/// Makes a change that is not saved.
fn change(app: &mut Headless) {
    app.press_key("mod+delete").unwrap();
    app.settle();
}

#[test]
fn a_file_in_another_charset_opens_and_reopens() {
    let folder = Folder::new("charset");
    let file = folder.file("thai.srt", windows_874(THAI));
    let mut app = english();
    open(&mut app, &file);
    // Two rows so short leave some doubt.
    app.wait_for("Which Charset?").unwrap();
    app.settle();
    app.press_key("enter").unwrap();
    app.wait_for("Opened thai.srt (windows-874), lines: 2").unwrap();

    // Read as something else, all of it is wrong, and can be put right.
    choose(&mut app, &["File", "Reopen with Another Charset…"]);
    app.wait_for("Which Charset?").unwrap();
    app.press("windows-874").unwrap();
    app.press("Open").unwrap();
    app.wait_for("Opened thai.srt (windows-874), lines: 2").unwrap();
    assert_eq!(grid(&app, &["น้ำใจที่ให้กัน", "ไม่เคยหมดไป"]).len(), 2);

    // It is saved as UTF-8, whole.
    change(&mut app);
    app.press_key("mod+s").unwrap();
    app.wait_for("Saved thai.srt").unwrap();
    let saved = std::fs::read_to_string(&file).unwrap();
    assert!(saved.contains("ไม่เคยหมดไป") && !saved.contains("น้ำใจ"), "{saved}");
    assert_eq!(std::fs::read_dir(&folder.0).unwrap().count(), 1, "nothing is left beside it");
}

#[test]
fn a_format_that_loses_something_asks_first() {
    let folder = Folder::new("losses");
    let script = "[Script Info]\n[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\n\
        Dialogue: 3,0:00:01.00,0:00:02.00,Default,Somchai,0,0,0,,{\\pos(1,2)}one\n";
    let file = folder.file("one.ass", script);
    let (srt, kept) = (folder.0.join("one.srt"), folder.0.join("kept.ass"));
    let mut app = english();
    open(&mut app, &file);
    app.wait_for("Opened one.ass, lines: 1").unwrap();

    app.on_save_dialog(Some(srt.clone())).unwrap();
    app.press_key("mod+shift+s").unwrap();
    app.wait_for("Not Everything Fits in This Format").unwrap();
    for lost in ["Override tags", "Actors", "Layers"] {
        assert!(app.shows(lost), "{lost}");
    }
    app.press("Cancel").unwrap();
    app.settle();
    assert!(!srt.exists());

    // Kept as ASS after all: it asks where.
    app.press_key("mod+shift+s").unwrap();
    app.wait_for("Not Everything Fits in This Format").unwrap();
    app.on_save_dialog(Some(kept.clone())).unwrap();
    app.press("Save as ASS").unwrap();
    app.wait_for("Saved kept.ass").unwrap();
    assert!(!srt.exists());
    assert!(std::fs::read_to_string(&kept).unwrap().contains("Dialogue: 3,0:00:01.00,0:00:02.00,Default,Somchai"));

    // Agreed to, it does not ask again for the same.
    app.on_save_dialog(Some(srt.clone())).unwrap();
    app.press_key("mod+shift+s").unwrap();
    app.wait_for("Not Everything Fits in This Format").unwrap();
    app.press("Save Without These").unwrap();
    app.wait_for("Saved one.srt").unwrap();
    app.press_key("alt+up").unwrap();
    app.press_key("insert").unwrap();
    app.press_key("mod+z").unwrap();
    app.press_key("f2").unwrap();
    app.settle();
    assert!(!app.shows("Not Everything Fits in This Format"));
    assert!(std::fs::read_to_string(&srt).unwrap().contains("one"));
}

#[test]
fn a_plain_text_is_imported_as_the_user_says() {
    let folder = Folder::new("text");
    let file = folder.file("talk.txt", "Malee: hello\n# a note\n\nbye\n");
    let mut app = english();
    open(&mut app, &file);
    app.wait_for("Import Plain Text").unwrap();
    app.press("Cancel").unwrap();
    app.settle();
    assert!(!app.shows("hello"));

    open(&mut app, &file);
    app.wait_for("Import Plain Text").unwrap();
    app.press("Import").unwrap();
    app.wait_for("Opened talk.txt, lines: 3").unwrap();
    assert_eq!(grid(&app, &["hello", "a note", "bye", "Malee"]).len(), 5);
}

#[test]
fn nothing_replaces_unsaved_changes_without_asking() {
    let folder = Folder::new("asking");
    let first = folder.file("first.srt", THAI);
    let second = folder.file("second.srt", THAI.replace("น้ำใจที่ให้กัน", "second"));
    let mut app = english_without_tabs();
    open(&mut app, &second);
    app.wait_for("Opened second.srt, lines: 2").unwrap();
    app.drop_files("CPS", vec![uri(&first)]).unwrap();
    app.wait_for("Opened first.srt, lines: 2").unwrap();
    change(&mut app);

    let asks = |app: &mut Headless, what: &str| {
        app.wait_for("Unsaved Changes").unwrap_or_else(|e| panic!("{what}: {e}"));
        app.press_key("escape").unwrap();
        app.settle();
        assert!(!app.shows("Unsaved Changes"), "{what}");
        assert_eq!(grid(app, &["ไม่เคยหมดไป", "second"]), ["ไม่เคยหมดไป"], "{what}");
    };
    app.press_key("mod+n").unwrap();
    asks(&mut app, "new");
    app.press_key("mod+o").unwrap();
    asks(&mut app, "open");
    app.drop_files("CPS", vec![uri(&second)]).unwrap();
    asks(&mut app, "drop");
    // The middle of a long path is left out, and the folder of temporary files
    // is deep on some machines.
    let choose_recent = |app: &mut Headless| {
        choose(app, &["File", "Recent Files"]);
        let shown = app.screen().texts().into_iter().rfind(|text| text.ends_with("second.srt")).unwrap().to_string();
        app.press(&shown).unwrap();
    };
    choose_recent(&mut app);
    asks(&mut app, "recent");
    choose(&mut app, &["File", "Reopen with Another Charset…"]);
    asks(&mut app, "reopen");
    app.press_window_close("main").unwrap();
    asks(&mut app, "close");
    app.quit_request().unwrap();
    asks(&mut app, "quit");
    assert!(!app.quit());

    // Let go of, they are gone and the file is as it was.
    choose_recent(&mut app);
    app.press("Do Not Save").unwrap();
    app.wait_for("Opened second.srt, lines: 2").unwrap();
    assert_eq!(std::fs::read_to_string(&first).unwrap(), THAI);

    // Undone, there is nothing to ask about.
    change(&mut app);
    app.press_key("mod+z").unwrap();
    app.press_key("mod+n").unwrap();
    app.wait_for("New subtitles, lines: 1").unwrap();
}

#[test]
fn enter_on_a_button_presses_that_button() {
    let folder = Folder::new("enter");
    let file = folder.file("first.srt", THAI);
    let mut app = english_without_tabs();
    open(&mut app, &file);
    app.wait_for("Opened first.srt, lines: 2").unwrap();
    change(&mut app);
    app.press_key("mod+n").unwrap();
    app.wait_for("Unsaved Changes").unwrap();
    // From "Save Subtitles", which has the keyboard at first.
    app.press_key("tab").unwrap();
    app.press_key("tab").unwrap();
    app.press_key("enter").unwrap();
    app.settle();
    assert!(!app.shows("Unsaved Changes") && app.shows("ไม่เคยหมดไป"));
    assert_eq!(std::fs::read_to_string(&file).unwrap(), THAI);
}

#[test]
fn what_is_no_script_is_told_apart() {
    let folder = Folder::new("others");
    let mut app = english();
    let film = folder.file("film.zip", [0x1A, 0x45, 0xDF, 0xA3, 0, 0, 0, 1]);
    app.drop_files("CPS", vec![uri(&film)]).unwrap();
    app.wait_for("film.zip is not a text file").unwrap();
    let broken = folder.file("broken.srt", "no cues here");
    open(&mut app, &broken);
    app.wait_for("broken.srt has no subtitles KaniSub can read").unwrap();
    // Contents tell what the name does not.
    let unnamed = folder.file("cues.old", THAI);
    app.drop_files("CPS", vec![uri(&unnamed)]).unwrap();
    app.wait_for("Opened cues.old, lines: 2").unwrap();
}
