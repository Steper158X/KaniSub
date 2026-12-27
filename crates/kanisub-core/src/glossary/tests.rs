// Copyright 2026 KaniSub contributors
// SPDX-License-Identifier: Apache-2.0

use std::sync::Arc;

use proptest::prelude::*;

use super::{
    file::{NotOne, read, write},
    merge::merge,
    naming::{file_name, fits, series},
    table::{self, Labels, Sheet},
    *,
};
use crate::{document::Span, original::Origin};

fn word(spellings: &[&str], translations: &[&str]) -> Word {
    Word { spellings: tidy_all(spellings), translations: tidy_all(translations), ..Word::default() }
}

fn checker(words: Vec<Word>) -> Checker {
    Checker::new(Arc::new(Glossary { words, ..Glossary::default() }))
}

/// What is found in a text, as it stands there.
fn found<'a>(checker: &Checker, text: &'a str) -> Vec<&'a str> {
    checker.hits(text).into_iter().map(|hit| &text[hit.range]).collect()
}

#[test]
fn english_words_are_whole_words() {
    let all = checker(vec![
        Word { kind: Kind::Name, ..word(&["Frieren"], &["ฟรีเรน"]) },
        word(&["Demon King"], &["จอมมาร"]),
        word(&["demon"], &["ปีศาจ"]),
        word(&["mana"], &["มานา"]),
        word(&["Dr. Stone"], &["ด็อกเตอร์สโตน"]),
        word(&["C++"], &["ซี"]),
    ]);
    for (text, wanted) in [
        ("Frieren's here, FRIEREN!", vec!["Frieren", "FRIEREN"]),
        ("The Demon King's demons", vec!["Demon King", "demon"]),
        ("manage the mana, manabolt", vec!["mana"]),
        ("Frierens Frieren’s Frieren-sama", vec!["Frieren", "Frieren"]),
        ("demon'll demon've demonn't demonize", vec!["demon", "demon"]),
        ("the demons' king", vec!["demon"]),
        ("Dr. Stone. dr.  stone", vec!["Dr. Stone", "dr.  stone"]),
        ("use C++ or C+", vec!["C++"]),
        ("ซาFrierenมา", vec!["Frieren"]),
        ("", vec![]),
    ] {
        assert_eq!(found(&all, text), wanted, "{text}");
    }
    let mut own = word(&["Will"], &["วิล"]);
    own.has_case = true;
    assert_eq!(found(&checker(vec![own]), "Will will WILL"), ["Will"]);
    let other = checker(vec![word(&["Brien"], &["x"]), word(&["Allemagne"], &["x"]), word(&["CAFÉ"], &["x"])]);
    assert_eq!(found(&other, "O'Brien de l'Allemagne d’Allemagne"), ["Allemagne", "Allemagne"]);
    assert_eq!(found(&other, "Cafe cafe\u{301} café"), ["cafe\u{301}", "café"]);
}

#[test]
fn the_longest_wins_where_two_overlap() {
    let all = checker(vec![
        word(&["Bell of Orlen", "the Bell"], &["ระฆัง"]),
        word(&["Orlen"], &["ออร์เลน"]),
        word(&["of"], &["ของ"]),
    ]);
    assert_eq!(found(&all, "The Bell of Orlen, the Bell of it, Orlen"), ["Bell of Orlen", "the Bell", "of", "Orlen"]);
}

#[test]
fn joined_scripts_have_no_limits() {
    let all = checker(vec![
        word(&["魔王"], &["จอมมาร"]),
        word(&["魔王城"], &["ปราสาทจอมมาร"]),
        word(&["フリーレン", "芙莉蓮"], &["ฟรีเรน"]),
        word(&["か"], &["x"]),
        word(&["프리렌"], &["ฟรีเรน"]),
        word(&["กิน"], &["eat"]),
    ]);
    assert_eq!(found(&all, "魔王城の魔王はフリーレン様"), ["魔王城", "魔王", "フリーレン"]);
    // Half of a letter with its sign is none.
    assert_eq!(found(&all, "かが\u{304B}\u{3099}"), ["か"]);
    // As old files have it.
    assert_eq!(found(&all, "ﾌﾘｰﾚﾝ"), ["ﾌﾘｰﾚﾝ"]);
    assert_eq!(found(&all, "프리렌은 가프리렌"), ["프리렌"]);
    assert_eq!(found(&all, "หญ้ากินีไปกินข้าว"), ["กิน"]);
}

