//! What a script belongs with, and going by the scenes of a video.

mod common;

use std::path::{Path, PathBuf};

use common::*;
use nsh_testing::Headless;

const FRAME: &str = "Number of the frame";
const TITLE: &str = "Files of This Script";
const NO_VIDEO: &str = "No video is open. Open one, or time against a blank video.";
const EVENTS: &str = "[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\n";

fn sample(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../kanisub-media/tests/data").join(name)
}

fn drop(app: &mut Headless, files: &[&Path]) {
    let url = |file: &&Path| format!("file:///{}", file.display().to_string().replace('\\', "/"));
    app.drop_files("CPS", files.iter().map(url).collect::<Vec<_>>()).unwrap();
}

fn field(app: &Headless, label: &str) -> String {
    app.screen().input_text(&format!("label:{label}")).unwrap().unwrap_or_default().to_owned()
}

fn key(app: &mut Headless, keys: &str) {
    app.press_key(keys).unwrap();
    app.settle();
}

fn go_to(app: &mut Headless, frame: u32) {
    app.type_text(&format!("label:{FRAME}"), &frame.to_string()).unwrap();
    key(app, "enter");
}

fn times(app: &Headless) -> (String, String) {
    (field(app, "Start"), field(app, "End"))
}

/// A folder with a video and a script that has these rows about its files.
fn project(name: &str, rows: &str, info: &str) -> (Folder, PathBuf) {
    // SAFETY: every test sets the same, before anything reads it.
    unsafe { std::env::set_var("KANISUB_AUDIO", "nowhere") };
    let folder = Folder::new(name);
    folder.file("ep 1.mkv", std::fs::read(sample("variable.mkv")).unwrap());
    let text = format!(
        "[Script Info]\nScriptType: v4.00+\n{info}\n[Aegisub Project Garbage]\n{rows}\n{EVENTS}\
         Dialogue: 0,0:00:00.10,0:00:00.40,Default,,0,0,0,,one\n"
    );
    let script = folder.file("ep 1.ass", text);
    (folder, script)
}

#[test]
fn a_project_opens_with_one_question() {
    let (_folder, script) = project(
        "linked",
        "Audio File: ep 1.mkv\nVideo File: ep 1.mkv\nTimecodes File: gone.txt\nVideo Position: 7\n",
        "PlayResX: 320\nPlayResY: 180\n",
    );
    let mut app = english();
    drop(&mut app, &[&script]);
    soon(&mut app, "the question", |app| app.shows(TITLE));
    let said = app.screen().texts().join("\n");
    assert!(said.contains("ep 1.mkv") && said.contains("gone.txt"), "{said}");
    // The video brings its sound: only the menu has that word.
    assert_eq!(said.lines().filter(|text| *text == "Audio").count(), 1, "{said}");
    app.press("Open").unwrap();
    soon(&mut app, "the frame", |app| field(app, FRAME) == "7");
    assert!(!app.shows(TITLE) && app.shows("Files of this script that were not found: gone.txt"));

    go_to(&mut app, 9);
    key(&mut app, "ctrl+s");
    soon(&mut app, "the file", |app| app.shows("Saved ep 1.ass"));
    let saved = std::fs::read_to_string(&script).unwrap();
    for row in ["Video File: ep 1.mkv\n", "Audio File: ep 1.mkv\n", "Video Position: 9\n"] {
        assert!(saved.replace('\r', "").contains(row), "{row} in {saved}");
    }
    assert!(!saved.contains("gone.txt"), "{saved}");
}

#[test]
fn what_opens_unasked_leaves_the_window_as_the_file_was_left() {
    let (folder, script) = project("left", "Video File: ep 1.mkv\n", "PlayResX: 320\nPlayResY: 180\n");
    let other = folder.file("ep 2.ass", format!("[Script Info]\n\n{EVENTS}"));
    let has_panel = |app: &Headless| app.screen().layout("label:Position in the video").unwrap().is_some();
    let mut app = english_without_tabs();
    key(&mut app, "mod+shift+1");
    drop(&mut app, &[&script]);
    soon(&mut app, "the question", |app| app.shows(TITLE));
    app.press("Do this every time").unwrap();
    app.press("Open").unwrap();
    // It is open once its size can be compared.
    soon(&mut app, "the video", |app| has_panel(app) && app.shows("Leave It"));
    key(&mut app, "mod+shift+1");
    drop(&mut app, &[&other]);
    soon(&mut app, "the other", |app| app.shows("Opened ep 2.ass, lines: 1"));
    choose(&mut app, &["Video", "Close Video"]);
    app.settle();
    drop(&mut app, &[&script]);
    soon(&mut app, "the script", |app| app.shows("one"));
    std::thread::sleep(std::time::Duration::from_millis(500));
    app.settle();
    assert!(!has_panel(&app));
    // It is open all the same.
    key(&mut app, "mod+shift+2");
    soon(&mut app, "the video", |app| app.shows("Leave It"));
    assert!(has_panel(&app) && !app.shows(NO_VIDEO));
}

