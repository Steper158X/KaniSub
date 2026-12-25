//! The commands on lines do what Aegisub 3.5.1 did to the same files, and
//! undo gives back the file.

use kanisub_core::{
    Document, Edit, History, Line, Selection, Span, ass,
    edit::{self, Field, Join, Side, SortBy, Times},
    timecodes::{Framerate, Rounding},
};

fn run(document: &mut Document, selection: &mut Selection, command: &str) {
    let fps = Framerate::constant(23.976).unwrap();
    // The video was at the start of the active line, the caret after 6 letters.
    let frame = fps.frame_at(document.span(selection.active()).unwrap().start, Rounding::Start);
    let now = fps.time_at(frame, Rounding::Start);
    let (d, s) = (document, selection);
    match command {
        "insert-before" => edit::insert(d, s, Side::Before, edit::DURATION),
        "insert-after" => edit::insert(d, s, Side::After, edit::DURATION),
        "video-before" => edit::insert_at(d, s, Side::Before, now, edit::DURATION),
        "video-after" => edit::insert_at(d, s, Side::After, now, edit::DURATION),
        "duplicate" => edit::duplicate(d, s),
        "frame-before" => edit::split_at_frame(d, s, Side::Before, &fps, frame),
        "frame-after" => edit::split_at_frame(d, s, Side::After, &fps, frame),
        "swap" => edit::swap(d, s),
        "up" => edit::shift_rows(d, s, Side::Before),
        "down" => edit::shift_rows(d, s, Side::After),
        "join" => edit::join(d, s, Join::Texts),
        "join-first" => edit::join(d, s, Join::First),
        "join-karaoke" => edit::join(d, s, Join::Karaoke),
        "recombine" => edit::recombine(d, s),
        "karaoke" => edit::split_karaoke(d, s),
        "delete" => edit::delete(d, s),
        "split-keep" => edit::split(d, s, 6, Times::Keep),
        "split-estimate" => edit::split(d, s, 6, Times::Estimate),
        "split-frame" => edit::split(d, s, 6, Times::Frame(&fps, frame)),
        _ => {
            let (sort, by) = command.split_once('-').unwrap();
            let by = match by {
                "start" => SortBy::Start,
                "end" => SortBy::End,
                "style" => SortBy::Style,
                "actor" => SortBy::Actor,
                "effect" => SortBy::Effect,
                "layer" => SortBy::Layer,
                _ => panic!("{command}"),
            };
            edit::sort(d, s, by, sort == "sortsel");
        }
    }
}

/// The rows whose Effect says that they were selected, and which was active.
fn marked(document: &Document) -> Selection {
    let rows = |what: &str| {
        let rows = document.iter().enumerate().filter(|(_, (_, line))| line.effect.contains(what));
        rows.map(|(row, _)| row).collect::<Vec<_>>()
    };
    Selection::of(rows("sel").into_iter().map(|row| row..row + 1), rows("act")[0])
}

fn rows(document: &Document) -> Vec<String> {
    let text = ass::lines_to_text(document.iter());
    text.split("\r\n").map(str::to_owned).collect()
}

#[test]
fn commands_do_what_aegisub_does() {
    let mut cases = 0;
    for file in [
        include_str!("data/aegisub/edits/mix.txt"),
        include_str!("data/aegisub/edits/pair.txt"),
        include_str!("data/aegisub/edits/over.txt"),
        include_str!("data/aegisub/edits/kara.txt"),
        include_str!("data/aegisub/edits/edge.txt"),
    ] {
        let mut parts = file.split("# ").skip(1).map(|part| part.split_once('\n').unwrap());
        let mut before = ass::template();
        before.insert(0, ass::lines_from_text(parts.next().unwrap().1));
        for (command, after) in parts {
            let mut history = History::new(before.clone());
            let mut selection = marked(&before);
            let changed = history.edit(Edit::Lines, |document| run(document, &mut selection, command));
            assert_eq!(rows(history.document()), after.lines().collect::<Vec<_>>(), "{command}");
            assert!(selection.active() < history.document().len(), "{command}");
            assert!(selection.ranges().last().unwrap().end <= history.document().len(), "{command}");

            let done = ass::write(history.document());
            assert_eq!(history.undo().is_some(), changed, "{command}");
            assert_eq!(ass::write(history.document()), ass::write(&before), "{command}");
            history.redo();
            assert_eq!(ass::write(history.document()), done, "{command}");
            cases += 1;
        }
    }
    assert_eq!(cases, 48);
}

