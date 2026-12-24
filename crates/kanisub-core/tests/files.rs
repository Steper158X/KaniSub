//! Files come back as they were, whatever is in them.

use kanisub_core::{
    Colour, Document, Line, Span, Style,
    ass::{self, Loaded, Warning, WarningKind, read, write},
};
use proptest::prelude::*;

const SAMPLE: &str = "\u{feff}[Script Info]\r\n; made by hand\r\nTitle: ทดสอบ\r\nScriptType: v4.00+\r\nPlayResX: 1920\r\n\r\n[Aegisub Project Garbage]\r\nVideo File: a.mkv\r\nActive Line: 1\r\n\r\n[V4+ Styles]\r\nFormat: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding\r\nStyle: Default,TH Sarabun,48.5,&H00FFFFFF,&H000000FF,&H00000000,&H80000000,-1,0,0,0,100,100,0,0,1,2,1.5,2,10,10,10,222\r\nStyle: Sign,Tahoma,40,&Hffffff&,&HFF,0,0,700,0,0,0,100,100,0,0,1,2,2,8,0010,10,10,1\r\n\r\n[Fonts]\r\nfontname: a_0.ttf\r\n[ABC]!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!]\r\nABC\r\n\r\n[Events]\r\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\r\nDialogue: 1,0:00:01.00,0:00:03.50,Default,สมชาย,1,2,3,fx,น้ำใจ, ที่ให้กัน\\Nหมดไป  \r\n; between lines\r\nPicture: 0,odd\r\nComment: 0,0:00:04.00,0:00:05.00,Sign,,0,0,0,,{=1=22}note{=3}\r\nSound: 0,last\r\n\r\n[Aegisub Extradata]\r\nData: 1,key,evalue\r\nData: 22,key,uABC\r\n\r\n[My Section]\r\nany: thing\r\n  at all\r\n";

fn lines(document: &Document) -> Vec<(Span, Line)> {
    document.iter().map(|(span, line)| (span, line.clone())).collect()
}

fn texts(document: &Document) -> Vec<&str> {
    document.iter().map(|(_, line)| &*line.text).collect()
}

#[test]
fn a_file_comes_back_as_it_was() {
    for text in [SAMPLE.to_owned(), SAMPLE.replace("\r\n", "\n")] {
        let Loaded { document, warnings } = read(&text).unwrap();
        assert_eq!(write(&document), text);
        assert_eq!(warnings, []);
    }
    let document = read(SAMPLE).unwrap().document;
    let (span, line) = (document.span(0).unwrap(), document.line(0).unwrap());
    assert_eq!(span, Span { start: 1000, end: 3500 });
    assert_eq!(&*line.text, "น้ำใจ, ที่ให้กัน\\Nหมดไป  ");
    assert_eq!((&*line.actor, &*line.effect, line.margins, line.layer), ("สมชาย", "fx", [1, 2, 3], 1));
    let note = document.line(1).unwrap();
    assert_eq!((note.comment, &*note.text), (true, "note{=3}"));
    assert_eq!(document.value("script info", "playresx"), Some("1920"));
    assert_eq!(document.value("Aegisub Project Garbage", "Video File"), Some("a.mkv"));
}

/// The same script saved by Aegisub 3.5.1.
#[test]
fn a_file_of_aegisub_comes_back_as_it_was() {
    let text = include_str!("data/aegisub/saved.ass");
    let Loaded { document, warnings } = read(text).unwrap();
    assert!(write(&document) == text);
    assert_eq!((document.len(), warnings), (2, vec![]));
}

#[test]
fn rows_between_lines_outlive_the_lines() {
    let original = read(SAMPLE).unwrap().document;
    let mut document = original.clone();
    let copy = lines(&document);
    document.insert(1, copy);
    let text = write(&document);
    assert_eq!(text.matches("Picture: 0,odd").count(), 1);
    // The copy keeps its data, which later lines may share.
    assert_eq!(text.matches("{=1=22}note").count(), 2);
    document.remove(0..4);
    let text = write(&document);
    assert!(text.contains("Text\r\n; between lines\r\nPicture: 0,odd\r\nSound: 0,last\r\n"), "{text}");

    let mut document = original;
    document.rearrange(0, &[1, 0]);
    let text = write(&document);
    let place = |row: &str| text.find(row).unwrap();
    assert!(place("Picture") < place("Comment") && place("Comment") < place("Dialogue"));
}

