//! The edit box on nsh's headless engine.

mod common;

use common::{english, open_blank_video};
use nsh_core::{Point, Size, geometry::px};
use nsh_testing::{Headless, TouchAction, TouchPointer};

/// An app of one line that says `text`, the caret at its end.
fn with_line(text: &str) -> Headless {
    let mut app = english();
    app.set_clipboard(Some(format!("Dialogue: 0,0:00:01.00,0:00:03.00,Default,,0,0,0,,{text}\n")));
    app.press("Edit").unwrap();
    app.press("Paste Lines").unwrap();
    app.settle();
    app.press_key("end").unwrap();
    app
}

/// The rows the edit box shows `text` in.
fn rows(app: &Headless, text: &str) -> Vec<String> {
    let texts = app.screen().texts();
    for from in 0..texts.len() {
        let mut joined = String::new();
        for to in from..texts.len() {
            joined.push_str(texts[to]);
            if joined == text {
                return texts[from..=to].iter().map(ToString::to_string).collect();
            }
        }
    }
    panic!("{text} is not shown: {texts:?}");
}

/// A browser takes the keyboard back between the press and the release. Here a
/// second finger on the lines does it.
#[test]
fn a_press_below_the_text_has_the_keyboard_at_its_end() {
    const PAUSE: TouchAction = TouchAction::Pause { duration: None };
    let mut app = with_line("some words");
    let at = |x, y| Some(Point { x: px(x), y: px(y) });
    let below = TouchAction::Down { target: "Text of the line".to_owned(), position: at(100.0, 70.0) };
    let lines = TouchAction::Down { target: "text:some words >> nth=1".to_owned(), position: None };
    app.press_key("tab").unwrap();
    app.touch(&[
        TouchPointer::new(1, vec![below, PAUSE, PAUSE, PAUSE, TouchAction::Up]),
        TouchPointer::new(2, vec![PAUSE, lines, TouchAction::Up]),
    ])
    .unwrap();
    app.settle();
    app.press_key("x").unwrap();
    app.settle();
    assert!(app.shows("some wordsx"), "{:?}", app.screen().texts());
}

const LONG: [&str; 5] = [
    "เมื่อวานนี้คุณสมชายบอกว่าจะพาพวกเราไปเที่ยวทะเลกันตอนวันหยุดยาวแต่ฝนตกหนักมากจนต้องยกเลิกแผนทั้งหมดแล้วเปลี่ยนไปดูหนังที่ห้างสรรพสินค้าแทน",
    "ช่วยเปิด Aegisub แล้วโหลดไฟล์ episode 12 ให้หน่อย เพราะว่าเครื่องของฉันขึ้น error ตลอดเวลาเลยไม่รู้ว่าเป็นเพราะ Windows update หรือเปล่า",
    "{\\an8\\fad(200,200)}ถ้าไม่รีบออกเดินทางตั้งแต่ตอนนี้{\\i1}เราคงไปไม่ทันรถไฟเที่ยวสุดท้ายแน่นอน{\\i0}\\Nเพราะฉะนั้นเก็บของให้เสร็จภายในห้านาทีเข้าใจไหม",
    "คุณทาจิบานะกับคุณฮิรายามะเดินทางไปพบอาจารย์คุโรซาวะที่เมืองคานาซาวะเพื่อขอคำแนะนำเกี่ยวกับดาบโบราณของตระกูลโทคุกาวะ",
    "เด็กๆ วิ่งเล่นกันอยู่ในสนามหน้าโรงเรียนอย่างสนุกสนาน ในขณะที่คุณครูนั่งมองอยู่ใต้ต้นไม้ใหญ่ด้วยรอยยิ้มเต็มไปด้วยความสุขมากๆ เลยทีเดียว",
];

#[test]
fn long_thai_text_wraps_between_words() {
    for text in LONG {
        let mut app = with_line(text);
        let ends = kanisub_core::tags::words::row_ends(text);
        let mut most = 0;
        for width in (900..1600).step_by(35) {
            app.set_viewport(Size { width: px(width as f32), height: px(862.0) }).unwrap();
            app.settle();
            let rows = rows(&app, text);
            most = most.max(rows.len());
            let mut at = 0;
            for row in &rows[..rows.len() - 1] {
                at += row.len();
                let after_space = text[..at].ends_with(' ') || text[..at].ends_with('}');
                assert!(ends.contains(&at) || after_space, "{width}: {rows:#?}");
            }
        }
        assert!(most > 1, "it wraps at all: {text}");
    }
}

#[test]
fn no_break_hint_leaves_the_edit_box() {
    for text in LONG {
        let mut app = with_line(text);
        app.press_key("mod+a").unwrap();
        app.press_key("mod+c").unwrap();
        app.settle();
        assert_eq!(app.screen().clipboard(), Some(text));
        app.type_text("label:Text of the line", "ก").unwrap();
        app.settle();
        assert!(app.screen().texts().iter().all(|shown| !shown.contains('\u{200B}')));
    }
}

