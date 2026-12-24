//! Finding and replacing in the lines' texts.

use crate::document::Document;

/// Where `needle` is in `text`, in bytes. Letter case is ignored unless
/// `match_case`; both are compared a character at a time, so the place is
/// right even where a lower case letter has another length.
pub fn find_in(text: &str, needle: &str, match_case: bool) -> Option<(usize, usize)> {
    if needle.is_empty() {
        return None;
    }
    if match_case {
        return text.find(needle).map(|at| (at, at + needle.len()));
    }
    let wanted: Vec<char> = needle.chars().flat_map(char::to_lowercase).collect();
    text.char_indices().find_map(|(start, _)| {
        let mut left = wanted.as_slice();
        for (at, c) in text[start..].char_indices() {
            for lower in c.to_lowercase() {
                left = left.strip_prefix(&[lower])?;
            }
            if left.is_empty() {
                return Some((start, start + at + c.len_utf8()));
            }
        }
        None
    })
}

/// The first line after `row` that holds `needle`, going round the end; `row`
/// itself comes last.
pub fn next(document: &Document, row: usize, needle: &str, match_case: bool) -> Option<usize> {
    let count = document.len();
    (1..=count)
        .map(|step| (row + step) % count)
        .find(|&row| document.line(row).is_some_and(|l| find_in(&l.text, needle, match_case).is_some()))
}

/// `text` with every `needle` replaced; `None` when it holds none.
pub fn replaced(text: &str, needle: &str, with: &str, match_case: bool) -> Option<String> {
    let mut out = String::new();
    let mut rest = text;
    while let Some((start, end)) = find_in(rest, needle, match_case) {
        out.push_str(&rest[..start]);
        out.push_str(with);
        rest = &rest[end..];
    }
    (rest.len() != text.len()).then(|| out + rest)
}

/// The rows whose text holds `needle`.
pub fn rows(document: &Document, needle: &str, match_case: bool) -> Vec<usize> {
    let holds = |text: &str| find_in(text, needle, match_case).is_some();
    document.iter().enumerate().filter(|(_, (_, l))| holds(&l.text)).map(|(row, _)| row).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::{Line, Span};

    #[test]
    fn case_and_script() {
        assert_eq!(find_in("Say HELLO", "hello", false), Some((4, 9)));
        assert_eq!(find_in("Say HELLO", "hello", true), None);
        assert_eq!(find_in("İx", "x", false), Some((2, 3)));
        assert_eq!(find_in("น้ำใจ", "ใจ", false), Some((9, 15)));
        assert_eq!(find_in("abc", "", false), None);
    }

    #[test]
    fn replacing_never_loops_on_its_own_output() {
        assert_eq!(replaced("aAa", "a", "aa", false).as_deref(), Some("aaaaaa"));
        assert_eq!(replaced("xyz", "a", "b", false), None);
    }

    #[test]
    fn next_goes_round() {
        let document: Document =
            ["a", "b", "a"].iter().map(|t| (Span::default(), Line { text: (*t).into(), ..Line::default() })).collect();
        assert_eq!(next(&document, 0, "a", true), Some(2));
        assert_eq!(next(&document, 2, "a", true), Some(0));
        assert_eq!(next(&document, 1, "b", true), Some(1));
        assert_eq!(next(&document, 1, "z", true), None);
        assert_eq!(next(&Document::default(), 0, "a", true), None);
        assert_eq!(rows(&document, "a", true), [0, 2]);
    }
}
