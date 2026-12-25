//! Fonts that come with a video or a script.

mod common;

use std::path::{Path, PathBuf};

use common::*;
use nsh_testing::Headless;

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
    let mut app = english();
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
    app.press_key("mod+o").unwrap();
    see(&mut app, "Opened other.srt, lines: 12");
    choose(&mut app, &["Video", "Video Details"]);
    assert!(!app.shows("2, used for this file only"));
}

#[test]
fn fonts_of_a_video_go_into_one_folder() {
    let folder = Folder::new("fonts-saved");
    let film = video(&folder);
    let out = folder.0.join("out").join("fonts");
    std::fs::create_dir_all(&out).unwrap();
    std::fs::write(out.join("BOX.ttf"), "mine").unwrap();
    let mut app = english();
    drop_file(&mut app, &film);
    sees(&mut app, "Fonts from film.mkv");
    app.on_open_dialog(vec![out.clone()]).unwrap();
    choose(&mut app, &["Video", "Save Fonts from the Video…"]);
    see(&mut app, "Files are there already");
    see(&mut app, "box.ttf");
    app.press_key("Escape").unwrap();
    app.settle();
    assert_eq!(files(&out), [("BOX.ttf".to_owned(), 4)]);
    let all =
        [(".._.._box.ttf".to_owned(), BOX.len() as u64), ("BOX.ttf".to_owned(), 4), ("broken.ttf".to_owned(), 16)];
    choose(&mut app, &["Video", "Save Fonts from the Video…"]);
    see(&mut app, "Files are there already");
    app.press_key("Enter").unwrap();
    see(&mut app, "Files saved in fonts: 2. Left as they were: 1");
    assert_eq!(files(&out), all);
    choose(&mut app, &["Video", "Save Fonts from the Video…"]);
    see(&mut app, "Files are there already");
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
