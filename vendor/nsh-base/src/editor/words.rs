//! Added by KaniSub (see its vendor/README.md): what the app knows about
//! words in scripts that write them without spaces, such as Thai.

use std::{ops::Range, sync::OnceLock};

/// What an app tells every editor about words.
#[derive(Debug, Clone, Copy)]
pub struct EditorWords {
    /// Where the row over `row` of `line` ends: after `row.start`, at or
    /// before `row.end`, which is where it is full. The last argument is the
    /// place the editor found itself, by UAX #14.
    pub row_end: fn(&str, Range<usize>, Option<usize>) -> Option<usize>,
    /// The word at an offset of a run of letters, for a double click.
    pub word_at: fn(&str, usize) -> Range<usize>,
}

static WORDS: OnceLock<EditorWords> = OnceLock::new();

/// Tells every editor of the program about words, once and before the first
/// editor is made.
pub fn set_editor_words(words: EditorWords) {
    let _ = WORDS.set(words);
}

/// Where a row ends by the app's words, else where the editor `found`.
pub(crate) fn row_end(line: &str, row: Range<usize>, found: Option<usize>) -> Option<usize> {
    let Some(words) = WORDS.get() else {
        return found;
    };
    let valid = |end: &usize| row.start < *end && *end <= row.end && line.is_char_boundary(*end);
    (words.row_end)(line, row.clone(), found)
        .filter(valid)
        .or(found)
}

/// The app's word at `at` of a run of letters, else all of the run.
pub(crate) fn word_at(run: &str, at: usize) -> Range<usize> {
    let all = 0..run.len();
    let Some(words) = WORDS.get().filter(|_| !run.is_ascii()) else {
        return all;
    };
    let word = (words.word_at)(run, at);
    if run.get(word.clone()).is_some_and(|word| !word.is_empty()) {
        word
    } else {
        all
    }
}