#[test]
fn a_script_keeps_what_it_names_when_nothing_was_opened() {
    let (_folder, script) = project("kept", "Video File: ep 1.mkv\nKeyframes File: k.txt\n", "");
    let before = std::fs::read_to_string(&script).unwrap();
    let mut app = english_without_tabs();
    drop(&mut app, &[&script]);
    soon(&mut app, "the question", |app| app.shows(TITLE));
    app.press("Do this every time").unwrap();
    app.press("Not Now").unwrap();
    app.settle();
    key(&mut app, "ctrl+s");
    soon(&mut app, "the file", |app| app.shows("Saved ep 1.ass"));
    assert_eq!(std::fs::read_to_string(&script).unwrap().trim_start_matches('\u{feff}'), before);
    // It was to be so every time.
    drop(&mut app, &[&script]);
    soon(&mut app, "the script", |app| app.shows("Opened ep 1.ass, lines: 1"));
    std::thread::sleep(std::time::Duration::from_millis(200));
    app.settle();
    assert!(!app.shows(TITLE));
}

#[test]
fn a_video_beside_the_script_asks_nothing_and_belongs_to_it() {
    let (folder, script) = project("beside", "Video File: other.mkv\n", "");
    let mut app = english();
    drop(&mut app, &[&folder.0.join("ep 1.mkv"), &script]);
    has_video(&mut app);
    std::thread::sleep(std::time::Duration::from_millis(300));
    app.settle();
    assert!(!app.shows(TITLE));
    key(&mut app, "ctrl+s");
    soon(&mut app, "the file", |app| app.shows("Saved ep 1.ass"));
    assert!(std::fs::read_to_string(&script).unwrap().contains("Video File: ep 1.mkv"));

    // Another script has nothing to do with that video.
    let other = folder.file("ep 2.ass", format!("[Script Info]\n\n{EVENTS}"));
    drop(&mut app, &[&other]);
    soon(&mut app, "the other", |app| app.shows("ep 2.ass – KaniSub") || app.shows("Opened ep 2.ass, lines: 1"));
    key(&mut app, "ctrl+s");
    soon(&mut app, "the file", |app| app.shows("Saved ep 2.ass"));
    assert!(!std::fs::read_to_string(&other).unwrap().contains("Video File"));
}

#[test]
fn lines_snap_to_frames_and_scenes_of_a_video_without_a_steady_rate() {
    let (folder, _) = project("scenes", "", "");
    let mut app = english();
    let times_file = folder.file("times.txt", "# timecode format v2\n0\n40\n100\n200\n300\n450\n500\n700\n900\n1000\n");
    let keys_file = folder.file("keys.txt", "# keyframe format v1\nfps 0\n0\n3\n6\n");
    drop(&mut app, &[&folder.0.join("ep 1.mkv")]);
    soon(&mut app, "the video", is_video_open);
    std::thread::sleep(std::time::Duration::from_millis(300));
    drop(&mut app, &[&times_file]);
    soon(&mut app, "the times", |app| app.screen().texts().iter().any(|t| t.contains("those of times.txt")));
    drop(&mut app, &[&keys_file]);
    soon(&mut app, "the keyframes", |app| app.shows("Keyframes are those of keys.txt: 3"));

    // Frame 4 is from 300 to 450 ms; its scene is frames 3 to 5. Lines start
    // and end halfway between the times of two frames.
    go_to(&mut app, 4);
    assert_eq!(field(&app, "Time of the picture"), "0:00:00.30");
    key(&mut app, "ctrl+3");
    key(&mut app, "ctrl+4");
    assert_eq!(times(&app), ("0:00:00.25".to_owned(), "0:00:00.38".to_owned()));
    key(&mut app, "ctrl+5");
    assert_eq!(times(&app), ("0:00:00.15".to_owned(), "0:00:00.48".to_owned()));

    // From key to key, with the keyboard at the slider.
    key(&mut app, "ctrl+space");
    let mut to = |keys: &str| {
        key(&mut app, keys);
        field(&app, FRAME)
    };
    let last = [to("shift+right"), to("shift+left"), to("shift+left"), to("shift+left")];
    assert_eq!(last, ["6", "3", "0", "0"]);
    choose(&mut app, &["Video", "Close Keyframes"]);
    choose(&mut app, &["Video", "Close Timecodes File"]);
    app.settle();
    go_to(&mut app, 4);
    assert_ne!(field(&app, "Time of the picture"), "0:00:00.30");
}

