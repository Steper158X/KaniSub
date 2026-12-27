//! Recovery copies through the interface. That the lock of a killed process
//! is free is not to be seen here: `docs/decisions/recovery.md` says how that
//! was tried.

mod common;

use std::{
    fs,
    path::{Path, PathBuf},
    time::Duration,
};

use common::*;
use kanisub_core::recovery::{Kind, Session, copy_name};
use nsh_testing::Headless;

const TWO: &str = "1\n00:00:01,000 --> 00:00:02,000\none\n\n2\n00:00:03,000 --> 00:00:04,000\ntwo\n";

fn start_at(folder: &Path) -> Headless {
    let mut app = start_in(&storage("en"), Some(folder));
    see(&mut app, "File");
    app
}

fn see(app: &mut Headless, text: &str) {
    soon(app, text, |app| app.shows(text));
}

fn open(app: &mut Headless, file: &Path) {
    app.on_open_dialog(vec![file.to_owned()]).unwrap();
    app.press_key("mod+o").unwrap();
    let name = file.file_name().unwrap().to_str().unwrap();
    see(app, &format!("Opened {name}, lines: 2"));
}

fn files(folder: &Path, ending: &str) -> Vec<PathBuf> {
    let files = fs::read_dir(folder.join("recovery")).unwrap().map(|file| file.unwrap().path());
    let mut files: Vec<_> = files.filter(|file| file.to_str().unwrap().ends_with(ending)).collect();
    files.sort();
    files
}

/// Whether a session in `folder` names a copy that is there, and nothing is
/// being written.
fn is_kept(folder: &Path) -> bool {
    let copies = files(folder, ".AUTOSAVE.ass");
    let names = |session: &PathBuf| {
        let session = Session::parse(&fs::read_to_string(session).unwrap_or_default());
        session.copy.is_some_and(|copy| copies.iter().any(|path| path.ends_with(&copy)))
    };
    files(folder, "-part").is_empty() && files(folder, ".session").iter().any(names)
}

/// Lets the time pass after which a copy is due, and the copy be written.
fn a_copy_is_due(app: &mut Headless, folder: &Path) {
    app.settle();
    assert!(!is_kept(folder));
    app.fast_forward(Duration::from_secs(51)).unwrap();
    soon(app, "the copy", |_| is_kept(folder));
}

/// What a killed KaniSub leaves: the files as they are now, and no lock.
fn killed(from: &Path, to: &Path) {
    fs::create_dir_all(to.join("recovery")).unwrap();
    for file in files(from, "").into_iter().filter(|file| file.extension().is_none_or(|e| e != "lock")) {
        fs::copy(&file, to.join("recovery").join(file.file_name().unwrap())).unwrap();
    }
}

#[test]
fn work_that_was_not_saved_is_offered_and_restored() {
    let (scripts, data, next) = (Folder::new("crash-files"), Folder::new("crash-data"), Folder::new("crash-next"));
    let file = scripts.file("mine.srt", TWO);
    let mut app = start_at(&data.0);
    open(&mut app, &file);
    app.press_key("mod+delete").unwrap();
    a_copy_is_due(&mut app, &data.0);
    assert_eq!(files(&data.0, ".AUTOSAVE.ass").len(), 1, "{:?}", files(&data.0, ""));
    assert_eq!(fs::read_to_string(&file).unwrap(), TWO);
    killed(&data.0, &next.0);

    // Another starts while the first still runs: that one did not crash.
    let beside = start_at(&data.0);
    assert!(!beside.shows("Restore Unsaved Work?"));
    drop(beside);

    // The work is not only offered but, once restored, safe again.
    for _ in 0..2 {
        let mut app = start_at(&next.0);
        see(&mut app, "Restore Unsaved Work?");
        assert!(app.shows("mine.srt") && app.shows("lines: 1"));
        app.press("Restore").unwrap();
        see(&mut app, "Restored mine.srt, lines: 1. It is not saved yet.");
        assert_eq!(grid(&app, &["one", "two"]), ["two"]);
        soon(&mut app, "the next session", |_| files(&next.0, ".session").len() == 1 && is_kept(&next.0));
        let after = Folder::new("crash-after");
        killed(&next.0, &after.0);
        drop(app);
        fs::remove_dir_all(next.0.join("recovery")).unwrap();
        killed(&after.0, &next.0);
    }

    // It is saved only where the user says.
    let mut app = start_at(&next.0);
    see(&mut app, "Restore Unsaved Work?");
    app.press("Restore").unwrap();
    see(&mut app, "Restored mine.srt, lines: 1. It is not saved yet.");
    let other = scripts.0.join("other.srt");
    app.on_save_dialog(Some(other.clone())).unwrap();
    app.press_key("mod+s").unwrap();
    see(&mut app, "Saved other.srt");
    assert_eq!(fs::read_to_string(&file).unwrap(), TWO);
    assert!(fs::read_to_string(&other).unwrap().contains("two"));
}

