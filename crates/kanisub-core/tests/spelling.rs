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
fn aegisub_lists_are_read() {
    let mut speller = Speller::with_english();
    speller.add_list("2\nXqzt\nZqxt\n");
    speller.add_list("\u{feff}Qwzx\r\n\r\n");
    assert_eq!(speller.user_words(), "3\nQwzx\nXqzt\nZqxt\n");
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
