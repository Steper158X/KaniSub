use proptest::prelude::*;

use super::*;
use crate::{
    glossary::{Glossary, Word},
    history::{Edit, History},
    proposals,
    tags::Ignore,
};

fn rules() -> Rules {
    let pace = Pace { warning: 15, error: 30, ignored: Ignore::ALL };
    Rules { kinds: Kinds::ALL, translates: true, pace, overlap: 20, rows: 2, short: 500 }
}

fn span(start: i32, end: i32) -> Span {
    Span { start, end }
}

fn said(text: &str) -> Line {
    Line { text: text.into(), ..Line::default() }
}

fn styles() -> Vec<Style> {
    let named = |name: &str, alignment| Style { name: name.into(), alignment, ..Style::default() };
    vec![named("Default", 2), named("Italics", 2), named("Top", 8)]
}

fn script(lines: Vec<(Span, Line)>) -> Document {
    let mut document: Document = lines.into_iter().collect();
    for (at, style) in styles().iter().enumerate() {
        document.set_style(at, style);
    }
    assert_eq!(document.styles().len(), 3);
    document
}

fn look(document: &Document) -> Vec<Found> {
    Check::new(document, rules(), &Proposals::default(), None).list(|_| Some(false)).0
}

/// What is wrong with a single line of two seconds.
fn wrong(line: Line) -> Vec<&'static str> {
    look(&script(vec![(span(0, 2000), line)])).iter().map(|found| found.what.slot()).collect()
}

#[test]
fn each_kind_is_found() {
    let none: [&str; 0] = [];
    assert_eq!(wrong(said("Hello there.")), none);
    assert_eq!(wrong(said("{\\i1")), ["brace"]);
    assert_eq!(wrong(said("{a note} said}")), none);
    assert_eq!(wrong(Line { style: "Gone".into(), ..said("Hello") }), ["style"]);
    assert_eq!(wrong(Line { style: "*Default".into(), ..said("Hello") }), none);
    assert_eq!(wrong(Line { style: "default".into(), ..said("Hello") }), none);
    assert_eq!(wrong(said("one {\\rGone}two{\\r}")), ["style"]);
    assert_eq!(wrong(said("one {\\rTop}two{\\r}")), none);
    assert_eq!(wrong(said("")), ["empty"]);
    assert_eq!(wrong(said("{\\an8}\\N ")), ["empty"]);
    assert_eq!(wrong(said("{\\p1}m 0 0 l 1 1")), none, "a drawing is something");
    assert_eq!(wrong(said("a\\Nb\\Nc")), ["rows"]);
    assert_eq!(wrong(said("a\\Nb")), none);
    assert_eq!(wrong(said("{\\pos(1,1)}a\\Nb\\Nc")), none, "a sign may have many");
    assert_eq!(wrong(said("abcdefghijklmnopqrstuvwxyz abcdef")), ["fast"]);
    // Everything at once, and nothing of it in a comment.
    let bad = Line { style: "Gone".into(), ..said("a\\Nb\\Nabcdefghijklmnopqrstuvwxyz abcdefgh {") };
    assert_eq!(wrong(bad.clone()), ["style", "brace", "rows", "fast"]);
    assert_eq!(wrong(Line { comment: true, ..bad }), none);
}

#[test]
fn times_that_cannot_be() {
    let of = |span| look(&script(vec![(span, said("Hi"))])).into_iter().map(|found| found.what).collect::<Vec<_>>();
    assert_eq!(of(span(1000, 1000)), [What::Backwards(0)]);
    assert_eq!(of(span(1000, 400)), [What::Backwards(-600)]);
    assert_eq!(of(span(1000, 1499)), [What::Short(499)]);
    assert_eq!(of(span(1000, 1500)), []);
    // Signs are set for a single frame.
    let sign = script(vec![(span(0, 42), said("{\\pos(1,1)}Exit"))]);
    assert_eq!(look(&sign), []);
}

/// Whether the second of two lines runs into the first.
fn overlaps(first: (Span, Line), second: (Span, Line)) -> bool {
    look(&script(vec![first, second])).iter().any(|found| found.what.kind() == Kind::Overlap)
}

