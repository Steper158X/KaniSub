//! The app as the tests start it, and what they all do with it.

#![allow(dead_code, reason = "no test uses all of it")]

use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant, SystemTime},
};

use nsh_core::{Size, geometry::px, platform::Os, time::Clock};
use nsh_engine::{EngineConfig, Root};
use nsh_testing::{Headless, MemoryStorage};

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
    app.press("Open").unwrap();
    soon(app, "the video", |app| !app.shows("No video is open. Open one, or time against a blank video."));
    // The keyboard comes back from the dialog a moment later.
    std::thread::sleep(Duration::from_millis(40));
    app.settle();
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