#[test]
fn tags_and_rows_do_not_hide_a_word() {
    let all = checker(vec![
        word(&["Demon King"], &["จอมมาร"]),
        word(&["フリーレン"], &["ฟรีเรน"]),
        word(&["m 0 0"], &["x"]),
        word(&["well-known"], &["x"]),
    ]);
    for (text, wanted) in [
        (r"the De{\i1}mon\NKing{\i0}!", vec![r"De{\i1}mon\NKing"]),
        (r"Demon {\b1}\N King", vec![r"Demon {\b1}\N King"]),
        (r"Demon\hKing Demon\n King", vec![r"Demon\hKing", r"Demon\n King"]),
        (r"{\k20}フ{\k30}リー\Nレ{\k10}ン", vec![r"フ{\k30}リー\Nレ{\k10}ン"]),
        (r"{\p1}m 0 0 l 1 1{\p0} m 0 0", vec!["m 0 0"]),
        (r"Demon{\p1}m 1 1{\p0} King", vec![]),
        (r"{Demon King}x", vec![]),
        (r"well-\Nknown", vec![r"well-\Nknown"]),
        (r"Demon\King", vec![]),
        ("Demon {King", vec![]),
    ] {
        assert_eq!(found(&all, text), wanted, "{text}");
    }
}

#[test]
fn a_translation_follows_when_any_accepted_one_is_in_it() {
    let mut kept = word(&["Zoltraak"], &[]);
    kept.is_kept = true;
    let mut quiet = word(&["Himmel"], &["ฮิมเมล"]);
    quiet.unmarked.everywhere = true;
    let mut words =
        vec![word(&["water"], &["น้ำ", "สายน้ำ"]), kept, word(&["Heiter"], &[]), quiet, word(&["New York"], &["นิวยอร์ก"])];
    words[0].unmarked.leave("the water here");
    let all = checker(words);
    let missed = |original: &str, text: &str| -> Vec<Entry> {
        all.misses(original, "", text).into_iter().map(|miss| miss.entry).collect()
    };
    assert_eq!(missed("Water, water!", "เหล้า"), [Entry::Word(0)]);
    // The vowel in two parts, as some keyboards write it, and in two rows.
    for text in ["ดื่มน้ำ", "ดื่มน\u{E49}\u{E4D}\u{E32}", "ดื่มน\u{E4D}\u{E49}\u{E32}", r"ดื่มน้{\i1}ำ", r"นิว\Nยอร์กน้ำ"]
    {
        assert_eq!(missed("water", text), [], "{text}");
    }
    assert_eq!(missed("water New York", r"น้ำ นิว\Nยอร์ก"), []);
    assert_eq!(missed("Zoltraak!", "โซลทราค"), [Entry::Word(1)]);
    assert_eq!(missed("Zoltraak!", "ZOLTRAAK"), []);
    assert_eq!(missed("Heiter and Himmel", "x"), []);
    assert_eq!(missed("the water here", "x"), []);
    assert_eq!(missed("the water there", "x"), [Entry::Word(0)]);
}

#[test]
fn names_of_characters_count_as_words() {
    let characters = vec![
        Character { names: tidy_all(["Will"]), translations: tidy_all(["วิล"]), ..Character::default() },
        Character { names: tidy_all(["Fern", "Fern (child)"]), own: "หนู".into(), ..Character::default() },
    ];
    let glossary = Arc::new(Glossary { characters, ..Glossary::default() });
    let all = Checker::new(glossary.clone());
    assert_eq!(found(&all, "Will you? I will. WILL! Fern"), ["Will", "WILL"]);
    assert_eq!(all.misses("Will!", "", "ใคร").len(), 1);
    assert_eq!(glossary.speakers("FERN (Child)"), [1]);
    assert_eq!(glossary.speakers("Fern & Will"), [1, 0]);
    assert!(glossary.speakers("Fernando").is_empty());
    assert!(glossary.speakers("").is_empty());
}

