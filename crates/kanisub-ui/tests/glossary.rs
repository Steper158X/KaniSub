//! The glossary of a series: found beside the script, shown at the line, told
//! to AI programs, looked after in its dialog.

mod common;

use std::{fs, path::Path};

use common::{programs::*, *};
use kanisub_core::glossary::{Glossary, Kind, file};
use nsh_testing::Headless;
use serde_json::json;

const SCRIPT: &str = "[Script Info]
ScriptType: v4.00+
PlayResX: 1920
PlayResY: 1080

[V4+ Styles]
Format: Name, Fontname, Fontsize
Style: Default,Tahoma,60

[Events]
Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text
Dialogue: 0,0:00:01.00,0:00:04.00,Default,Ann,0,0,0,,The Dragon\\NGate is open, Bob.
Dialogue: 0,0:00:04.00,0:00:07.00,Default,Bob,0,0,0,,Then we go home.
Dialogue: 0,0:00:07.00,0:00:10.00,Default,Cat,0,0,0,,Dragon gate? Never heard of it.
";

const GLOSSARY: &str = r#"{
"kanisub_glossary": 1,
"words": [
{"word": ["Dragon Gate"], "translation": ["ประตูมังกร", "ด่านมังกร"], "kind": "place", "note": "A town"},
{"word": ["winter"], "translation": ["หน้าหนาว"], "kind": "term"}
],
"characters": [
{"names": ["Ann"], "translation": ["แอน"], "self": "ฉัน", "others": "คุณ", "endings": "ค่ะ", "to": [{"name": "Bob", "self": "เรา", "others": "นาย"}]},
{"names": ["Bob"], "translation": ["บ๊อบ"], "self": "ผม"}
]
}
"#;

/// A series of its own with a script and, if there is one, its glossary.
fn series(name: &str, glossary: Option<&str>) -> (Folder, std::path::PathBuf) {
    let folder = Folder::new(name);
    let script = folder.file("Show - 01.ass", SCRIPT);
    if let Some(glossary) = glossary {
        folder.file("Show.glossary.kanisub", glossary);
    }
    (folder, script)
}

fn kept(folder: &Path) -> Glossary {
    let text = fs::read_to_string(folder.join("Show.glossary.kanisub")).unwrap_or_default();
    file::read(&text).map(|read| read.glossary).unwrap_or_default()
}

/// Waits until the file has what `is_so` wants.
fn soon_kept(app: &mut Headless, folder: &Folder, what: &str, is_so: impl Fn(&Glossary) -> bool) {
    soon(app, what, |_| is_so(&kept(&folder.0)));
}

/// The app with the script of `folder`, translating it.
fn translating(script: &Path) -> Headless {
    translating_in("tabs", script)
}

fn translating_in(open_in: &str, script: &Path) -> Headless {
    let mut app = ready_in(open_in, None, script);
    translate(&mut app);
    app
}

const TEXT: &str = "label:Translation of the line";

/// The keyboard is in the translation, and all of it is selected.
fn all_of(app: &mut Headless) {
    app.type_text(TEXT, "").unwrap();
    key(app, "mod+a");
}

/// What the line has for a translation.
fn write(app: &mut Headless, text: &str) {
    all_of(app);
    app.type_text(TEXT, text).unwrap();
    app.settle();
}

fn signs(app: &Headless) -> usize {
    app.screen().texts().iter().filter(|text| **text == "≠").count()
}

fn fill(app: &mut Headless, field: &str, text: &str) {
    let field = format!("label:{field}");
    app.clear(&field).unwrap();
    app.type_text(&field, text).unwrap();
    app.settle();
    key(app, "enter");
}

/// The list of a dialog takes the keyboard a moment after that opened, and
/// Enter is the dialog's again a moment after something used it.
fn settled(app: &mut Headless) {
    std::thread::sleep(std::time::Duration::from_millis(60));
    app.settle();
}

/// The same in the glossary itself, where Enter closes it.
fn put(app: &mut Headless, field: &str, text: &str) {
    settled(app);
    let field = format!("label:{field}");
    app.clear(&field).unwrap();
    app.type_text(&field, text).unwrap();
    app.settle();
    key(app, "tab");
}

