//! Fonts that come with a video or a script.

mod common;

use std::path::{Path, PathBuf};

use common::*;
use nsh_testing::Headless;

/// A file in the way of `box.ttf`: on Windows also with other letters.
const THERE: &str = if cfg!(windows) { "BOX.ttf" } else { "box.ttf" };
const BOX: &[u8] = include_bytes!("../../kanisub-media/tests/data/box.ttf");

fn see(app: &mut Headless, text: &str) {
    soon(app, text, |app| app.shows(text));
}

fn sees(app: &mut Headless, start: &str) {
    soon(app, start, |app| app.screen().texts().iter().any(|text| text.starts_with(start)));
}

fn video(folder: &Folder) -> PathBuf {
    folder.file("film.mkv", include_bytes!("../../kanisub-core/tests/data/attached.mkv"))
}

fn drop_file(app: &mut Headless, file: &Path) {
    app.drop_files("CPS", vec![format!("file:///{}", file.display().to_string().replace('\\', "/"))]).unwrap();
}

fn files(folder: &Path) -> Vec<(String, u64)> {
    let mut all: Vec<_> = std::fs::read_dir(folder)
        .unwrap()
        .map(|file| file.unwrap())
        .map(|file| (file.file_name().into_string().unwrap(), file.metadata().unwrap().len()))
        .collect();
    all.sort();
    all
}

#[test]
fn fonts_of_the_video_are_used_and_none_is_missed() {
    let folder = Folder::new("fonts-used");
    let film = video(&folder);
    let mut app = english_without_tabs();
    drop_file(&mut app, &film);
    sees(&mut app, "Fonts from film.mkv used for this file: 2. Not used, damaged or too large: 1");
    choose(&mut app, &["File", "Subtitles from an MKV Video…"]);
    see(&mut app, "Subtitles in film.mkv:");
    app.press("Open").unwrap();
    see(&mut app, "boxes");
    sees(&mut app, "Fonts from film.mkv used for this file: 2.");
    std::thread::sleep(std::time::Duration::from_millis(500));
    app.settle();
    let texts = app.screen().texts().join("\n");
    assert!(!texts.contains("Fonts not on this computer"), "{texts}");
    choose(&mut app, &["Video", "Video Details"]);
    see(&mut app, "2, used for this file only");
    assert!(!app.shows("Missing fonts"));
    app.press_key("Escape").unwrap();
    app.settle();
    // They stay with the script when its video goes, and go with the script.
    choose(&mut app, &["Video", "Close Video"]);
    app.settle();
    open_blank_video(&mut app);
    choose(&mut app, &["Video", "Video Details"]);
    see(&mut app, "2, used for this file only");
    app.press_key("Escape").unwrap();
    app.settle();
    let script = include_str!("../../kanisub-core/tests/data/ffmpeg.srt");
    app.on_open_dialog(vec![folder.file("other.srt", script)]).unwrap();
    // "Opened other.srt" may give way at once to what is said of its fonts.
    assert!(!app.shows("Line 1 of 12, selected: 1"));
    app.press_key("mod+o").unwrap();
    see(&mut app, "Line 1 of 12, selected: 1");
    choose(&mut app, &["Video", "Video Details"]);
    assert!(!app.shows("2, used for this file only"));
}

#[test]
fn fonts_of_a_video_go_into_one_folder() {
    let folder = Folder::new("fonts-saved");
    let film = video(&folder);
    let out = folder.0.join("out").join("fonts");
    std::fs::create_dir_all(&out).unwrap();
    std::fs::write(out.join(THERE), "mine").unwrap();
    let mut app = english();
    drop_file(&mut app, &film);
    sees(&mut app, "Fonts from film.mkv");
    app.on_open_dialog(vec![out.clone()]).unwrap();
    choose(&mut app, &["Video", "Save Fonts from the Video…"]);
    see(&mut app, "Files Are There Already");
    see(&mut app, "box.ttf");
    app.press_key("Escape").unwrap();
    app.settle();
    assert_eq!(files(&out), [(THERE.to_owned(), 4)]);
    let all = [(".._.._box.ttf".to_owned(), BOX.len() as u64), (THERE.to_owned(), 4), ("broken.ttf".to_owned(), 16)];
    choose(&mut app, &["Video", "Save Fonts from the Video…"]);
    see(&mut app, "Files Are There Already");
    app.press_key("Enter").unwrap();
    see(&mut app, "Files saved in fonts: 2. Left as they were: 1");
    assert_eq!(files(&out), all);
    choose(&mut app, &["Video", "Save Fonts from the Video…"]);
    see(&mut app, "Files Are There Already");
    app.press("Replace").unwrap();
    see(&mut app, "Files saved in fonts: 1. Left as they were: 2");
    assert_eq!(std::fs::read(out.join("box.ttf")).unwrap(), BOX);
    // Now all are there, and there is nothing to ask.
    choose(&mut app, &["Video", "Save Fonts from the Video…"]);
    see(&mut app, "Files saved in fonts: 0. Left as they were: 3");
    // Nothing went beside the folder.
    assert_eq!(files(&folder.0).len(), 2);
    assert_eq!(files(&folder.0.join("out")).len(), 1);
}

fn open(app: &mut Headless, file: PathBuf) {
    let name = file.file_name().unwrap().to_string_lossy().into_owned();
    app.on_open_dialog(vec![file]).unwrap();
    app.press_key("mod+o").unwrap();
    sees(app, &format!("Opened {name}"));
}