/// What is in the edit box after `keys` in a line of `text`.
fn after(text: &str, keys: &[&str]) -> String {
    let mut app = with_line(text);
    for key in keys {
        app.press_key(key).unwrap();
    }
    app.press_key("mod+a").unwrap();
    app.press_key("mod+c").unwrap();
    app.settle();
    app.screen().clipboard().unwrap_or_default().to_owned()
}

#[test]
fn keys_go_and_delete_by_thai_words() {
    let text = "เธอไปโรงเรียน with me วันนี้";
    assert_eq!(after(text, &["mod+backspace"]), "เธอไปโรงเรียน with me ");
    assert_eq!(after(text, &["mod+backspace", "mod+backspace", "mod+backspace"]), "เธอไปโรงเรียน ");
    assert_eq!(after(text, &["mod+left", "mod+left", "mod+left", "mod+backspace"]), "เธอไปwith me วันนี้");
    assert_eq!(after(text, &["home", "mod+right", "mod+shift+right", "backspace"]), "เธอโรงเรียน with me วันนี้");
    assert_eq!(
        after(text, &["home", "mod+right", "mod+right", "mod+shift+left", "backspace"]),
        "เธอโรงเรียน with me วันนี้"
    );
    assert_eq!(after("ที่นี่", &["backspace"]), "ที่นี");
}

/// Two lines, both selected and the first active, and an empty one.
fn two_lines() -> Headless {
    let mut app = english();
    app.set_clipboard(Some(
        "Dialogue: 0,0:00:01.00,0:00:03.00,Default,Ann,0,0,0,,one\n\
         Dialogue: 0,0:00:04.00,0:00:06.00,Default,Bob,0,0,0,,two\n"
            .to_owned(),
    ));
    app.press("Edit").unwrap();
    app.press("Paste Lines").unwrap();
    back_to_work(&mut app);
    app
}

/// The first of [`two_lines`] selected.
fn first_line() -> Headless {
    let mut app = two_lines();
    click(&mut app, "one");
    app
}

/// The left button on the row that says `text`, which is not above the grid.
fn click(app: &mut Headless, text: &str) {
    let count = app.screen().texts().iter().filter(|shown| **shown == text).count();
    let row = format!("text:{text} >> nth={}", count - 1);
    app.drag(&row, Default::default(), nsh_testing::DragOptions::default()).unwrap();
    app.settle();
}

/// The lines of the script.
fn lines(app: &mut Headless) -> Vec<String> {
    app.press("Edit").unwrap();
    app.press("Select All Lines").unwrap();
    app.press("Edit").unwrap();
    app.press("Copy Lines").unwrap();
    app.settle();
    app.screen().clipboard().unwrap_or_default().lines().map(str::to_owned).collect()
}

/// Puts the keyboard in the field of this name.
fn enter(app: &mut Headless, field: &str) {
    app.type_text(&format!("label:{field}"), "").unwrap();
    app.settle();
}

/// The keyboard goes back a moment after a menu closes.
fn back_to_work(app: &mut Headless) {
    app.settle();
    app.fast_forward(std::time::Duration::from_millis(50)).ok();
    std::thread::sleep(std::time::Duration::from_millis(40));
    app.settle();
}

/// Types `keys` as the keyboard would, one after another.
fn keys(app: &mut Headless, keys: &[&str]) {
    for key in keys {
        match key.chars().count() {
            1 => app.press_char(key).unwrap(),
            _ => app.press_key(key).unwrap(),
        }
        app.settle();
    }
}

#[test]
fn typing_goes_into_all_selected_lines_and_is_one_step() {
    let mut app = two_lines();
    enter(&mut app, "Text of the line");
    // The line that was active last.
    keys(&mut app, &["mod+a", "n", "e", "w"]);
    let now = lines(&mut app);
    assert!(now[..2].iter().all(|line| line.ends_with(",,new")), "{now:#?}");
    app.press("Edit").unwrap();
    app.press("Undo").unwrap();
    let now = lines(&mut app);
    assert!(now[0].ends_with(",,one") && now[1].ends_with(",,two"), "{now:#?}");
}

#[test]
fn choosing_other_lines_changes_none() {
    let mut app = two_lines();
    let before = lines(&mut app);
    enter(&mut app, "Text of the line");
    click(&mut app, "two");
    click(&mut app, "one");
    assert_eq!(lines(&mut app), before);
}