#[test]
fn an_orderly_end_offers_nothing() {
    let (scripts, data) = (Folder::new("end-files"), Folder::new("end-data"));
    let file = scripts.file("mine.srt", TWO);
    let mut app = start_at(&data.0);
    open(&mut app, &file);
    app.press_key("mod+delete").unwrap();
    a_copy_is_due(&mut app, &data.0);
    app.press_window_close("main").unwrap();
    see(&mut app, "Unsaved Changes");
    app.press("Do Not Save").unwrap();
    soon(&mut app, "the end", |_| files(&data.0, ".lock").is_empty());
    assert!(files(&data.0, ".session").is_empty());
    drop(app);

    // What was let go of can still be had.
    let mut app = start_at(&data.0);
    soon(&mut app, "its lock", |_| !files(&data.0, ".session").is_empty());
    assert!(!app.shows("Restore Unsaved Work?"));
    choose(&mut app, &["File", "Open a Recovery Copy…"]);
    see(&mut app, "Autosaved");
    app.press("Restore").unwrap();
    see(&mut app, "Restored mine.ass, lines: 1. It is not saved yet.");
}

#[test]
fn the_first_save_keeps_the_file_as_it_was() {
    let (scripts, data) = (Folder::new("first-files"), Folder::new("first-data"));
    let file = scripts.file("mine.srt", TWO);
    let mut app = start_at(&data.0);
    open(&mut app, &file);
    for _ in 0..2 {
        app.press_key("mod+delete").unwrap();
        app.press_key("mod+s").unwrap();
        see(&mut app, "Saved mine.srt");
    }
    let kept = files(&data.0, ".ORIGINAL.srt");
    assert_eq!(kept.len(), 1, "{:?}", files(&data.0, ""));
    assert_eq!(fs::read_to_string(&kept[0]).unwrap(), TWO);
    assert_ne!(fs::read_to_string(&file).unwrap(), TWO);
}

#[test]
fn a_file_that_cannot_be_written_stays_unsaved() {
    let scripts = Folder::new("read-only");
    let file = scripts.file("mine.srt", TWO);
    let set = |on: bool| {
        let mut rights = fs::metadata(&file).unwrap().permissions();
        rights.set_readonly(on);
        fs::set_permissions(&file, rights).unwrap();
    };
    let mut app = english_without_tabs();
    open(&mut app, &file);
    set(true);
    app.press_key("mod+delete").unwrap();
    app.press_key("mod+s").unwrap();
    soon(&mut app, "the error", |app| app.screen().texts().iter().any(|text| text.contains("read-only")));
    set(false);
    assert_eq!(fs::read_to_string(&file).unwrap(), TWO);
    app.press_key("mod+n").unwrap();
    see(&mut app, "Unsaved Changes");
}