#[test]
fn an_entry_is_seen_on_its_line_and_told_to_a_program() {
    let _turn = turn();
    let (_folder, script) = series("glossary-thin", Some(GLOSSARY));
    let mut app = ready(None, &script);
    translate(&mut app);
    see(&mut app, "Dragon Gate → ประตูมังกร");
    see(&mut app, "Bob → บ๊อบ");
    see(&mut app, "Ann: ฉัน → คุณ · ค่ะ · to Bob: เรา → นาย");

    let claude = Client::new("claude");
    let open = claude.call(&mut app, "get_open_subtitles", json!({})).unwrap();
    assert_eq!(open["open"][0]["glossary"], json!({ "words": 2, "characters": 2 }));
    let id = open["open"][0]["script"].as_str().unwrap().to_owned();
    let read = claude.call(&mut app, "read_lines", json!({ "script": id })).unwrap();
    // Only what these lines need.
    let words = read["glossary"]["words"].as_array().unwrap();
    assert_eq!(words.len(), 1, "{read}");
    assert_eq!(words[0]["translation"], json!(["ประตูมังกร", "ด่านมังกร"]));
    assert_eq!(read["glossary"]["characters"].as_array().unwrap().len(), 2);
    let two = json!({ "script": id, "from": 2, "count": 1 });
    let read = claude.call(&mut app, "read_lines", two).unwrap();
    assert!(read["glossary"]["words"].is_null(), "{read}");
    assert_eq!(read["glossary"]["characters"][0]["names"], "Bob");
}

#[test]
fn without_a_glossary_there_is_nothing_of_it() {
    let _turn = turn();
    let (folder, script) = series("glossary-none", None);
    let mut app = translating(&script);
    let texts = app.screen().texts();
    assert!(!texts.iter().any(|text| text.to_lowercase().contains("glossary")), "{texts:?}");
    key(&mut app, "f6");
    see(&mut app, "Words (0)");
    key(&mut app, "escape");
    // Only an entry makes a file.
    assert_eq!(fs::read_dir(&folder.0).unwrap().count(), 1);
}

#[test]
fn a_word_goes_into_the_translation() {
    let _turn = turn();
    let (_folder, script) = series("glossary-insert", Some(GLOSSARY));
    let mut app = translating(&script);
    see(&mut app, "Dragon Gate → ประตูมังกร");
    all_of(&mut app);
    key(&mut app, "alt+g");
    app.type_text(TEXT, "เปิดแล้วนะ").unwrap();
    key(&mut app, "alt+g");
    key(&mut app, "alt+g");
    see(&mut app, "No glossary word is left to insert in this line");
    save(&mut app, &script, &["ประตูมังกรเปิดแล้วนะบ๊อบ"]);
    // Or with a click.
    key(&mut app, "pagedown");
    key(&mut app, "pagedown");
    all_of(&mut app);
    app.press("Dragon Gate → ประตูมังกร").unwrap();
    app.settle();
    app.type_text(TEXT, "เหรอ").unwrap();
    save(&mut app, &script, &["ประตูมังกรเปิดแล้วนะบ๊อบ", "Then we go home.", "ประตูมังกรเหรอ"]);
}

#[test]
fn a_line_without_the_word_is_marked_until_told_otherwise() {
    let _turn = turn();
    let (folder, script) = series("glossary-marks", Some(GLOSSARY));
    let mut app = translating(&script);
    see(&mut app, "Dragon Gate → ประตูมังกร");
    // Nothing is translated, so nothing is wrong.
    assert_eq!(signs(&app), 0);
    write(&mut app, "ประตูมังกรเปิดแล้ว บ๊อบ");
    assert_eq!(signs(&app), 0);
    // The other accepted one, broken into two rows.
    write(&mut app, "ด่าน\\Nมังกรเปิดแล้ว บ๊อบ");
    assert_eq!(signs(&app), 0);
    write(&mut app, "ประตูเปิดแล้ว บ๊อบ");
    soon(&mut app, "a sign", |app| signs(app) == 1);
    app.right_click("Dragon Gate → ประตูมังกร").unwrap();
    app.settle();
    app.press("Don't Mark in This Line").unwrap();
    soon(&mut app, "no sign", |app| signs(app) == 0);
    soon_kept(&mut app, &folder, "the line left", |now| now.words[0].unmarked.lines.len() == 1);
    // The other line with the word is marked still, until no line is.
    key(&mut app, "pagedown");
    key(&mut app, "pagedown");
    write(&mut app, "ไม่เคยได้ยินเลย");
    soon(&mut app, "a sign", |app| signs(app) == 1);
    app.right_click("Dragon Gate → ประตูมังกร").unwrap();
    app.settle();
    app.press("Never Mark This Word").unwrap();
    soon(&mut app, "no sign", |app| signs(app) == 0);
    soon_kept(&mut app, &folder, "the word left", |now| now.words[0].unmarked.everywhere);
    // And nothing of all this is in the script.
    save(&mut app, &script, &["ประตูเปิดแล้ว บ๊อบ"]);
    assert!(!fs::read_to_string(&script).unwrap().to_lowercase().contains("glossary"));
}