#[test]
fn the_lines_on_the_picture_are_selected() {
    let mut app = english();
    open_blank_video(&mut app);
    let line = |from: u32, until: u32, text: &str| {
        format!("Dialogue: 0,0:00:0{from}.00,0:00:0{until}.00,Default,,0,0,0,,{text}\n")
    };
    app.set_clipboard(Some([line(1, 3, "a"), line(4, 5, "b"), line(2, 6, "c"), line(3, 4, "d")].concat()));
    choose(&mut app, &["Edit", "Paste Lines"]);
    soon(&mut app, "the lines", |app| app.shows("d"));
    app.type_text("label:Time of the picture", "0:00:03.50").unwrap();
    key(&mut app, "enter");
    choose(&mut app, &["Edit", "Select Visible Lines"]);
    app.settle();
    // An empty first line is there from 0 to 5 s.
    assert!(app.screen().texts().iter().any(|t| t.ends_with("selected: 3")), "{:?}", app.screen().texts());
    assert_eq!(field(&app, "Time of the picture"), "0:00:03.50");
}

#[test]
fn a_script_for_another_shape_can_be_mended() {
    let (folder, script) = project("shape", "", "PlayResX: 640\nPlayResY: 480\n");
    let mut app = english();
    drop(&mut app, &[&folder.0.join("ep 1.mkv"), &script]);
    let says = |app: &Headless| app.screen().texts().iter().any(|t| t.starts_with("The script is for 640 × 480"));
    soon(&mut app, "the notice", says);
    let button = app.screen().texts().iter().find(|t| t.starts_with("Use ")).unwrap().to_string();
    app.press(&button).unwrap();
    app.settle();
    assert!(!says(&app));
    key(&mut app, "ctrl+z");
    assert!(says(&app));
    app.press("Leave It").unwrap();
    app.settle();
    assert!(!says(&app));
}

/// Left with the lines alone, it still shows what is opened with it.
#[test]
fn what_opens_with_a_script_gets_its_panel() {
    let (folder, script) = project("room", "Video File: ep 1.mkv\n", "PlayResX: 320\nPlayResY: 180\n");
    let has_panel = |app: &Headless| app.screen().layout("label:Position in the video").unwrap().is_some();
    let mut app = english_without_tabs();
    key(&mut app, "mod+shift+1");
    drop(&mut app, &[&script]);
    soon(&mut app, "the question", |app| app.shows(TITLE));
    app.press("Not Now").unwrap();
    app.settle();
    assert!(!has_panel(&app));
    drop(&mut app, &[&script]);
    soon(&mut app, "the question", |app| app.shows(TITLE));
    app.press("Open").unwrap();
    soon(&mut app, "the panel", has_panel);

    let mut app = english_without_tabs();
    key(&mut app, "mod+shift+1");
    drop(&mut app, &[&folder.0.join("ep 1.mkv"), &script]);
    soon(&mut app, "the panel, with the script", |app| app.shows("one") && has_panel(app));
}

// --- Paths that say who uses this computer ---

/// A script outside of the folder of its user, whose video is in there, with
/// the video open. As it is once it was saved.
fn private(name: &str) -> (Folder, Folder, PathBuf, Headless) {
    let (folder, script) = project(name, "", "PlayResX: 320\nPlayResY: 180\n");
    let data = Folder::new(&format!("{name}-data"));
    let videos = folder.0.join("Users/Somchai Dee/Videos");
    std::fs::create_dir_all(&videos).unwrap();
    std::fs::rename(folder.0.join("ep 1.mkv"), videos.join("ep 1.mkv")).unwrap();
    std::fs::create_dir_all(folder.0.join("subs")).unwrap();
    let place = folder.0.join("subs/ep 1.ass");
    std::fs::rename(script, &place).unwrap();
    let mut app = start_in(&always(), Some(&data.0));
    app.wait_for("File").unwrap();
    drop(&mut app, &[&videos.join("ep 1.mkv"), &place]);
    has_video(&mut app);
    key(&mut app, "ctrl+s");
    soon(&mut app, "the file", |app| app.shows("Saved ep 1.ass"));
    (folder, data, place, app)
}