#[test]
fn of_two_crashes_the_other_is_offered_later() {
    let data = Folder::new("two");
    fs::create_dir_all(data.0.join("recovery")).unwrap();
    let mut copies = Vec::new();
    for (n, name) in ["a.ass", "b.ass"].into_iter().enumerate() {
        let time = 1_790_000_000_000 + n as u64;
        let copy = copy_name(name, name, Kind::Autosave, time);
        let script = format!("[Events]\nDialogue: 0,0:00:01.00,0:00:02.00,Default,,0,0,0,,{name} text\n");
        fs::write(data.0.join("recovery").join(&copy), script).unwrap();
        let session =
            Session { owner: n.to_string(), name: name.to_owned(), copy: Some(copy.clone()), ..Default::default() };
        fs::write(data.0.join(format!("recovery/{n}.session")), session.to_text()).unwrap();
        copies.push(copy);
    }
    let mut app = start_at(&data.0);
    see(&mut app, "Restore Unsaved Work?");
    assert!(app.shows("a.ass") && app.shows("b.ass"));
    app.press_key("enter").unwrap();
    app.run_for(Duration::from_millis(50)).unwrap();
    // Its own session and that of the other are left.
    soon(&mut app, "two sessions", |_| files(&data.0, ".session").len() == 2);
    assert!(app.screen().texts().iter().any(|text| text.contains("It is not saved yet.")));
}

/// Each tab has copies of its own, and after a crash all are offered together.
#[test]
fn the_work_of_every_tab_is_offered_together() {
    let (scripts, data, next) = (Folder::new("tabs-files"), Folder::new("tabs-data"), Folder::new("tabs-next"));
    let names = ["first.srt", "second.srt", "third.srt"];
    let mut app = start_at(&data.0);
    for name in names {
        open(&mut app, &scripts.file(name, TWO));
        app.press_key("mod+delete").unwrap();
        app.settle();
    }
    let copies = |folder: &Path| files(folder, ".AUTOSAVE.ass").len();
    app.fast_forward(Duration::from_secs(51)).unwrap();
    soon(&mut app, "all copies", |_| copies(&data.0) == 3 && files(&data.0, "-part").is_empty());
    std::thread::sleep(Duration::from_millis(100));
    app.settle();
    killed(&data.0, &next.0);
    drop(app);

    let mut app = start_at(&next.0);
    see(&mut app, "Restore Unsaved Work?");
    for name in names {
        assert!(app.shows(name), "{name}: {:?}", app.screen().texts());
    }
    // Without the second.
    app.press("second.srt").unwrap();
    app.settle();
    app.press("Restore").unwrap();
    soon(&mut app, "two tabs", |app| !app.shows("Restore Unsaved Work?") && app.shows("third.srt"));
    app.settle();
    assert!(app.shows("first.srt") && !app.shows("second.srt"), "{:?}", app.screen().texts());
    for _ in 0..2 {
        assert_eq!(grid(&app, &["one", "two"]), ["two"]);
        app.press_key("mod+tab").unwrap();
        app.settle();
    }
    // The one that was left out can still be had.
    app.press_key("mod+n").unwrap();
    app.settle();
    choose(&mut app, &["File", "Open a Recovery Copy…"]);
    see(&mut app, "Autosaved");
}

/// Another program or another window may have written the file meanwhile:
/// what it wrote is not lost when KaniSub writes over it.
#[test]
fn what_another_program_wrote_into_the_file_is_kept() {
    let (scripts, data) = (Folder::new("other-files"), Folder::new("other-data"));
    let file = scripts.file("mine.srt", TWO);
    let mut app = start_at(&data.0);
    open(&mut app, &file);
    app.press_key("mod+delete").unwrap();
    app.press_key("mod+s").unwrap();
    see(&mut app, "Saved mine.srt");
    // Copies are named after the time.
    app.fast_forward(Duration::from_secs(1)).unwrap();
    let theirs = TWO.replace("one", "theirs");
    fs::write(&file, &theirs).unwrap();
    app.press_key("mod+z").unwrap();
    app.press_key("mod+s").unwrap();
    see(&mut app, "Saved mine.srt. Another program had changed it: that version is with the recovery copies.");
    let kept = files(&data.0, ".ORIGINAL.srt");
    assert!(kept.iter().any(|file| fs::read_to_string(file).unwrap() == theirs), "{kept:?}");
    assert!(fs::read_to_string(&file).unwrap().contains("one"));

    // What KaniSub wrote itself is no other version.
    app.press_key("mod+delete").unwrap();
    app.press_key("mod+s").unwrap();
    soon(&mut app, "the last save", |_| !fs::read_to_string(&file).unwrap().contains("one"));
    app.settle();
    assert_eq!(files(&data.0, ".ORIGINAL.srt").len(), 2);
}