#[test]
fn what_the_speaker_calls_somebody_stands_for_the_name() {
    let one = |name: &str, translation: &str, other: &str, manners: Vec<Manner>| Character {
        names: tidy_all([name]),
        translations: tidy_all([translation]),
        other: other.into(),
        manners,
        ..Character::default()
    };
    let to_ilse = Manner { to: "ilse".into(), own: "ผม".into(), other: "พี่ / เจ๊".into() };
    let characters = vec![one("Ilse", "อิลเซ", "", Vec::new()), one("Bram", "แบรม", "ท่าน", vec![to_ilse])];
    let all = Checker::new(Arc::new(Glossary { characters, ..Glossary::default() }));
    let count = |actor: &str, text: &str| all.misses("Ilse, wait!", actor, text).len();
    assert_eq!((count("Bram", "พี่ รอด้วย"), count("Bram", "เจ๊รอด้วย"), count("BRAM", "อิลเซ รอด้วย")), (0, 0, 0));
    assert_eq!((count("Bram", "ท่าน รอด้วย"), count("Bram", "รอด้วย")), (1, 1));
    assert_eq!((count("Corvin", "พี่ รอด้วย"), count("", "พี่ รอด้วย"), count("Ilse", "พี่")), (1, 1, 1));
}

#[test]
fn only_translated_lines_can_be_wrong() {
    let of = |texts: &[&str]| {
        let lines = texts.iter().map(|text| (Span::default(), Line { text: (*text).into(), ..Line::default() }));
        lines.collect::<Document>()
    };
    let mut script = of(&["Frieren!", "Frieren?", "Frieren.", "Frieren"]);
    script.keep_original("a.ass");
    for (row, text) in [(1, "ใครน่ะ"), (2, "ฟรีเรน"), (3, "เธอ")] {
        script.update(row, |line| line.text = text.into());
    }
    // A line the user added.
    script.update(3, |line| line.origin = Origin::default());
    let all = checker(vec![word(&["Frieren"], &["ฟรีเรน"])]);
    let misses: Vec<usize> = (0..4).map(|row| all.line_misses(&script, script.line(row).unwrap()).len()).collect();
    assert_eq!(misses, [0, 1, 0, 0]);
}

#[test]
fn a_file_comes_back_as_it_was() {
    let text = "\u{FEFF}{\n\"kanisub_glossary\": 7,\n\"words\": [\n\
        {\"word\": [\"Frieren\", \"芙莉蓮\"], \"translation\": \"ฟรีเรน\", \"kind\": \"name\", \"color\": [1, 2]},\n\
        {\"word\": \"x\\ny {\\\\b1}\\u202e\", \"keep\": true, \"kind\": \"spell\"},\n{\"word\": \"\"}, 5\n],\n\
        \"characters\": [{\"names\": \"Fern\", \"self\": \"หนู\", \"to\": [{\"name\": \"Stark\", \"others\": \"นาย\"}, {}]}],\n\
        \"theme\": {\"a\": 1}}";
    let first = read(text).unwrap();
    assert_eq!(first.lost, 2);
    assert_eq!(first.glossary.words[1].spellings, [r"x y \b1"]);
    assert_eq!(first.glossary.characters[0].manners.len(), 1);
    let written = write(&first.glossary);
    assert!(written.contains("\"color\": [1, 2]") && written.contains("\"theme\""), "{written}");
    assert_eq!(read(&written).unwrap(), file::Read { lost: 0, ..first });
    assert_eq!(read(&write(&Glossary::default())).unwrap().glossary, Glossary::default());
}

#[test]
fn what_is_whole_in_a_damaged_file_is_read() {
    let words = (0..50).map(|n| word(&[&format!("word{n}")], &["คำ"])).collect();
    let whole = write(&Glossary { words, ..Glossary::default() });
    let cut: String = whole.chars().take(whole.chars().count() / 2).collect();
    let read = read(&cut).unwrap();
    assert!(read.lost > 0);
    assert!((20..30).contains(&read.glossary.words.len()));
    for foreign in ["", "{}", "[Script Info]", "[1, 2]", "{\"words\": []}", "{\"kanisub_glossary\"", "\0\0\0"] {
        assert_eq!(super::file::read(foreign), Err(NotOne), "{foreign}");
    }
}

