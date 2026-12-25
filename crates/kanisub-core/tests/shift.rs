//! Shifting lines and the timing post-processor.

use kanisub_core::{
    Document, Line, Span,
    post::{Adjacent, Backwards, Post, Scenes, apply, process},
    shift::{By, Ends, Which, shift},
    timecodes::Framerate,
};
use proptest::prelude::*;

fn script(spans: &[(i32, i32)]) -> Document {
    spans.iter().map(|&(start, end)| (Span { start, end }, Line::default())).collect()
}

fn times(document: &Document) -> Vec<(i32, i32)> {
    document.iter().map(|(span, _)| (span.start, span.end)).collect()
}

const NOTHING: Post = Post { lead_in: None, lead_out: None, adjacent: None, snap: None };

fn processed(spans: &[(i32, i32)], post: Post, scenes: Option<Scenes>) -> Vec<(i32, i32)> {
    let mut document = script(spans);
    let changes = process(&document, &post, scenes, |_, _| true).unwrap();
    apply(&mut document, &changes);
    times(&document)
}

#[test]
fn a_shift_takes_the_lines_and_times_it_was_told() {
    let all = script(&[(1000, 2000), (3000, 4000), (5000, 6000)]);
    let after = |which: Which, ends, by| {
        let mut document = all.clone();
        shift(&mut document, &which.rows(&[1..2], 3), ends, By::Time(by));
        times(&document)
    };
    assert_eq!(after(Which::All, Ends::Both, -1500), [(0, 500), (1500, 2500), (3500, 4500)]);
    assert_eq!(after(Which::Selected, Ends::Start, 100), [(1000, 2000), (3100, 4000), (5000, 6000)]);
    assert_eq!(after(Which::Onward, Ends::End, 100), [(1000, 2000), (3000, 4100), (5000, 6100)]);
}

#[test]
fn frames_are_those_of_the_video_also_where_they_vary() {
    let rate = Framerate::from_times(vec![0, 100, 200, 240, 280, 320, 1320]).unwrap();
    let mut document = script(&[(150, 260), (0, 0)]);
    shift(&mut document, &[0..2], Ends::Both, By::Frames(1, &rate));
    // From the frames at 200 and 240 to those at 240 and 280.
    assert_eq!(times(&document)[0], (220, 300));
    shift(&mut document, &[0..2], Ends::Both, By::Frames(-1, &rate));
    assert_eq!(times(&document)[0], (150, 260));
}

#[test]
fn leads_stop_at_lines_they_do_not_overlap() {
    let post = Post { lead_in: Some(100), ..NOTHING };
    assert_eq!(processed(&[(50, 900), (950, 2000), (1500, 3000)], post, None), [(0, 900), (900, 2000), (1400, 3000)]);
    let post = Post { lead_out: Some(350), ..NOTHING };
    assert_eq!(processed(&[(0, 900), (950, 2000), (1500, 3000)], post, None), [(0, 950), (950, 2350), (1500, 3350)]);
}

#[test]
fn small_gaps_and_overlaps_close() {
    let post = Post { adjacent: Some(Adjacent { gap: 300, overlap: 50, bias: 0.5 }), ..NOTHING };
    let spans = [(0, 1000), (1200, 2000), (1960, 3000), (3310, 4000), (3940, 5000)];
    assert_eq!(processed(&spans, post, None), [(0, 1100), (1100, 1980), (1980, 3000), (3310, 4000), (3940, 5000)]);
}

#[test]
fn times_go_to_scenes_near_them() {
    let rate = Framerate::constant(25.0).unwrap();
    let scenes = Scenes { keys: &[0, 25, 50], rate: &rate, last: Some(99) };
    let post = Post { snap: Post::default().snap, ..NOTHING };
    // A line starts with the first frame of a scene and ends with the last.
    let first = processed(&[(860, 1800), (1200, 2300)], post, Some(scenes));
    assert_eq!(first, [(980, 1980), (1200, 2300)]);
    // It is there already.
    assert_eq!(processed(&first, post, Some(scenes)), first);
}

#[test]
fn other_lines_stay_as_they_are() {
    let mut document = script(&[(1000, 2000), (3000, 4000), (5000, 6000)]);
    document.update(1, |line| line.comment = true);
    let changes = process(&document, &Post::default(), None, |row, _| row != 2).unwrap();
    assert_eq!(changes, [(0, Span { start: 900, end: 2350 })]);
    document.set_span(2, Span { start: 10, end: 0 });
    assert_eq!(process(&document, &Post::default(), None, |_, _| true), Err(Backwards(2)));
}

/// The leads as Aegisub finds them: each line is compared with every other.
fn slow(spans: &[(i32, i32)], lead_in: i32, lead_out: i32) -> Vec<(i32, i32)> {
    let mut sorted: Vec<(usize, i32, i32)> = spans.iter().enumerate().map(|(n, s)| (n, s.0, s.1)).collect();
    sorted.sort_by_key(|line| line.1);
    let apart = |a: (usize, i32, i32), b: (usize, i32, i32)| if a.1 < b.1 { b.1 >= a.2 } else { a.1 >= b.2 };
    // A lead of nothing is none: Aegisub does not look at the lines at all.
    for n in 0..if lead_in > 0 { sorted.len() } else { 0 } {
        let others = sorted[..n].iter().filter(|other| apart(sorted[n], **other));
        sorted[n].1 = others.fold(sorted[n].1 - lead_in, |time, other| time.max(other.2)).max(0);
    }
    for n in 0..if lead_out > 0 { sorted.len() } else { 0 } {
        let others = sorted[n + 1..].iter().filter(|other| apart(sorted[n], **other));
        sorted[n].2 = others.fold(sorted[n].2 + lead_out, |time, other| time.min(other.1));
    }
    sorted.sort_by_key(|line| line.0);
    sorted.into_iter().map(|line| (line.1, line.2)).collect()
}

proptest! {
    #[test]
    fn leads_are_those_of_the_slow_way(
        lines in proptest::collection::vec((0..80_i32, 0..25_i32), 1..40),
        (lead_in, lead_out) in (0..30_i32, 0..30_i32),
    ) {
        let spans: Vec<_> = lines.iter().map(|(start, long)| (start * 10, (start + long) * 10)).collect();
        let post = Post { lead_in: Some(lead_in * 10), lead_out: Some(lead_out * 10), ..NOTHING };
        prop_assert_eq!(processed(&spans, post, None), slow(&spans, lead_in * 10, lead_out * 10));
    }

    #[test]
    fn there_and_back_is_the_same_but_at_zero(
        spans in proptest::collection::vec((0..100_000_i32, 0..5000_i32), 1..600),
        by in 0..50_000_i32,
    ) {
        let spans: Vec<_> = spans.iter().map(|(start, long)| (*start, start + long)).collect();
        let mut document = script(&spans);
        shift(&mut document, &[0..spans.len()], Ends::Both, By::Time(by));
        shift(&mut document, &[0..spans.len()], Ends::Both, By::Time(-by));
        prop_assert_eq!(times(&document), spans);
    }
}