#[test]
fn the_first_entry_begins_the_file_beside_the_script() {
    let _turn = turn();
    let (folder, script) = series("glossary-first", None);
    let mut app = translating(&script);
    write(&mut app, "ประตูมังกร");
    key(&mut app, "mod+a");
    key(&mut app, "mod+shift+g");
    see(&mut app, "Add to Glossary");
    fill(&mut app, "Word in the original", "Dragon Gate");
    see(&mut app, "In the glossary: Dragon Gate");
    see(&mut app, "Dragon Gate → ประตูมังกร");
    soon_kept(&mut app, &folder, "the file", |now| now.words.len() == 1);
    assert_eq!(kept(&folder.0).words[0].translations, ["ประตูมังกร"]);
    save(&mut app, &script, &["ประตูมังกร"]);
    // The next episode finds it.
    let next = folder.file("Show - 02.ass", SCRIPT);
    open(&mut app, &next);
    translate(&mut app);
    see(&mut app, "Dragon Gate → ประตูมังกร");
}

#[test]
fn the_dialog_makes_changes_and_takes_them_back() {
    let _turn = turn();
    let (folder, script) = series("glossary-dialog", Some(GLOSSARY));
    let mut app = translating(&script);
    see(&mut app, "Dragon Gate → ประตูมังกร");
    key(&mut app, "f6");
    see(&mut app, "Words (2)");
    put(&mut app, "Translation", "ประตูเมืองมังกร | ด่านมังกร");
    soon_kept(&mut app, &folder, "the change", |now| now.words[0].translations[0] == "ประตูเมืองมังกร");
    app.press("New Entry").unwrap();
    app.settle();
    app.type_text("label:Word in the original", "Moon").unwrap();
    app.settle();
    key(&mut app, "enter");
    see(&mut app, "Words (3)");
    put(&mut app, "Translation", "พระจันทร์");
    soon_kept(&mut app, &folder, "the new one", |now| {
        now.words.len() == 3 && now.words[2].translations == ["พระจันทร์"] && now.words[2].name() == "Moon"
    });
    fill(&mut app, "Search the glossary", "จันทร์");
    app.press("Delete Entries").unwrap();
    see(&mut app, "Words (2)");
    key(&mut app, "mod+z");
    see(&mut app, "Words (3)");
    key(&mut app, "mod+y");
    see(&mut app, "Words (2)");
    app.press("Undo").unwrap();
    app.press("Undo").unwrap();
    app.press("Undo").unwrap();
    app.press("Undo").unwrap();
    soon_kept(&mut app, &folder, "all back", |now| {
        now.words.len() == 2 && now.words[0].translations == ["ประตูมังกร", "ด่านมังกร"]
    });
    // Characters from the actors: Cat is the one that is not here yet.
    app.press("Characters (2)").unwrap();
    app.settle();
    app.press("Fill from Actors").unwrap();
    see(&mut app, "Characters (3)");
    see(&mut app, "Characters added: 1");
    soon_kept(&mut app, &folder, "Cat", |now| now.characters.last().is_some_and(|one| one.name() == "Cat"));
}