#[test]
fn where_no_copy_can_be_kept_the_other_version_is_not_lost_unasked() {
    let scripts = Folder::new("other-no-copy");
    let file = scripts.file("mine.srt", TWO);
    let mut app = english_without_tabs();
    open(&mut app, &file);
    let theirs = TWO.replace("one", "theirs");
    fs::write(&file, &theirs).unwrap();
    app.press_key("mod+delete").unwrap();
    app.press_key("mod+s").unwrap();
    see(
        &mut app,
        "Not saved: another program changed mine.srt. Save again to write over it, or save under another name.",
    );
    assert_eq!(fs::read_to_string(&file).unwrap(), theirs);
    app.press_key("mod+s").unwrap();
    see(&mut app, "Saved mine.srt");
    assert!(!fs::read_to_string(&file).unwrap().contains("theirs"));
}

/// Two copies as a crash leaves them, `b.ass` the newer, each of a
/// translation with its original.
fn two_translations(data: &Folder) -> Vec<String> {
    fs::create_dir_all(data.0.join("recovery")).unwrap();
    let mut copies = Vec::new();
    for (n, name) in ["a.ass", "b.ass"].into_iter().enumerate() {
        let copy = copy_name(name, name, Kind::Autosave, 1_790_000_000_000 + n as u64);
        let script = |text: &str| {
            let line = format!("[Events]\nDialogue: 0,0:00:01.00,0:00:02.00,Default,,0,0,0,,{text}\n");
            kanisub_core::Format::Ass.read(&line).unwrap().document
        };
        let mut document = script(&format!("before {name}"));
        document.keep_original(name);
        let original = kanisub_core::original::write(&document, kanisub_core::Format::Ass).unwrap();
        let path = data.0.join("recovery").join(&copy);
        fs::write(&path, kanisub_core::ass::write(&script(&format!("after {name}")))).unwrap();
        fs::write(format!("{}.{}", path.display(), kanisub_core::original::EXTENSION), original).unwrap();
        let session =
            Session { owner: n.to_string(), name: name.to_owned(), copy: Some(copy.clone()), ..Default::default() };
        fs::write(data.0.join(format!("recovery/{n}.session")), session.to_text()).unwrap();
        copies.push(copy);
    }
    copies
}

#[test]
fn every_restored_translation_has_its_original() {
    let data = Folder::new("two-originals");
    two_translations(&data);
    let mut app = start_at(&data.0);
    see(&mut app, "Restore Unsaved Work?");
    app.press("Restore").unwrap();
    soon(&mut app, "two tabs", |app| app.shows("a.ass") && app.shows("b.ass") && !app.shows("Restore"));
    for _ in 0..2 {
        app.settle();
        app.press_key("mod+shift+5").unwrap();
        app.settle();
        let has = |app: &Headless, text: &str| app.screen().texts().iter().any(|shown| shown.contains(text));
        let name = if has(&app, "after a.ass") { "a.ass" } else { "b.ass" };
        soon(&mut app, &format!("the original of {name}"), |app| has(app, &format!("before {name}")));
        app.press_key("mod+tab").unwrap();
    }
}

#[test]
fn a_copy_that_could_not_be_restored_is_offered_again() {
    let data = Folder::new("not-restored");
    let copies = two_translations(&data);
    let mut app = start_at(&data.0);
    see(&mut app, "Restore Unsaved Work?");
    // It cannot be read just now.
    let (path, aside) = (data.0.join("recovery").join(&copies[0]), data.0.join("aside"));
    fs::rename(&path, &aside).unwrap();
    app.press("Restore").unwrap();
    soon(&mut app, "the other", |app| app.screen().texts().iter().any(|text| text.contains("after b.ass")));
    soon(&mut app, "the end of it", |_| !data.0.join("recovery/1.session").exists());
    app.settle();
    assert!(data.0.join("recovery/0.session").exists());
}
