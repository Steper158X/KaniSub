//! Finding, replacing and choosing lines.

use std::ops::Range;

use kanisub_core::{
    Document, Edit, History, Line, Selection, Span,
    search::{Choose, Finder, Kinds, Part, Query, Replaced, Template, Way, Wrong, next, replace, replace_all, rows},
};

fn script(texts: &[&str]) -> Document {
    let line = |text: &&str| (Span::default(), Line { text: (*text).into(), ..Line::default() });
    texts.iter().map(line).collect()
}

fn query(find: &str) -> Query {
    Query { find: find.into(), ..Query::default() }
}

fn regex(find: &str) -> Query {
    Query { way: Way::Regex, ..query(find) }
}

fn found(query: Query, text: &str) -> Option<Range<usize>> {
    Finder::new(query).unwrap().find(text, 0).unwrap()
}

fn all(query: Query, with: &str, text: &str) -> (String, usize) {
    let mut document = script(&[text]);
    let (finder, with) = (Finder::new(query.clone()).unwrap(), Template::new(with, &query));
    let count = replace_all(&mut document, &finder, &with, None, || true).unwrap();
    (document.line(0).unwrap().text.to_string(), count)
}

#[test]
fn letters_are_found_whatever_their_case() {
    assert_eq!(found(query("hello"), "Say HELLO"), Some(4..9));
    assert_eq!(found(Query { match_case: true, ..query("hello") }, "Say HELLO"), None);
    // One letter that is two without its case, and places after it.
    assert_eq!(found(query("x"), "İx"), Some(2..3));
    assert_eq!(found(query("strasse"), "Die Straße"), Some(4..11));
    assert_eq!(found(query("s"), "ß"), None);
    assert_eq!(found(query("ΌΣΟΣ"), "όσος"), Some(0..8));
    assert_eq!(found(query("i"), "ı"), None);
    assert_eq!(found(query(""), "abc"), Some(0..0));
}

#[test]
fn thai_is_found_with_its_marks() {
    assert_eq!(found(query("ใจ"), "น้ำใจ"), Some(9..15));
    // A mark is a character of its own, as in Aegisub.
    assert_eq!(found(query("นำ"), "น้ำ"), None);
    // The tone before the vowel and after it are the same letter.
    let (one, other) = ("ก\u{E38}\u{E48}", "ก\u{E48}\u{E38}");
    assert_eq!(found(query(one), &format!("x{other}y")), Some(1..10));
    assert_eq!(found(query(other), &format!("x{one}y")), Some(1..10));
    assert_eq!(found(query("é"), "cafe\u{301}!"), Some(3..6));
    assert_eq!(all(query("é"), "e", "cafe\u{301} e\u{301}!"), ("cafe e!".into(), 2));
}

#[test]
fn tags_in_the_middle_do_not_hide_a_word() {
    let across = |find: &str, text: &str| found(Query { skip_tags: true, ..query(find) }, text);
    let text = r"{\i1}he{\b1}ll{\b0}o{\i0} there";
    assert_eq!(across("hello", text), Some(5..20));
    assert_eq!(&text[5..20], r"he{\b1}ll{\b0}o");
    // Those before and after stay outside.
    assert_eq!(across("ll", text), Some(12..14));
    assert_eq!(across("b1", text), None);
    assert_eq!(found(query("b1"), text), Some(9..11));
    assert_eq!(across("{x", "a{x"), Some(1..3));
    assert_eq!(across("", r"{\i1}"), Some(5..5));
    let thai = r"สวั{\c&HFF&}สดี";
    assert_eq!(across("สวัสดี", thai), Some(0..thai.len()));
    assert_eq!(all(Query { skip_tags: true, ..query("hello") }, "bye", text), (r"{\i1}bye{\i0} there".into(), 1));
    let pattern = Query { skip_tags: true, ..regex(r"(\w+)o\b") };
    assert_eq!(all(pattern, "<$1>", text), (r"{\i1}<hell>{\i0} there".into(), 1));
}