#[test]
fn other_layouts_become_the_usual_one() {
    let source = "[Events]\nFormat: Start, End, Colour, Text\nDialogue: 0:00:01.00,0:00:02.00,red,a, b\nFormat: Mood, Text\nDialogue: sad,c\n";
    let document = read(source).unwrap().document;
    let again = "\u{feff}[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Colour, Mood, Text\nDialogue: 0,0:00:01.00,0:00:02.00,Default,,0,0,0,,red,,a, b\nDialogue: 0,0:00:00.00,0:00:00.00,Default,,0,0,0,,,sad,c\n";
    assert_eq!(write(&document), again);
    assert_eq!(write(&read(again).unwrap().document), again);

    let source = "[Events]\nFormat: Start, End, Text\nDialogue: 1,0:00:01.00,0:00:02.00,Default,,0,0,0,,as usual\n";
    let Loaded { document, warnings } = read(source).unwrap();
    assert_eq!((texts(&document), warnings[0].kind), (vec!["as usual"], WarningKind::LineRepaired));
}

#[test]
fn ssa_stays_ssa() {
    let source = "[Script Info]\nScriptType: v4.00\n\n[V4 Styles]\nFormat: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, TertiaryColour, BackColour, Bold, Italic, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, AlphaLevel, Encoding\nStyle: Default,Arial,20,65535,255,7,-2147483640,-1,0,1,2,3,10,30,30,30,0,0\n\n[Events]\nFormat: Marked, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\nDialogue: Marked=0,0:00:01.00,0:00:02.00,Default,,0000,0000,0000,!Effect,hi\n";
    let mut document = read(source).unwrap().document;
    assert_eq!(write(&document), format!("\u{feff}{}", source.replace("0000", "0")));
    let mut style = document.styles().remove(0);
    assert_eq!(
        (style.alignment, style.shadow_colour, style.outline_colour),
        (5, Colour(0x8000_0008), Colour(0x8000_0008))
    );
    style.size = 22.5;
    document.set_style(0, &style);
    assert!(
        write(&document).contains("Style: Default,Arial,22.5,65535,255,7,-2147483640,-1,0,1,2,3,10,30,30,30,0,0\n")
    );
}

#[test]
fn script_info_changes_a_row_at_a_time() {
    let mut document = read(SAMPLE).unwrap().document;
    document.set_value("Script Info", "PlayResX", Some("1280"));
    document.set_value("Script Info", "PlayResY", Some("720\nx"));
    document.set_value("Script Info", "Title", None);
    let changed = SAMPLE.replace("Title: ทดสอบ\r\n", "").replace("1920\r\n", "1280\r\nPlayResY: 720 x\r\n");
    assert_eq!(write(&document), changed);
    document.set_value("New", "a", Some("b"));
    assert!(write(&document).contains("ABC\r\n\r\n[New]\r\na: b\r\n\r\n[Events]"));

    let mut empty = Document::default();
    empty.set_style(0, &Style::default());
    empty.set_value("Script Info", "ScriptType", Some("v4.00+"));
    empty.insert(0, [(Span::default(), Line::default())]);
    let text = write(&empty);
    let again = read(&text).unwrap();
    assert_eq!((write(&again.document), again.warnings), (text.clone(), vec![]));
    assert_eq!(again.document.styles(), [Style::default()]);
    assert!(
        text.starts_with("\u{feff}[Script Info]\r\nScriptType: v4.00+\r\n\r\n[V4+ Styles]\r\nFormat: Name"),
        "{text}"
    );
}

#[test]
fn a_style_changes_only_what_was_changed() {
    let mut document = read(SAMPLE).unwrap().document;
    let mut style = document.styles().remove(1);
    assert_eq!((style.name.as_str(), style.primary, style.bold), ("Sign", Colour(0xFF_FFFF), true));
    style.font = "Noto, Sans".into();
    document.set_style(1, &style);
    assert_eq!(write(&document), SAMPLE.replace("Tahoma", "Noto; Sans"));
    document.set_style(9, &Style { name: "New".into(), ..Style::default() });
    document.remove_style(0);
    let names: Vec<String> = document.styles().into_iter().map(|style| style.name).collect();
    assert_eq!(names, ["Sign", "New"]);
}