#[test]
fn what_stands_where_a_list_should_is_counted_as_lost() {
    let read = read(r#"{"kanisub_glossary": 1, "words": {"word": "Moon"}, "characters": []}"#).unwrap();
    assert_eq!((read.glossary.words.len(), read.lost), (0, 1));
}

#[test]
fn too_much_is_cut() {
    let words = (0..MOST_WORDS + 3).map(|n| word(&[&format!("w{n}")], &[])).collect();
    let read = read(&write(&Glossary { words, ..Glossary::default() })).unwrap();
    assert_eq!((read.glossary.words.len(), read.lost), (MOST_WORDS, 3));
    let long = "ก".repeat(5000);
    let one = Word { note: long.clone(), ..word(&[&long], &[]) }.tidied().unwrap();
    assert_eq!((one.spellings[0].chars().count(), one.note.chars().count()), (LONGEST, LONGEST_NOTE));
}

#[test]
fn two_windows_keep_what_each_changed() {
    let base = Glossary { words: ["a", "b", "c", "d"].map(|name| word(&[name], &["1"])).into(), ..Glossary::default() };
    let (mut mine, mut theirs) = (base.clone(), base.clone());
    mine.words[0].translations = vec!["mine".into()];
    mine.words[0].unmarked.leave("x");
    mine.words.remove(1); // b
    mine.words.push(word(&["e"], &[]));
    theirs.words[0].note = "theirs".into();
    theirs.words[0].unmarked.leave("y");
    theirs.words[1].note = "changed".into();
    theirs.words.remove(2); // c
    theirs.words.push(word(&["f"], &[]));
    let both = merge(&base, &mine, &theirs);
    let names: Vec<&str> = both.words.iter().map(Word::name).collect();
    assert_eq!(names, ["a", "d", "e", "b", "f"]);
    let a = &both.words[0];
    assert_eq!((&*a.translations[0], &*a.note, a.unmarked.lines.len()), ("mine", "theirs", 2));
    // Undo is the same: what others did since stays.
    let undone = merge(&mine, &base, &both);
    let names: Vec<&str> = undone.words.iter().map(Word::name).collect();
    assert_eq!(names, ["a", "b", "d", "f"]);
    assert_eq!((&*undone.words[0].translations[0], &*undone.words[0].note), ("1", "theirs"));
}

#[test]
fn the_series_is_in_the_name() {
    for (name, wanted) in [
        ("[SubsPlease] Sousou no Frieren - 03v2 (1080p) [ABCD1234].th.ass", "Sousou no Frieren"),
        ("Frieren.S01E03.1080p.WEB-DL.x264.ass", "Frieren"),
        ("Frieren_-_28_END.ass", "Frieren"),
        ("Frieren S2 - 04.ass", "Frieren"),
        ("Mob Psycho 100 - 03.ass", "Mob Psycho 100"),
        ("86 - 03.ass", ""),
        ("01.ass", ""),
        ("ฟรีเรน ตอนที่ 3.ass", "ฟรีเรน"),
        ("ฟรีเรน ตอน 3 การเดินทาง.srt", "ฟรีเรน"),
        ("葬送のフリーレン 第03話.ass", "葬送のフリーレン"),
        ("My Show 1x04 The Title.ass", "My Show"),
        ("Movie.ass", "Movie"),
        ("Show Episode 12 - Name.ass", "Show"),
        ("(only) .ass", "only"),
        ("Frieren.glossary.kanisub", "Frieren"),
        ("ep01.ass", ""),
        ("", ""),
    ] {
        assert_eq!(series(name), wanted, "{name}");
    }
    let is_of = |glossary: &str, name: &str| fits(&file_name(glossary), name).is_some();
    assert!(is_of("Frieren", "[X] FRIEREN - 04.ass"));
    assert!(is_of("Re:Zero", "Re Zero - 04.ass"));
    assert!(is_of("Frieren", "Frieren Beyond - 04.ass"));
    assert!(!is_of("Re", "Record - 04.ass"));
    assert!(!is_of("Frieren", "Dandadan - 04.ass"));
    assert_eq!(file_name("Re:Zero? .."), "Re Zero.glossary.kanisub");
    assert_eq!(file_name("//"), "Series.glossary.kanisub");
}

fn labels() -> [Labels; 2] {
    let of = |columns: &str, kinds: &str, yes: &str| Labels {
        columns: columns.split(',').map(str::to_owned).collect(),
        kinds: kinds.split(',').map(str::to_owned).collect(),
        yes: yes.to_owned(),
    };
    [
        of("Original,Translation,Kind,Keep,Case,Note,Name,Self,Others,Endings,To", "Name,Place,Term", "Yes"),
        of("ต้นฉบับ,คำแปล,ชนิด,คงไว้,ตัวพิมพ์,หมายเหตุ,ชื่อ,เรียกตัวเอง,เรียกคนอื่น,คำลงท้าย,พูดกับ", "ชื่อคน,สถานที่,คำศัพท์", "ใช่"),
    ]
}

#[test]
fn tables_from_elsewhere_are_read() {
    let [en, th] = labels();
    let known = [en, th];
    let text = "ต้นฉบับ;คำแปล;ชนิด\r\nFrieren | 芙莉蓮;\"ฟรีเรน; เอลฟ์\";ชื่อคน\r\n;;\r\n;ไม่มี;\r\n'=x;'-ya;?";
    let table = table::read(text, &known, Sheet::Characters);
    assert_eq!((table.sheet, table.len(), table.skipped), (Sheet::Words, 2, 1));
    let mut old = word(&["FRIEREN"], &["x"]);
    old.note = "stays".into();
    let mut glossary = Glossary { words: vec![old], ..Glossary::default() };
    let taken = table.put_into(&mut glossary);
    assert_eq!((taken.added, taken.changed), (1, 1));
    let one = &glossary.words[0];
    assert_eq!((one.spellings.len(), &*one.translations[0], &*one.note), (2, "ฟรีเรน; เอลฟ์", "stays"));
    assert_eq!((one.kind, glossary.words[1].name(), glossary.words[1].translation()), (Kind::Name, "=x", "-ya"));
    // A list without headings, out of a spreadsheet.
    let table = table::read("sword\tดาบ\nbow\tธนู\tอาวุธ", &known, Sheet::Words);
    let mut glossary = Glossary::default();
    assert_eq!(table.put_into(&mut glossary).added, 2);
    assert_eq!((glossary.words[1].translation(), &*glossary.words[1].note), ("ธนู", "อาวุธ"));
    assert!(table::read("", &known, Sheet::Words).is_empty());
}

prop_compose! {
    /// Texts with what makes trouble, in the letters of several languages.
    fn some_text()(text in r#"[a-cA-Cก-ฮะ-ูเ-์あア漢é'"=+@,;|\\{}\t -]{1,8}"#) -> String { text }
}

prop_compose! {
    fn some_word()(
        spellings in prop::collection::vec(some_text(), 1..4),
        translations in prop::collection::vec(some_text(), 0..3),
        kind in 0..3_usize, is_kept: bool, has_case: bool, note in some_text(),
    ) -> Word {
        Word { spellings, translations, kind: Kind::ALL[kind], is_kept, has_case, note, ..Word::default() }
    }
}

fn some_words() -> impl Strategy<Value = Vec<Word>> {
    prop::collection::vec(some_word(), 0..12).prop_map(|words| words.into_iter().filter_map(Word::tidied).collect())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(300))]

    /// A word is found again where it was put, whatever tags cut it up, and
    /// what is found is always a part of the text.
    #[test]
    fn a_word_is_found_through_tags(
        name in "[A-Z][a-z]{2,6}|[ア-ン]{2,6}|[A-Z][a-z]{1,3} [A-Z][a-z]{1,3}",
        before in "([a-z]{0,4}[ ,.!])?", after in "([ ,.!?][a-z]{0,4})?", cuts in prop::collection::vec(0..12_usize, 0..4),
    ) {
        let mut inside: Vec<String> = name.chars().map(String::from).collect();
        for cut in cuts {
            let at = 1 + cut % (inside.len() - 1);
            inside.insert(at, r"{\k12\i1}".to_owned());
        }
        let inside = inside.concat().replace(' ', r"\N");
        let text = format!("{before}{inside}{after}");
        let hits = checker(vec![word(&[&name], &["x"])]).hits(&text);
        prop_assert!(hits.iter().any(|hit| text[hit.range.clone()] == *inside), "{text}: {hits:?}");
    }

    #[test]
    fn nothing_breaks_it(words in some_words(), text in r"([a-cก-ฮะ-ูเ-์あア漢é' -]|\\N|\{\\i1\}|\{|\}|\\p1|\{\\p1\}){0,20}") {
        let all = checker(words);
        let mut last = 0;
        for hit in all.hits(&text) {
            prop_assert!(last <= hit.range.start && hit.range.start < hit.range.end);
            prop_assert!(text.get(hit.range.clone()).is_some());
            last = hit.range.end;
        }
        all.misses(&text, "a", &text);
    }

    #[test]
    fn files_and_tables_come_back(words in some_words()) {
        let glossary = Glossary { words, ..Glossary::default() };
        prop_assert_eq!(&read(&write(&glossary)).unwrap(), &file::Read { glossary: glossary.clone(), lost: 0 });
        for own in &labels() {
            let table = table::read(&table::write(&glossary, Sheet::Words, own), &labels(), Sheet::Words);
            // Words of the same name become one, so they are compared alone.
            for word in &glossary.words {
                let alone = Glossary { words: vec![word.clone()], ..Glossary::default() };
                let mut back = Glossary::default();
                table::read(&table::write(&alone, Sheet::Words, own), &labels(), Sheet::Words).put_into(&mut back);
                prop_assert_eq!(&back, &alone);
            }
            prop_assert_eq!(table.len(), glossary.words.len());
        }
    }

    #[test]
    fn merging_loses_nothing(base in some_words(), mine in some_words(), theirs in some_words()) {
        let of = |words: &[Word]| Glossary { words: words.to_vec(), ..Glossary::default() };
        let (base, mine, theirs) = (of(&base), of(&mine), of(&theirs));
        prop_assert_eq!(merge(&base, &mine, &base), mine.clone());
        prop_assert_eq!(merge(&base, &base, &theirs), theirs.clone());
        let both = merge(&base, &mine, &theirs);
        for word in mine.words.iter().chain(&theirs.words) {
            let is_there = both.words.iter().any(|one| one.name() == word.name());
            prop_assert!(is_there || base.words.contains(word), "{word:?}");
        }
    }
}

