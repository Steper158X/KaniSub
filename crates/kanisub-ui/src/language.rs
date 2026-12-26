//! That switching the language leaves nothing on the screen in the old one,
//! with everything open that can be.

use std::{
    cell::Cell,
    collections::{BTreeMap, BTreeSet},
    io::Cursor,
    sync::{Arc, OnceLock},
};

use kanisub_core::{
    Style, charset,
    format::{Loss, LossKind as Kind},
    matroska,
    recovery::Kind as CopyKind,
    releases::Release,
};
use kanisub_media::{Made, Missing};
use nsh_core::{
    keymap::When,
    platform::{Languages, Locale},
    prelude::*,
};
use nsh_testing::{Headless, MemoryStorage};

use crate::{
    LOCALES,
    ask::question,
    audio,
    command::Command,
    editor::{Editor, Modal, Status, Why},
    linked::{Linked, Source},
    platform::{export::Written, files::Place},
    recovery::Copy,
    styles::{Ask, Editing, List},
    tool::Tool,
    tracks::Purpose,
    updates::{self, Shown},
    video,
};

/// Every dialog there is. [`number`] has to know them all.
fn every(editor: Editor) -> Vec<Modal> {
    let place = |name: &str| Place::of(name).unwrap();
    let copy = |name: &str, kind| Copy {
        file: String::new(),
        name: name.to_owned(),
        origin: String::new(),
        kind,
        time: "1".to_owned(),
        lines: 7,
    };
    let text: Vec<u8> = "1\n00:00:01,000 --> 00:00:02,000\n\u{a0}\u{b4}\u{e9}\n".chars().map(|c| c as u8).collect();
    let film = include_bytes!("../../kanisub-core/tests/data/subtitles.mks");
    let tracks = || Arc::new(matroska::tracks(Cursor::new(&film[..])).unwrap());
    let losses = [
        Kind::Times,
        Kind::Comments,
        Kind::EmptyLines,
        Kind::Tags,
        Kind::Drawings,
        Kind::Styles,
        Kind::Actors,
        Kind::Layers,
        Kind::Margins,
        Kind::Effects,
        Kind::Attachments,
        Kind::Extradata,
        Kind::Script,
    ];
    let mut linked = Linked::default();
    linked.video = Some(Source::Made(video::blank::FIRST));
    linked.audio = Some(Source::Made(Made::Noise));
    (linked.timecodes, linked.keyframes) = (Some(place("times.txt")), Some(place("keys.txt")));
    linked.is_far = true;
    vec![
        Modal::Jump,
        Modal::PasteOver,
        Modal::Preferences,
        Modal::About,
        Modal::VisualHelp,
        Modal::BlankVideo,
        Modal::Details,
        Modal::Discard(question().0),
        Modal::Leave { unsaved: vec![editor, editor], answer: question().0 },
        Modal::Charset {
            file: ("a.srt".to_owned(), Arc::new(text.clone())),
            found: charset::detect(&text).unwrap(),
            answer: question().0,
        },
        Modal::Import(question().0),
        Modal::Losses {
            name: "a.srt".to_owned(),
            losses: losses.map(|kind| Loss { kind, lines: 3, first: 4 }).to_vec(),
            answer: question().0,
        },
        Modal::Copies {
            crashed: true,
            copies: vec![copy("a", CopyKind::Autosave), copy("b", CopyKind::Original)],
            answer: question().0,
        },
        Modal::Linked { linked, missing: vec!["c.txt".to_owned()], answer: question().0 },
        Modal::Finish(question().0),
        Modal::Tracks { name: "a.mks".to_owned(), tracks: tracks(), purpose: Purpose::Script, answer: question().0 },
        Modal::Taking { name: "a.mks".to_owned(), share: signal(40), answer: question().0 },
        Modal::Properties,
        Modal::Attachments,
        Modal::Fit,
        Modal::Glossary(None),
        Modal::Term(crate::glossary::Draft::default()),
        Modal::Fonts,
        Modal::Kanji,
        Modal::KaraokeHelp,
        Modal::Update(Shown::Looking),
        Modal::Update(Shown::Newest),
        Modal::Update(Shown::New(Release::new("v9.0.0", true, "- 1").unwrap())),
        Modal::Update(Shown::Failed(updates::Why::NoWay)),
        Modal::Update(Shown::Failed(updates::Why::NotSecure)),
        Modal::Update(Shown::Failed(updates::Why::NoAnswer)),
        Modal::Update(Shown::Failed(updates::Why::Limit(5))),
        Modal::Update(Shown::Failed(updates::Why::NoBrowser("a".to_owned()))),
        Modal::Replace { folder: "b".to_owned(), names: vec!["c.ttf".to_owned()], answer: question().0 },
        Modal::Style(Editing { list: List::Script, at: Some(0), style: Style::default() }),
        Modal::NewStorage,
        Modal::Missed { folder: "e".to_owned(), instead: Some("f".to_owned()), answer: question().0 },
        Modal::AskStyles(Ask::Overwrite(vec!["a".to_owned()]), question().0),
        Modal::ImportStyles {
            name: "a.ass".to_owned(),
            styles: std::rc::Rc::new(vec![Style::default()]),
            answer: question().0,
        },
    ]
}