#[test]
fn only_speech_in_the_same_place_overlaps() {
    let (long, late) = (span(0, 2000), span(1900, 4000));
    let plain = || said("Hello");
    assert!(overlaps((long, plain()), (late, plain())));
    assert!(overlaps((long, plain()), (late, Line { style: "Italics".into(), ..plain() })));
    assert!(overlaps((long, said("{\\an8}up")), (late, Line { style: "Top".into(), ..said("up") })));
    assert!(overlaps((long, said("{\\a6}up")), (late, said("{\\an8}up"))));
    assert!(overlaps((long, plain()), (span(500, 1500), plain())), "one within the other");
    // One ends as the other starts, or a hundredth later.
    assert!(!overlaps((long, plain()), (span(2000, 4000), plain())));
    assert!(!overlaps((long, plain()), (span(1980, 4000), plain())));
    assert!(overlaps((long, plain()), (span(1979, 4000), plain())));
    // Meant to be together.
    for other in [
        Line { style: "Top".into(), ..plain() },
        Line { layer: 1, ..plain() },
        Line { comment: true, ..plain() },
        Line { effect: "fx".into(), ..plain() },
        Line { margins: [0, 0, 90], ..plain() },
        said("{\\an8}up"),
        said("{\\pos(1,2)}sign"),
        said("{\\move(1,2,3,4)}sign"),
        said("{\\k20}ka{\\kf20}ra"),
        said("{\\p1}m 0 0 l 1 1"),
    ] {
        assert!(!overlaps((long, plain()), (late, other.clone())), "{other:?}");
        assert!(!overlaps((long, other.clone()), (late, plain())), "{other:?}");
    }
    assert!(!overlaps((long, plain()), (long, said("both at once"))));
    // Nobody is in the way of a line that never shows.
    assert!(!overlaps((long, plain()), (span(500, 500), plain())));
}

#[test]
fn an_overlap_is_told_once_with_the_longest() {
    let line = || said("Hello");
    let lines = vec![(span(0, 5000), line()), (span(3000, 3700), line()), (span(3500, 8000), line())];
    let found = look(&script(lines));
    let overlap = |row, by, with| Found { row, what: What::Overlap { by, with } };
    assert_eq!(found, [overlap(1, 700, 0), overlap(2, 1500, 0)]);
    // The order in the file does not matter, only the times.
    let found = look(&script(vec![(span(900, 2000), line()), (span(0, 1000), line())]));
    assert_eq!(found, [overlap(0, 100, 1)]);
}

/// The rule for two lines is the one the list goes by.
#[test]
fn two_lines_are_judged_as_in_the_list() {
    let (a, b) = (said("Hello"), Line { style: "Italics".into(), ..said("there") });
    let by = |first, second| overlap(&styles(), (first, &a), (second, &b));
    assert_eq!(by(span(0, 2000), span(1900, 4000)), Some(100));
    assert_eq!(by(span(1900, 4000), span(0, 2000)), Some(100));
    assert_eq!(by(span(0, 2000), span(0, 2000)), None);
    assert_eq!(by(span(0, 2000), span(2000, 3000)), None);
}

#[test]
fn what_is_not_translated() {
    let mut document = script(vec![
        (span(0, 2000), said("Hello")),
        (span(2000, 4000), said("Good bye")),
        (span(4000, 6000), said("Later")),
        (span(6000, 8000), said("")),
        (span(8000, 9000), said("...")),
    ]);
    let slots = |document: &Document, proposals: &Proposals| {
        let found = Check::new(document, rules(), proposals, None).list(|_| Some(false)).0;
        found.into_iter().map(|found| (found.row, found.what.slot())).collect::<Vec<_>>()
    };
    // Without an original only what is empty can be told.
    assert_eq!(slots(&document, &Proposals::default()), [(3, "empty")]);
    document.keep_original("original.ass");
    document.update(1, |line| line.text = "ลาก่อน".into());
    document.update(2, |line| line.text = "{\\i1}".into());
    // What was empty in the original is no fault of the translation.
    assert_eq!(slots(&document, &Proposals::default()), [(0, "same"), (2, "empty")]);
    let mut waiting = Proposals::default();
    waiting.put(proposals::id(&document, 0).unwrap(), "สวัสดี", "AI".into());
    waiting.put(proposals::id(&document, 1).unwrap(), "บาย", "AI".into());
    assert_eq!(slots(&document, &waiting), [(0, "proposal"), (1, "proposal"), (2, "empty")]);
    // One the user added.
    document.insert(5, [(span(9000, 9900), said(""))]);
    assert_eq!(slots(&document, &Proposals::default()), [(0, "same"), (2, "empty"), (5, "empty")]);
    // Accepted as it is.
    document.update(0, |line| line.accepted = crate::original::ALL_ACCEPTED);
    assert_eq!(slots(&document, &Proposals::default()), [(2, "empty"), (5, "empty")]);
}

