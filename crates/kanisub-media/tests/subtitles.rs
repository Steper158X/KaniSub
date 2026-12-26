//! Subtitles through libass itself.
#![cfg(not(target_arch = "wasm32"))]

mod common;

use std::sync::Arc;

use kanisub_core::ass;
use kanisub_core::attachment::Font;
use kanisub_core::document::{Document, Line, Span};
use kanisub_media::subtitles::{Layer, Libass, Stage, SubtitleRenderer};

const SIZE: (usize, usize) = (640, 360);

fn stage() -> Stage {
    Stage::new(Box::new(Libass::new().unwrap_or_else(|e| panic!("{e}. Run tools/libass/fetch.ps1 first."))))
}

fn script(lines: &[(i32, i32, &str)]) -> Document {
    let mut script = common::script();
    script.set_value("Script Info", "PlayResX", Some("640"));
    script.set_value("Script Info", "PlayResY", Some("360"));
    let line = |&(start, end, text): &(i32, i32, &str)| {
        (Span { start, end }, Line { style: "Default".into(), text: text.into(), ..Line::default() })
    };
    script.insert(0, lines.iter().map(line));
    script
}

/// libass with the whole file.
fn whole(script: &Document) -> Libass {
    let mut libass = Libass::new().unwrap();
    libass.start(&script.sections().map(|s| format!("{}\n{}\n", s.heading, s.text)).collect::<String>());
    for (row, (span, line)) in script.iter().enumerate().filter(|(_, (_, line))| !line.comment) {
        libass.add(row, span, line);
    }
    libass
}

#[test]
fn only_the_lines_on_the_picture_and_the_same_picture() {
    let mut script = script(&[
        (0, 1000, "first"),
        (500, 3000, "ภาษาไทยที่ยาวพอสมควรเพื่อดูการตัดบรรทัดของ libass ในภาพขนาดเล็ก ที่มีช่องว่างบ้าง"),
        (500, 2000, "{\\an8\\1c&H0000FF&}top"),
        (900, 2500, "above the second"),
        (5000, 6000, "{\\move(0,0,600,300)}moves"),
    ]);
    script.update(2, |line| line.layer = 3);
    let mut stage = stage();
    stage.set_script(script.clone());
    let mut whole = whole(&script);
    for ms in [0, 499, 500, 999, 1000, 1999, 2500, 3000, 5000, 5400, 6000] {
        let (drawn, whole) = (stage.draw(ms, SIZE), whole.draw(ms, SIZE));
        let place = |layer: &Layer| (layer.x, layer.y, layer.width, layer.height);
        assert_eq!(place(&drawn), place(&whole), "at {ms}");
        assert!(drawn == whole, "at {ms}");
    }
    assert!(!stage.draw(5999, SIZE).is_empty());
    assert!(stage.draw(6000, SIZE).is_empty());
}

#[test]
fn a_line_stays_where_it_was_when_others_come() {
    // The second begins first; played, it keeps its place at the bottom.
    let script = script(&[(1000, 3000, "comes later"), (0, 3000, "is there first")]);
    let mut played = stage();
    played.set_script(script);
    let before = played.draw(500, SIZE);
    let after = played.draw(1500, SIZE);
    assert_eq!(after.y + after.height, before.y + before.height);
    assert!(after.y < before.y);
}

#[test]
fn an_edit_shows_and_one_elsewhere_does_not_draw() {
    let mut script = script(&[(0, 1000, "one"), (2000, 3000, "two")]);
    let mut stage = stage();
    stage.set_script(script.clone());
    let one = stage.draw(100, SIZE);
    assert!(!one.is_empty());
    script.update(1, |line| line.text = "other".into());
    stage.set_script(script.clone());
    assert!(Arc::ptr_eq(&one, &stage.draw(100, SIZE)));
    script.update(0, |line| line.text = "more of it".into());
    stage.set_script(script.clone());
    let more = stage.draw(100, SIZE);
    assert!(more.width > one.width);
    script.update(0, |line| line.comment = true);
    stage.set_script(script.clone());
    assert!(stage.draw(100, SIZE).is_empty());
    // A style, with the lines as they were.
    script.update(0, |line| line.comment = false);
    stage.set_script(script.clone());
    let plain = stage.draw(100, SIZE);
    let mut style = script.styles()[0].clone();
    style.size *= 2.0;
    script.set_style(0, &style);
    stage.set_script(script);
    assert!(stage.draw(100, SIZE).height > plain.height);
}

#[test]
fn missing_fonts_of_the_whole_script() {
    let [first, second, others @ ..] = common::INSTALLED else { unreachable!() };
    let here = format!("{{\\fn{second}}}here{{\\fn{}}}ก{{\\fn{}}}", first.to_lowercase(), others.join("}a{\\fn"));
    let mut script = script(&[
        (0, 1000, here.as_str()),
        (9000, 9500, "{\\fnNo Such Font, 1}there"),
        (9000, 9500, "{\\fnno such font, 1\\b1}again"),
    ]);
    let mut stage = stage();
    stage.set_script(script.clone());
    stage.draw(100, SIZE);
    assert_eq!(stage.missing_fonts(|| true).unwrap(), ["No Such Font, 1", "no such font, 1"]);
    script.remove(1..3);
    stage.set_script(script);
    assert_eq!(stage.missing_fonts(|| true).unwrap(), Vec::<String>::new());
}