#[test]
fn characters_come_back_from_a_table() {
    let characters = vec![Character {
        names: tidy_all(["Fern", "Fern (child)"]),
        translations: tidy_all(["เฟิร์น"]),
        own: "หนู, ฉัน".into(),
        other: "คุณ".into(),
        endings: "ค่ะ/คะ".into(),
        note: "สุภาพ\"มาก\"".into(),
        manners: vec![
            Manner { to: "Stark".into(), own: "ฉัน".into(), other: "นาย/แก".into() },
            Manner { to: "Frieren".into(), own: String::new(), other: "ท่าน".into() },
        ],
        ..Character::default()
    }];
    let glossary = Glossary { characters, ..Glossary::default() };
    for own in &labels() {
        let mut back = Glossary::default();
        let text = table::write(&glossary, Sheet::Characters, own);
        table::read(&text, &labels(), Sheet::Words).put_into(&mut back);
        assert_eq!(back, glossary, "{text}");
    }
}

#[test]
fn the_part_that_tells_one_file_from_the_next() {
    for (name, wanted) in [
        ("[Group] A Long Series Name - 03 (1080p).ass", "03 (1080p).ass"),
        ("[Group] A Long Series Name - 03v2 [1080p][ABCD1234].th.ass", "03v2 [1080p][ABCD1234].th.ass"),
        ("A Long Series Name S01E03 The Gate.srt", "S01E03 The Gate.srt"),
        ("A.Long.Series.Name.S01E03.1080p.WEB.x264.ass", "S01E03.1080p.WEB.x264.ass"),
        ("A_Long_Series_Name_-_03_[720p].ass", "03_[720p].ass"),
        ("[Group][A Long Series Name][03][1080p].ass", "03][1080p].ass"),
        ("A-Long-Series-Name-03.ass", "03.ass"),
        ("ชื่อเรื่องที่ยาวมาก ตอนที่ 3.ass", "ตอนที่ 3.ass"),
        ("Mob Psycho 100 - 03.ass", "03.ass"),
        // No number: the last word.
        ("A Long Film Name Final Version.ass", "Version.ass"),
        ("A Long Film Name (2024) Signs [1080p].ass", "Signs [1080p].ass"),
        ("[Group] Film.ass", "Film.ass"),
        // Nothing before it.
        ("03.ass", "03.ass"),
        ("subtitles.ass", "subtitles.ass"),
        ("[1080p].ass", "1080p].ass"),
        (".ass", ".ass"),
        ("", ""),
    ] {
        assert_eq!(&name[naming::telling(name)..], wanted, "{name}");
    }
}
