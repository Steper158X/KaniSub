//! The script's properties as the user changes them.

mod common;

use std::path::{Path, PathBuf};

use common::*;
use nsh_core::platform::Os;
use nsh_testing::Headless;

const FILE: &str = "\u{feff}[Script Info]\r\n; a remark\r\ntitle:  Two  words \r\nX-Own: 1\r\n\
    ScaledBorderAndShadow: Yes\r\nPlayResX: 640\r\nPlayResY: 480\r\n\r\n\
    [Events]\r\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\r\n\
    Dialogue: 0,0:00:01.00,0:00:02.00,Default,,0,0,0,,one line\r\n";

fn open(folder: &Folder) -> (Headless, PathBuf) {
    // SAFETY: every test sets the same, before anything reads it.
    unsafe { std::env::set_var("KANISUB_AUDIO", "nowhere") };
    let file = folder.file("a.ass", FILE);
    let mut app = start_on(Os::Linux, &storage("en"), None);
    app.wait_for("File").unwrap();
    drop(&mut app, &file);
    soon(&mut app, "the script", |app| app.shows("one line"));
    (app, file)
}

fn drop(app: &mut Headless, file: &Path) {
    app.drop_files("CPS", vec![format!("file:///{}", file.display().to_string().replace('\\', "/"))]).unwrap();
}

fn key(app: &mut Headless, keys: &str) {
    app.press_key(keys).unwrap();
    app.settle();
    // What a dialog does on Enter comes a moment later.
    std::thread::sleep(std::time::Duration::from_millis(40));
    app.settle();
}

fn field(app: &Headless, label: &str) -> String {
    app.screen().input_text(&format!("label:{label}")).unwrap().unwrap_or_default().to_owned()
}

fn ask(app: &mut Headless) {
    choose(app, &["File", "Script Properties…"]);
    app.settle();
    assert!(app.shows("Synch point"), "{:?}", app.screen().texts());
}

fn save(app: &mut Headless, file: &Path, wanted: &str) {
    key(app, "ctrl+s");
    soon(app, wanted, |_| std::fs::read_to_string(file).is_ok_and(|text| text.contains(wanted)));
}

#[test]
fn a_look_changes_nothing() {
    let folder = Folder::new("properties-look");
    let (mut app, file) = open(&folder);
    ask(&mut app);
    assert_eq!([field(&app, "Title"), field(&app, "Script width")], ["Two  words", "640"]);
    key(&mut app, "enter");
    assert!(!app.shows("Synch point"));
    // Nor does a list that is closed take Enter for itself.
    ask(&mut app);
    app.press("label:Wrap style").unwrap();
    app.settle();
    key(&mut app, "escape");
    assert!(app.shows("Synch point"));
    key(&mut app, "enter");
    assert!(!app.shows("Synch point"));
    // Nothing to undo, and what is saved is what was opened.
    app.press("Edit").unwrap();
    assert!(app.press("Undo").unwrap_err().to_string().contains("is disabled"));
    std::fs::remove_file(&file).unwrap();
    key(&mut app, "escape");
    save(&mut app, &file, "one line");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), FILE);
}

#[test]
fn all_of_it_is_one_step_and_the_rest_stays() {
    let folder = Folder::new("properties-step");
    let (mut app, file) = open(&folder);
    ask(&mut app);
    app.type_text("label:Title", "เรื่องใหม่").unwrap();
    app.type_text("label:Update details", "all").unwrap();
    app.type_text("label:Script width", "1920").unwrap();
    app.type_text("label:Script height", "wide").unwrap();
    app.press("label:Wrap style").unwrap();
    app.settle();
    app.press("2: No wrapping, both \\n and \\N break").unwrap();
    app.settle();
    app.press("label:Collisions").unwrap();
    app.settle();
    app.press("Reverse: earlier lines move away").unwrap();
    app.settle();
    app.press("Scale border and shadow with the resolution").unwrap();
    app.settle();
    assert_eq!(field(&app, "Script height"), "480", "no number, no size");
    app.press("OK").unwrap();
    app.settle();
    let wanted = FILE
        .replace("title:  Two  words ", "Title: เรื่องใหม่")
        .replace("Shadow: Yes", "Shadow: no")
        .replace("PlayResX: 640", "PlayResX: 1920")
        .replace("480\r\n", "480\r\nUpdate Details: all\r\nWrapStyle: 2\r\nCollisions: Reverse\r\n");
    save(&mut app, &file, "Reverse");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), wanted);
    key(&mut app, "ctrl+z");
    save(&mut app, &file, "words");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), FILE);
}

#[test]
fn sizes_and_colours_come_from_the_video() {
    let folder = Folder::new("properties-video");
    let (mut app, file) = open(&folder);
    ask(&mut app);
    let refused = app.press("label:Script Resolution from Video").unwrap_err().to_string();
    assert!(refused.contains("is disabled"), "there is no video: {refused}");
    key(&mut app, "escape");
    assert!(!app.shows("Synch point"));
    drop(&mut app, &Path::new(env!("CARGO_MANIFEST_DIR")).join("../kanisub-media/tests/data/h264.mp4"));
    soon(&mut app, "the video", |app| {
        let screen = app.screen();
        !screen.texts().iter().any(|text| text.starts_with("No video is open") || text.starts_with("Opening "))
    });
    ask(&mut app);
    for name in ["Script Resolution", "Layout Resolution", "YCbCr Matrix"] {
        app.press(&format!("label:{name} from Video")).unwrap();
        app.settle();
    }
    let size = [field(&app, "Script width"), field(&app, "Script height")];
    assert_ne!(size, ["640", "480"]);
    assert_eq!([field(&app, "Layout width"), field(&app, "Layout height")], size);
    app.press("OK").unwrap();
    app.settle();
    save(&mut app, &file, "YCbCr Matrix: TV.");
    let text = std::fs::read_to_string(&file).unwrap();
    let [width, height] = size;
    for row in [
        format!("PlayResX: {width}\r\nPlayResY: {height}\r\n"),
        format!("LayoutResX: {width}\r\nLayoutResY: {height}\r\n"),
    ] {
        assert!(text.contains(&row), "{text}");
    }
}