#[test]
fn whole_texts_can_be_asked_for() {
    let exact = |find: &str, text: &str| found(Query { way: Way::Exact, ..query(find) }, text);
    assert_eq!(exact("ABC", "abc"), Some(0..3));
    assert_eq!(exact("ab", "abc"), None);
    assert_eq!(exact("", ""), Some(0..0));
    assert_eq!(exact("", "abc"), None);
}

#[test]
fn replacing_never_loops_on_its_own_output() {
    assert_eq!(all(query("a"), "aa", "aAa"), ("aaaaaa".into(), 3));
    assert_eq!(all(query("a"), "b", "xyz"), ("xyz".into(), 0));
    // Not a pattern: what it says is what goes in.
    assert_eq!(all(query("a"), r"$1\N", "a"), (r"$1\N".into(), 1));
}

#[test]
fn finding_nothing_always_goes_on() {
    assert_eq!(all(regex("x*"), "-", "ab"), ("-a-b-".into(), 3));
    // A letter and its mark are one step, and so is a letter after a tag.
    assert_eq!(all(regex("x*"), "-", "fe\u{301}s"), ("-f-e\u{301}-s-".into(), 4));
    let bare = Query { skip_tags: true, ..regex("x*") };
    assert_eq!(all(bare, "-", "{\\b1}a{\\b0}b").1, 3);
}

#[test]
fn a_regular_expression_fills_in_its_groups() {
    let with = |with: &str| all(regex("(b)(c)?"), with, "abd").0;
    assert_eq!(with("[$1]"), "a[b]d");
    assert_eq!(with("[${1}1]"), "a[b1]d");
    assert_eq!(with(r"[\1$2$&]"), "a[bb]d");
    assert_eq!(with("$$ $` $' $"), "a$ a d $d");
    assert_eq!(with(r"\\N\n\q"), r"a\N\Nqd");
    assert_eq!(with(r"\U$1x\Ey\u$1$1"), "aBXyBbd");
    assert_eq!(all(regex("(?<who>[a-z]+):"), "$+{who} -", "ann: hi").0, "ann - hi");
    assert_eq!(all(regex(r"(\d+)-(\d+)"), "$2-$1", "1-2 3-4"), ("2-1 4-3".into(), 2));
    assert_eq!(all(regex("^a"), "b", "aaa"), ("baa".into(), 1));
    assert_eq!(all(regex("x*"), "-", "axb"), ("-a--b-".into(), 4));
    assert_eq!(all(regex("(?<=a)b"), "c", "ab"), ("ac".into(), 1));
    assert_eq!(all(regex("$"), "!", ""), ("!".into(), 1));
}

#[test]
fn a_wrong_or_slow_pattern_says_so() {
    assert!(matches!(Finder::new(regex("(a")), Err(Wrong::Pattern(_))));
    let slow = Finder::new(regex(r"^(?:(a|a)*)*\1b$")).unwrap();
    let mut document = script(&["x", &"a".repeat(60)]);
    let before = document.clone();
    let with = Template::new("", slow.query());
    assert_eq!(replace_all(&mut document, &slow, &with, None, || true), Err(Wrong::Slow));
    assert_eq!(document.changes(&before).added, 0);
    let many = script(&["a"; 1000]);
    assert_eq!(next(&many, &Finder::new(query("b")).unwrap(), (0, 0), None, || false), Err(Wrong::Slow));
}

#[test]
fn the_next_one_goes_round() {
    let document = script(&["a a", "b", "a"]);
    let from = |row, at, find: &str| next(&document, &Finder::new(query(find)).unwrap(), (row, at), None, || true);
    assert_eq!(from(0, 1, "a"), Ok(Some((0, 2..3))));
    assert_eq!(from(0, 3, "a"), Ok(Some((2, 0..1))));
    assert_eq!(from(2, 1, "a"), Ok(Some((0, 0..1))));
    // Back at the only one, and at one before the caret in the same line.
    assert_eq!(from(1, 1, "b"), Ok(Some((1, 0..1))));
    assert_eq!(from(1, 1, "z"), Ok(None));
    assert_eq!(next(&Document::default(), &Finder::new(query("a")).unwrap(), (0, 0), None, || true), Ok(None));
    // Nothing is found once at each place.
    let ends = Finder::new(regex("$")).unwrap();
    assert_eq!(next(&document, &ends, (0, 3), None, || true), Ok(Some((1, 1..1))));
    assert_eq!(next(&document, &ends, (0, 2), None, || true), Ok(Some((0, 3..3))));
}

