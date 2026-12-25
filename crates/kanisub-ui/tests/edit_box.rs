//! The edit box on nsh's headless engine.

use nsh_core::{Size, geometry::px, platform::Os};
use nsh_engine::{EngineConfig, Root};
use nsh_testing::{Headless, MemoryStorage};

fn start() -> Headless {
    let root = Root::of::<kanisub_ui::App>().translations(kanisub_ui::translations());
    let mut config = EngineConfig::new(root);
    config.ui_sets = vec![nsh_base::registry()];
    config.viewport = Size { width: px(1586.0), height: px(862.0) };
    config.environment.os = Os::Windows;
    config.storage = Some(MemoryStorage::new([("language".to_owned(), "en".to_owned())]));
    let mut app = Headless::start(config).expect("the app starts");
    app.first_render().unwrap();
    app.wait_for("File").unwrap();
    app
}

/// An app of one line that says `text`, the caret at its end.
fn with_line(text: &str) -> Headless {
    let mut app = start();
    app.set_clipboard(Some(format!("Dialogue: 0,0:00:01.00,0:00:03.00,Default,,0,0,0,,{text}\n")));
    app.press("Edit").unwrap();
    app.press("Paste lines").unwrap();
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
