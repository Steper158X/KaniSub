//! The app as the tests start it, and what they all do with it.

#![allow(dead_code, reason = "no test uses all of it")]

pub mod programs;

use std::{
    path::{Path, PathBuf},
    sync::{Arc, Once},
    time::{Duration, Instant, SystemTime},
};

use nsh_core::{Command, Point, Size, geometry::px, platform::Os, time::Clock};
use nsh_engine::{EngineConfig, Root};
use nsh_testing::{Headless, MemoryStorage, TouchAction, TouchPointer};

/// The app in a window of its own, with no folder for its data.
pub fn start(storage: &Arc<MemoryStorage>) -> Headless {
    start_in(storage, None)
}

/// The app with its data in `folder`, and then with a clock the test moves.
pub fn start_in(storage: &Arc<MemoryStorage>, folder: Option<&Path>) -> Headless {
    start_on(Os::Windows, storage, folder)
}

/// Only as Linux does the engine tell a view of the keys pressed in it.
pub fn start_on(os: Os, storage: &Arc<MemoryStorage>, folder: Option<&Path>) -> Headless {
    start_root(Root::of::<kanisub_ui::App>(), os, storage, folder)
}

/// The app inside a component of a test.
pub fn start_root(root: Root, os: Os, storage: &Arc<MemoryStorage>, folder: Option<&Path>) -> Headless {
    // A font that is there: only the tests of missing ones want a warning.
    if cfg!(target_os = "linux") {
        kanisub_core::ass::write_in("Noto Sans".into());
    }
    let root = root.translations(kanisub_ui::translations());
    let mut config = EngineConfig::new(root);
    config.ui_sets = vec![nsh_base::registry()];
    config.viewport = Size { width: px(1586.0), height: px(862.0) };
    config.environment.os = os;
    config.storage = Some(storage.clone());
    if let Some(folder) = folder {
        config.data_dir = Some(folder.to_owned());
        config.clock = Clock::manual(SystemTime::now());
    }
    let mut app = Headless::start(config).expect("the app starts");
    app.first_render().unwrap();
    app
}

/// Until the program gave the keyboard to where the work is, as it does at its
/// start and after a dialog. A key pressed before is nobody's.
pub fn wait_for_the_keyboard(app: &mut Headless) {
    soon(app, "the keyboard", |app| app.screen().sent(&Command::Focus));
    app.settle();
}

pub fn choose(app: &mut Headless, path: &[&str]) {
    for item in path {
        app.press(item).unwrap();
    }
}

pub fn storage(language: &str) -> Arc<MemoryStorage> {
    // Sixty blank pictures a second, for numbers that are easy to follow.
    let blank = "?dummy:60:36000:320:180:0:0:0:";
    MemoryStorage::new([("language", language), ("blank_video", blank)].map(|(k, v)| (k.to_owned(), v.to_owned())))
}

/// Opens the blank video. The keyboard stays in its panel.
pub fn open_blank_video(app: &mut Headless) {
    app.press("Blank Video…").unwrap();
    app.settle();
    app.clear_commands();
    app.press("Open").unwrap();
    soon(app, "the video", |app| !app.shows("No video is open. Open one, or time against a blank video."));
    // The keyboard comes back from the dialog a moment later.
    wait_for_the_keyboard(app);
}

/// Each file opens in place of the one before, as the user can have it.
pub fn without_tabs() -> Arc<MemoryStorage> {
    let kept = storage("en").entries().into_iter();
    MemoryStorage::new(kept.chain([("open_in".to_owned(), "windows".to_owned())]))
}

pub fn english_without_tabs() -> Headless {
    let mut app = start(&without_tabs());
    app.wait_for("File").unwrap();
    app
}

pub fn english() -> Headless {
    let mut app = start(&storage("en"));
    app.wait_for("File").unwrap();
    app
}

/// Those of the texts `of` that rows of the grid have, from the top.
pub fn grid(app: &Headless, of: &[&str]) -> Vec<String> {
    let texts = app.screen().texts();
    let header = texts.iter().rposition(|text| *text == "CPS").expect("the grid has a header");
    texts[header..].iter().filter(|text| of.contains(text)).map(ToString::to_string).collect()
}

/// Waits for what is done away from the interface, in real time.
pub fn soon(app: &mut Headless, what: &str, is_so: impl Fn(&Headless) -> bool) {
    let start = Instant::now();
    loop {
        app.settle();
        if is_so(app) {
            return;
        }
        assert!(start.elapsed() < Duration::from_secs(10), "{what} never came; on screen: {:?}", app.screen().texts());
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// A folder that is gone when the test ends.
pub struct Folder(pub PathBuf);

impl Folder {
    pub fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("kanisub-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        Folder(path)
    }

    pub fn file(&self, name: &str, contents: impl AsRef<[u8]>) -> PathBuf {
        let path = self.0.join(name);
        std::fs::write(&path, contents).unwrap();
        path
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

// --- With a sound ---

pub const NO_SOUND: &str = "No audio is open. Open an audio file, or a video for its sound.";
pub const WAVE: &str = "Waveform";

/// Every test begins here, before it reads anything of the environment.
pub fn quiet() {
    static SET: Once = Once::new();
    // SAFETY: the other tests wait here, and nothing else runs yet.
    SET.call_once(|| unsafe { std::env::set_var("KANISUB_AUDIO", "nowhere") });
}

/// The left button goes down `from` pixels from the left and up at `to`.
pub fn drag(app: &mut Headless, from: f32, to: f32) {
    let at = |x| Point { x: px(x), y: px(40.0) };
    let mut actions = vec![TouchAction::Down { target: WAVE.to_owned(), position: Some(at(from)) }];
    if from != to {
        actions.extend((1..=8).map(|n| TouchAction::Move { position: at(from + (to - from) * n as f32 / 8.0) }));
    }
    actions.push(TouchAction::Up);
    app.touch(&[TouchPointer::new(1, actions)]).unwrap();
}

pub fn click(app: &mut Headless, x: f32) {
    drag(app, x, x);
}

/// A tone that comes and goes, in one channel of 8000 samples a second.
pub fn tone(folder: &Folder, seconds: u32) -> std::path::PathBuf {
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

pub fn drop_file(app: &mut Headless, sound: &Path) {
    app.drop_files("CPS", vec![format!("file:///{}", sound.display().to_string().replace('\\', "/"))]).unwrap();
}

/// The app with a sound of a minute to time against, and nothing timed.
pub fn with_sound(name: &str) -> (Folder, Headless) {
    with_sound_in(name, &storage("en"))
}

pub fn with_sound_in(name: &str, storage: &Arc<MemoryStorage>) -> (Folder, Headless) {
    quiet();
    let folder = Folder::new(name);
    let mut app = start_on(Os::Linux, storage, None);
    app.wait_for(NO_SOUND).unwrap();
    let sound = tone(&folder, 60);
    drop_file(&mut app, &sound);
    soon(&mut app, "the sound", |app| !app.shows(NO_SOUND));
    // Until the display knows how wide it is.
    app.settle();
    std::thread::sleep(std::time::Duration::from_millis(50));
    app.settle();
    (folder, app)
}

/// The start and the end of the lines in the grid.
pub fn times(app: &Headless) -> Vec<String> {
    let texts = app.screen().texts();
    let header = texts.iter().rposition(|text| *text == "CPS").expect("the grid has a header");
    texts[header..].iter().filter(|t| t.starts_with("0:") && t.len() == 10).map(ToString::to_string).collect()
}
