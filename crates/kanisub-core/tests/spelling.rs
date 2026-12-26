//! Spelling in Thai, English and both in one line.

use kanisub_core::spelling::Speller;

fn wrong<'a>(speller: &Speller, line: &'a str) -> Vec<&'a str> {
    speller.misspellings(line).into_iter().map(|at| &line[at]).collect()
}

/// Every line that a suggestion for the first misspelling makes.
fn repairs(speller: &Speller, line: &str) -> Vec<String> {
    let at = speller.misspellings(line).remove(0);
    let put = |fix: kanisub_core::spelling::Suggestion| {
        format!("{}{}{}", &line[..fix.replaces.start], fix.word, &line[fix.replaces.end..])
    };
    speller.suggest(line, at).into_iter().map(put).collect()
}

#[test]
fn right_words_are_right() {
    let speller = Speller::with_english();
    for line in [
        "น้ำใจที่ให้กันไม่เคยหมดไป",
        "เด็กๆ ไปโรงเรียนกันทุกวัน",
        "ผมใช้ computer ทุกวัน",
        "I don't know. It’s Alice's.",
        // Capitals, numbers, abbreviations and other scripts.
        "NASA XQZT 12 ก.ค. 2568 พ.ศ.",
        "ナルト привет 안녕",
        "{\\fnXqzt Sans\\i1}hello{xqzt}\\Nthere{\\p1}m 0 0 l 10 10{\\p0}",
        "",
    ] {
        assert_eq!(wrong(&speller, line), [""; 0], "{line}");
    }
}

/// Names and new words are common in subtitles: no slip explains these.
#[test]
fn thai_that_only_looks_wrong_is_not_marked() {
    let speller = Speller::with_english();
    for line in [
        "ซาสึเกะกับนารูโตะไปโคโนฮะ",
        "มิสเตอร์แม็คเคนซี่โทรมา",
        // The vowel ำ in two letters, as some keyboards write it.
        "ท\u{E4D}างานให้น\u{E4D}\u{E49}าหน่อย",
        // Karaoke cuts words.
        r"{\k20}re{\k15}mem{\k30}ber {\k20}นัก{\k20}เรีย{\k10}น",
    ] {
        assert_eq!(wrong(&speller, line), [""; 0], "{line}");
    }
    assert_eq!(wrong(&speller, r"hello{\i1}recieved{\i0}"), ["recieved"]);
    // Places are those of the line as it is.
    let line = "ท\u{E4D}างานในโรงเรีนย";
    assert!(repairs(&speller, line).contains(&"ท\u{E4D}างานในโรงเรียน".to_owned()));
}

#[test]
fn slips_are_found_and_repaired() {
    let speller = Speller::with_english();
    assert_eq!(wrong(&speller, "He recieved it ผม xqzt"), ["recieved", "xqzt"]);
    for (line, right) in [
        ("He recieved it", "He received it"),
        ("Dont go", "Don't go"),
        ("นักเรียรไปโรงเรียน", "นักเรียนไปโรงเรียน"),
        ("เราไปโรงเรีนยกัน", "เราไปโรงเรียนกัน"),
        ("ขอบคุฯมาก", "ขอบคุณมาก"),
    ] {
        let found = repairs(&speller, line);
        assert!(found.iter().take(3).any(|fix| fix == right), "{line}: {found:?}");
    }
}

#[test]
fn the_user_teaches_words() {
    let mut speller = Speller::with_english();
    let line = "ซาสึเกะกับ Xqzt";
    assert!(!wrong(&speller, line).is_empty());
    assert!(speller.add("ซาสึเกะ") && speller.add("Xqzt"));
    assert!(!speller.add("Xqzt") && !speller.add(" ") && !speller.add("a\nb"));
    assert_eq!(wrong(&speller, line), [""; 0]);
    // A slip in one is repaired by it.
    assert_eq!(repairs(&speller, "ซาสึเกกับเธอ")[0], "ซาสึเกะกับเธอ");

    let list = speller.user_words();
    let mut other = Speller::with_english();
    other.add_list(&list);
    assert_eq!(wrong(&other, line), [""; 0]);
    assert_eq!(other.user_words(), list);

    assert!(speller.remove("Xqzt") && !speller.remove("Xqzt") && !speller.is_added("Xqzt"));
    assert_eq!(wrong(&speller, line), ["Xqzt"]);
    speller.ignore("Xqzt");
    assert_eq!(wrong(&speller, line), [""; 0]);
    assert!(!speller.user_words().contains("Xqzt"));
}