/// A new dialog belongs into [`every`] too.
fn number(modal: &Modal) -> usize {
    match modal {
        Modal::Jump => 0,
        Modal::PasteOver => 1,
        Modal::Preferences => 2,
        Modal::About => 3,
        Modal::BlankVideo => 4,
        Modal::Details => 5,
        Modal::Discard(_) => 6,
        Modal::Charset { .. } => 7,
        Modal::Import(_) => 8,
        Modal::Losses { .. } => 9,
        Modal::Copies { .. } => 10,
        Modal::Linked { .. } => 11,
        Modal::Finish(_) => 12,
        Modal::Tracks { .. } => 13,
        Modal::Taking { .. } => 14,
        Modal::Properties => 15,
        Modal::Style(_) => 16,
        Modal::NewStorage => 17,
        Modal::AskStyles(..) => 18,
        Modal::ImportStyles { .. } => 19,
        Modal::Replace { .. } => 20,
        Modal::Attachments => 21,
        Modal::Fit => 22,
        Modal::Fonts => 23,
        Modal::VisualHelp => 24,
        Modal::Kanji => 25,
        Modal::KaraokeHelp => 26,
        Modal::Missed { .. } => 27,
        Modal::Glossary(_) => 28,
        Modal::Term(_) => 29,
        Modal::Update(shown) => match shown {
            Shown::Looking => 30,
            Shown::Newest => 31,
            Shown::New(_) => 32,
            Shown::Failed(updates::Why::NoWay) => 33,
            Shown::Failed(updates::Why::NotSecure) => 34,
            Shown::Failed(updates::Why::NoAnswer) => 35,
            Shown::Failed(updates::Why::Limit(_)) => 36,
            Shown::Failed(updates::Why::NoBrowser(_)) => 37,
        },
        Modal::Leave { .. } => 38,
    }
}
const DIALOGS: usize = 39;

/// Something of each kind that says more than its own words.
fn statuses() -> Vec<Status> {
    let name = || "a.ass".to_owned();
    let missing = || Missing::Files("b".into());
    vec![
        Status::Failed(Why::Command),
        Status::Failed(Why::Reading),
        Status::Failed(Why::Original),
        Status::Carried { name: name(), used: 2, left_out: 1 },
        Status::Exported(name(), Written { failed: vec![("c.ttf".to_owned(), "d".to_owned())], ..Written::default() }),
        Status::Sound(audio::Stage::Failed(name(), Why::Halfway)),
        Status::Sound(audio::Stage::NeedsFfmpeg(name(), missing())),
        Status::Video(video::Stage::Failed(name(), Why::Halfway)),
        Status::Video(video::Stage::NoSubtitles(missing())),
    ]
}

/// What commands and entries of menus are called, in the language of the first
/// test that opened a dialog: only a running app can say it.
pub static NAMES: OnceLock<Vec<String>> = OnceLock::new();

fn names() -> Vec<String> {
    let commands = Command::ALL.iter().map(|(command, _)| command.label());
    commands.chain(crate::menu::names()).collect()
}

/// In tests, F24 opens the next dialog and the next tool.
pub fn probe(editor: Editor) {
    let next = Cell::new(0);
    on_key_with(
        "f24",
        KeyOptions { when: When::Always, over_focused: true.into(), ..KeyOptions::default() },
        move |_| {
            let at = next.replace(next.get() + 1);
            NAMES.get_or_init(names);
            let mut modals = every(editor);
            modals.sort_by_key(number);
            // Nothing opens where a number is missing or there twice, and the
            // test looks for that: a panic in here would not be noticed.
            let modal = modals.into_iter().nth(at).filter(|modal| number(modal) == at);
            editor.modal.set(modal);
            editor.status.set(statuses().swap_remove(at % statuses().len()));
            // Behind the dialogs, and after the last one, one tool after another.
            editor.open_tool(Tool::ALL[at % Tool::ALL.len()]);
        },
    );
}

fn speak(app: &mut Headless, language: &str) {
    let locale = Locale::parse(language).unwrap();
    app.set_environment(language, |environment| {
        environment.locale = locale;
        environment.locale_settings.languages = Languages::one(locale);
    })
    .unwrap();
    app.settle();
}