fn checker() -> Arc<Checker> {
    let word =
        Word { spellings: vec!["Fern".into()], translations: vec!["เฟิร์น".into()], ..Word::default() };
    Arc::new(Checker::new(Arc::new(Glossary { words: vec![word], ..Glossary::default() })))
}

#[test]
fn what_was_not_looked_for_is_named() {
    let mut document = script(vec![(span(0, 2000), said("Fern, wait"))]);
    let gaps = |document: &Document, kinds, checker: Option<&Arc<Checker>>, measures, unknown| {
        Check::new(document, Rules { kinds, ..rules() }, &Proposals::default(), checker).gaps(measures, unknown)
    };
    let (untranslated, glossary, wide) = (Kind::Untranslated, Kind::Glossary, Kind::Wide);
    assert_eq!(
        gaps(&document, Kinds::ALL, None, true, 0),
        [(untranslated, Gap::NoOriginal), (glossary, Gap::NoOriginal)]
    );
    document.keep_original("original.ass");
    // A file that was translated elsewhere is its own original, and not "still
    // the original" in every line.
    let elsewhere = Check::new(&document, Rules { translates: false, ..rules() }, &Proposals::default(), None);
    assert_eq!(elsewhere.gaps(true, 0), [(untranslated, Gap::NoOriginal), (glossary, Gap::NoOriginal)]);
    assert_eq!(elsewhere.list(|_| None).0.iter().filter(|one| one.what == What::Same).count(), 0);
    assert_eq!(gaps(&document, Kinds::ALL, None, false, 1), [(glossary, Gap::NoGlossary), (wide, Gap::NoMeasure)]);
    let checker = checker();
    assert_eq!(gaps(&document, Kinds::ALL, Some(&checker), true, 7), [(wide, Gap::Measuring(7))]);
    let off = Kinds::ALL.with(glossary, false);
    assert_eq!(gaps(&document, off, Some(&checker), true, 0), [(glossary, Gap::Off)]);
    // And nothing of a kind that is off is found.
    document.update(0, |line| line.text = "เดี๋ยว".into());
    let found = |kinds| {
        let check = Check::new(&document, Rules { kinds, ..rules() }, &Proposals::default(), Some(&checker));
        check.list(|_| Some(true)).0.into_iter().map(|found| found.what).collect::<Vec<_>>()
    };
    let miss = What::Glossary(vec![("Fern".into(), "เฟิร์น".into())]);
    assert_eq!(found(Kinds::ALL), [miss.clone(), What::Wide]);
    assert_eq!(found(off), [What::Wide]);
    assert_eq!(found(Kinds::ALL.with(wide, false)), [miss]);
    assert_eq!(found(Kinds::NONE), []);
}

#[test]
fn how_wide_lines_are_comes_later() {
    let document = script(vec![(span(0, 2000), said("a")), (span(2000, 4000), said("a\\Nb\\Nc {"))]);
    let check = Check::new(&document, rules(), &Proposals::default(), None);
    let (found, unknown) = check.list(|line| (&*line.text != "a").then_some(true));
    assert_eq!(unknown, 1);
    assert_eq!(
        found.iter().map(|one| (one.row, one.what.slot())).collect::<Vec<_>>(),
        [(1, "brace"), (1, "wide"), (1, "rows")]
    );
}

