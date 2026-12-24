//! SRT, plain text and SSA, and what each would lose.

use kanisub_core::{
    Colour, Document, Format, Line, Span,
    ass::{self, WarningKind},
    format::{Loss, LossKind},
    plain::{self, Import},
};
use proptest::prelude::*;

fn texts(document: &Document) -> Vec<&str> {
    document.iter().map(|(_, line)| &*line.text).collect()
}

fn script(lines: &[&str]) -> Document {
    let rows = lines.iter().enumerate().map(|(n, text)| {
        let start = n as i32 * 1000;
        (Span { start, end: start + 500 }, Line { text: (*text).into(), ..Line::default() })
    });
    let mut document = ass::template();
    document.insert(0, rows.collect::<Vec<_>>());
    document
}

const SRT: &str = "\u{feff}1\r\n00:00:01,234 --> 00:00:03,500\r\nน้ำใจ<i>ที่ให้</i>กัน\r\nสองแถว\r\n\r\n2\r\n00:00:02,000 --> 01:00:04,000\r\n{\\an8}<font face=\"TH Sarabun\" size=\"20\" color=\"#ff8000\"><b>a</b></font> <u>b</u>\r\n\r\nafter a gap\r\n2024\r\n\r\n3\r\n00:00:03,500 --> 00:00:05,000\r\n1 < 2 <br> <x>\r\n\r\n";

#[test]
fn srt_comes_back_as_it_was() {
    let script = Format::Srt.read(SRT).unwrap();
    assert_eq!(script.warnings, []);
    assert_eq!(
        texts(&script.document),
        [
            "น้ำใจ{\\i1}ที่ให้{\\i}กัน\\Nสองแถว",
            "{\\an8}{\\fnTH Sarabun\\fs20\\c&H0080FF&\\b1}a{\\b\\fn\\fs\\c} {\\u1}b{\\u}\\N\\Nafter a gap\\N2024",
            "1 < 2 <br> <x>"
        ]
    );
    assert_eq!(script.document.span(0), Some(Span { start: 1234, end: 3500 }));
    // Times that overlap stay as they are.
    assert_eq!(Format::Srt.write(&script.document), SRT);
    assert_eq!(Format::Srt.losses(&script.document), []);
}

#[test]
fn srt_of_any_quality_is_read() {
    let source = "credits\n0:0:1.5-->0:0:2,25 X1:1 X2:2\n\n\none\n2\n00:00:03,000 --> 00:00:04,000\n3\n00:00:05,000 --> 00:00:06,000\n12\n\n34\n\n4\n00:00:07,000 --> 00:00:08,000";
    let script = Format::Srt.read(source).unwrap();
    assert_eq!(texts(&script.document), ["\\N\\None", "", "12\\N\\N34", ""]);
    assert_eq!(script.document.span(0), Some(Span { start: 1500, end: 2250 }));
    let warnings: Vec<_> = script.warnings.iter().map(|warning| (warning.row, warning.kind)).collect();
    assert_eq!(warnings, [(1, WarningKind::TextDropped), (2, WarningKind::LineRepaired)]);
    assert!(Format::Srt.read("just text\n\n1\n").is_err());
    assert!(Format::Srt.read("").is_err());
}

#[test]
fn tags_of_srt_nest_well() {
    for (ass, srt) in [
        ("{\\i1}a{\\b1}b{\\i0}c", "<i>a<b>b</b></i><b>c</b>"),
        ("{\\b700\\pos(1,2)}a\\hb{\\b0}\\nc", "<b>a b</b>\r\nc"),
        ("{\\i1}{\\i0}x{note}", "x"),
        ("{\\1c&H0000FF&}red{\\r}no", "<font color=\"#ff0000\">red</font>no"),
        ("{\\p1}m 0 0{\\p0}x{\\t(\\i1)}y", "xy"),
    ] {
        let written = Format::Srt.write(&script(&[ass]));
        assert_eq!(written, format!("\u{feff}1\r\n00:00:00,000 --> 00:00:00,500\r\n{srt}\r\n\r\n"), "{ass}");
    }
}

#[test]
fn losses_are_told_first() {
    use LossKind::*;
    let mut document = script(&["{\\i1}fine", "{\\pos(1,2)}x", "{\\p1}m 0 0{\\p0}{\\blur1}", "", "x{note}", "comment"]);
    document.update(5, |line| line.comment = true);
    document.update(0, |line| line.style = "Sign".into());
    document.update(1, |line| line.layer = 3);
    let told = |format: Format, document: &Document| {
        format.losses(document).into_iter().map(|loss| (loss.kind, loss.lines, loss.first)).collect::<Vec<_>>()
    };
    assert_eq!(
        told(Format::Srt, &document),
        [(Styles, 1, 0), (Tags, 2, 1), (Layers, 1, 1), (EmptyLines, 2, 2), (Drawings, 1, 2), (Comments, 2, 4)]
    );
    assert_eq!(told(Format::Ass, &document), []);
    let text = told(Format::Text, &document);
    assert!(
        text.contains(&(Times, 5, 0)) && text.contains(&(Tags, 3, 0)) && text.contains(&(Comments, 1, 4)),
        "{text:?}"
    );

    document.set_value("Fonts", "fontname", Some("a.ttf"));
    document.set_value("Aegisub Extradata", "Data", Some("1,a,eb"));
    let losses = Format::Srt.losses(&document);
    for kind in [Attachments, Extradata, Script] {
        assert!(losses.contains(&Loss { kind, lines: 0, first: 0 }), "{kind:?}");
    }
}

