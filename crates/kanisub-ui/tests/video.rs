//! Opening videos and moving through them, as the user does it.

mod common;

use std::path::PathBuf;

use common::*;
use nsh_testing::Headless;

const NONE: &str = "No video is open. Open one, or time against a blank video.";
const FRAME: &str = "Number of the frame";

/// A file of the tests of `kanisub-media`.
fn sample(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../kanisub-media/tests/data").join(name)
}

fn drop(app: &mut Headless, file: &std::path::Path) {
    app.drop_files("CPS", vec![format!("file:///{}", file.display().to_string().replace('\\', "/"))]).unwrap();
}

fn with(name: &str) -> Headless {
    // SAFETY: every test sets the same, before anything reads it.
    unsafe { std::env::set_var("KANISUB_AUDIO", "nowhere") };
    let mut app = english();
    drop(&mut app, &sample(name));
    soon(&mut app, "the video", |app| !app.shows(NONE) && !app.shows(&format!("Opening {name}...")));
    app
}

fn field(app: &Headless, label: &str) -> String {
    app.screen().input_text(&format!("label:{label}")).unwrap().unwrap_or_default().to_owned()
}

fn key(app: &mut Headless, keys: &str) {
    app.press_key(keys).unwrap();
    app.settle();
}

/// Everything is known of the video: the last frame there is has this number.
fn last_frame(app: &mut Headless, number: &str) {
    app.type_text(&format!("label:{FRAME}"), "99999").unwrap();
    app.press_key("enter").unwrap();
    app.settle();
    assert_eq!(field(app, FRAME), number);
}

#[test]
fn a_video_opens_and_shows_its_frames() {
    let mut app = with("variable.mkv");
    // How many there are is known once the file is read.
    std::thread::sleep(std::time::Duration::from_millis(300));
    app.settle();
    key(&mut app, "ctrl+space");
    assert_eq!(field(&app, FRAME), "0");
    key(&mut app, "right");
    assert_eq!(field(&app, FRAME), "1");
    key(&mut app, "alt+right");
    assert_eq!(field(&app, FRAME), "11");
    choose(&mut app, &["Video", "Video Details"]);
    app.settle();
    assert!(app.shows("variable.mkv") && app.shows("Decoded by"), "{:?}", app.screen().texts());
}

#[test]
fn what_cannot_be_shown_says_why() {
    let folder = Folder::new("video");
    let broken = folder.file("broken.mkv", b"this is no video at all");
    let cut = folder.file("half.mp4", &std::fs::read(sample("h264.mp4")).unwrap()[..3000]);
    let sound = folder.file("sound.mp4", std::fs::read(sample("aac.m4a")).unwrap());
    let empty = folder.file("empty.mp4", b"");
    for file in [broken, cut, empty, sound] {
        let name = file.file_name().unwrap().to_string_lossy().into_owned();
        let app = &mut english();
        drop(app, &file);
        soon(app, "an answer", |app| !app.shows(NONE) && !app.shows(&format!("Opening {name}...")));
        assert!(app.screen().texts().iter().any(|t| t.contains(&name)), "{name}: {:?}", app.screen().texts());
    }
}

#[test]
fn a_blank_video_is_as_it_was_asked_for() {
    let mut app = english();
    open_blank_video(&mut app);
    last_frame(&mut app, "35999");
    // The picture is where the time is.
    app.type_text("label:Time of the picture", "0:00:10.00").unwrap();
    app.press_key("enter").unwrap();
    app.settle();
    assert_eq!(field(&app, FRAME), "600");
    choose(&mut app, &["Video", "Close Video"]);
    app.settle();
    assert!(app.shows(NONE));
}

#[test]
fn the_video_goes_to_the_chosen_line_until_told_not_to() {
    let mut app = english();
    open_blank_video(&mut app);
    app.set_clipboard(Some(
        "Dialogue: 0,0:00:02.00,0:00:03.00,Default,,0,0,0,,one\nDialogue: 0,0:00:05.00,0:00:06.00,Default,,0,0,0,,two\n"
            .to_owned(),
    ));
    choose(&mut app, &["Edit", "Paste lines"]);
    soon(&mut app, "the lines", |app| app.shows("two"));
    key(&mut app, "ctrl+f13");
    assert_eq!(field(&app, FRAME), "300");
    choose(&mut app, &["Video", "Go to the Selected Line Automatically"]);
    key(&mut app, "ctrl+f14");
    assert_eq!(field(&app, FRAME), "300");
}

#[test]
fn the_video_can_have_the_whole_window() {
    let mut app = english();
    open_blank_video(&mut app);
    choose(&mut app, &["Video", "Video Fills the Window (Esc to leave)"]);
    app.settle();
    assert!(!app.shows("CPS") && !app.shows("File"), "{:?}", app.screen().texts());
    key(&mut app, "escape");
    assert!(app.shows("CPS") && app.shows("File"));
}

#[test]
fn the_line_can_still_be_written_under_a_large_video() {
    let mut app = english();
    open_blank_video(&mut app);
    choose(&mut app, &["Video", "Enlarge Video"]);
    app.settle();
    let place = |of: &str| app.screen().layout(of).unwrap().unwrap();
    let (frame, text, header) = (place(FRAME), place("label:Text of the line"), place("CPS"));
    let in_order = frame.bounds.bottom() <= text.bounds.top() && text.bounds.bottom() <= header.bounds.top();
    assert!(in_order, "{frame:?} {text:?} {header:?}");
}

#[test]
fn it_plays_by_the_clock_and_goes_on_from_elsewhere() {
    let mut app = english();
    open_blank_video(&mut app);
    let frame = |app: &Headless| field(app, FRAME).parse::<i32>().unwrap();
    app.press_key("ctrl+p").unwrap();
    std::thread::sleep(std::time::Duration::from_millis(1000));
    app.catch_up();
    let now = frame(&app);
    assert!((50..200).contains(&now), "{now}");
    // Back to the first frame of the line, and on from there.
    app.press_key("ctrl+1").unwrap();
    std::thread::sleep(std::time::Duration::from_millis(200));
    app.catch_up();
    let again = frame(&app);
    assert!((1..now).contains(&again), "{again} after {now}");
    key(&mut app, "ctrl+p");
    let still = frame(&app);
    std::thread::sleep(std::time::Duration::from_millis(100));
    app.catch_up();
    assert_eq!(frame(&app), still);
}
