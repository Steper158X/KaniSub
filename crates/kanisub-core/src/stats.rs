//! Reading speed and length, counted as readers see characters: a Thai
//! consonant with its vowel and tone mark is one.

use crate::document::{Line, Span};
use unicode_segmentation::UnicodeSegmentation;

/// The runs of `text` a viewer sees: without `{override tags}`, broken at
/// `\N`, `\n` and `\h`.
fn visible(text: &str) -> impl Iterator<Item = &str> {
    let mut rest = text;
    std::iter::from_fn(move || {
        if rest.is_empty() {
            return None;
        }
        // An opening brace without a closing one is text.
        if rest.starts_with('{')
            && let Some(end) = rest.find('}')
        {
            rest = &rest[end + 1..];
            return Some("");
        }
        if ["\\N", "\\n", "\\h"].iter().any(|b| rest.starts_with(b)) {
            let run = &rest[..2];
            rest = &rest[2..];
            return Some(run);
        }
        let end = rest.char_indices().skip(1).find(|(_, c)| matches!(c, '{' | '\\')).map_or(rest.len(), |(at, _)| at);
        let (run, after) = rest.split_at(end);
        rest = after;
        Some(run)
    })
}

fn letters(run: &str) -> usize {
    run.graphemes(true)
        .filter(|g| g.chars().any(|c| c.is_alphanumeric() || !(c.is_ascii() || c.is_whitespace() || is_punctuation(c))))
        .count()
}

/// The general punctuation blocks; letters of every script lie outside.
fn is_punctuation(c: char) -> bool {
    matches!(c, '\u{2010}'..='\u{2027}' | '\u{2030}'..='\u{205E}' | '\u{3001}'..='\u{3003}' | '\u{3008}'..='\u{3011}' | '\u{A1}' | '\u{AB}' | '\u{B7}' | '\u{BB}' | '\u{BF}' | '\u{FF01}'..='\u{FF0F}')
}

/// The characters of the longest row a line shows, spaces and punctuation
/// left out.
pub fn longest_row(text: &str) -> usize {
    let (mut longest, mut row) = (0, 0);
    for run in visible(text) {
        if matches!(run, "\\N" | "\\n") {
            row = 0;
        } else if run != "\\h" {
            row += letters(run);
            longest = longest.max(row);
        }
    }
    longest
}

/// Characters per second; `None` for a comment, an empty line or one too
/// short to read.
pub fn cps(span: Span, line: &Line) -> Option<u32> {
    if line.comment && line.text.is_empty() || span.duration() < 100 {
        return None;
    }
    let count: usize = visible(&line.text).filter(|r| !r.starts_with('\\')).map(letters).sum();
    u32::try_from(count as u64 * 1000 / span.duration() as u64).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cps_of(text: &str) -> Option<u32> {
        cps(Span { start: 0, end: 2000 }, &Line { text: text.into(), ..Line::default() })
    }

    /// The numbers Aegisub 3.5.1 shows for the same lines.
    #[test]
    fn counts_match_aegisub() {
        assert_eq!(cps_of("น้ำใจที่ให้กันไม่เคยหมดไป"), Some(9));
        assert_eq!(cps_of("ผู้ใหญ่ฝึกซ้อมทุกเช้า"), Some(7));
        assert_eq!(cps_of("{\\i1}Where are we going?{\\i0}"), Some(7));
        assert_eq!(cps_of("กรุงเทพฯ อยู่ที่นี่ ตั้งแต่เมื่อวาน"), Some(10));
        assert_eq!(cps_of("ปฏิบัติการครั้งนี้\\Nต้องสำเร็จ"), Some(9));
        assert_eq!(cps_of("ก๊วยเตี๋ยวต้มยำน้ำข้น"), Some(6));
        assert_eq!(longest_row("กรุงเทพฯ อยู่ที่นี่ ตั้งแต่เมื่อวาน"), 21);
    }

    #[test]
    fn rows_count_apart() {
        assert_eq!(longest_row("ab\\Ncdef\\Nx"), 4);
        assert_eq!(longest_row("a{\\b1}b{no end"), 7);
        assert_eq!(longest_row(""), 0);
        assert_eq!(cps(Span { start: 5, end: 5 }, &Line::default()), None);
    }
}
