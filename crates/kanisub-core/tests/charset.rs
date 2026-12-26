//! Detecting and decoding charsets. The files in tests/data/charset are from
//! the tests of Aegisub.

use kanisub_core::charset::{Charset, Reason, decode, detect};
use proptest::prelude::*;

const THAI: &str = "[Events]\r\nDialogue: 0,0:00:01.00,0:00:02.00,Default,,0,0,0,,น้ำใจที่ให้กันไม่เคยหมดไป\r\nDialogue: 0,0:00:03.00,0:00:04.00,Default,,0,0,0,,เราจะไปที่ไหนกันดีวันนี้\r\n";
const JAPANESE: &str = "[Events]\r\nDialogue: 0,0:00:01.00,0:00:02.00,Default,,0,0,0,,今日はどこへ行きましょうか\r\nDialogue: 0,0:00:03.00,0:00:04.00,Default,,0,0,0,,ありがとうございます、先生。\r\n";

fn encoded(text: &str, name: &str) -> Vec<u8> {
    let encoding = encoding_rs::Encoding::for_label(name.as_bytes()).unwrap();
    let (bytes, _, failed) = encoding.encode(text);
    assert!(!failed, "{name}");
    bytes.into_owned()
}

fn wide(text: &str, unit: fn(u16) -> [u8; 2]) -> Vec<u8> {
    text.encode_utf16().flat_map(unit).collect()
}

fn file(name: &str) -> Vec<u8> {
    std::fs::read(format!("{}/tests/data/charset/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

fn assert_reads(bytes: &[u8], charset: Charset, reason: Reason, text: &str) {
    let found = detect(bytes).unwrap();
    assert_eq!((found.charset, found.reason), (charset, reason), "{found:?}");
    let decoded = decode(bytes, charset);
    assert_eq!((&*decoded.text, decoded.damaged, decoded.first_damaged_row), (text, 0, None));
}

#[test]
fn files_in_many_charsets() {
    for (name, charset, reason) in [
        ("utf-8.txt", Charset::UTF_8, Reason::ValidUtf8),
        ("ascii.txt", Charset::UTF_8, Reason::ValidUtf8),
        ("utf-8-bom.txt", Charset::UTF_8, Reason::Signature),
        ("windows-1250.txt", Charset::from_name("windows-1250").unwrap(), Reason::Guess),
    ] {
        let found = detect(&file(name)).unwrap();
        assert_eq!((found.charset, found.reason), (charset, reason), "{name}");
    }
    assert_ne!(detect(&file("utf-8-truncated.txt")).unwrap().reason, Reason::ValidUtf8);
}

#[test]
fn thai_and_japanese_files() {
    for name in ["windows-874", "tis-620", "iso-8859-11"] {
        assert_reads(&encoded(THAI, name), Charset::WINDOWS_874, Reason::Guess, THAI);
    }
    assert_reads(&encoded(JAPANESE, "shift_jis"), Charset::SHIFT_JIS, Reason::Guess, JAPANESE);
    for name in ["euc-jp", "iso-2022-jp"] {
        assert_reads(&encoded(JAPANESE, name), Charset::from_name(name).unwrap(), Reason::Guess, JAPANESE);
    }
}

#[test]
fn wide_files_with_and_without_a_mark() {
    for text in [THAI, JAPANESE] {
        let (little, big) = (wide(text, u16::to_le_bytes), wide(text, u16::to_be_bytes));
        assert_reads(&little, Charset::UTF_16LE, Reason::Wide, text);
        assert_reads(&big, Charset::UTF_16BE, Reason::Wide, text);
        assert_reads(&[&[0xFF, 0xFE], &*little].concat(), Charset::UTF_16LE, Reason::Signature, text);
        assert_reads(&[&[0xFE, 0xFF], &*big].concat(), Charset::UTF_16BE, Reason::Signature, text);
        let marked: Vec<char> = std::iter::once('\u{FEFF}').chain(text.chars()).collect();
        let little: Vec<u8> = marked.iter().flat_map(|&c| u32::from(c).to_le_bytes()).collect();
        let big: Vec<u8> = marked.iter().flat_map(|&c| u32::from(c).to_be_bytes()).collect();
        assert_reads(&little, Charset::UTF_32LE, Reason::Signature, text);
        assert_reads(&big, Charset::UTF_32BE, Reason::Signature, text);
    }
}

#[test]
fn a_wrong_choice_can_be_made_again() {
    let bytes = encoded(THAI, "windows-874");
    let wrong = decode(&bytes, Charset::from_name("windows-1252").unwrap());
    assert_ne!(wrong.text, THAI);
    assert_eq!(decode(&bytes, Charset::WINDOWS_874).text, THAI);
}

#[test]
fn doubt_comes_with_choices_to_read() {
    // Two letters say very little.
    let found = detect(&encoded("caf\u{e9} \u{e8}\n", "windows-1252")).unwrap();
    assert!(!found.sure && found.candidates.len() > 1, "{found:?}");
    assert_eq!(found.candidates[0].charset, found.charset);
    assert!(found.candidates.iter().all(|c| !c.preview.is_empty()));
    let found = detect(&encoded(THAI, "windows-874")).unwrap();
    assert_eq!(found.candidates[0].preview, "น้ำใจที่ให้กันไม่เคยหมดไป\nเราจะไปที่ไหนกันดีวันนี้");
    assert!(found.sure, "{found:?}");
}

#[test]
fn a_few_broken_bytes_do_not_turn_utf_8_into_something_else() {
    let mut bytes = THAI.as_bytes().to_vec();
    let at = THAI.find("เราจะ").unwrap();
    bytes.splice(at..at + 3, [0xE0]);
    let found = detect(&bytes).unwrap();
    assert_eq!((found.charset, found.reason, found.sure), (Charset::UTF_8, Reason::DamagedUtf8, false));
    let decoded = decode(&bytes, Charset::UTF_8);
    assert_eq!((decoded.damaged, decoded.first_damaged_row), (1, Some(3)));
    assert_eq!(decoded.text.replace('\u{FFFD}', "เ"), THAI);
}

#[test]
fn a_replacement_character_in_the_file_is_not_damage() {
    assert_eq!(decode("a\u{FFFD}b".as_bytes(), Charset::UTF_8).damaged, 0);
    assert_eq!(decode(b"a\xEF\xBF\xBDb\xFF", Charset::UTF_8).damaged, 1);
}

#[test]
fn not_text() {
    assert_eq!(detect(&[0x1A, 0x45, 0xDF, 0xA3, b'a', b'b', b'c', b'd', b'e', b'f']), None);
    let binary: Vec<u8> = (0..2000_u32).map(|i| (i.wrapping_mul(2_654_435_761) >> 13) as u8 % 64).collect();
    assert_eq!(detect(&binary), None);
    assert_eq!(detect(b"").unwrap().charset, Charset::UTF_8);
}

#[test]
fn names_lead_back() {
    for charset in Charset::all() {
        assert_eq!(Charset::from_name(charset.name()), Some(charset));
    }
}

proptest! {
    #[test]
    fn any_bytes_can_be_read(bytes in prop::collection::vec(any::<u8>(), 0..300)) {
        detect(&bytes);
        for charset in Charset::all() {
            decode(&bytes, charset);
        }
    }

    #[test]
    fn any_utf_8_reads_as_itself(text in "[^\u{0}-\u{1f}\u{feff}]{0,60}") {
        let found = detect(text.as_bytes()).unwrap();
        prop_assert_eq!(found.charset, Charset::UTF_8);
        prop_assert_eq!(decode(text.as_bytes(), Charset::UTF_8).text, &*text);
    }
}