/// Whatever in it has the keyboard.
#[test]
fn escape_closes_and_enter_is_the_main_button() {
    let _turn = turn();
    let (folder, script) = series("glossary-keys", Some(GLOSSARY));
    let mut app = translating(&script);
    see(&mut app, "Dragon Gate → ประตูมังกร");
    let stops = |app: &mut Headless, count: usize| (0..count).for_each(|_| key(app, "tab"));
    // The fields, the kind, the tick and the buttons, and once around.
    for stop in 0..8 {
        key(&mut app, "mod+shift+g");
        see(&mut app, "Add to Glossary");
        stops(&mut app, stop);
        key(&mut app, "escape");
        assert!(!app.shows("Add to Glossary"), "Escape at stop {stop}");
    }
    // An open list goes first.
    key(&mut app, "mod+shift+g");
    app.press("label:Kind").unwrap();
    see(&mut app, "Place");
    key(&mut app, "escape");
    assert!(app.shows("Add to Glossary") && !app.shows("Place"));
    app.type_text("label:Word in the original", "Moon").unwrap();
    // On to the list of kinds: it is closed, so Enter is not its own.
    stops(&mut app, 2);
    key(&mut app, "enter");
    see(&mut app, "In the glossary: Moon");
    assert!(!app.shows("Add to Glossary"));
    // Open, it is.
    key(&mut app, "mod+shift+g");
    settled(&mut app);
    app.type_text("label:Word in the original", "Sun").unwrap();
    stops(&mut app, 2);
    for stroke in ["space", "down", "down", "enter"] {
        key(&mut app, stroke);
    }
    assert!(app.shows("Add to Glossary") && app.shows("Place"), "{:?}", app.screen().texts());
    settled(&mut app);
    key(&mut app, "enter");
    soon_kept(&mut app, &folder, "the place", |now| {
        now.word("Sun").is_some_and(|at| now.words[at].kind == Kind::Place)
    });

    for page in ["Words (4)", "Characters (2)"] {
        for stop in 0..20 {
            key(&mut app, "f6");
            see(&mut app, "Words (4)");
            app.press(page).unwrap();
            stops(&mut app, stop);
            key(&mut app, "escape");
            assert!(!app.shows("Words (4)"), "Escape at stop {stop} of {page}");
        }
    }
    // What is in the field is taken before it closes.
    key(&mut app, "f6");
    see(&mut app, "Words (4)");
    settled(&mut app);
    fill(&mut app, "Translation", "ประตูใหญ่");
    soon(&mut app, "it is closed", |app| !app.shows("Words (4)"));
    soon_kept(&mut app, &folder, "the translation", |now| now.words[0].translations == ["ประตูใหญ่"]);
    // A new entry, and whom somebody speaks to, are made by it first.
    key(&mut app, "f6");
    see(&mut app, "Words (4)");
    settled(&mut app);
    app.press("New Entry").unwrap();
    app.settle();
    fill(&mut app, "Word in the original", "Star");
    see(&mut app, "Words (5)");
    app.press("Characters (2)").unwrap();
    app.settle();
    app.type_text("label:To >> nth=1", "Cat").unwrap();
    app.type_text("label:Calls self >> nth=2", "หนู").unwrap();
    key(&mut app, "enter");
    soon_kept(&mut app, &folder, "Cat", |now| now.characters[0].manners.len() == 2);
    // And a search goes to what it found.
    fill(&mut app, "Search the glossary", "Bob");
    assert!(app.shows("Words (5)"));
    settled(&mut app);
    key(&mut app, "enter");
    soon(&mut app, "it is closed", |app| !app.shows("Words (5)"));
}