#[test]
fn text_is_read_with_its_speakers() {
    let source = "สมชาย: สวัสดี\r\nต่อ\r\n\r\n# note\r\nAnn : 12:30\r\n  a: b\r\nBob:\r\n";
    let script = Format::Text.read(source).unwrap().document;
    let lines: Vec<_> = script.iter().map(|(_, l)| (l.comment, &*l.actor, &*l.text)).collect();
    assert_eq!(
        lines,
        [
            (false, "สมชาย", "สวัสดี"),
            (false, "สมชาย", "ต่อ"),
            (true, "", "note"),
            (false, "Ann", "12:30"),
            (false, "Ann", "a: b"),
            (true, "", "")
        ]
    );
    let written = Format::Text.write(&script);
    assert_eq!(written, "\u{feff}สมชาย: สวัสดี\r\nสมชาย: ต่อ\r\n# : note\r\nAnn: 12:30\r\nAnn: a: b\r\n");

    let how = Import { actor_separator: "".into(), comment_starter: "//".into(), blank_rows: true };
    let script = plain::read("a: b\n\n//c", &how).document;
    let lines: Vec<_> = script.iter().map(|(_, l)| (l.comment, &*l.text)).collect();
    assert_eq!(lines, [(false, "a: b"), (true, ""), (true, "c")]);
    let few = "one\r\ntwo\r\n\\Nthree\r\n";
    assert_eq!(Format::Text.write(&Format::Text.read(few).unwrap().document), format!("\u{feff}{few}"));
    assert!(Format::Text.read("# timecode format v2\n0\n").is_err());
}

#[test]
fn ssa_becomes_ass() {
    let source = "[Script Info]\nScriptType: v4.00\n\n[V4 Styles]\nFormat: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, TertiaryColour, BackColour, Bold, Italic, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, AlphaLevel, Encoding\n; note\nStyle: Default,Arial,20,65535,255,7,8,-1,0,1,2,3,6,30,31,32,0,222\n\n[Events]\nFormat: Marked, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\nDialogue: Marked=1,0:00:01.00,0:00:02.00,Default,,0,0,0,,hi\n";
    let document = Format::Ssa.read(source).unwrap().document;
    assert_eq!(Format::Ssa.write(&document), format!("\u{feff}{source}"));
    let text = Format::Ass.write(&document);
    assert_eq!(
        text,
        "\u{feff}[Script Info]\nScriptType: v4.00+\n\n[V4+ Styles]\nFormat: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding\n; note\nStyle: Default,Arial,20,&H0000FFFF,&H000000FF,&H00000008,&H00000008,-1,0,0,0,100,100,0,0,1,2,3,8,30,31,32,222\n\n[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\nDialogue: 0,0:00:01.00,0:00:02.00,Default,,0,0,0,,hi\n"
    );
    let ass = ass::read(&text).unwrap().document;
    assert!(!ass.is_ssa());
    assert_eq!(ass.styles()[0].primary, Colour(0xFFFF));
}

#[test]
fn a_name_tells_the_format() {
    assert_eq!(Format::of("a.b.SRT"), Some(Format::Srt));
    assert_eq!((Format::of("a.mkv"), Format::of("srt")), (None, None));
    // Unless the file is a script.
    let text = ass::write(&script(&["x"]));
    assert_eq!(Format::Text.read(&text).unwrap().document.len(), 1);
}

proptest! {
    #[test]
    fn any_text_is_read(text in "(1\n|00:00:01,000 --> 00:00:02,000\n|<[bius]>|</[bius]>|<font (color|size|face)=[\"']?[a-z#0-9]{0,7}[\"']?>|</font>|[\n\r{}\\\\Nab<> ]|-->|\\PC){0,40}") {
        for format in [Format::Srt, Format::Text, Format::Ssa] {
            let Ok(script) = format.read(&text) else { continue };
            format.write(&script.document);
            format.losses(&script.document);
        }
    }

    #[test]
    fn srt_is_written_the_same_again(texts in prop::collection::vec("(<[bius]>|</[bius]>|<font (color=\"#[0-9a-f]{6}\"|size=[1-9])>|</font>|\n|<|\\{\\\\(an[1-9]|b1|i0|pos\\(1,2\\)|r|k5)\\}|\\\\N|[a-c1-3 ก่]){0,12}", 1..4)) {
        let mut source = String::new();
        for text in &texts {
            source += &format!("1\n00:00:01,000 --> 00:00:02,000\n{text}\n\n");
        }
        let first = Format::Srt.write(&Format::Srt.read(&source).unwrap().document);
        if let Ok(again) = Format::Srt.read(&first) {
            prop_assert_eq!(Format::Srt.write(&again.document), first);
        }
    }
}