#[test]
fn damage_is_told_and_kept() {
    let source = "[Script Info]\nDialogue: 0,0:00:01.00,0:00:02.00,Default,,0,0,0,,lost\n[V4+ Styles]\nStyle: Default,Arial\n[Events]\nDialogue: 0,0:00:01.00\nDialogue: soon,later,x,,,,,,,\nDialogue: x2,-0:00:01.00,0:00:0b2,Default,,0,1o,0,,read\nDialogue: 0,0:00:01.00,0:00:02.00,Default,,0,0,0,,good\n";
    let Loaded { document, warnings } = read(source).unwrap();
    use WarningKind::*;
    let expected = [(2, LineNotShown), (4, OddStyle), (6, LineNotShown), (7, LineNotShown), (8, LineRepaired)];
    assert_eq!(warnings, expected.map(|(row, kind)| Warning { row, kind }));
    assert_eq!(texts(&document), ["read", "good"]);
    assert_eq!(document.span(0), Some(Span { start: 1000, end: 2000 }));
    assert_eq!(document.line(0).unwrap().margins, [0, 1, 0]);
    let text = write(&document);
    for row in source.lines().filter(|row| !row.contains("x2")) {
        assert!(text.contains(row), "{row}");
    }

    assert_eq!(read("hello").unwrap_err(), ass::NotAss);
    assert_eq!(read("").unwrap_err(), ass::NotAss);
    let empty = read("[Script Info]\rTitle: old Mac\r").unwrap();
    assert_eq!(empty.warnings[0].kind, NoEvents);
    assert_eq!(empty.document.value("Script Info", "title"), Some("old Mac"));
}

#[test]
fn a_line_cannot_break_the_file() {
    let line =
        Line { style: "a,b".into(), actor: "x\r\ny".into(), text: "one\n[Fonts]\r\ntwo".into(), ..Line::default() };
    let document: Document = [(Span { start: -5, end: i32::MAX }, line)].into_iter().collect();
    let again = read(&write(&document)).unwrap().document;
    assert_eq!(texts(&again), ["one[Fonts]two"]);
    let line = again.line(0).unwrap();
    assert_eq!((&*line.style, &*line.actor), ("a;b", "xy"));
}

#[test]
fn lines_go_through_the_clipboard() {
    let document = read(SAMPLE).unwrap().document;
    let text = ass::lines_to_text(document.iter());
    let back = ass::lines_from_text(&(text + "\r\nแค่ข้อความ: ธรรมดา\r\nDialogue: odd\r\n"));
    assert_eq!(back.len(), 4);
    assert_eq!(back[0].1, *document.line(0).unwrap());
    assert_eq!(back[1].1.kept.as_ref().unwrap().extradata, "=1=22");
    assert_eq!(&*back[2].1.text, "แค่ข้อความ: ธรรมดา");
    assert_eq!(&*back[3].1.text, "Dialogue: odd");
}

/// Every script in Aegisub's source, and any more in the folders given:
/// `ASS_FILES="D:/Aegisub;..." cargo test --test files -- --ignored`.
#[test]
#[ignore = "needs a folder of files"]
fn real_files_keep_their_meaning() {
    let mut folders: Vec<_> = std::env::var("ASS_FILES").unwrap().split(';').map(std::path::PathBuf::from).collect();
    let mut count = 0;
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("ass") || e.eq_ignore_ascii_case("ssa")) {
                let bytes = std::fs::read(&path).unwrap();
                let Some(found) = kanisub_core::charset::detect(&bytes) else { continue };
                let text = kanisub_core::charset::decode(&bytes, found.charset).text;
                let Ok(first) = read(&text) else {
                    println!("not a script: {}", path.display());
                    continue;
                };
                let written = write(&first.document);
                let again = read(&written).unwrap();
                assert_eq!(lines(&again.document), lines(&first.document), "{}", path.display());
                assert_eq!(write(&again.document), written);
                let same = written.trim_start_matches('\u{feff}') == text.trim_start_matches('\u{feff}');
                println!("{} {} lines, {:?}, same bytes: {same}", path.display(), first.document.len(), first.warnings);
                if !same {
                    let rows = text.lines().zip(written.trim_start_matches('\u{feff}').lines());
                    println!("  {:?}", rows.into_iter().find(|(a, b)| a.trim_start_matches('\u{feff}') != *b));
                }
                count += 1;
            }
        }
    }
    println!("{count} files");
    assert!(count > 0);
}

