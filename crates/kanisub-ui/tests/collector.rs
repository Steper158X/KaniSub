//! The fonts a script needs.

mod common;

use std::{
    path::PathBuf,
    sync::{
        OnceLock,
        atomic::{AtomicU64, Ordering::Relaxed},
    },
    time::{Duration, Instant},
};

use common::*;
use kanisub_core::fonts::Face;
use kanisub_ui::{
    app,
    platform::fonts::{Finder, Installed, find_with},
};
use nsh_core::{platform::Os, prelude::*};
use nsh_engine::Root;
use nsh_testing::Headless;

const BOX: &[u8] = include_bytes!("../../kanisub-media/tests/data/box.ttf");

/// Where the fonts are that this computer is said to have.
static FONTS: OnceLock<PathBuf> = OnceLock::new();

fn look_up(face: &Face, characters: &[char]) -> Option<Installed> {
    let path = |name: &str| FONTS.get().map(|folder| folder.join(name));
    match face.family.as_str() {
        "Arial" => Some(Installed {
            path: path(if face.weight < 600 { "arial.ttf" } else { "arialbd.ttf" }),
            fake_italic: face.italic,
            missing: characters.iter().copied().filter(|c| ('ก'..='๛').contains(c)).collect(),
            ..Installed::default()
        }),
        "Bitmap" => Some(Installed::default()),
        _ => None,
    }
}

/// Every test of this file runs in one process with one set of fonts.
fn have_fonts() {
    static ONCE: OnceLock<Folder> = OnceLock::new();
    ONCE.get_or_init(|| {
        let folder = Folder::new("collector-fonts");
        folder.file("arial.ttf", "regular");
        folder.file("arialbd.ttf", "the bold one");
        FONTS.set(folder.0.clone()).unwrap();
        find_with(Finder { names: || vec!["Arial".to_owned()], look_up });
        folder
    });
}

fn see(app: &mut Headless, text: &str) {
    soon(app, text, |app| app.shows(text));
}

fn sees(app: &mut Headless, start: &str) {
    soon(app, start, |app| app.screen().texts().iter().any(|text| text.starts_with(start)));
}

fn script(lines: &[(&str, &str)]) -> String {
    let mut text = String::from(
        "\u{feff}[Script Info]\r\nTitle: a\r\n\r\n[V4+ Styles]\r\nFormat: Name, Fontname, Bold\r\nStyle: Default,Arial,0\r\nStyle: Sign,KaniSub Box,0\r\n\r\n[Events]\r\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\r\n",
    );
    for (style, line) in lines {
        text.push_str(&format!("Dialogue: 0,0:00:00.00,0:00:05.00,{style},,0,0,0,,{line}\r\n"));
    }
    text
}

const LINES: [(&str, &str); 6] = [
    ("Default", "plain"),
    ("Default", "ไทย"),
    ("Default", "{\\b1}bold"),
    ("Sign", "sign"),
    ("Gone", "gone"),
    ("Default", "{\\fnNobody}x"),
];

fn open(app: &mut Headless, file: PathBuf) {
    let name = file.file_name().unwrap().to_string_lossy().into_owned();
    app.on_open_dialog(vec![file]).unwrap();
    app.press_key("mod+o").unwrap();
    sees(app, &format!("Opened {name}"));
}

fn collector(app: &mut Headless, summary: &str) {
    choose(app, &["File", "Fonts Collector…"]);
    see(app, summary);
}

fn action(app: &mut Headless, name: &str) {
    app.press("Action").unwrap();
    app.press(name).unwrap();
    app.settle();
}