// --- Marks ---

#[test]
fn a_mark_holds_for_the_line_as_it_was() {
    let mut document =
        script(vec![(span(0, 2000), said("Hi")), (span(1500, 4000), said("Hello")), (span(5000, 5100), said("Oh"))]);
    let found = look(&document);
    assert_eq!(found.iter().map(|one| one.what.slot()).collect::<Vec<_>>(), ["overlap", "short"]);
    let mut marks = Marks::default();
    marks.put(&document, &found[0], true);
    let has = |marks: &Marks, document: &Document| {
        look(document).iter().map(|one| marks.has(document, one)).collect::<Vec<_>>()
    };
    assert_eq!(has(&marks, &document), [true, false]);
    // All of it later, and lines before it: nothing about it is new.
    document.shift(&[0..3], 700);
    document.insert(0, [(span(0, 600), said("New"))]);
    assert_eq!(has(&marks, &document), [true, false]);
    // The other line lies elsewhere: that is another overlap.
    let before = document.clone();
    document.set_span(1, span(0, 3000));
    assert!(!has(&marks, &document).contains(&true));
    document = before.clone();
    document.update(2, |line| line.text = "Hello!".into());
    assert!(!has(&marks, &document).contains(&true));
    // Undone it holds again, and it can be taken back.
    assert_eq!(has(&marks, &before), [true, false]);
    marks.put(&before, &look(&before)[0], false);
    assert_eq!(has(&marks, &before), [false, false]);
    assert!(marks.is_empty());
}

#[test]
fn marks_find_their_lines_when_a_file_is_opened_again() {
    // Three that are the same, of which one is marked.
    let lines =
        || (0..6).map(|n| (span(n * 1000, n * 1000 + 300), said(if n % 2 == 0 { "Same" } else { "Else" }))).collect();
    let document = script(lines());
    let mut marks = Marks::default();
    marks.put(&document, &look(&document)[2], true);
    let kept = marks.kept(&document);
    assert_eq!(kept.len(), 1);
    let marked = |document: &Document| {
        let marks = Marks::restore(kept.clone(), document);
        look(document).iter().filter(|one| marks.has(document, one)).map(|one| one.row).collect::<Vec<_>>()
    };
    assert_eq!(marked(&script(lines())), [2]);
    // Another program put a line before it: the nearest that is the same.
    let mut other = script(lines());
    other.insert(0, [(span(0, 1000), said("New"))]);
    assert_eq!(marked(&other), [3]);
    // Or changed it: then only its twins are left, the nearest of which has it.
    let mut other = script(lines());
    other.update(2, |line| line.text = "Changed".into());
    other.update(4, |line| line.text = "Changed".into());
    assert_eq!(marked(&other), [0]);
    other.update(0, |line| line.text = "Changed".into());
    assert!(marked(&other).is_empty());
    assert_eq!(Marks::restore(Vec::new(), &document), Marks::default());
}

// --- One version after another ---

/// Which of several lines that are the same is gone cannot be seen from what
/// they say, but it moves the one with the proposal.
#[test]
fn a_proposal_stays_with_its_line_among_others_that_are_the_same() {
    let mut document = script(vec![(span(0, 2000), said("Hello")); 6]);
    let mut proposals = Proposals::default();
    proposals.put(proposals::id(&document, 3).unwrap(), "สวัสดี", "AI".into());
    let mut check = Check::new(&document, rules(), &proposals, None);
    let rows = |check: &Check| {
        let waits = check.found.iter().filter(|one| matches!(one.what, What::Proposal(_)));
        waits.map(|one| one.row).collect::<Vec<_>>()
    };
    assert_eq!(rows(&check), [3]);
    document.remove(0..1);
    check.go_on(&document, rules(), &proposals, None);
    assert_eq!(rows(&check), [2]);
    // Another line in its place that says the same is not the one meant.
    let line = document.line(2).unwrap().clone();
    document.remove(2..3);
    document.insert(2, [(span(0, 2000), line)]);
    check.go_on(&document, rules(), &proposals, None);
    assert!(rows(&check).is_empty());
}