/// What is on the screen, to see and to hear.
fn all(app: &Headless) -> BTreeSet<String> {
    let mut said: BTreeSet<String> = app.screen().texts().into_iter().map(str::to_owned).collect();
    let mut nodes = vec![app.screen().accessibility(None).unwrap().unwrap()];
    while let Some(node) = nodes.pop() {
        said.extend([node.label, node.value, node.description].into_iter().flatten());
        nodes.extend(node.children);
    }
    said
}

fn has_dialog(app: &Headless) -> bool {
    let mut nodes = vec![app.screen().accessibility(None).unwrap().unwrap()];
    while let Some(node) = nodes.pop() {
        if node.role == Some(AccessibilityRole::Dialog) {
            return true;
        }
        nodes.extend(node.children);
    }
    false
}

pub type Texts = BTreeMap<String, String>;

pub fn texts(of: &str) -> Texts {
    let (_, json) = LOCALES.iter().find(|(tag, _)| *tag == of).unwrap();
    serde_json::from_str(json).unwrap()
}

/// Whether `said` is `text` with something in the place of its arguments.
pub fn is_of(said: &str, text: &str) -> bool {
    let mut parts = text.split("%{").enumerate().map(|(n, part)| match n {
        0 => part,
        _ => part.split_once('}').map_or("", |(_, rest)| rest),
    });
    let Some(mut left) = said.strip_prefix(parts.next().unwrap_or_default()) else { return false };
    let parts: Vec<&str> = parts.collect();
    if parts.is_empty() {
        return left.is_empty();
    }
    for part in &parts {
        let Some(at) = left.find(part) else { return false };
        left = &left[at + part.len()..];
    }
    left.is_empty() || parts.last().is_some_and(|last| last.is_empty())
}

const OF_KEYS: [&str; 8] = [
    "language.name",
    "encoding.default",
    "styles.delete",
    "attachments.delete",
    "grid.left",
    "grid.right",
    "styles.left",
    "styles.right",
];

/// Texts of `old` on the screen that are said another way now.
fn left_over(app: &Headless, old: &Texts, now: &Texts) -> Vec<String> {
    let has_words =
        |text: &str| text.split("%{").any(|p| p.rsplit('}').next().unwrap_or(p).chars().any(char::is_alphabetic));
    let same = |said: &str| now.values().any(|text| has_words(text) && is_of(said, text));
    let is_old = |said: &str| {
        let differ = |(key, text): (&String, &String)| {
            // A style and some keys have these names in any language.
            !OF_KEYS.contains(&key.as_str()) && now[key] != *text && has_words(text) && is_of(said, text)
        };
        old.iter().any(differ)
    };
    all(app).into_iter().filter(|said| is_old(said) && !same(said)).collect()
}

/// Goes to the other language and back, and looks for what stays behind.
fn switch(app: &mut Headless, what: &str) {
    let (thai, english) = (texts("th"), texts("en"));
    let before = all(app);
    speak(app, "en");
    assert_eq!(left_over(app, &thai, &english), [""; 0], "{what} in English");
    // Nothing put together from Thai pieces either. Languages keep their names,
    // and files what is in them.
    let is_thai = |said: &&String| said.chars().any(|c| ('\u{e00}'..'\u{e80}').contains(&c));
    // The words that show a font are in both alphabets.
    let own = ["ไทย", "ไทยเต็ม", "ไทย (tha)", "ไทย (tha) ไทยเต็ม", "ด้", "กขค Abc", "กขค น้ำใจ Aa 123"];
    let is_own = |said: &&String| !own.contains(&said.as_str());
    let shown = all(app);
    let left: Vec<_> = shown.iter().filter(is_thai).filter(is_own).collect();
    assert!(left.is_empty(), "{what} in English still says {left:?}");
    speak(app, "th");
    assert_eq!(left_over(app, &english, &thai), [""; 0], "{what} in Thai");
    assert_eq!(all(app), before, "{what} there and back");
}

fn start(language: &str) -> Headless {
    let blank = ("blank_video".to_owned(), "?dummy:60:36000:320:180:0:0:0:".to_owned());
    let mut config =
        nsh_engine::EngineConfig::new(nsh_engine::Root::of::<crate::App>().translations(crate::translations()));
    config.ui_sets = vec![nsh_base::registry()];
    config.viewport = nsh_core::Size { width: px(1586.0), height: px(862.0) };
    config.environment.os = nsh_core::platform::Os::Windows;
    config.storage = Some(MemoryStorage::new([blank]));
    let mut app = Headless::start(config).unwrap();
    app.first_render().unwrap();
    speak(&mut app, language);
    app
}