fn script(texts: &[&str]) -> Document {
    let lines = texts.iter().enumerate().map(|(n, text)| {
        let start = n as i32 * 1000;
        (Span { start, end: start + 1000 }, Line { text: (*text).into(), ..Line::default() })
    });
    lines.collect()
}

fn texts(document: &Document) -> Vec<&str> {
    document.iter().map(|(_, line)| &*line.text).collect()
}

fn select(rows: &[usize], active: usize) -> Selection {
    Selection::of(rows.iter().map(|&row| row..row + 1), active)
}

#[test]
fn the_selection_goes_with_the_lines() {
    let source = script(&["a", "b", "c", "d", "e"]);
    let after = |rows: &[usize], active, command| {
        let (mut document, mut selection) = (source.clone(), select(rows, active));
        run(&mut document, &mut selection, command);
        (texts(&document).concat(), selection)
    };
    assert_eq!(after(&[1, 3], 3, "up"), ("badce".into(), select(&[0, 2], 2)));
    assert_eq!(after(&[0, 1, 4], 1, "up"), ("abced".into(), select(&[0, 1, 3], 1)));
    assert_eq!(after(&[3, 4], 3, "down"), ("abcde".into(), select(&[3, 4], 3)));
    assert_eq!(after(&[0, 3], 3, "swap"), ("dbcae".into(), select(&[0, 3], 0)));
    assert_eq!(after(&[0, 2, 3], 0, "duplicate"), ("aabcdcde".into(), select(&[1, 5, 6], 1)));
    assert_eq!(after(&[1, 2, 4], 4, "delete"), ("ad".into(), select(&[1], 1)));
    assert_eq!(after(&[3, 4], 4, "delete"), ("abc".into(), select(&[2], 2)));
    assert_eq!(after(&[1, 2, 4], 4, "join"), ("ab c ed".into(), select(&[1], 1)));
    assert_eq!(after(&[2], 2, "split-keep"), ("abcde".into(), select(&[2], 2)));

    let (mut document, mut all) = (source.clone(), select(&[0, 1, 2, 3, 4], 0));
    edit::delete(&mut document, &mut all);
    assert_eq!((texts(&document), all), (vec![""], select(&[0], 0)));
}

#[test]
fn a_caret_inside_a_letter_does_not_split_it() {
    let mut document = script(&["น้ำ ใจ"]);
    edit::split(&mut document, &mut Selection::at(0), 4, Times::Keep);
    assert_eq!(texts(&document), ["น", "้ำ ใจ"]);
    edit::split(&mut document, &mut Selection::at(1), 99, Times::Estimate);
    assert_eq!(texts(&document), ["น", "้ำ ใจ", ""]);
}

#[test]
fn lines_are_copied_and_pasted() {
    let source = script(&["a", "b", "c", "d"]);
    let copied = ass::lines_to_text(edit::selected(&source, &select(&[1, 3], 1)).iter().map(|(s, l)| (*s, l)));
    assert_eq!(copied.matches("Dialogue: ").count(), 2);
    assert!(!copied.ends_with('\n'));

    let (mut document, mut selection) = (source.clone(), select(&[2], 2));
    edit::paste(&mut document, &mut selection, ass::lines_from_text(&copied));
    assert_eq!((texts(&document).concat(), &selection), ("abbdcd".into(), &select(&[2, 3], 2)));
    assert_eq!(document.span(3).unwrap().start, 3000);
    // Any other text becomes the text of new lines.
    edit::paste(&mut document, &mut selection, ass::lines_from_text(" x\r\n\r\ny: z\n"));
    assert_eq!(texts(&document)[2..4], ["x", "y: z"]);
    assert_eq!(document.span(2), Some(Span::default()));
}