#[test]
fn digits_go_over_a_time() {
    let mut app = first_line();
    enter(&mut app, "Start");
    // All is selected at first: the digits start over.
    keys(&mut app, &["0", "0", "0", "0", "2", "5"]);
    assert!(lines(&mut app)[0].contains("0:00:02.50,0:00:03.00"));

    let mut app = first_line();
    enter(&mut app, "Start");
    // A start after the end takes it along, and lets go again. Backspace
    // goes back without deleting, Delete does nothing, letters neither.
    keys(&mut app, &["0", "0", "0", "0", "9", "backspace", "x", "delete", "๒"]);
    assert!(lines(&mut app)[0].contains("0:00:02.00,0:00:03.00"));
    app.press("Edit").unwrap();
    app.press("Undo").unwrap();
    assert!(lines(&mut app)[0].contains("0:00:01.00,0:00:03.00"), "one step");
}

#[test]
fn a_time_goes_into_all_selected_lines() {
    let mut app = two_lines();
    enter(&mut app, "Duration");
    keys(&mut app, &["0", "0", "0", "0", "5"]);
    let now = lines(&mut app);
    assert!(now[0].contains("0:00:01.00,0:00:06.00") && now[1].contains("0:00:04.00,0:00:09.00"), "{now:#?}");
}

#[test]
fn names_and_numbers_are_taken_as_typed() {
    let mut app = first_line();
    enter(&mut app, "Actor");
    keys(&mut app, &["C", ",", "y"]);
    enter(&mut app, "Left margin");
    keys(&mut app, &["1", "x", "backspace", "2"]);
    enter(&mut app, "L");
    keys(&mut app, &["-", "4"]);
    let now = lines(&mut app);
    assert_eq!(now[0], "Dialogue: 0,0:00:01.00,0:00:03.00,Default,C;y,12,0,0,,one");
}

#[test]
fn styles_switch_on_and_off() {
    let mut app = first_line();
    enter(&mut app, "Text of the line");
    keys(&mut app, &["end", "shift+left"]);
    app.press("label:Bold").unwrap();
    app.settle();
    keys(&mut app, &["X"]);
    assert!(lines(&mut app)[0].ends_with(r",,on{\b1}X{\b0}"), "the letter stays selected");

    let mut app = first_line();
    enter(&mut app, "Text of the line");
    keys(&mut app, &["mod+a"]);
    app.press("label:Italic").unwrap();
    app.press("label:Italic").unwrap();
    app.settle();
    let now = lines(&mut app);
    assert!(now[0].ends_with(r",,{\i0}one{\i1}"), "{now:#?}");
}

#[test]
fn the_original_comes_back() {
    let mut app = first_line();
    app.press("Show original").unwrap();
    enter(&mut app, "Text of the line");
    keys(&mut app, &["end", "!", "?"]);
    assert_eq!(app.screen().texts().iter().filter(|text| **text == "one").count(), 1, "above what is typed");
    app.press("Insert Original").unwrap();
    app.settle();
    keys(&mut app, &["."]);
    assert!(lines(&mut app)[0].ends_with(",,one!?one."));
    click(&mut app, "two");
    app.press("Clear").unwrap();
    app.settle();
    let now = lines(&mut app);
    assert!(now[0].ends_with("one.") && now[1].ends_with(",,"), "{now:#?}");
}

#[test]
fn the_caret_stays_at_its_character() {
    let mut app = first_line();
    enter(&mut app, "Text of the line");
    keys(&mut app, &["home", "right", "enter", "|"]);
    assert!(lines(&mut app)[1].ends_with(",,t|wo"));
}

#[test]
fn times_show_as_frames() {
    let mut app = first_line();
    open_blank_video(&mut app);
    app.press("Frame").unwrap();
    app.settle();
    enter(&mut app, "End");
    keys(&mut app, &["9", "9"]);
    app.press("Time").unwrap();
    app.settle();
    let now = lines(&mut app);
    assert!(now[0].contains("0:00:01.00,0:00:01.66"), "{now:#?}");
}

#[test]
fn the_text_has_a_menu_of_its_own() {
    let mut app = first_line();
    enter(&mut app, "Text of the line");
    app.right_click("label:Text of the line").unwrap();
    app.settle();
    app.press("Select All").unwrap();
    app.settle();
    keys(&mut app, &["Z"]);
    assert!(lines(&mut app)[0].ends_with(",,Z"));
}

#[test]
fn an_input_method_composes_before_it_types() {
    let mut app = first_line();
    enter(&mut app, "Text of the line");
    keys(&mut app, &["mod+a"]);
    app.compose("label:Text of the line", "にほん").unwrap();
    app.settle();
    assert!(app.shows("two"), "only the active line is being changed");
    app.compose("label:Text of the line", "").unwrap();
    app.type_text("label:Text of the line", "日本").unwrap();
    app.settle();
    assert!(lines(&mut app)[0].ends_with(",,日本"));
}