/// Opens all there is, one after another, and has `look` see each.
pub fn everywhere(language: &str, look: &mut dyn FnMut(&mut Headless, &str)) {
    let mut app = start(language);
    let texts = texts(language);
    let say = |key: &str| texts[key].clone();
    assert!(app.shows(&say("menu.file")));
    look(&mut app, "the empty window");

    // With a picture and a sound, and both of a line's texts.
    for (key, empty) in [("video.blank", "video.empty"), ("audio.blank", "audio.empty")] {
        app.press(&say(key)).unwrap();
        app.settle();
        // Its button, for the keyboard reaches a dialog a moment later.
        if app.shows(&say("blank.rate")) {
            app.press(&say("blank.ok")).unwrap();
        }
        for _ in 0..500 {
            app.settle();
            if !app.shows(&say(empty)) && !app.shows(&say("blank.rate")) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(!app.shows(&say(empty)), "{:?}", app.screen().texts());
    }
    look(&mut app, "every panel");
    for keys in ["mod+shift+1", "mod+shift+2", "mod+shift+3", "mod+shift+5", "mod+shift+4"] {
        app.press_key(keys).unwrap();
        app.settle();
        look(&mut app, keys);
    }
    for key in ["file", "edit", "subtitle", "timing", "video", "audio", "view", "tools", "help"] {
        app.press(&say(&format!("menu.{key}"))).unwrap();
        app.settle();
        look(&mut app, key);
        app.press_key("escape").unwrap();
        app.settle();
    }
    for dialog in 0..=DIALOGS + Tool::ALL.len() {
        app.press_key("f24").unwrap();
        app.settle();
        assert_eq!(has_dialog(&app), dialog < DIALOGS, "dialog {dialog}: is it in `every` and `number`?");
        // The post-processor counts beside the interface.
        for _ in 0..200 {
            if !app.shows(&say("post.counting")) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
            app.settle();
        }
        look(&mut app, &format!("dialog {dialog}"));
        if !app.shows(&say("preferences.program")) {
            continue;
        }
        for page in ["audio", "video", "interface", "colours", "keys"] {
            // Some are menus too.
            let name = say(&format!("preferences.{page}"));
            let press = |app: &mut Headless, which: &str| app.press(&format!("{name}{which}"));
            press(&mut app, "")
                .or_else(|_| press(&mut app, " >> nth=0"))
                .or_else(|_| press(&mut app, " >> nth=1"))
                .unwrap();
            app.settle();
            look(&mut app, page);
        }
    }
}

#[test]
fn nothing_stays_in_the_old_language() {
    everywhere("th", &mut switch);
}

/// A dialog that is not made with [`shell`](crate::dialogs::shell) would have
/// neither.
#[test]
fn every_dialog_is_in_the_middle_with_the_window_dimmed_behind_it() {
    let mut app = start("en");
    let mut shade = None;
    // The last is what a window of 1280 × 720 has at 200 %.
    let sizes = [(1586.0, 862.0), (1000.0, 700.0), (640.0, 360.0)];
    for dialog in 0..DIALOGS {
        app.press_key("f24").unwrap();
        app.settle();
        for (width, height) in sizes {
            let what = format!("dialog {dialog} at {width} × {height}");
            app.set_viewport(nsh_core::Size { width: px(width), height: px(height) }).unwrap();
            app.settle();
            let screen = app.screen();
            assert_eq!(screen.count("role:dialog").unwrap(), 1, "{what}");
            assert_eq!(screen.count("id:behind-dialog").unwrap(), 1, "{what} is not dimmed, or twice");
            let behind = screen.layout("id:behind-dialog").unwrap().unwrap().bounds;
            let place = [behind.origin.x, behind.origin.y, behind.size.width, behind.size.height].map(|side| side.0);
            assert_eq!(place, [0.0, 0.0, width, height], "{what} does not dim all");
            let style = screen.view_style("id:behind-dialog").unwrap().unwrap();
            let now = (style.background_color, style.effective_opacity);
            assert!(now.0.is_some() && now.1 > 0.0, "{what} dims nothing");
            assert_eq!(*shade.get_or_insert(now), now, "{what} has a shade of its own");
            let frame = screen.layout("id:dialog").unwrap().unwrap().bounds;
            let (left, top) = (frame.origin.x.0, frame.origin.y.0);
            let (right, bottom) = (width - left - frame.size.width.0, height - top - frame.size.height.0);
            assert!((left - right).abs() < 1.5 && (top - bottom).abs() < 1.5, "{what} is not in the middle: {frame:?}");
            assert!(left > 0.0 && top > 0.0, "{what} is larger than the window: {frame:?}");
        }
    }
}
