//! Subtitles out of an MKV file, from the dialog to the script on screen.

mod common;

use std::{
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering::Relaxed},
    time::{Duration, Instant},
};

use common::*;
use kanisub_ui::app;
use nsh_core::{platform::Os, prelude::*};
use nsh_engine::Root;
use nsh_testing::Headless;

fn see(app: &mut Headless, text: &str) {
    soon(app, text, |app| app.shows(text));
}

fn video(folder: &Folder, name: &str) -> PathBuf {
    folder.file(name, include_bytes!("../../kanisub-core/tests/data/subtitles.mks"))
}

fn from_video(app: &mut Headless, file: &Path) {
    app.on_open_dialog(vec![file.to_owned()]).unwrap();
    choose(app, &["File", "Subtitles from an MKV Video…"]);
}

#[test]
fn a_track_becomes_the_script() {
    let folder = Folder::new("tracks");
    let mut app = english();
    from_video(&mut app, &video(&folder, "film.mkv"));
    see(&mut app, "Subtitles in film.mkv:");
    for text in ["ไทย (tha)", "ไทยเต็ม", "ASS", "English (eng)", "SRT"] {
        assert!(app.shows(text), "{text}");
    }
    // By the keyboard alone; there is no third.
    for key in ["ArrowDown", "ArrowDown", "ArrowUp", "ArrowDown", "Enter"] {
        app.press_key(key).unwrap();
        app.settle();
    }
    see(&mut app, "Opened film.eng.srt, lines: 12");
    assert!(app.shows("◦เอียง◦\\Nแถวสอง"), "{:?}", app.screen().texts());
    assert!(std::fs::read_dir(&folder.0).unwrap().count() == 1, "nothing is written without being asked");
}

#[test]
fn a_track_becomes_the_original() {
    let folder = Folder::new("track-original");
    let file = video(&folder, "film.mkv");
    let mut app = english_without_tabs();
    // A translation of the same times.
    let theirs = include_str!("../../kanisub-core/tests/data/ffmpeg.srt").replace("Plain", "ธรรมดา");
    app.on_open_dialog(vec![folder.file("thai.srt", theirs)]).unwrap();
    app.press_key("mod+o").unwrap();
    see(&mut app, "Opened thai.srt, lines: 12");
    from_video(&mut app, &file);
    see(&mut app, "Subtitles in film.mkv:");
    app.press("English (eng)").unwrap();
    app.press("Use as Original").unwrap();
    see(&mut app, "Show each line's picture");
    see(&mut app, "Plain");
    assert!(app.shows("ธรรมดา"));
    // The same through the translation view, and through the usual dialog.
    app.on_open_dialog(vec![file.clone()]).unwrap();
    choose(&mut app, &["Tools", "Original", "Take the Original from Another File…"]);
    see(&mut app, "Subtitles in film.mkv:");
    assert!(!app.shows("Open"), "here it can only be the original");
    app.press("Cancel").unwrap();
    app.settle();
    app.on_open_dialog(vec![file]).unwrap();
    app.press_key("mod+o").unwrap();
    see(&mut app, "Subtitles in film.mkv:");
    app.press("Open").unwrap();
    see(&mut app, "Unsaved Changes");
    app.press("Do Not Save").unwrap();
    see(&mut app, "Opened film.tha.ass, lines: 16");
}

/// The video is `variable.mkv` of `kanisub-media` with the first track of
/// `subtitles.mks`, put together by FFmpeg.
#[test]
fn a_track_of_the_open_video_belongs_with_it() {
    let folder = Folder::new("track-of-open");
    let video = folder.file("ep 1.mkv", include_bytes!("../../kanisub-core/tests/data/video.mkv"));
    let mut app = english_without_tabs();
    // Not the first script: what is open belonged to that one.
    app.on_open_dialog(vec![folder.file("old.srt", "1\n00:00:01,000 --> 00:00:02,000\nold\n")]).unwrap();
    app.press_key("mod+o").unwrap();
    see(&mut app, "Opened old.srt, lines: 1");
    app.drop_files("CPS", vec![format!("file:///{}", video.display().to_string().replace('\\', "/"))]).unwrap();
    see(&mut app, "Fit");
    see(&mut app, "ep 1.mkv has no sound in it");
    std::thread::sleep(Duration::from_millis(300));
    // It asks for no file.
    choose(&mut app, &["File", "Subtitles from an MKV Video…"]);
    see(&mut app, "Subtitles in ep 1.mkv:");
    app.press("Open").unwrap();
    // By its line: "Opened ep 1" may give way at once to what is said of fonts.
    see(&mut app, "Hello, world, again");
    let saved = folder.0.join("ep 1.ass");
    app.on_save_dialog(Some(saved.clone())).unwrap();
    app.press_key("mod+s").unwrap();
    see(&mut app, "Saved ep 1.ass");
    assert!(std::fs::read_to_string(saved).unwrap().contains("Video File: ep 1.mkv"));
}

