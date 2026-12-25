//! Lists of styles, stored ones, and a new name for one.

use kanisub_core::{
    Document, Style,
    styles::{self, Move},
};

const SCRIPT: &str = "[Script Info]\r\nTitle: x\r\n\r\n[V4+ Styles]\r\nFormat: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding\r\n; mine\r\nStyle: Main, Sarabun,48.0,&H00FFFFFF,&H000000FF,&H00000000,&H00000000,0,0,0,0,100,100,0,0,1,2,2,2,10,10,10,1\r\nStyle: b,Arial,20,&H00FFFFFF,&H000000FF,&H00000000,&H00000000,0,0,0,0,100,100,0,0,1,2,2,2,10,10,10,1\r\nStyle: เพลง (A),Arial,20,&H00FFFFFF,&H000000FF,&H00000000,&H00000000,0,0,0,0,100,100,0,0,1,2,2,2,10,10,10,1\r\n\r\n[Events]\r\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\r\nDialogue: 0,0:00:00.00,0:00:01.00,b,,0,0,0,,a{\\rb}b{\\i1\\r b \\b1}c{\\rB}{\\rbb}{\\r}\\rb\r\nComment: 0,0:00:00.00,0:00:01.00,Main,,0,0,0,,{\\t(0,100,\\rเพลง (A))}x{\\rเพลง (A)}{\\t(\\rb)}\r\nDialogue: 0,0:00:00.00,0:00:01.00,Main,,0,0,0,,b {b} {\\rb\r\n";

fn read(text: &str) -> Document {
    kanisub_core::ass::read(text).unwrap().document
}

fn names(document: &Document) -> Vec<String> {
    document.styles().into_iter().map(|style| style.name).collect()
}

#[test]
fn a_stored_file_comes_back_as_aegisub_wrote_it() {
    let rows = "Style: Default,Arial,48,&H00FFFFFF,&H000000FF,&H00000000,&H00000000,0,0,0,0,100,100,0,0,1,2,2,2,10,10,10,1\nStyle: ไทย,TH Sarabun New,72.5,&H00FFFFFF,&H000000FF,&H00000000,&H80000000,-1,0,0,0,100,100,0,0,3,2.25,0,8,10,10,30,222\n";
    let text = format!("\u{FEFF}{rows}");
    let read = styles::read(&text);
    assert_eq!(read.len(), 2);
    assert_eq!((read[1].name.as_str(), read[1].size, read[1].bold, read[1].encoding), ("ไทย", 72.5, true, 222));
    assert_eq!(styles::write(&read), text);
    // Rows that are no styles are passed over.
    let broken = format!("[V4+ Styles]\r\nStyle: short,Arial\r\n\r\n{}junk\0", rows.replace('\n', "\r\n"));
    assert_eq!(styles::read(&broken), read);
    assert!(styles::read("").is_empty());
    assert_eq!(Style::parse(&Style::default().row()), Some(Style::default()));
    assert_eq!(styles::find(&read, "DEFAULT"), Some(0));
    assert_eq!(styles::find(&read, "none"), None);
}

#[test]
fn a_new_name_goes_to_the_lines_and_their_resets() {
    let mut document = read(SCRIPT);
    assert_eq!(document.lines_with_style("b"), 2);
    document.rename_style("b", "ใหม่");
    let text = |row: usize| document.line(row).unwrap().text.to_string();
    assert_eq!(&*document.line(0).unwrap().style, "ใหม่");
    assert_eq!(text(0), "a{\\rใหม่}b{\\i1\\r ใหม่ \\b1}c{\\rB}{\\rbb}{\\r}\\rb");
    assert_eq!(text(1), "{\\t(0,100,\\rเพลง (A))}x{\\rเพลง (A)}{\\t(\\rใหม่)}");
    // A block that never ends is text.
    assert_eq!(text(2), "b {b} {\\rb");
    assert_eq!(document.lines_with_style("b"), 0);
    document.rename_style("เพลง (A)", "x");
    assert_eq!(&*document.line(1).unwrap().text, "{\\t(0,100,\\rx)}x{\\rx}{\\t(\\rใหม่)}");
    assert_eq!(names(&document), ["Main", "b", "เพลง (A)"]);
}

#[test]
fn styles_move_with_their_rows_as_written() {
    let mut document = read(SCRIPT);
    let (order, rows) = Move::Up.order(3, &(2..3)).unwrap();
    document.arrange_styles(&order);
    assert_eq!((names(&document), rows), (vec!["Main".into(), "เพลง (A)".into(), "b".into()], 1..2));
    document.arrange_styles(&Move::Bottom.order(3, &(0..1)).unwrap().0);
    let written = kanisub_core::ass::write(&document);
    assert!(written.contains("Style: Main, Sarabun,48.0,&H00FFFFFF"), "{written}");
    assert!(written.contains("Encoding\r\n; mine\r\nStyle: เพลง (A)"), "{written}");
    document.arrange_styles(&styles::sorted(&document.styles()).unwrap());
    assert_eq!(names(&document), ["Main", "b", "เพลง (A)"]);
    assert_eq!(kanisub_core::ass::write(&document).trim_start_matches('\u{FEFF}'), SCRIPT);
    assert_eq!(styles::sorted(&document.styles()), None);
    // Not an order at all.
    document.arrange_styles(&[0, 0, 1]);
    assert_eq!(kanisub_core::ass::write(&document).trim_start_matches('\u{FEFF}'), SCRIPT);
}

#[test]
fn styles_stop_at_the_ends_of_their_list() {
    let order = |how: Move, rows| how.order(5, &rows).map(|(order, rows)| (order, rows.start));
    assert_eq!(order(Move::Up, 0..2), None);
    assert_eq!(order(Move::Top, 0..2), None);
    assert_eq!(order(Move::Down, 3..5), None);
    assert_eq!(order(Move::Bottom, 3..5), None);
    assert_eq!(order(Move::Up, 0..0), None);
    assert_eq!(order(Move::Top, 2..4), Some((vec![2, 3, 0, 1, 4], 0)));
    assert_eq!(order(Move::Down, 1..3), Some((vec![0, 3, 1, 2, 4], 2)));
    assert_eq!(order(Move::Bottom, 1..3), Some((vec![0, 3, 4, 1, 2], 3)));
}
