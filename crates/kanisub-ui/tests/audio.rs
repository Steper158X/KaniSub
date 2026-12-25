//! Timing lines against a sound, as the user does it. Nothing is played: the
//! sound goes nowhere here.

mod common;

use std::{path::Path, sync::Once};

use common::*;
use nsh_core::{Point, geometry::px, platform::Os};
use nsh_testing::{Headless, TouchAction, TouchPointer};

const NONE: &str = "No audio is open. Open an audio file, or a video for its sound.";
const WAVE: &str = "Waveform";

/// Every test begins here, before it reads anything of the environment.
fn quiet() {
    static SET: Once = Once::new();
    // SAFETY: the other tests wait here, and nothing else runs yet.
    SET.call_once(|| unsafe { std::env::set_var("KANISUB_AUDIO", "nowhere") });
}

/// The left button goes down `from` pixels from the left and up at `to`.
fn drag(app: &mut Headless, from: f32, to: f32) {
    let at = |x| Point { x: px(x), y: px(40.0) };
    let mut actions = vec![TouchAction::Down { target: WAVE.to_owned(), position: Some(at(from)) }];
    if from != to {
        actions.extend((1..=8).map(|n| TouchAction::Move { position: at(from + (to - from) * n as f32 / 8.0) }));
    }
    actions.push(TouchAction::Up);
    app.touch(&[TouchPointer::new(1, actions)]).unwrap();
}

fn click(app: &mut Headless, x: f32) {
    drag(app, x, x);
}

/// A tone that comes and goes, in one channel of 8000 samples a second.
fn tone(folder: &Folder, seconds: u32) -> std::path::PathBuf {
    let samples: Vec<u8> = (0..seconds * 8000)
        .flat_map(|n| {
            {
                let loud = if n / 8000 % 2 == 0 { 12_000.0 } else { 300.0 };
                ((n as f32 * 0.3).sin() * loud) as i16
            }
            .to_le_bytes()
        })
        .collect();
    let mut file = b"RIFF".to_vec();
    file.extend((36 + samples.len() as u32).to_le_bytes());
    file.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
    file.extend(8000_u32.to_le_bytes());
    file.extend(16_000_u32.to_le_bytes());
    file.extend(b"\x02\0\x10\0data");
    file.extend((samples.len() as u32).to_le_bytes());
    file.extend(samples);
    folder.file("tone.wav", file)
}

fn drop(app: &mut Headless, sound: &Path) {
    app.drop_files("CPS", vec![format!("file:///{}", sound.display().to_string().replace('\\', "/"))]).unwrap();
}

/// The app with a sound of a minute to time against, and nothing timed.
fn with_sound(name: &str) -> (Folder, Headless) {
    quiet();
    let folder = Folder::new(name);
    let mut app = start_on(Os::Linux, &storage("en"), None);
    app.wait_for(NONE).unwrap();
    let sound = tone(&folder, 60);
    drop(&mut app, &sound);
    soon(&mut app, "the sound", |app| !app.shows(NONE));
    // Until the display knows how wide it is.
    app.settle();
    std::thread::sleep(std::time::Duration::from_millis(50));
    app.settle();
    (folder, app)
}

/// The start and the end of the lines in the grid.
fn times(app: &Headless) -> Vec<String> {
    let texts = app.screen().texts();
    let header = texts.iter().rposition(|text| *text == "CPS").expect("the grid has a header");
    texts[header..].iter().filter(|t| t.starts_with("0:") && t.len() == 10).map(ToString::to_string).collect()
}

#[test]
fn a_line_is_timed_with_clicks_and_a_key() {
    let (_folder, mut app) = with_sound("timing");
    // 20 ms a pixel at first.
    click(&mut app, 100.0);
    assert_eq!(times(&app), ["0:00:00.00", "0:00:05.00"], "it waits for a commit");
    app.press_key("g").unwrap();
    // A new line of three seconds came after the last one.
    assert_eq!(times(&app), ["0:00:02.00", "0:00:05.00", "0:00:05.00", "0:00:08.00"]);
    // The right button moves the end: to the middle here.
    app.right_click(WAVE).unwrap();
    app.press_key("g").unwrap();
    let rows = times(&app);
    assert!(rows[2] == "0:00:05.00" && *rows[3] > *"0:00:08.00", "{rows:?}");
    // One step back for each commit, and the line that came with it.
    app.press_key("z").unwrap();
    app.press_key("mod+z").unwrap();
    app.press_key("mod+z").unwrap();
    assert_eq!(times(&app)[..4], ["0:00:02.00", "0:00:05.00", "0:00:05.00", "0:00:08.00"]);
}

#[test]
fn a_mark_is_dragged_and_keys_add_time_around_the_line() {
    let (_folder, mut app) = with_sound("drag");
    click(&mut app, 100.0);
    drag(&mut app, 102.0, 150.0);
    // Lead-in and lead-out.
    app.press_key("c").unwrap();
    app.press_key("v").unwrap();
    choose(&mut app, &["Audio", "Go to the Next Line on Commit"]);
    app.press_key("g").unwrap();
    assert_eq!(times(&app), ["0:00:02.90", "0:00:05.35"], "{:?}", app.screen().texts());
}

#[test]
fn with_auto_commit_every_move_is_in_the_script_at_once() {
    let (_folder, mut app) = with_sound("auto");
    choose(&mut app, &["Audio", "Commit Changes at Once"]);
    click(&mut app, 100.0);
    assert_eq!(times(&app), ["0:00:02.00", "0:00:05.00"]);
    drag(&mut app, 100.0, 150.0);
    assert_eq!(times(&app), ["0:00:03.00", "0:00:05.00"]);
}

#[test]
fn a_file_without_sound_says_so_and_nothing_else_changes() {
    quiet();
    let folder = Folder::new("no-sound");
    let mut app = english();
    let broken = folder.file("broken.wav", "not a sound");
    drop(&mut app, &broken);
    soon(&mut app, "the reason", |app| app.screen().texts().iter().any(|t| t.contains("broken.wav")));
    assert_eq!(times(&app), ["0:00:00.00", "0:00:05.00"]);
}

#[test]
fn the_lines_of_a_script_opened_later_are_timed() {
    let (folder, mut app) = with_sound("later");
    let script =
        folder.file("two.srt", "1\n00:00:01,000 --> 00:00:02,000\none\n\n2\n00:00:03,000 --> 00:00:04,000\ntwo\n");
    drop(&mut app, &script);
    app.wait_for("Opened two.srt, lines: 2").unwrap();
    // Near the start of the first line, which goes along.
    drag(&mut app, 52.0, 60.0);
    app.press_key("g").unwrap();
    assert_eq!(times(&app), ["0:00:01.20", "0:00:02.00", "0:00:03.00", "0:00:04.00"]);
}

#[test]
fn the_time_under_the_pointer_is_told() {
    let (_folder, mut app) = with_sound("pointer");
    let labels = |app: &Headless| app.screen().texts().iter().filter(|t| t.starts_with("0:")).count();
    let before = labels(&app);
    app.hover(WAVE).unwrap();
    assert_eq!(labels(&app), before + 1, "{:?}", app.screen().texts());
}