#[test]
fn what_is_no_such_file_says_so() {
    let folder = Folder::new("no-tracks");
    let mut app = english();
    from_video(&mut app, &folder.file("a.mkv", "RIFF this is something else"));
    see(&mut app, "a.mkv is not an MKV file");
    let whole = include_bytes!("../../kanisub-core/tests/data/subtitles.mks");
    from_video(&mut app, &folder.file("cut.mkv", &whole[..whole.len() - 300]));
    see(&mut app, "Subtitles in cut.mkv:");
    app.press("Open").unwrap();
    soon(&mut app, "part", |app| {
        app.screen().texts().iter().any(|t| t.starts_with("cut.mkv is damaged or incomplete."))
    });
}

/// The longest time in microseconds that the interface was busy without a
/// pause, by a timer that asks to be called every 5 ms.
static LONGEST: AtomicU64 = AtomicU64::new(0);

#[component]
fn Beating() -> impl IntoElement {
    spawn(async {
        loop {
            let asked = Instant::now();
            timer(Duration::from_millis(5)).await;
            LONGEST.fetch_max(asked.elapsed().as_micros() as u64, Relaxed);
        }
    });
    app()
}

fn longest_since() -> Duration {
    Duration::from_micros(LONGEST.swap(0, Relaxed))
}

/// With the path of a video of gigabytes in `KANISUB_BIG_MKV`
/// (`tools/bench/compare_mkv.py --big` runs it): the interface goes on while
/// the video is read, and reading can be stopped.
#[test]
#[ignore = "needs a large file"]
fn a_large_video_holds_up_nothing() {
    let file = PathBuf::from(std::env::var_os("KANISUB_BIG_MKV").expect("the path of a video"));
    let mut app = start_root(Root::of::<Beating>(), Os::Windows, &storage("en"), None);
    app.wait_for("File").unwrap();
    longest_since();
    std::thread::sleep(Duration::from_secs(1));
    println!("doing nothing: the longest pause {:.1?}", longest_since());
    for stops in [true, false] {
        from_video(&mut app, &file);
        see(&mut app, "ไทย (tha)");
        println!("the tracks: the longest pause {:.1?}", longest_since());
        app.press("Open").unwrap();
        let (began, mut said, mut is_stopped) = (Instant::now(), Vec::new(), false);
        while !app.screen().texts().iter().any(|t| t.starts_with("Opened ")) {
            app.settle();
            let texts = app.screen().texts();
            if let Some(text) = texts.iter().find(|t| t.starts_with("Reading ")).map(ToString::to_string) {
                if said.last() != Some(&text) {
                    said.push(text);
                }
                if stops && said.len() > 1 {
                    app.press("Cancel").unwrap();
                    is_stopped = true;
                    std::thread::sleep(Duration::from_millis(300));
                    app.settle();
                    assert!(!app.screen().texts().iter().any(|t| t.starts_with("Opened ")));
                    break;
                }
            }
            assert!(began.elapsed() < Duration::from_secs(120), "{said:?}");
        }
        let longest = longest_since();
        println!(
            "{}: {:.1?}, the longest pause {longest:.1?}, said {:?}",
            // From the memory of Windows it is read before there is a dialog.
            if is_stopped { "stopped" } else { "read whole" },
            began.elapsed(),
            said.last()
        );
        assert!(longest < Duration::from_millis(50), "the interface was busy for {longest:?}");
    }
}