#[test]
fn what_is_there_and_what_is_not() {
    have_fonts();
    let folder = Folder::new("collector-looks");
    let file = folder.file("a.ass", script(&LINES));
    let mut app = english();
    open(&mut app, file);
    collector(&mut app, "Fonts used: 4. Not found: 2. Lacking characters: 1");
    for text in ["Arial, bold", "Found", "Nobody", "Not found", "Gone", "Style not in the script", "This computer"] {
        assert!(app.shows(text), "{text}: {:?}", app.screen().texts());
    }
    // The first one lacks the Thai letters of one line.
    see(&mut app, "Characters it lacks: ท ย ไ");
    see(&mut app, "Lines: 1");
    app.press("Only those with missing characters").unwrap();
    see(&mut app, "Lines: 3");
    app.press("Only those with missing characters").unwrap();
    app.press("Go to Line").unwrap();
    see(&mut app, "Line 2 of 6, selected: 1");
    assert!(!app.shows("Fonts Collector"));
    collector(&mut app, "Fonts used: 4. Not found: 2. Lacking characters: 1");
    app.press("Nobody").unwrap();
    see(&mut app, "This font is neither in the script, in its video nor on this computer.");
    see(&mut app, "Lines: 1");
    app.press("Select All").unwrap();
    see(&mut app, "Line 6 of 6, selected: 1");
}

#[test]
fn copies_of_them() {
    have_fonts();
    let folder = Folder::new("collector-copies");
    let file = folder.file("a.ass", script(&LINES));
    let out = folder.0.join("out");
    let mut app = english();
    open(&mut app, file.clone());
    collector(&mut app, "Fonts used: 4. Not found: 2. Lacking characters: 1");
    assert!(app.shows("Whether a font may be passed on is decided by its own license."));
    std::fs::create_dir(&out).unwrap();
    // On Windows one is in the way with other letters too.
    std::fs::write(out.join(if cfg!(windows) { "ARIAL.TTF" } else { "arial.ttf" }), "mine").unwrap();
    action(&mut app, "Copy fonts to folder");
    // It asks where to when it does not know.
    app.on_open_dialog(vec![out.clone()]).unwrap();
    app.press("Start!").unwrap();
    see(&mut app, "Files Are There Already");
    app.press_key("Enter").unwrap();
    see(&mut app, "Files saved in out: 1. Left as they were: 1");
    assert_eq!(std::fs::read(out.join("arial.ttf")).unwrap(), b"mine");
    assert_eq!(std::fs::read(out.join("arialbd.ttf")).unwrap(), b"the bold one");
    // Now it knows.
    app.press("Start!").unwrap();
    see(&mut app, "Files Are There Already");
    app.press("Replace").unwrap();
    see(&mut app, "Files saved in out: 1. Left as they were: 1");
    soon(&mut app, "the other one", |_| std::fs::read(out.join("arial.ttf")).unwrap() == b"regular");

    action(&mut app, "Copy fonts to the script's folder");
    app.press("Start!").unwrap();
    sees(&mut app, "Files saved in kanisub-test-collector-copies");
    assert_eq!(std::fs::read(folder.0.join("arial.ttf")).unwrap(), b"regular");

    action(&mut app, "Copy fonts to zipped archive");
    let zip = folder.0.join("all.zip");
    app.on_save_dialog(Some(zip.clone())).unwrap();
    app.press("Start!").unwrap();
    see(&mut app, "Files saved in all.zip: 2");
    let archive = std::fs::read(&zip).unwrap();
    assert!(archive.starts_with(b"PK\x03\x04") && archive.windows(11).any(|part| part == b"arialbd.ttf"));
    // Another time it asks before it replaces.
    app.press("Start!").unwrap();
    see(&mut app, "Files Are There Already");
    app.press_key("Escape").unwrap();
    see(&mut app, "Fonts Collector");
    assert_eq!(std::fs::read(&zip).unwrap(), archive);
    // Only the files that were wanted.
    assert_eq!(std::fs::read_dir(&folder.0).unwrap().count(), 5);
}

#[test]
fn fonts_go_into_the_script_as_one_step() {
    have_fonts();
    let folder = Folder::new("collector-attach");
    let text = script(&LINES);
    let file = folder.file("a.ass", &text);
    let mut app = english();
    open(&mut app, file.clone());
    collector(&mut app, "Fonts used: 4. Not found: 2. Lacking characters: 1");
    action(&mut app, "Attach fonts to the script");
    app.press("Start!").unwrap();
    see(&mut app, "Files saved in the script: 2");
    app.press("Start!").unwrap();
    see(&mut app, "Files saved in the script: 0. Left as they were: 2");
    app.press("Close").unwrap();
    app.settle();
    app.press_key("mod+s").unwrap();
    soon(&mut app, "the fonts", |_| {
        std::fs::read_to_string(&file).unwrap().contains("[Fonts]\r\nfontname: arial_0.ttf\r\n")
    });
    app.press_key("mod+z").unwrap();
    app.press_key("mod+s").unwrap();
    soon(&mut app, "the script as it was", |_| std::fs::read_to_string(&file).unwrap() == text);
}

