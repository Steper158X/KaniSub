//! The tools on the picture: what a drag or a key there makes of the lines.

mod common;

use common::*;
use nsh_core::{Point, geometry::px};
use nsh_testing::{Headless, TouchAction, TouchPointer};

const TEXT: &str = "label:Text of the line";

/// Lines for a picture of 320 × 180, two of them on the first one of a blank
/// video of that size.
fn script(texts: &[&str]) -> String {
    let mut script = "[Script Info]\nScriptType: v4.00+\nPlayResX: 320\nPlayResY: 180\n\n[V4+ Styles]\nFormat: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding\nStyle: Default,Arial,20,&H00FFFFFF,&H000000FF,&H00000000,&H00000000,0,0,0,0,100,100,0,0,1,2,2,2,10,10,10,1\n\n[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\n".to_owned();
    for text in texts {
        script += &format!("Dialogue: 0,0:00:00.00,0:00:05.00,Default,,0,0,0,,{text}\n");
    }
    script + "Dialogue: 0,0:01:00.00,0:01:05.00,Default,,0,0,0,,elsewhere\n"
}

struct Desk {
    app: Headless,
    _folder: Folder,
}

impl Desk {
    fn new(name: &str, texts: &[&str]) -> Self {
        // SAFETY: every test sets the same, before anything reads it.
        unsafe { std::env::set_var("KANISUB_AUDIO", "nowhere") };
        let folder = Folder::new(&format!("visual-{name}"));
        let file = folder.file("a.ass", script(texts));
        let mut app = english();
        open_blank_video(&mut app);
        let address = format!("file:///{}", file.display().to_string().replace('\\', "/"));
        app.drop_files("CPS", vec![address]).unwrap();
        soon(&mut app, "the script", |app| app.shows("elsewhere"));
        let mut desk = Desk { app, _folder: folder };
        // The keyboard goes to the slider, as when the user presses there.
        desk.act(vec![desk.down((300.0, 10.0)), TouchAction::Up]);
        desk
    }

    fn key(&mut self, keys: &str) {
        self.app.press_key(keys).unwrap();
        self.app.settle();
    }

    fn text(&self) -> String {
        self.app.screen().input_text(TEXT).unwrap().unwrap_or_default().to_owned()
    }

    /// Where a place of the script is in the panel.
    fn place(&self, x: f32, y: f32) -> Point<nsh_core::Points> {
        let size = self.app.screen().layout("label:Picture").unwrap().expect("a picture").bounds.size;
        let (width, height) = (f32::from(size.width), f32::from(size.height));
        let scale = (width / 320.0).min(height / 180.0);
        let along = |x: f32, room: f32, size: f32| px((room - size * scale) / 2.0 + x * scale);
        Point::new(along(x, width, 320.0), along(y, height, 180.0))
    }

    fn act(&mut self, actions: Vec<TouchAction>) {
        self.app.touch(&[TouchPointer::new(1, actions)]).unwrap();
        self.app.settle();
    }

    fn down(&self, (x, y): (f32, f32)) -> TouchAction {
        TouchAction::Down { target: "label:Picture".to_owned(), position: Some(self.place(x, y)) }
    }

    fn to(&self, (x, y): (f32, f32)) -> TouchAction {
        TouchAction::Move { position: self.place(x, y) }
    }

    fn drag(&mut self, from: (f32, f32), to: (f32, f32)) {
        let middle = ((from.0 + to.0) / 2.0, (from.1 + to.1) / 2.0);
        self.act(vec![self.down(from), self.to(middle), self.to(to), TouchAction::Up]);
    }

    /// The numbers of a tag, rounded: the picture has no even size here.
    fn numbers(&self, tag: &str) -> Vec<i32> {
        let text = self.text();
        let from = text.find(tag).unwrap_or_else(|| panic!("no {tag} in {text}")) + tag.len();
        let end = text[from..].find(['\\', '}']).unwrap() + from;
        let parts = text[from..end].trim_matches(['(', ')']).split([',', ' ']);
        parts.filter_map(|part| part.parse::<f32>().ok()).map(|n| n.round() as i32).collect()
    }
}

#[test]
fn a_drag_is_one_step() {
    let mut desk = Desk::new("drag", &[r"{\pos(100,100)\b1}one", "two"]);
    desk.key("s");
    let (from, to) = ((100.0, 100.0), (150.0, 60.0));
    // While the button is held the script stays as it is.
    desk.act(vec![desk.down(from), desk.to((120.0, 90.0)), desk.to(to)]);
    assert_eq!(desk.text(), r"{\pos(100,100)\b1}one");
    desk.act(vec![TouchAction::Up]);
    assert_eq!(desk.numbers("\\pos"), [150, 60]);
    assert!(desk.text().starts_with(r"{\b1\pos(") && desk.text().ends_with(")}one"), "{}", desk.text());
    desk.key("ctrl+z");
    assert_eq!(desk.text(), r"{\pos(100,100)\b1}one");
    desk.key("ctrl+y");
    assert_eq!(desk.numbers("\\pos"), [150, 60]);
}

#[test]
fn escape_puts_a_drag_back() {
    let mut desk = Desk::new("escape", &[r"{\pos(100,100)}one", r"{\pos(200,100)}two"]);
    desk.key("s");
    // The other line is taken, which selects it; that goes back too.
    desk.act(vec![desk.down((200.0, 100.0)), desk.to((250.0, 60.0))]);
    assert_eq!(desk.text(), r"{\pos(200,100)}two");
    desk.key("escape");
    assert_eq!(desk.text(), r"{\pos(100,100)}one");
    desk.act(vec![desk.to((260.0, 60.0)), TouchAction::Up]);
    desk.key("ctrl+down");
    assert_eq!(desk.text(), r"{\pos(200,100)}two");
}