/// Saves until the file is so: what was said of the last time still shows.
fn saves(app: &mut Headless, file: &Path, is_so: impl Fn(&str) -> bool) {
    app.press_key("mod+s").unwrap();
    soon(app, "the saved file", |_| is_so(&std::fs::read_to_string(file).unwrap()));
}

const SCRIPT: &str = "\u{feff}[Script Info]\r\n; odd  \r\nTitle: a\r\n\r\n[V4+ Styles]\r\nFormat: Name, Fontname\r\nStyle: Default,Arial\r\n\r\n[Strange]\r\nkeep  me\r\n\r\n[Fonts]\r\nfontname: ../../evil_0.ttf\r\n!!!!\r\n\r\n[Events]\r\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\r\nDialogue: 0,0:00:00.00,0:00:05.00,Default,,0,0,0,,text\r\n";

#[test]
fn files_go_into_the_script_and_out_again() {
    let folder = Folder::new("attach");
    let script = folder.file("a.ass", SCRIPT);
    let (font, note) = (folder.file("box.ttf", BOX), folder.file("note.ttf", "no font"));
    let picture = folder.file("ภาพ.png", [1, 2, 3, 4, 5]);
    let out = folder.0.join("out");
    std::fs::create_dir(&out).unwrap();
    let mut app = english();
    open(&mut app, script.clone());
    choose(&mut app, &["File", "Attachments…"]);
    see(&mut app, "../../evil.ttf");
    assert!(app.shows("Whether a font may be passed on is decided by its own license."));
    // One that is no font is told, and the other one is attached.
    app.on_open_dialog(vec![font, note]).unwrap();
    app.press("Attach Font…").unwrap();
    see(&mut app, "Files not attached: 1. note.ttf: it is not a TrueType or OpenType font");
    see(&mut app, "box.ttf");
    app.on_open_dialog(vec![picture]).unwrap();
    app.press("Attach Graphics…").unwrap();
    see(&mut app, "Files attached: 1");
    see(&mut app, "ภาพ.png");
    see(&mut app, "5 bytes");
    // All of them into a folder, by the keyboard.
    app.press_key("mod+a").unwrap();
    app.on_open_dialog(vec![out.clone()]).unwrap();
    app.press("Extract…").unwrap();
    see(&mut app, "Files saved in out: 3");
    let names = [(".._.._evil.ttf".to_owned(), 3), ("box.ttf".to_owned(), BOX.len() as u64), ("ภาพ.png".to_owned(), 5)];
    assert_eq!(files(&out), names);
    assert_eq!(std::fs::read(out.join("box.ttf")).unwrap(), BOX);
    // One goes where the user says.
    app.press("ภาพ.png").unwrap();
    let alone = folder.0.join("alone.png");
    app.on_save_dialog(Some(alone.clone())).unwrap();
    app.press("Extract…").unwrap();
    soon(&mut app, "the picture", |_| alone.exists());
    assert_eq!(std::fs::read(alone).unwrap(), [1, 2, 3, 4, 5]);
    app.press_key("Escape").unwrap();
    app.settle();
    saves(&mut app, &script, |text| text.contains("fontname: box_0.ttf\r\n") && text.contains("filename: ภาพ.png\r\n"));
    // Each was one step.
    app.press_key("mod+z").unwrap();
    app.press_key("mod+z").unwrap();
    app.settle();
    saves(&mut app, &script, |text| text == SCRIPT);
    app.press_key("mod+y").unwrap();
    app.settle();
    choose(&mut app, &["File", "Attachments…"]);
    see(&mut app, "box.ttf");
    app.press_key("mod+a").unwrap();
    app.press_key("Delete").unwrap();
    see(&mut app, "Nothing is attached");
    app.press_key("Escape").unwrap();
    app.settle();
    let without = SCRIPT.replace("fontname: ../../evil_0.ttf\r\n!!!!\r\n", "");
    saves(&mut app, &script, |text| text == without);
    app.press_key("mod+z").unwrap();
    app.settle();
    choose(&mut app, &["File", "Attachments…"]);
    see(&mut app, "../../evil.ttf");
    see(&mut app, "box.ttf");
}

#[test]
fn a_question_comes_back_to_the_list() {
    let folder = Folder::new("attach-ask");
    let film = video(&folder);
    let out = folder.0.join("out");
    std::fs::create_dir(&out).unwrap();
    std::fs::write(out.join("note.txt"), "mine").unwrap();
    let mut app = english();
    drop_file(&mut app, &film);
    sees(&mut app, "Fonts from film.mkv");
    choose(&mut app, &["File", "Attachments…"]);
    see(&mut app, "note.txt");
    app.press_key("mod+a").unwrap();
    app.on_open_dialog(vec![out.clone()]).unwrap();
    app.press("Extract…").unwrap();
    see(&mut app, "Files Are There Already");
    app.press_key("Escape").unwrap();
    see(&mut app, "Attach Font…");
    assert_eq!(files(&out).len(), 1);
    app.press_key("mod+a").unwrap();
    app.press("Extract…").unwrap();
    see(&mut app, "Files Are There Already");
    app.press_key("Enter").unwrap();
    see(&mut app, "Files saved in out: 3. Left as they were: 1");
    assert_eq!(std::fs::read(out.join("note.txt")).unwrap(), b"mine");
    // Those of the video are not the script's to delete.
    app.press_key("Delete").unwrap();
    app.settle();
    assert!(app.shows("note.txt"));
}