fn always() -> std::sync::Arc<nsh_testing::MemoryStorage> {
    let kept = [("language", "en"), ("linked_files", "always"), ("open_in", "window")];
    nsh_testing::MemoryStorage::new(kept.map(|(key, value)| (key.to_owned(), value.to_owned())))
}

/// The panel says so for as long as it is not: before, and while it opens.
fn is_video_open(app: &Headless) -> bool {
    !app.shows(NO_VIDEO) && !app.shows("Opening ep 1.mkv")
}

/// The script is open and its video too. Only then is what is saved certain.
fn has_video(app: &mut Headless) {
    soon(app, "the script", |app| app.shows("one"));
    soon(app, "the video", is_video_open);
}

/// What the script says of its files. Never who uses this computer.
fn said(script: &Path) -> Vec<String> {
    let text = std::fs::read_to_string(script).unwrap();
    assert!(!text.contains("Somchai") && !text.contains("Users"), "{text}");
    text.lines().filter(|line| line.contains(" File: ")).map(str::to_owned).collect()
}

/// Opened by a KaniSub that was just started, it has its video.
fn opens(data: &Folder, script: &Path) -> Headless {
    let mut app = start_in(&always(), Some(&data.0));
    app.wait_for("File").unwrap();
    drop(&mut app, &[script]);
    has_video(&mut app);
    app
}

#[test]
fn a_script_does_not_say_who_made_it_and_still_finds_its_video() {
    let (_folder, data, script, mut app) = private("private");
    let names = ["Video File: ep 1.mkv"];
    assert_eq!(said(&script), names);
    // Saved again it is the same.
    let before = std::fs::read(&script).unwrap();
    key(&mut app, "ctrl+s");
    app.settle();
    assert_eq!(std::fs::read(&script).unwrap(), before);
    std::mem::drop(app);
    let mut app = opens(&data, &script);
    key(&mut app, "ctrl+s");
    soon(&mut app, "the file", |app| app.shows("Saved ep 1.ass"));
    assert_eq!(said(&script), names);
    // The sound and the video are closed: it keeps the names, and where they are.
    std::mem::drop(app);
    let mut app = opens(&data, &script);
    choose(&mut app, &["Video", "Close Video"]);
    app.settle();
    key(&mut app, "ctrl+s");
    app.settle();
    std::mem::drop(app);
    assert!(said(&script).iter().all(|name| names.contains(&name.as_str())));
}

#[test]
fn a_script_that_moved_was_renamed_or_lost_the_mark_finds_its_video() {
    let (folder, data, script, app) = private("private-moves");
    std::mem::drop(app);
    let moved = folder.0.join("other/deep");
    std::fs::create_dir_all(&moved).unwrap();
    let moved = moved.join("new name.ass");
    std::fs::copy(&script, &moved).unwrap();
    std::mem::drop(opens(&data, &moved));
    // Another program leaves out what it does not know.
    let text = std::fs::read_to_string(&script).unwrap();
    let text: String =
        text.lines().filter(|line| !line.starts_with("KaniSub Files")).map(|line| format!("{line}\n")).collect();
    std::fs::write(&script, text).unwrap();
    std::mem::drop(opens(&data, &script));
    // Nobody else's KaniSub knows where it was.
    let other = Folder::new("private-other");
    let mut app = start_in(&always(), Some(&other.0));
    app.wait_for("File").unwrap();
    drop(&mut app, &[&moved]);
    soon(&mut app, "what is missing", |app| app.shows("Files of this script that were not found: ep 1.mkv"));
}

