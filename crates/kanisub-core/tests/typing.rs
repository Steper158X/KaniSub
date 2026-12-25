//! What the edit box does to lines: tags switched on and off, and times typed
//! for many lines at once.

use kanisub_core::{
    Document, Line, Selection, Span,
    edit::{self, Side, TimePart, retime},
    tags::{same_place, toggle, without_words},
    timecodes::{Framerate, Rounding},
};
use proptest::prelude::*;

/// Switches `\i` for what is between the bars, or from the only one on, and
/// marks where the selection went.
fn italic(marked: &str) -> String {
    let start = marked.find('|').unwrap();
    let end = marked.rfind('|').unwrap();
    let selected = start..if end == start { start } else { end - 1 };
    let (mut text, moved) = toggle(&marked.replace('|', ""), "i", selected.clone(), false);
    text.insert(selected.start.strict_add_signed(moved), '|');
    text
}

#[test]
fn a_style_goes_on_and_off() {
    for (before, after) in [
        ("a|b", r"a{\i1}|b"),
        ("a |word| b", r"a {\i1}|word{\i0} b"),
        ("|ที่นี่|", r"{\i1}|ที่นี่{\i0}"),
        // Off again, in the blocks that are there.
        (r"a {\i1}|word|{\i0} b", r"a {\i0}|word{\i1} b"),
        (r"{\b1}|a|", r"{\b1\i1}|a{\i0}"),
        (r"{\an8}a|b", r"{\an8}a{\i1}|b"),
        // On by a tag further back.
        (r"{\i1}ab|c", r"{\i1}ab{\i0}|c"),
        // Not what `\t` and longer names have.
        (r"{\t(\i1)\iclip(1,1,2,2)}|a", r"{\t(\i1)\iclip(1,1,2,2)\i1}|a"),
        // Twice in a block: once is left.
        (r"{\i1\b1\i1}|a", r"{\i0\b1}|a"),
        // A comment stays whole.
        ("{no|te}a", r"{\i1}{no|te}a"),
        (r"{\p1}m 0 |0 l 1 1", r"{\p1\i1}m 0 |0 l 1 1"),
    ] {
        assert_eq!(italic(before), after, "{before}");
    }
    assert_eq!(toggle("a", "b", 0..1, true).0, r"{\b0}a{\b1}");
    assert_eq!(toggle(r"{\b700}a", "b", 7..8, false).0, r"{\b0}a{\b1}");
}

#[test]
fn a_place_is_found_in_other_lines() {
    assert_eq!(same_place(r"{\i1}abc", 7, "xyz"), 2);
    assert_eq!(same_place("abc", 2, r"x{\b1}yz"), 7);
    assert_eq!(same_place("กขค", 6, "abc"), 2);
    assert_eq!(same_place("abc", 3, "a"), 1);
    assert_eq!(same_place("abc", 0, r"{\b1}a"), 0);
}

#[test]
fn words_go_and_tags_stay() {
    assert_eq!(without_words(r"{\i1}ที่\Nนี่{note}{\i0} a"), r"{\i1}{note}{\i0}");
    assert_eq!(without_words(r"{\p1}m 0 0{\p0}a"), r"{\p1}m 0 0{\p0}");
    assert_eq!(without_words("a {b"), "");
}

fn lines(spans: &[(i32, i32)]) -> Document {
    spans.iter().map(|&(start, end)| (Span { start, end }, Line::default())).collect()
}

fn spans(document: &Document) -> Vec<(i32, i32)> {
    document.iter().map(|(span, _)| (span.start, span.end)).collect()
}

#[test]
fn typed_times_go_to_every_line() {
    let mut document = lines(&[(0, 1000), (2000, 9000), (0, 500)]);
    let mut before = document.clone();
    let mut set = |part, value| {
        retime(&mut document, &mut before, &[0..2], part, value, None);
        spans(&document)
    };
    // Past the end on the way to a time before it.
    assert_eq!(set(TimePart::Start, 5000), [(5000, 5000), (5000, 9000), (0, 500)]);
    assert_eq!(set(TimePart::Start, 500), [(500, 1000), (500, 9000), (0, 500)]);
    assert_eq!(set(TimePart::Duration, 700), [(500, 1200), (500, 1200), (0, 500)]);
    assert_eq!(set(TimePart::End, 100), [(100, 100), (100, 100), (0, 500)]);
    assert_eq!(set(TimePart::End, 2000), [(500, 2000), (500, 2000), (0, 500)]);
}

#[test]
fn typed_frames_show_again() {
    let rate = Framerate::constant(24000.0 / 1001.0).unwrap();
    let mut document = lines(&[(0, 0)]);
    let mut before = document.clone();
    let mut set = |part, value| {
        retime(&mut document, &mut before, &[0..1], part, value, Some(&rate));
        let (start, end) = spans(&document)[0];
        (rate.frame_at(start, Rounding::Start), rate.frame_at(end, Rounding::End))
    };
    assert_eq!(set(TimePart::Start, 100).0, 100);
    assert_eq!(set(TimePart::End, 147), (100, 147));
    assert_eq!(set(TimePart::Duration, 10), (100, 109));
}

proptest! {
    #[test]
    fn toggling_changes_only_tags(text in r"(\{(\\i[01]|\\b1|x)*\}|[a-cก-ค]|\\N){0,8}", at in 0_usize..40, more in 0_usize..40) {
        let place = |at: usize| (0..=at.min(text.len())).rev().find(|&at| text.is_char_boundary(at)).unwrap();
        let (start, end) = (place(at), place(at + more));
        let (after, _) = toggle(&text, "i", start..end, false);
        let words = |text: &str| {
            let mut left = text.to_owned();
            while let Some((from, to)) = left.find('{').and_then(|from| Some((from, from + left[from..].find('}')?))) {
                left.replace_range(from..=to, "");
            }
            left
        };
        prop_assert_eq!(words(&after), words(&text));
    }
}

#[test]
fn times_close_the_gaps_between_lines() {
    let source: Document =
        [(0, 10), (15, 25), (20, 40)].map(|(start, end)| (Span { start, end }, Line::default())).into_iter().collect();
    let times = |rows: std::ops::Range<usize>, side| {
        let mut document = source.clone();
        edit::make_continuous(&mut document, &Selection::of([rows], 0), side);
        document.iter().map(|(span, _)| (span.start, span.end)).collect::<Vec<_>>()
    };
    assert_eq!(times(0..3, Side::Before), [(0, 10), (10, 25), (25, 40)]);
    assert_eq!(times(0..3, Side::After), [(0, 15), (15, 20), (20, 40)]);
    // A line alone goes up to its neighbour.
    assert_eq!(times(1..2, Side::Before), [(0, 10), (10, 25), (20, 40)]);
    assert_eq!(times(1..2, Side::After), [(0, 10), (15, 20), (20, 40)]);
    assert_eq!(times(0..1, Side::Before), times(2..3, Side::After));
}

#[test]
fn lines_snap_to_a_frame() {
    let frame = Span { start: 100, end: 140 };
    let snapped = |start, end, side| {
        let mut document: Document = [(Span { start, end }, Line::default())].into_iter().collect();
        edit::snap(&mut document, &Selection::at(0), side, frame);
        document.span(0).unwrap()
    };
    assert_eq!(snapped(50, 500, Side::Before), Span { start: 100, end: 500 });
    assert_eq!(snapped(50, 500, Side::After), Span { start: 50, end: 140 });
    // Where the other end is on the wrong side, only this frame is left.
    assert_eq!(snapped(50, 90, Side::Before), frame);
    assert_eq!(snapped(300, 500, Side::After), frame);
}