#[test]
fn two_windows_have_the_same_glossary() {
    let _turn = turn();
    let (folder, script) = series("glossary-two", Some(GLOSSARY));
    let other = folder.file("Show - 02.ass", SCRIPT);
    let (mut one, mut two) = (translating(&script), translating(&other));
    for app in [&mut one, &mut two] {
        see(app, "Dragon Gate → ประตูมังกร");
        key(app, "f6");
        app.settle();
    }
    // Both change it at the same time, in different places.
    put(&mut one, "Translation", "ประตูใหญ่");
    two.press("Characters (2)").unwrap();
    two.settle();
    put(&mut two, "Calls self >> nth=0", "หนู");
    let is_both = |now: &Glossary| now.words[0].translations == ["ประตูใหญ่"] && now.characters[0].own == "หนู";
    let start = std::time::Instant::now();
    while !is_both(&kept(&folder.0)) {
        one.settle();
        two.settle();
        assert!(start.elapsed().as_secs() < 10, "{:?}", kept(&folder.0));
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    key(&mut two, "escape");
    see(&mut two, "Dragon Gate → ประตูใหญ่");
    key(&mut one, "escape");
    soon(&mut one, "the way of the other window", |app| {
        app.screen().texts().iter().any(|text| text.starts_with("Ann: หนู"))
    });
}

#[test]
fn damaged_and_foreign_files_harm_nothing() {
    let _turn = turn();
    let damaged = GLOSSARY.replace("{\"word\": [\"winter\"]", "{\"word\": winter\"]");
    let (folder, script) = series("glossary-damaged", Some(&damaged));
    // What is said about the glossary comes after the file is opened.
    let opened = || {
        let mut app = english();
        app.on_open_dialog(vec![script.clone()]).unwrap();
        key(&mut app, "mod+o");
        see(&mut app, "Then we go home.");
        translate(&mut app);
        app
    };
    let mut app = opened();
    see(&mut app, "Dragon Gate → ประตูมังกร");
    see(&mut app, "The glossary “Show” is damaged. Entries that could not be read: 1. A copy of the file is kept.");
    drop(app);
    let foreign = "\u{0}\u{1}not one at all";
    folder.file("Show.glossary.kanisub", foreign);
    let mut app = opened();
    see(&mut app, "Show.glossary.kanisub is not a glossary, or is damaged. It stays as it is.");
    write(&mut app, "ก");
    key(&mut app, "mod+shift+g");
    fill(&mut app, "Word in the original", "Moon");
    see(&mut app, "In the glossary: Moon");
    // The new one takes another name.
    soon(&mut app, "a second file", |_| folder.0.join("Show 2.glossary.kanisub").exists());
    assert_eq!(fs::read_to_string(folder.0.join("Show.glossary.kanisub")).unwrap(), foreign);
}

#[test]
fn a_script_never_saved_has_one_that_goes_along() {
    let _turn = turn();
    let (folder, data) = (Folder::new("glossary-unsaved"), Folder::new("glossary-unsaved-data"));
    let storage = nsh_testing::MemoryStorage::new([("language".to_owned(), "en".to_owned())]);
    let mut app = start_in(&storage, Some(&data.0));
    app.wait_for("File").unwrap();
    key(&mut app, "mod+shift+g");
    fill(&mut app, "Word in the original", "Moon");
    counted(&mut app, "In the glossary: Moon");
    let inside = || {
        let files = fs::read_dir(data.0.join("glossaries")).into_iter().flatten().flatten();
        files.filter(|file| file.file_name().to_string_lossy().starts_with("Unsaved ")).count()
    };
    // On a busy computer the clock may refuse a move, or go on before the timer is there: one move is not enough.
    let begun = std::time::Instant::now();
    while inside() != 1 {
        assert!(begun.elapsed().as_secs() < 10, "it never came into the folder of the app: {:?}", app.screen().texts());
        let _ = app.fast_forward(std::time::Duration::from_millis(100));
        app.settle();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let script = folder.0.join("Show - 01.ass");
    app.on_save_dialog(Some(script)).unwrap();
    key(&mut app, "mod+s");
    for _ in 0..400 {
        let _ = app.fast_forward(std::time::Duration::from_millis(20));
        app.settle();
        if !kept(&folder.0).words.is_empty() && inside() == 0 {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    panic!("it never went along: {:?}", app.screen().texts());
}

#[test]
fn a_table_goes_out_and_comes_back() {
    let _turn = turn();
    let (folder, script) = series("glossary-table", Some(GLOSSARY));
    let mut app = translating(&script);
    see(&mut app, "Dragon Gate → ประตูมังกร");
    key(&mut app, "f6");
    let table = folder.0.join("words.csv");
    app.on_save_dialog(Some(table.clone())).unwrap();
    app.press("Export CSV…").unwrap();
    see(&mut app, "Exported to words.csv");
    let text = fs::read_to_string(&table).unwrap();
    // The sign that Excel reads Thai by.
    assert!(text.starts_with('\u{feff}') && text.contains("ประตูมังกร"), "{text}");
    fs::write(&table, text.replace("หน้าหนาว", "ฤดูหนาว") + "Moon,พระจันทร์\r\n").unwrap();
    app.on_open_dialog(vec![table]).unwrap();
    app.press("Import CSV…").unwrap();
    see(&mut app, "Entries added: 1, changed: 1");
    soon_kept(&mut app, &folder, "both", |now| {
        now.words.len() == 3 && now.words[1].translations == ["ฤดูหนาว"] && now.words[0].note == "A town"
    });
    key(&mut app, "mod+z");
    see(&mut app, "Words (2)");
}

#[test]
fn what_a_program_proposes_waits_beside() {
    let _turn = turn();
    let (folder, script) = series("glossary-offers", Some(GLOSSARY));
    let mut app = translating(&script);
    see(&mut app, "Dragon Gate → ประตูมังกร");
    let before = kept(&folder.0);
    let claude = Client::new("claude");
    let id = claude.script(&mut app);
    let all = json!({
        "script": id,
        "words": [{ "word": "Moon", "translation": "พระจันทร์" }, { "word": "dragon gate", "translation": "x" }],
        "characters": [{ "names": ["Cat"], "self": "หนู" }, { "names": ["Bob"], "others": "เธอ", "self": "ข้า" }],
    });
    let done = claude.call(&mut app, "propose_glossary", all).unwrap();
    assert_eq!((&done["kept"], done["refused"].as_array().unwrap().len()), (&json!(3), 1), "{done}");
    see(&mut app, "claude proposed entries for the glossary: 3");
    assert_eq!(kept(&folder.0), before);
    app.press("Glossary proposals: 3…").unwrap();
    see(&mut app, "Proposed (3)");
    see(&mut app, "พระจันทร์");
    app.press("Take").unwrap();
    see(&mut app, "Proposed (2)");
    soon_kept(&mut app, &folder, "the word", |now| now.words.len() == 3 && now.words[2].name() == "Moon");
    app.press("Take All Proposals").unwrap();
    // What Bob had stays, what was empty is filled.
    soon_kept(&mut app, &folder, "the characters", |now| {
        now.characters.len() == 3 && now.characters[1].own == "ผม" && now.characters[1].other == "เธอ"
    });

    // A translation that is not as in the glossary is kept, and said to be so.
    key(&mut app, "escape");
    let lines = claude.lines(&mut app, &id, "untranslated");
    let done = claude.propose(&mut app, &id, &[(&lines[0].1, "ประตูเปิดแล้ว"), (&lines[1].1, "กลับบ้านกัน")]);
    assert_eq!((&done["kept"], &done["kept_without_problems"]), (&json!(2), &json!(1)), "{done}");
    let wrong = done["problems"][0]["wrong"].to_string();
    assert!(wrong.contains("Dragon Gate is ประตูมังกร"), "{wrong}");
}

// --- The switch ---

/// Turns all of it off or on where the user does.
fn turn_it(app: &mut Headless) {
    key(app, "alt+o");
    app.press("Interface").unwrap();
    app.settle();
    app.press("label:Use a glossary while translating").unwrap();
    app.settle();
    key(app, "escape");
}

fn says_glossary(app: &Headless) -> bool {
    app.screen().texts().iter().any(|text| text.to_lowercase().contains("glossary"))
}

fn written(app: &Headless) -> String {
    app.screen().input_text(TEXT).unwrap().unwrap().to_owned()
}

#[test]
fn turned_off_there_is_nothing_of_it_and_turned_on_all_is_there_again() {
    let _turn = turn();
    let (folder, script) = series("glossary-off", Some(GLOSSARY));
    let mut app = translating_in("windows", &script);
    see(&mut app, "Dragon Gate → ประตูมังกร");
    write(&mut app, "เปิดแล้ว");
    soon(&mut app, "a sign", |app| signs(app) == 1);
    // A change that is not in the file yet when it is turned off.
    key(&mut app, "mod+shift+g");
    fill(&mut app, "Word in the original", "Moon");
    see(&mut app, "In the glossary: Moon");
    turn_it(&mut app);
    let texts = app.screen().texts().join("\n");
    assert!(!says_glossary(&app), "{texts}");
    assert!(!texts.contains("ประตูมังกร") && !texts.contains("Ann: ฉัน") && signs(&app) == 0, "{texts}");
    assert_eq!(written(&app), "เปิดแล้ว");
    soon_kept(&mut app, &folder, "what was due", |now| now.word("Moon").is_some());

    // No key and no menu has anything of it.
    all_of(&mut app);
    for keys in ["f6", "mod+shift+g", "alt+g"] {
        key(&mut app, keys);
    }
    assert!(!app.shows("Add to Glossary") && !app.shows("Words (3)"));
    assert_eq!(written(&app), "เปิดแล้ว");
    app.press("Tools").unwrap();
    see(&mut app, "Preferences…");
    assert!(!app.shows("Glossary…") && !app.shows("Add to Glossary…"), "{:?}", app.screen().texts());
    key(&mut app, "escape");
    // Nor is there one for another script: this one would be said to be damaged.
    fs::create_dir(folder.0.join("else")).unwrap();
    let next = folder.file("else/Other - 01.ass", SCRIPT);
    let damaged = GLOSSARY.replace("{\"word\": [\"winter\"]", "{\"word\": winter\"]");
    folder.file("else/Other.glossary.kanisub", &damaged);
    save(&mut app, &script, &["เปิดแล้ว"]);
    open(&mut app, &next);
    translate(&mut app);
    settled(&mut app);
    assert!(!says_glossary(&app) && !app.shows("Dragon Gate → ประตูมังกร"));
    turn_it(&mut app);
    see(&mut app, "Dragon Gate → ประตูมังกร");
    see(&mut app, "The glossary “Other” is damaged. Entries that could not be read: 1. A copy of the file is kept.");

    // In the middle of a line, and somebody else goes on with the file.
    open(&mut app, &script);
    see(&mut app, "Dragon Gate → ประตูมังกร");
    write(&mut app, "ประตู");
    turn_it(&mut app);
    let now = fs::read_to_string(folder.0.join("Show.glossary.kanisub")).unwrap();
    folder.file("Show.glossary.kanisub", now.replace("ประตูมังกร", "ประตูใหญ่"));
    assert!(!says_glossary(&app));
    turn_it(&mut app);
    see(&mut app, "Dragon Gate → ประตูใหญ่");
    assert_eq!(written(&app), "ประตู");
    key(&mut app, "f6");
    see(&mut app, "Words (3)");
}

#[test]
fn a_program_hears_nothing_of_one_that_is_off() {
    let _turn = turn();
    let (folder, script) = series("glossary-off-ai", Some(GLOSSARY));
    let mut app = translating(&script);
    see(&mut app, "Dragon Gate → ประตูมังกร");
    let claude = Client::new("claude");
    let id = claude.script(&mut app);
    let moon = json!({ "script": id, "words": [{ "word": "Moon", "translation": "พระจันทร์" }] });
    claude.call(&mut app, "propose_glossary", moon.clone()).unwrap();
    see(&mut app, "Glossary proposals: 1…");

    turn_it(&mut app);
    assert!(!app.shows("Glossary proposals: 1…"));
    let open = claude.call(&mut app, "get_open_subtitles", json!({})).unwrap();
    let read = claude.call(&mut app, "read_lines", json!({ "script": id })).unwrap();
    let line = read["lines"][0]["line"].as_str().unwrap();
    let done = claude.propose(&mut app, &id, &[(line, "เปิดแล้ว")]);
    for said in [&open, &read, &done] {
        assert!(!said.to_string().to_lowercase().contains("glossary"), "{said}");
    }
    let refused = claude.call(&mut app, "propose_glossary", moon).unwrap_err();
    assert!(refused.starts_with("The person has turned the glossary off in KaniSub"), "{refused}");
    assert!(!refused.trim_end_matches('.').contains(". "), "one sentence: {refused}");

    turn_it(&mut app);
    see(&mut app, "Glossary proposals: 1…");
    let open = claude.call(&mut app, "get_open_subtitles", json!({})).unwrap();
    assert_eq!(open["open"][0]["glossary"]["words"], 2);
    assert_eq!(open["open"][0]["glossary_proposals_waiting"], 1);
    assert_eq!(kept(&folder.0).words.len(), 2);
}

#[test]
fn one_that_waits_for_a_file_comes_back_too() {
    let _turn = turn();
    let folder = Folder::new("glossary-off-unsaved");
    let mut app = english();
    translate(&mut app);
    key(&mut app, "mod+shift+g");
    fill(&mut app, "Word in the original", "Moon");
    see(&mut app, "In the glossary: Moon");
    turn_it(&mut app);
    app.on_save_dialog(Some(folder.0.join("Show - 01.ass"))).unwrap();
    key(&mut app, "mod+s");
    see(&mut app, "Saved Show - 01.ass");
    assert!(kept(&folder.0).words.is_empty());
    turn_it(&mut app);
    soon_kept(&mut app, &folder, "it beside the script", |now| now.word("Moon").is_some());
}

#[test]
fn two_tabs_have_the_same_glossary_at_once() {
    let _turn = turn();
    let (folder, first) = series("glossary-tabs", None);
    let second = folder.file("Show - 02.ass", SCRIPT);
    let mut app = translating(&first);
    open(&mut app, &second);
    translate(&mut app);
    // Begun in one, it is there in the other before it is written.
    write(&mut app, "ประตูมังกร");
    key(&mut app, "mod+a");
    key(&mut app, "mod+shift+g");
    see(&mut app, "Add to Glossary");
    fill(&mut app, "Word in the original", "Dragon Gate");
    see(&mut app, "Dragon Gate → ประตูมังกร");
    key(&mut app, "mod+tab");
    assert!(app.shows("Dragon Gate → ประตูมังกร"), "{:?}", app.screen().texts());
    soon_kept(&mut app, &folder, "the file", |now| now.words.len() == 1);
    // What one changes shows in the other, and each takes back its own.
    key(&mut app, "f6");
    put(&mut app, "Translation", "ประตูใหญ่");
    settled(&mut app);
    key(&mut app, "escape");
    app.settle();
    see(&mut app, "Dragon Gate → ประตูใหญ่");
    key(&mut app, "mod+tab");
    assert!(app.shows("Dragon Gate → ประตูใหญ่"));
    // Saved elsewhere or closed, the other goes on with it.
    key(&mut app, "mod+s");
    see(&mut app, "Saved Show - 02.ass");
    key(&mut app, "mod+w");
    soon(&mut app, "one file", |app| !app.shows("Show - 02.ass"));
    assert!(app.shows("Dragon Gate → ประตูใหญ่"));
    soon_kept(&mut app, &folder, "the change", |now| now.words[0].translations == ["ประตูใหญ่"]);
}

fn start_with(data: &Folder) -> Headless {
    let storage = nsh_testing::MemoryStorage::new([("language".to_owned(), "en".to_owned())]);
    let mut app = start_in(&storage, Some(&data.0));
    app.wait_for("File").unwrap();
    app
}

fn open_in(app: &mut Headless, script: &Path) {
    app.on_open_dialog(vec![script.to_owned()]).unwrap();
    key(app, "mod+o");
    see(app, "Then we go home.");
    translate(app);
}

fn read_only(file: &Path, on: bool) {
    let mut rights = fs::metadata(file).unwrap().permissions();
    rights.set_readonly(on);
    fs::set_permissions(file, rights).unwrap();
}

/// What was put into a glossary whose file cannot be written is there the next
/// time, and goes into the file once it can be written.
#[test]
fn what_could_not_be_written_is_there_the_next_time() {
    let _turn = turn();
    let (folder, script) = series("glossary-read-only", Some(GLOSSARY));
    let data = Folder::new("glossary-read-only-data");
    let file = folder.0.join("Show.glossary.kanisub");
    let mut app = start_with(&data);
    open_in(&mut app, &script);
    see(&mut app, "Dragon Gate → ประตูมังกร");
    read_only(&file, true);
    key(&mut app, "mod+shift+g");
    fill(&mut app, "Word in the original", "Moon");
    counted(&mut app, "In the glossary: Moon");
    let is_said = |app: &Headless| app.screen().texts().iter().any(|text| text.contains("glossary could not be saved"));
    for _ in 0..200 {
        let _ = app.fast_forward(std::time::Duration::from_millis(50));
        app.settle();
        if is_said(&app) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(is_said(&app), "{:?}", app.screen().texts());
    drop(app);

    // Somebody else changes the file before the next time.
    read_only(&file, false);
    fs::write(&file, GLOSSARY.replace("หน้าหนาว", "ฤดูหนาว")).unwrap();
    let mut app = start_with(&data);
    open_in(&mut app, &script);
    for _ in 0..400 {
        let _ = app.fast_forward(std::time::Duration::from_millis(50));
        app.settle();
        if kept(&folder.0).word("Moon").is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let now = kept(&folder.0);
    assert!(now.word("Moon").is_some(), "{now:?}");
    assert_eq!(now.words[1].translations, ["ฤดูหนาว"]);
    drop(app);

    // It came back once: what is deleted now stays so.
    fs::write(&file, GLOSSARY).unwrap();
    let mut app = start_with(&data);
    open_in(&mut app, &script);
    see(&mut app, "Dragon Gate → ประตูมังกร");
    for _ in 0..60 {
        let _ = app.fast_forward(std::time::Duration::from_millis(50));
        app.settle();
    }
    assert!(kept(&folder.0).word("Moon").is_none());
}

/// The other tab hears of what another program wrote at the last moment too.
#[test]
fn a_tab_that_closes_brings_in_what_others_wrote() {
    let _turn = turn();
    let (folder, first) = series("glossary-closing", Some(GLOSSARY));
    let second = folder.file("Show - 02.ass", SCRIPT);
    let mut app = translating(&first);
    open(&mut app, &second);
    translate(&mut app);
    see(&mut app, "Dragon Gate → ประตูมังกร");
    key(&mut app, "f6");
    put(&mut app, "Translation", "ประตูใหญ่");
    settled(&mut app);
    fs::write(folder.0.join("Show.glossary.kanisub"), GLOSSARY.replace("ฉัน", "หนู")).unwrap();
    key(&mut app, "escape");
    key(&mut app, "mod+w");
    soon(&mut app, "one file", |app| !app.shows("Show - 02.ass"));
    soon_kept(&mut app, &folder, "both changes", |now| {
        now.words[0].translations == ["ประตูใหญ่"] && now.characters[0].own == "หนู"
    });
    see(&mut app, "Dragon Gate → ประตูใหญ่");
    soon(&mut app, "the way of the others", |app| app.screen().texts().iter().any(|text| text.starts_with("Ann: หนู")));
}