#[test]
fn a_script_saved_elsewhere_keeps_its_video() {
    let (folder, data, script, mut app) = private("private-as");
    let id = |script: &Path| {
        let text = std::fs::read_to_string(script).unwrap();
        text.lines().find_map(|line| line.strip_prefix("KaniSub Files: ")).map(str::to_owned)
    };
    let other = folder.0.join("done");
    std::fs::create_dir_all(&other).unwrap();
    let other = other.join("ep 1 new.ass");
    app.on_save_dialog(Some(other.clone())).unwrap();
    choose(&mut app, &["File", "Save Subtitles as…"]);
    soon(&mut app, "the file", |app| app.shows("Saved ep 1 new.ass"));
    said(&other);
    // Each is a script of its own from now on.
    assert!(id(&other).is_some() && id(&other) != id(&script));
    std::mem::drop(app);
    std::mem::drop(opens(&data, &other));
    std::mem::drop(opens(&data, &script));
}

#[test]
fn a_restored_copy_finds_the_video_too() {
    let (_folder, data, script, app) = private("private-crash");
    std::mem::drop(app);
    let mut app = opens(&data, &script);
    app.type_text("label:Effect", "changed").unwrap();
    app.settle();
    app.fast_forward(std::time::Duration::from_secs(120)).unwrap();
    let copies = || {
        let files = std::fs::read_dir(data.0.join("recovery")).into_iter().flatten().flatten().map(|file| file.path());
        files.filter(|file| file.extension().is_none_or(|kind| kind != "lock")).collect::<Vec<_>>()
    };
    // The session is there from the start, and names the copy once that is written.
    let is_named = |file: &Path| {
        let is_session = file.extension().is_some_and(|kind| kind == "session");
        is_session && std::fs::read_to_string(file).is_ok_and(|text| text.contains(".AUTOSAVE.ass"))
    };
    let is_partly = |file: &Path| file.to_str().unwrap().ends_with("-part");
    let is_whole = |files: &[PathBuf]| files.iter().any(|file| is_named(file)) && !files.iter().any(|f| is_partly(f));
    soon(&mut app, "the copy", |_| is_whole(&copies()));
    // It crashes: these are there, and nobody holds the lock.
    let left: Vec<_> = copies().into_iter().map(|file| (file.clone(), std::fs::read(file).unwrap())).collect();
    std::mem::drop(app);
    for (file, bytes) in left {
        std::fs::write(file, bytes).unwrap();
    }
    let mut app = start_in(&always(), Some(&data.0));
    soon(&mut app, "the copies", |app| app.shows("Restore"));
    app.press("Restore").unwrap();
    soon(&mut app, "the work", |app| field(app, "Effect") == "changed");
    has_video(&mut app);
}

/// What a script says of the files of somebody else stays until others are
/// opened with it; what an earlier KaniSub wrote of this user's goes at once.
#[test]
fn a_script_of_somebody_else_keeps_what_it_says_until_its_video_is_open() {
    // On Linux a path of Windows is the name of one file, which is not there.
    let (windows, linux) = (r"C:\Users\Person Two\Videos\ep 1.mkv", "/home/person two/Videos/ep 1.mkv");
    let readable = if cfg!(windows) { windows } else { linux };
    let own = std::env::var(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).unwrap();
    let saved = |theirs: &str, has_video: bool| {
        let rows = format!("Video File: {theirs}\nAudio File: {own}/deep/gone.wav\n");
        let (folder, script) = project("private-theirs", &rows, "");
        if !has_video {
            std::fs::remove_file(folder.0.join("ep 1.mkv")).unwrap();
        }
        let mut app = start_in(&always(), None);
        app.wait_for("File").unwrap();
        drop(&mut app, &[&script]);
        soon(&mut app, "the script", |app| app.shows("one"));
        if has_video {
            soon(&mut app, "the video", is_video_open);
        }
        // It comes last, when all that is there was opened.
        let is_said = |text: &str| text.starts_with("Files of this script that were not found");
        soon(&mut app, "what is missing", |app| app.screen().texts().iter().any(|text| is_said(text)));
        key(&mut app, "ctrl+s");
        soon(&mut app, "the file", |app| app.shows("Saved ep 1.ass"));
        let text = std::fs::read_to_string(&script).unwrap();
        text.lines().filter(|line| line.contains(" File: ")).map(str::to_owned).collect::<Vec<_>>()
    };
    for theirs in [windows, linux] {
        assert_eq!(saved(theirs, false), [&*format!("Video File: {theirs}"), "Audio File: gone.wav"]);
    }
    // One beside the script is opened in its place, and then it is that one.
    assert_eq!(saved(readable, true), ["Video File: ep 1.mkv", "Audio File: gone.wav"]);
}