#[test]
fn the_layer_over_a_picture_is_what_aegisub_blends() {
    // Half seen, over black and over white.
    let script = script(&[(0, 1000, "{\\an5\\1a&H80&\\3a&H40&\\blur2\\fs60}half")]);
    let layer = whole(&script).draw(0, SIZE);
    assert!(!layer.is_empty());
    for under in [0u8, 255, 100] {
        let mut picture = vec![under; SIZE.0 * SIZE.1 * 4];
        layer.over(&mut picture, SIZE.0);
        let at = ((layer.y + layer.height / 2) * SIZE.0 + layer.x + layer.width / 2) * 4;
        assert_eq!(picture.len(), SIZE.0 * SIZE.1 * 4);
        assert!(picture[..layer.y * SIZE.0 * 4].iter().all(|v| *v == under), "{at}");
        assert!(picture.iter().any(|v| *v != under));
    }
}

#[test]
fn ssa_and_odd_scripts_do_not_crash() {
    let ssa = "[Script Info]\nScriptType: v4.00\nPlayResX: 640\nPlayResY: 360\n\n[V4 Styles]\nFormat: Name, Fontname, \
        Fontsize, PrimaryColour, SecondaryColour, TertiaryColour, BackColour, Bold, Italic, BorderStyle, Outline, \
        Shadow, Alignment, MarginL, MarginR, MarginV, AlphaLevel, Encoding\nStyle: Default,Arial,40,16777215,255,0,0,0,\
        0,1,2,0,2,10,10,10,0,0\n\n[Events]\nFormat: Marked, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, \
        Text\nDialogue: Marked=1,0:00:00.00,0:00:01.00,Default,,0,0,0,,old\n";
    let mut stage = stage();
    stage.set_script(ass::read(ssa).unwrap().document);
    let layer = stage.draw(0, SIZE);
    assert!(layer.y > SIZE.1 / 2 && !layer.is_empty());
    for text in
        ["{\\t(", "{\\p1}m 0 0 l 9999999 0 -1 5", "{\\fscx1000000\\fs9999}x", "\0a\nb", "{\\fn\0}x", "\u{10ffff}"]
    {
        stage.set_script(script(&[(0, 1000, text), (i32::MIN / 2, i32::MAX, "long")]));
        stage.draw(0, SIZE);
        stage.draw(0, (1, 1));
        stage.missing_fonts(|| true).unwrap();
    }
    stage.set_script(Document::default());
    assert!(stage.draw(0, SIZE).is_empty());
}

/// Bytes as a script carries them: six bits a character, 80 in a row.
fn carried(bytes: &[u8]) -> String {
    let mut text = String::from("fontname: box_0.ttf\n");
    let mut characters = bytes.chunks(3).flat_map(|chunk| {
        let bits = chunk.iter().chain(&[0, 0]).take(3).fold(0, |bits, &byte| bits << 8 | u32::from(byte));
        (0..=chunk.len()).map(move |i| char::from((bits >> (18 - 6 * i) & 63) as u8 + 33))
    });
    loop {
        let row: String = characters.by_ref().take(80).collect();
        if row.is_empty() {
            return text;
        }
        text.push_str(&row);
        text.push('\n');
    }
}

#[test]
fn a_font_that_the_script_carries_is_used() {
    let mut script = script(&[(0, 1000, "{\\fnKaniSub Box\\fs100\\bord0\\shad0\\an7\\pos(0,0)}abc")]);
    let mut stage = stage();
    stage.set_script(script.clone());
    let without = stage.draw(0, SIZE);
    assert_eq!(stage.missing_fonts(|| true).unwrap(), ["KaniSub Box"]);
    let font = std::fs::read(common::data("box.ttf")).unwrap();
    let text = format!("{}\n[Fonts]\n{}\n", ass::write(&script), carried(&font));
    script = ass::read(&text).unwrap().document;
    stage.set_script(script.clone());
    let with = stage.draw(0, SIZE);
    // Three boxes of 100, with the edge libass leaves around a shape.
    assert!((300..320).contains(&with.width) && (100..120).contains(&with.height));
    assert!(with.width > without.width);
    assert_eq!(stage.missing_fonts(|| true).unwrap(), Vec::<String>::new());
    // Gone again with its section.
    script = ass::read(text.split("[Fonts]").next().unwrap()).unwrap().document;
    stage.set_script(script);
    assert_eq!(*stage.draw(0, SIZE), *without);
    assert_eq!(stage.missing_fonts(|| true).unwrap(), ["KaniSub Box"]);
}

#[test]
fn a_font_attached_to_the_video_draws_as_one_in_the_script() {
    let script = script(&[(0, 1000, "{\\fnKaniSub Box\\fs100\\an7\\pos(0,0)}abc")]);
    let data = std::fs::read(common::data("box.ttf")).unwrap();
    let text = format!("{}\n[Fonts]\n{}\n", ass::write(&script), carried(&data));
    let mut inside = stage();
    inside.set_script(ass::read(&text).unwrap().document);
    let mut stage = stage();
    stage.set_script(script);
    let without = stage.draw(0, SIZE);
    let font = |data: &[u8]| Arc::new(vec![Font { name: "box\0.ttf".into(), data: Arc::new(data.to_vec()) }]);
    stage.set_fonts(font(&data));
    let with = stage.draw(0, SIZE);
    assert!(with == inside.draw(0, SIZE) && with != without);
    assert_eq!(stage.missing_fonts(|| true).unwrap(), Vec::<String>::new());
    // One that is broken anywhere is no font, or draws something: never more.
    for end in [0, 1, 4, 11, 12, 60, data.len() / 2, data.len() - 1] {
        stage.set_fonts(font(&data[..end]));
        stage.draw(0, SIZE);
    }
    for at in (0..data.len()).step_by(7) {
        let mut broken = data.clone();
        broken[at] ^= 0xff;
        stage.set_fonts(font(&broken));
        stage.draw(0, SIZE);
    }
    stage.set_fonts(Arc::default());
    assert_eq!(*stage.draw(0, SIZE), *without);
}