#[test]
fn the_next_one_can_stay_in_the_selection_and_out_of_comments() {
    let mut document = script(&["a", "a", "a", "a"]);
    document.update(2, |line| line.comment = true);
    let finder = |skip_comments| Finder::new(Query { skip_comments, ..query("a") }).unwrap();
    let within = Selection::of([0..1, 2..4], 0);
    assert_eq!(next(&document, &finder(false), (0, 1), Some(&within), || true), Ok(Some((2, 0..1))));
    assert_eq!(next(&document, &finder(true), (0, 1), Some(&within), || true), Ok(Some((3, 0..1))));
    // One line is no choice of lines.
    assert_eq!(next(&document, &finder(true), (0, 1), Some(&Selection::at(3)), || true), Ok(Some((1, 0..1))));
}

#[test]
fn a_name_is_looked_for_in_the_next_lines() {
    let mut document = script(&["x", "x", "x"]);
    for row in [0, 2] {
        document.update(row, |line| line.actor = "Ann".into());
    }
    let finder = Finder::new(Query { part: Part::Actor, ..query("ann") }).unwrap();
    assert_eq!(next(&document, &finder, (0, 0), None, || true), Ok(Some((2, 0..3))));
    assert_eq!(next(&document, &finder, (2, 0), None, || true), Ok(Some((0, 0..3))));
}

#[test]
fn only_what_was_seen_is_replaced() {
    let line = Line { text: "one two".into(), ..Line::default() };
    let query = query("two");
    let (finder, with) = (Finder::new(query.clone()).unwrap(), Template::new("three", &query));
    assert_eq!(replace(&line, 0..0, &finder, &with), Ok(Some(Replaced::Show(4..7))));
    assert_eq!(replace(&line, 4..7, &finder, &with), Ok(Some(Replaced::Done("one three".into(), 4..9))));
    assert_eq!(replace(&line, 5..7, &finder, &with), Ok(None));
}

#[test]
fn replacing_all_is_one_step_and_keeps_to_the_selection() {
    let document = script(&["a", "b a", "a"]);
    let mut history = History::new(document);
    let before = history.document().clone();
    let query = query("a");
    let (finder, with) = (Finder::new(query.clone()).unwrap(), Template::new("ก", &query));
    let within = Selection::of([1..3], 1);
    let mut count = 0;
    history.edit(Edit::Lines, |d| count = replace_all(d, &finder, &with, Some(&within), || true).unwrap());
    assert_eq!(count, 2);
    assert_eq!(history.document().iter().map(|(_, l)| l.text.to_string()).collect::<Vec<_>>(), ["a", "b ก", "ก"]);
    history.undo();
    assert_eq!(history.document().changes(&before).added, 0);
}

#[test]
fn lines_are_chosen_by_what_is_in_them() {
    let mut document = script(&["a", "b", "a", "a"]);
    document.update(3, |line| line.comment = true);
    let finder = Finder::new(query("a")).unwrap();
    let choose =
        |dialogues, comments, has| rows(&document, &finder, Kinds { dialogues, comments }, has, || true).unwrap();
    assert_eq!(choose(true, false, true), [0..1, 2..3]);
    assert_eq!(choose(true, true, true), [0..1, 2..4]);
    assert_eq!(choose(true, true, false), [1..2]);

    let selection = Selection::of([1..4], 2);
    let of = |choose: Choose| {
        let (new, count) = choose.apply(&selection, vec![0..1, 2..3]);
        (new.ranges().to_vec(), new.active(), count)
    };
    assert_eq!(of(Choose::Set), (vec![0..1, 2..3], 2, 2));
    assert_eq!(of(Choose::Add), (vec![0..4], 2, 1));
    assert_eq!(of(Choose::Remove), (vec![1..2, 3..4], 1, 1));
    assert_eq!(of(Choose::Keep), (vec![2..3], 2, 2));
}