const TEXTS: [&str; 9] = [
    "Hello",
    "",
    "a\\Nb\\Nc",
    "{\\an8}up",
    "{\\pos(1,1)}sign",
    "{\\k10}ka",
    "a brace {",
    "Fern said a lot of things in very little time, and more",
    "เฟิร์น",
];

fn line() -> impl Strategy<Value = (Span, Line)> {
    let styles = prop::sample::select(vec!["Default", "Italics", "Top", "Gone"]);
    // Few times, so that many are the same.
    let times = (0..60_i32, -2..12_i32);
    (times, prop::sample::select(TEXTS.to_vec()), styles, 0..2_i32, prop::bool::weighted(0.1)).prop_map(
        |((start, length), text, style, layer, comment)| {
            let start = start * 100;
            let line = Line { comment, layer, style: style.into(), ..said(text) };
            (span(start, (start + length * 100).max(0)), line)
        },
    )
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(300))]

    /// Whatever is done to the lines, going on finds what looking at all of
    /// them anew does.
    #[test]
    fn going_on_finds_what_beginning_anew_does(
        lines in prop::collection::vec(line(), 1..40),
        steps in prop::collection::vec((0..11_u8, 0..60_usize, 1..6_usize, line()), 1..40),
        translates in any::<bool>(),
    ) {
        let mut document = script(lines);
        if translates {
            document.keep_original("original.ass");
        }
        let checker = checker();
        let mut proposals = Proposals::default();
        let mut history = History::new(document);
        let mut rules = rules();
        let mut check = Check::new(history.document(), rules, &proposals, Some(&checker));
        for (what, at, count, new) in steps {
            let len = history.document().len();
            let at = if len == 0 { 0 } else { at % len };
            let end = (at + count).min(len);
            match what {
                0 => drop(history.undo()),
                1 => drop(history.redo()),
                2 => rules.overlap = count as i32 * 50,
                3 => if let Some(id) = proposals::id(history.document(), at) {
                    proposals.put(id, "สวัสดี", "AI".into());
                },
                _ => drop(history.edit(Edit::Lines, |document| match what {
                    4 => document.insert(at, vec![new; count]),
                    5 => document.remove(at..end),
                    6 => document.set_span(at, new.0),
                    7 => document.shift(&[at..end], 300),
                    8 => { proposals.answer(document, at..end, proposals::Answer::Take); }
                    9 => document.set_style(2, &Style { name: "Gone".into(), ..Style::default() }),
                    _ => document.update(at, |line| line.text = new.1.text),
                })),
            }
            let document = history.document();
            check.go_on(document, rules, &proposals, Some(&checker));
            let anew = Check::new(document, rules, &proposals, Some(&checker));
            prop_assert_eq!(&check.found, &anew.found);
            // And as slowly as it can be done, straight from the rule.
            for (row, (own, line)) in document.iter().enumerate() {
                let told = anew.found.iter().find_map(|one| match one.what {
                    What::Overlap { by, .. } if one.row == row => Some(by),
                    _ => None,
                });
                let earlier = document.iter().enumerate().filter(|(other, (theirs, _))| {
                    (theirs.start, *other) < (own.start, row)
                });
                let most = earlier.filter_map(|(_, other)| overlap(&anew.styles, (own, line), other)).max();
                prop_assert_eq!(told, most.filter(|by| *by > rules.overlap));
            }
        }
    }
}

/// One edit in a script of thousands costs next to nothing, whatever is wrong
/// in the others.
#[test]
fn many_lines_with_thousands_of_findings() {
    let lines = (0..20_000).map(|n| (span(n * 1000, n * 1000 + 1100), said(TEXTS[n as usize % 9]))).collect();
    let mut document = script(lines);
    let mut check = Check::new(&document, rules(), &Proposals::default(), None);
    assert!(check.found.len() > 10_000, "{}", check.found.len());
    document.remove(7000..7003);
    document.update(12_000, |line| line.text = "".into());
    check.go_on(&document, rules(), &Proposals::default(), None);
    assert_eq!(check.found, Check::new(&document, rules(), &Proposals::default(), None).found);
}