/// `user_en_US.dic` as Aegisub writes it, and one written by hand.
#[test]
fn lists_of_words_are_read() {
    let mut speller = Speller::with_english();
    speller.add_list("2\nXqzt\nZqxt\n");
    speller.add_list("\u{feff}Qwzx\r\n\r\n");
    assert_eq!(speller.user_words(), "3\nQwzx\nXqzt\nZqxt\n");
}

#[test]
fn a_whole_script_is_gone_through() {
    use kanisub_core::{Document, Line, Span};
    let line =
        |text: &str, comment| (Span { start: 0, end: 1000 }, Line { text: text.into(), comment, ..Line::default() });
    let mut document: Document = [
        line("All fine, tomrrow and evryone", false),
        line("evryone", true),
        line("เราไปโรงเรีนยกัน", false),
        line("evryone evryone", false),
    ]
    .into_iter()
    .collect();
    let speller = Speller::with_english();
    let next = |from, skips| speller.next(&document, from, skips, || true).unwrap().map(|(row, at)| (row, at.start));
    assert_eq!(next((0, 0), false), Some((0, 10)));
    assert_eq!(next((0, 11), false), Some((0, 22)));
    assert_eq!(next((0, 23), false), Some((1, 0)));
    assert_eq!(next((0, 23), true).unwrap().0, 2);
    // Round the end, and in the line it began in.
    assert_eq!(next((3, 9), false), Some((0, 10)));
    let one: Document = [line("evryone is here", false)].into_iter().collect();
    assert_eq!(speller.next(&one, (0, 8), false, || true), Ok(Some((0, 0..7))));
    assert_eq!(speller.next(&Document::default(), (0, 0), false, || true), Ok(None));

    let all = |document: &mut Document, text, with| speller.replace_all(document, text, with, true, || true).unwrap();
    assert_eq!(all(&mut document, "evryone", "everyone"), 3);
    assert_eq!(all(&mut document, "โรงเรีนย", "โรงเรียน"), 1);
    let texts: Vec<_> = document.iter().map(|(_, line)| line.text.to_string()).collect();
    assert_eq!(texts, ["All fine, tomrrow and everyone", "evryone", "เราไปโรงเรียนกัน", "everyone everyone"]);
}

#[test]
fn capitals_can_be_checked() {
    let mut speller = Speller::with_english();
    speller.skip_uppercase = false;
    assert_eq!(wrong(&speller, "NASA XQZT"), ["XQZT"]);
}

#[test]
fn other_languages_bring_their_dictionary() {
    let mut speller = Speller::default();
    assert_eq!(wrong(&speller, "xqzt"), [""; 0]);
    // In Latin-1: é.
    speller.set_latin(b"SET ISO8859-1\n", b"1\ncaf\xE9\n").unwrap();
    assert_eq!(wrong(&speller, "café cafe ไปกัน"), ["cafe"]);
    assert!(speller.set_latin(b"SFX A\n", b"").is_err());
    assert_eq!(wrong(&speller, "café"), [""; 0]);
}

#[test]
fn any_line_can_be_checked() {
    use proptest::prelude::*;
    let speller = Speller::with_english();
    proptest!(ProptestConfig::with_cases(400), |(line in r"([{}\\N’'. a-z]|[ก-๛]{1,6}|\PC){0,20}")| {
        for at in speller.misspellings(&line) {
            for fix in speller.suggest(&line, at) {
                prop_assert!(line.get(fix.replaces).is_some());
            }
        }
    });
}