/// Bytes changed at random, all the way from the charset to the written file:
/// `FUZZ_SECONDS=300 cargo test --release --test files fuzz -- --ignored`.
#[test]
#[ignore = "runs as long as it is told to"]
fn fuzz() {
    let seconds = std::env::var("FUZZ_SECONDS").unwrap().parse().unwrap();
    let end = std::time::Instant::now() + std::time::Duration::from_secs(seconds);
    let mut state = std::time::SystemTime::UNIX_EPOCH.elapsed().unwrap().as_nanos() as u64 | 1;
    println!("seed {state}");
    let mut random = move |below: usize| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state >> 16) as usize % below.max(1)
    };
    let wide: Vec<u8> = SAMPLE.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let mut corpus = vec![SAMPLE.as_bytes().to_vec(), wide];
    let (mut runs, mut read_well) = (0_u64, 0_u64);
    while std::time::Instant::now() < end {
        let mut bytes = corpus[random(corpus.len())].clone();
        for _ in 0..=random(8) {
            let (at, length) = (random(bytes.len()), random(60));
            let part = at..(at + length).min(bytes.len());
            match random(5) {
                0 => bytes.insert(at, random(256) as u8),
                1 => drop(bytes.drain(part)),
                2 => {
                    let copy = bytes[part].to_vec();
                    let to = random(bytes.len());
                    bytes.splice(to..to, copy);
                }
                3 => bytes.truncate(at.max(1)),
                _ => {
                    let marks = b"\0\r\n,:{}=[]\xFF\xE0 -9.";
                    bytes[at] = marks[random(marks.len())];
                }
            }
            if bytes.is_empty() {
                break;
            }
        }
        runs += 1;
        let Some(found) = kanisub_core::charset::detect(&bytes) else { continue };
        let text = kanisub_core::charset::decode(&bytes, found.charset).text;
        let Ok(script) = read(&text) else { continue };
        read_well += 1;
        let written = write(&script.document);
        let again = read(&written).unwrap().document;
        assert!(write(&again) == written, "{text:?}");
        script.document.styles();
        for (_, line) in script.document.iter() {
            let tokens = kanisub_core::tags::problems(&line.text);
            assert!(tokens.iter().all(|t| line.text.get(t.start..t.end).is_some()));
        }
        if corpus.len() < 200 && runs % 50 == 0 && bytes.len() < 20_000 {
            corpus.push(bytes);
        }
    }
    println!("{runs} files, {read_well} of them read");
}

/// Pieces a script is made of, whole and broken, in any order.
fn script() -> impl Strategy<Value = String> {
    let pieces = proptest::sample::select(vec![
        "[Script Info]\n",
        "[V4+ Styles]\n",
        "[V4 Styles]\r\n",
        "[Events]\n",
        "[Fonts]\n",
        "[x]\n",
        "[",
        "]",
        "Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\n",
        "Format: Marked, Start, End, Text\n",
        "Format: Text, What, What\n",
        "Format:",
        "Format: Start\n",
        "Dialogue: 0,0:00:01.00,0:00:02.00,Default,,0,0,0,,a, b\n",
        "Comment: Marked=1,1:2,3,,,-1,9999999999,x,,{=1}\n",
        "Dialogue:",
        "Dialogue: ",
        "Comment: ",
        "Style: a,b,c\n",
        "Style:",
        "fontname: x\n",
        "Title: y\n",
        ",",
        ":",
        ".",
        "0:00:01.00",
        "{=1=2}",
        "{=",
        "\r",
        "\n",
        "\n\n",
        " ",
        "\0",
        "\u{feff}",
        "ไทย",
        "-",
        "9",
        "&HFF",
    ]);
    proptest::collection::vec(prop_oneof![9 => pieces.prop_map(str::to_owned), 1 => "\\PC{0,8}"], 0..40)
        .prop_map(|pieces| pieces.concat())
}

proptest! {
    /// Nothing panics, and what was written once is written the same again.
    #[test]
    fn any_text_settles_at_once(text in script()) {
        if let Ok(first) = read(&text) {
            let written = write(&first.document);
            let again = read(&written).unwrap().document;
            prop_assert_eq!(write(&again), written.clone());
            // Copies of names and rounded times apart, the lines are the same.
            prop_assert_eq!(again.len(), first.document.len());
            // Every row that is not a line of the script is still there.
            for row in text.lines().map(str::trim).filter(|row| !row.starts_with(['D', 'C', 'F', '\u{feff}', '['])) {
                prop_assert!(written.contains(row), "{:?} is gone", row);
            }
            let mut document = first.document;
            for (at, mut style) in document.styles().into_iter().enumerate() {
                style.size += 1.0;
                document.set_style(at, &style);
            }
            document.set_value("Script Info", "Title", Some("x"));
            document.set_style(usize::MAX, &Style::default());
            let count = document.len();
            prop_assert_eq!(read(&write(&document)).unwrap().document.len(), count);
        }
    }
}