#[test]
fn pasting_over_changes_only_the_chosen_fields() {
    let source = script(&["a", "b", "c", "d"]);
    let new = |text: &str| {
        let line = Line {
            comment: true,
            layer: 5,
            margins: [1, 2, 3],
            style: "S".into(),
            actor: "A".into(),
            effect: "E".into(),
            text: text.into(),
            ..Line::default()
        };
        (Span { start: 7, end: 8 }, line)
    };
    let lines = [new("1"), new("2"), new("3")];

    let mut document = source.clone();
    assert_eq!(edit::paste_over(&mut document, &select(&[0, 2], 2), &lines, &[Field::Text]), 2);
    let mut expected = source.clone();
    expected.update(0, |line| line.text = "1".into());
    expected.update(2, |line| line.text = "2".into());
    assert_eq!(ass::write(&document), ass::write(&expected));

    // One line selected: from there on, as far as there are lines.
    let mut document = source.clone();
    let fields = [Field::Start, Field::Style, Field::MarginRight, Field::Comment];
    assert_eq!(edit::paste_over(&mut document, &select(&[2], 2), &lines, &fields), 2);
    let line = document.line(3).unwrap();
    assert_eq!((&*line.style, &*line.actor, &*line.text, line.layer), ("S", "", "d", 0));
    assert_eq!((line.margins, line.comment), ([0, 2, 0], true));
    assert_eq!(document.span(3), Some(Span { start: 7, end: 4000 }));
    assert_eq!(texts(&document), ["a", "b", "c", "d"]);

    let every = [
        Field::Comment,
        Field::Layer,
        Field::Start,
        Field::End,
        Field::Style,
        Field::Actor,
        Field::MarginLeft,
        Field::MarginRight,
        Field::MarginVertical,
        Field::Effect,
        Field::Text,
    ];
    let mut document = source.clone();
    edit::paste_over(&mut document, &select(&[0], 0), &lines[..1], &every);
    assert_eq!((document.span(0).unwrap(), document.line(0).unwrap().clone()), lines[0]);
}

#[test]
fn rows_kept_with_a_line_survive_every_command() {
    let head = "[Script Info]\nScriptType: v4.00+\n\n[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\n";
    let mut source = head.to_owned();
    for n in 0..6 {
        source +=
            &format!(";note {n}\nDialogue: 0,0:00:0{n}.00,0:00:0{}.00,Default,,0,0,0,,{{\\k10}}a{{\\k5}}b\n", 9 - n);
    }
    let document = ass::read(&source).unwrap().document;
    let commands = "insert-before insert-after duplicate swap up down join join-karaoke recombine karaoke delete split-keep sort-end sortsel-end";
    for command in commands.split(' ') {
        for rows in [&[1, 3][..], &[0, 1, 2, 3, 4, 5], &[5]] {
            let (mut document, mut selection) = (document.clone(), select(rows, rows[0]));
            run(&mut document, &mut selection, command);
            let text = ass::write(&document);
            for n in 0..6 {
                assert_eq!(text.matches(&format!(";note {n}\n")).count(), 1, "{command} {rows:?}\n{text}");
            }
        }
    }
}

/// How long commands on 100,000 lines take: `cargo test --release -p
/// kanisub-core --test edit -- --ignored --nocapture`.
#[test]
#[ignore = "a measurement"]
fn commands_on_a_large_file() {
    let source: Document = (0..100_000)
        .map(|n| {
            let start = n * 7919 % 100_000 * 100;
            (Span { start, end: start + 2000 }, Line { text: "{\\k10}ka{\\k20}ra".into(), ..Line::default() })
        })
        .collect();
    let whole = Selection::of([0..100_000], 0);
    let every_other = Selection::of((0..50_000).map(|n| n * 2..n * 2 + 1), 0);
    for command in
        "insert-after duplicate up join recombine karaoke delete split-keep sort-start sortsel-start".split(' ')
    {
        for (name, selection) in [("all", &whole), ("every other", &every_other)] {
            let mut times: Vec<_> = (0..5)
                .map(|_| {
                    let (mut document, mut selection) = (source.clone(), selection.clone());
                    let start = std::time::Instant::now();
                    run(&mut document, &mut selection, command);
                    start.elapsed()
                })
                .collect();
            times.sort();
            println!("{command:14} {name:12} {:9.3} ms", times[2].as_secs_f64() * 1000.0);
        }
    }
}