/// A path that is typed starts at the script, and a search that is stopped by
/// closing the dialog does not hold up the next.
#[test]
fn closing_and_typing() {
    have_fonts();
    let folder = Folder::new("collector-again");
    let file = folder.file("a.ass", script(&LINES));
    let mut storage = vec![("language", "en"), ("collect_action", "folder"), ("collect_folder", "new/fonts")];
    storage.push(("collect_zip", ""));
    let mut app =
        start(&nsh_testing::MemoryStorage::new(storage.into_iter().map(|(k, v)| (k.to_owned(), v.to_owned()))));
    app.wait_for("File").unwrap();
    open(&mut app, file);
    for _ in 0..3 {
        choose(&mut app, &["File", "Fonts Collector…"]);
        app.press_key("Escape").unwrap();
    }
    collector(&mut app, "Fonts used: 4. Not found: 2. Lacking characters: 1");
    app.press("Start!").unwrap();
    see(&mut app, "Files saved in fonts: 2");
    assert_eq!(std::fs::read(folder.0.join("new").join("fonts").join("arial.ttf")).unwrap(), b"regular");
}

#[test]
fn a_font_that_the_script_has() {
    have_fonts();
    let folder = Folder::new("collector-own");
    let file = folder.file("a.ass", script(&[("Sign", "a")]));
    let mut app = english();
    open(&mut app, file);
    choose(&mut app, &["File", "Attachments…"]);
    app.on_open_dialog(vec![folder.file("box.ttf", BOX)]).unwrap();
    app.press("Attach Font…").unwrap();
    see(&mut app, "Files attached: 1");
    app.press_key("Escape").unwrap();
    app.settle();
    collector(&mut app, "KaniSub Box");
    see(&mut app, "The script");
    assert!(!app.shows("Not found"));
}

#[test]
fn the_keyboard_does_all_of_it() {
    have_fonts();
    let folder = Folder::new("collector-keys");
    let file = folder.file("a.ass", script(&LINES));
    // Only as Linux does the engine tell a view of the keys pressed in it.
    let mut app = start_on(Os::Linux, &storage("en"), None);
    app.wait_for("File").unwrap();
    open(&mut app, file);
    collector(&mut app, "Fonts used: 4. Not found: 2. Lacking characters: 1");
    app.press_key("end").unwrap();
    app.press_key("up").unwrap();
    see(&mut app, "Lines: 1");
    app.press_key("home").unwrap();
    see(&mut app, "Characters it lacks: ท ย ไ");
    app.press_key("Escape").unwrap();
    app.settle();
    assert!(!app.shows("Fonts Collector"));
}

/// The longest that the interface was busy with one thing, in microseconds.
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

/// A script of 100,000 lines, each with a font of its tags: the interface
/// goes on, and the search can be stopped. The bound is loose because this is
/// a debug build; docs/decisions has what the program takes.
#[test]
fn a_large_script_holds_up_nothing() {
    have_fonts();
    let folder = Folder::new("collector-large");
    let lines: Vec<_> = (0..100_000).map(|n| LINES[n % LINES.len()]).collect();
    let file = folder.file("large.ass", script(&lines));
    let mut app = start_root(Root::of::<Beating>(), Os::Windows, &storage("en"), None);
    app.wait_for("File").unwrap();
    open(&mut app, file);
    app.settle();
    std::thread::sleep(Duration::from_millis(200));
    app.settle();
    LONGEST.store(0, Relaxed);
    let began = Instant::now();
    collector(&mut app, "Fonts used: 4. Not found: 2. Lacking characters: 1");
    let (took, longest) = (began.elapsed(), Duration::from_micros(LONGEST.load(Relaxed)));
    println!("the fonts of 100,000 lines: {took:.1?}, the longest pause {longest:.1?}");
    see(&mut app, "Lines: 16667");
    assert!(longest < Duration::from_millis(100), "the interface was busy for {longest:?}");
}