#[test]
fn a_double_press_puts_the_line_there() {
    let mut desk = Desk::new("standard", &["one"]);
    let press = |desk: &mut Desk| desk.act(vec![desk.down((80.0, 40.0)), TouchAction::Up]);
    press(&mut desk);
    assert_eq!(desk.text(), "one");
    press(&mut desk);
    assert_eq!(desk.numbers("\\pos"), [80, 40]);
    choose(&mut desk.app, &["Video", "Copy Coordinates"]);
    choose(&mut desk.app, &["Edit", "Paste Lines"]);
    soon(&mut desk.app, "the coordinates", |app| {
        app.screen().input_text(TEXT).unwrap().is_some_and(|text| !text.contains("one"))
    });
    let copied = desk.text();
    let copied: Vec<i32> = copied.split(',').map(|n| n.parse::<f32>().unwrap().round() as i32).collect();
    assert_eq!(copied, [80, 40]);
}

#[test]
fn every_tool_writes_its_tag() {
    let mut desk = Desk::new("each", &[r"{\pos(160,90)}one"]);
    let first = desk.text();
    for (key, tags) in
        [("d", &["\\frz"][..]), ("f", &["\\frx", "\\fry"]), ("g", &["\\fscx", "\\fscy"]), ("h", &["\\clip("])]
    {
        desk.key(key);
        desk.drag((200.0, 90.0), (230.0, 120.0));
        for tag in tags {
            assert!(desk.text().contains(tag), "{key}: {}", desk.text());
        }
        desk.key("ctrl+z");
        assert_eq!(desk.text(), first, "{key}");
    }
    // A line without a clip is drawn on at once.
    desk.key("j");
    for place in [(20.0, 20.0), (100.0, 20.0), (60.0, 100.0)] {
        desk.act(vec![desk.down(place), TouchAction::Up]);
    }
    assert_eq!(desk.numbers("\\clip"), [20, 20, 100, 20, 60, 100]);
}

#[test]
fn keys_move_handles_and_join() {
    let mut desk = Desk::new("keys", &[r"{\pos(100,100)}one"]);
    desk.key("s");
    // On the slider the arrows go through the frames, as in Aegisub.
    desk.key("right");
    assert_eq!(desk.text(), r"{\pos(100,100)}one");
    desk.key("k");
    for key in ["right", "right", "shift+down"] {
        desk.key(key);
    }
    assert_eq!(desk.numbers("\\pos"), [102, 110]);
    desk.key("ctrl+z");
    assert_eq!(desk.text(), r"{\pos(100,100)}one");
    desk.key("escape");
    desk.key("right");
    assert_eq!(desk.text(), r"{\pos(100,100)}one");
}

#[test]
fn what_is_off_says_why() {
    let mut desk = Desk::new("off", &["one"]);
    desk.key("d");
    assert!(!desk.app.screen().texts().iter().any(|text| text.contains("not on this picture")));
    choose(&mut desk.app, &["Video", "Go to the Selected Line Automatically"]);
    desk.key("ctrl+down");
    assert!(desk.app.shows("The selected line is not on this picture. Ctrl+1 goes to it."));
    // Nothing is drawn on a line that is not there.
    desk.drag((100.0, 90.0), (120.0, 120.0));
    assert_eq!(desk.text(), "elsewhere");
}

#[test]
fn the_buttons_can_go() {
    let mut desk = Desk::new("bar", &[r"{\pos(100,100)}one"]);
    let is_there = |desk: &Desk| desk.app.screen().layout("label:Drag (S)").unwrap().is_some();
    assert!(is_there(&desk));
    choose(&mut desk.app, &["Video", "Visual Tools", "Show the Tools Beside the Picture"]);
    desk.app.settle();
    assert!(!is_there(&desk));
    desk.drag((100.0, 100.0), (150.0, 60.0));
    assert_eq!(desk.text(), r"{\pos(100,100)}one");
    // Asking for a tool brings them back.
    desk.key("s");
    assert!(is_there(&desk));
}

#[test]
fn each_tool_has_its_own_buttons() {
    let mut desk = Desk::new("own", &["one"]);
    let there = |desk: &Desk, name: &str| desk.app.screen().layout(&format!("label:{name}")).unwrap().is_some();
    // From one with buttons of its own right to the other.
    for (key, drag, clip) in [("s", true, false), ("j", false, true), ("s", true, false), ("d", false, false)] {
        desk.key(key);
        assert_eq!(there(&desk, "Stand Still or Move (\\pos, \\move)"), drag, "{key}");
        assert_eq!(there(&desk, "Draw Freehand"), clip, "{key}");
    }
}

#[test]
fn the_menu_says_what_a_tool_needs() {
    // SAFETY: every test sets the same, before anything reads it.
    unsafe { std::env::set_var("KANISUB_AUDIO", "nowhere") };
    let mut app = english();
    choose(&mut app, &["Video", "Visual Tools"]);
    app.settle();
    for tool in ["Coordinates and Position", "Drag", "Rotate Z", "Rotate XY", "Scale", "Clip to a Rectangle"] {
        assert!(app.shows(&format!("{tool} – open a video first")), "{tool}: {:?}", app.screen().texts());
    }
    assert!(app.shows("Show the Tools Beside the Picture"));
}
