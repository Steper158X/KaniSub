//! What the interface says of the folder with its data. One test, because a
//! host tells of it once.

mod common;

use std::fs;

use common::*;
use kanisub_ui::platform::home::{Home, tell};

#[test]
fn a_portable_one_says_where_its_data_is_and_follows_its_files() {
    let folder = Folder::new("home");
    let (before, now, instead) = (folder.0.join("before/KaniSub"), folder.0.join("now/KaniSub"), folder.0.join("own"));
    for place in [&before, &now, &instead] {
        fs::create_dir_all(place).unwrap();
    }
    // Both were beside the program, and one stayed behind when it moved.
    let (moved, stayed) = (folder.0.join("before/moved.srt"), folder.file("before/stayed.srt", ""));
    fs::write(folder.0.join("now/moved.srt"), "").unwrap();
    let text = |path: &std::path::Path| path.to_str().unwrap().to_owned();
    let storage = nsh_testing::MemoryStorage::new([
        ("language".to_owned(), "en".to_owned()),
        ("program_folder".to_owned(), text(&before)),
        ("recent".to_owned(), serde_json::json!([text(&moved), text(&stayed)]).to_string()),
    ]);
    tell(Home { program: Some(now.clone()), missed: Some(now.join("data")), instead: Some(instead.clone()) });

    let mut app = start_in(&storage, Some(&instead));
    let title = "KaniSub Cannot Write to Its Folder";
    soon(&mut app, title, |app| app.shows(title));
    let says = |app: &nsh_testing::Headless, path: &std::path::Path| {
        app.screen().texts().iter().any(|said| said.contains(path.to_str().unwrap()))
    };
    assert!(says(&app, &instead));
    app.press_key("escape").unwrap();
    // Only then it looks for lost work, and keeps copies.
    soon(&mut app, "the folder of copies", |_| instead.join("recovery").is_dir());
    let kept: Vec<std::path::PathBuf> = serde_json::from_str(&storage.entries()["recent"]).unwrap();
    assert_eq!(kept, [folder.0.join("now/moved.srt"), stayed]);
    // A picture of this one, sent to others, does not tell the name of the user.
    choose(&mut app, &["Help", "About KaniSub"]);
    app.settle();
    assert!(app.shows("About KaniSub") && !says(&app, &instead));
    drop(app);

    // Once is enough.
    let app = &mut start_in(&storage, Some(&instead));
    soon(app, "the menu", |app| app.shows("File"));
    app.settle();
    assert!(!app.shows(title));
}
