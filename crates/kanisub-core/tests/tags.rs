// Copyright 2026 KaniSub contributors
// SPDX-License-Identifier: Apache-2.0 AND ISC
//
// Ported from Aegisub tests/tests/dialogue_lexer.cpp, syntax_highlight.cpp, word_split.cpp and character_count.cpp (commit b8896988).
// Copyright (c) 2012-2014, Thomas Goyne <plorkyeran@aegisub.org>
//
// Permission to use, copy, modify, and distribute this software for any
// purpose with or without fee is hereby granted, provided that the above
// copyright notice and this permission notice appear in all copies.
//
// THE SOFTWARE IS PROVIDED "AS IS" AND THE AUTHOR DISCLAIMS ALL WARRANTIES
// WITH REGARD TO THIS SOFTWARE INCLUDING ALL IMPLIED WARRANTIES OF
// MERCHANTABILITY AND FITNESS. IN NO EVENT SHALL THE AUTHOR BE LIABLE FOR
// ANY SPECIAL, DIRECT, INDIRECT, OR CONSEQUENTIAL DAMAGES OR ANY DAMAGES
// WHATSOEVER RESULTING FROM LOSS OF USE, DATA OR PROFITS, WHETHER IN AN
// ACTION OF CONTRACT, NEGLIGENCE OR OTHER TORTIOUS ACTION, ARISING OUT OF
// OR IN CONNECTION WITH THE USE OR PERFORMANCE OF THIS SOFTWARE.

//! Aegisub's own cases for tags, words and counts, the Thai cases it lacks,
//! and properties that must hold for any text.

use kanisub_core::tags::{
    Ignore, ProblemKind, Token, TokenKind, characters, cps, highlight, longest_row, mark_drawings, nth_character,
    problems, split_words, tokenize, words,
};
use proptest::prelude::*;

mod tokens {
    use kanisub_core::tags::TokenKind::{self, *};

    pub type TokenKindCase = (&'static str, bool, &'static [(TokenKind, usize)]);

    pub const CASES: &[TokenKindCase] = &[
        (r"hello there", false, &[(Text, 11)]),
        (r"hello\Nthere", false, &[(Text, 5), (LineBreak, 2), (Text, 5)]),
        (r"hello\n\h\kthere", false, &[(Text, 5), (LineBreak, 4), (Text, 7)]),
        (
            r"{\b1}bold text{\b0}",
            false,
            &[
                (BlockStart, 1),
                (TagStart, 1),
                (TagName, 1),
                (Arg, 1),
                (BlockEnd, 1),
                (Text, 9),
                (BlockStart, 1),
                (TagStart, 1),
                (TagName, 1),
                (Arg, 1),
                (BlockEnd, 1),
            ],
        ),
        (
            r"{\fnComic Sans MS}text",
            false,
            &[
                (BlockStart, 1),
                (TagStart, 1),
                (TagName, 2),
                (Arg, 5),
                (Whitespace, 1),
                (Arg, 4),
                (Whitespace, 1),
                (Arg, 2),
                (BlockEnd, 1),
                (Text, 4),
            ],
        ),
        (
            r"{\pos(0,0)}a",
            false,
            &[
                (BlockStart, 1),
                (TagStart, 1),
                (TagName, 3),
                (OpenParen, 1),
                (Arg, 1),
                (ArgSeparator, 1),
                (Arg, 1),
                (CloseParen, 1),
                (BlockEnd, 1),
                (Text, 1),
            ],
        ),
        (
            r"{\pos( 0 , 0 )}a",
            false,
            &[
                (BlockStart, 1),
                (TagStart, 1),
                (TagName, 3),
                (OpenParen, 1),
                (Whitespace, 1),
                (Arg, 1),
                (Whitespace, 1),
                (ArgSeparator, 1),
                (Whitespace, 1),
                (Arg, 1),
                (Whitespace, 1),
                (CloseParen, 1),
                (BlockEnd, 1),
                (Text, 1),
            ],
        ),
        (
            r"{\c&HFFFFFF&\2c&H0000FF&\3c&H000000&}a",
            false,
            &[
                (BlockStart, 1),
                (TagStart, 1),
                (TagName, 1),
                (Arg, 9),
                (TagStart, 1),
                (TagName, 2),
                (Arg, 9),
                (TagStart, 1),
                (TagName, 2),
                (Arg, 9),
                (BlockEnd, 1),
                (Text, 1),
            ],
        ),
        (
            r"{\t(0,100,\clip(1, m 0 0 l 10 10 10 20))}a",
            false,
            &[
                (BlockStart, 1),
                (TagStart, 1),
                (TagName, 1),
                (OpenParen, 1),
                (Arg, 1),
                (ArgSeparator, 1),
                (Arg, 3),
                (ArgSeparator, 1),
                (TagStart, 1),
                (TagName, 4),
                (OpenParen, 1),
                (Arg, 1),
                (ArgSeparator, 1),
                (Whitespace, 1),
                (Arg, 1),
                (Whitespace, 1),
                (Arg, 1),
                (Whitespace, 1),
                (Arg, 1),
                (Whitespace, 1),
                (Arg, 1),
                (Whitespace, 1),
                (Arg, 2),
                (Whitespace, 1),
                (Arg, 2),
                (Whitespace, 1),
                (Arg, 2),
                (Whitespace, 1),
                (Arg, 2),
                (CloseParen, 2),
                (BlockEnd, 1),
                (Text, 1),
            ],
        ),
        (r"{\b\b", false, &[(BlockStart, 1), (TagStart, 1), (TagName, 1), (TagStart, 1), (TagName, 1)]),
        (
            r"{ \ fn Comic Sans MS }asd",
            false,
            &[
                (BlockStart, 1),
                (Whitespace, 1),
                (TagStart, 1),
                (Whitespace, 1),
                (TagName, 2),
                (Whitespace, 1),
                (Arg, 5),
                (Whitespace, 1),
                (Arg, 4),
                (Whitespace, 1),
                (Arg, 2),
                (Whitespace, 1),
                (BlockEnd, 1),
                (Text, 3),
            ],
        ),
        (r"{a}b", false, &[(BlockStart, 1), (Comment, 1), (BlockEnd, 1), (Text, 1)]),
        (r"{a\b}c", false, &[(BlockStart, 1), (Comment, 1), (TagStart, 1), (TagName, 1), (BlockEnd, 1), (Text, 1)]),
        (r"}", false, &[(Text, 1)]),
        (r"{{", false, &[(BlockStart, 1), (Error, 1)]),
        (
            r"{\pos(0,0}a",
            false,
            &[
                (BlockStart, 1),
                (TagStart, 1),
                (TagName, 3),
                (OpenParen, 1),
                (Arg, 1),
                (ArgSeparator, 1),
                (Arg, 1),
                (BlockEnd, 1),
                (Text, 1),
            ],
        ),
        (
            r"{\b1\}asdf",
            false,
            &[(BlockStart, 1), (TagStart, 1), (TagName, 1), (Arg, 1), (TagStart, 1), (BlockEnd, 1), (Text, 4)],
        ),
        (
            r"{\pos($x, $y)\fs!10 + 10!}abc",
            false,
            &[
                (BlockStart, 1),
                (TagStart, 1),
                (TagName, 3),
                (OpenParen, 1),
                (Arg, 2),
                (ArgSeparator, 1),
                (Whitespace, 1),
                (Arg, 2),
                (CloseParen, 1),
                (TagStart, 1),
                (TagName, 2),
                (Arg, 3),
                (Whitespace, 1),
                (Arg, 1),
                (Whitespace, 1),
                (Arg, 3),
                (BlockEnd, 1),
                (Text, 3),
            ],
        ),
        (r"{\b1!'}'!a", false, &[(BlockStart, 1), (TagStart, 1), (TagName, 1), (Arg, 3), (BlockEnd, 1), (Text, 3)]),
        (r"$a", true, &[(KaraokeVariable, 2)]),
        (
            r"{\pos($x,$y)}a",
            true,
            &[
                (BlockStart, 1),
                (TagStart, 1),
                (TagName, 3),
                (OpenParen, 1),
                (KaraokeVariable, 2),
                (ArgSeparator, 1),
                (KaraokeVariable, 2),
                (CloseParen, 1),
                (BlockEnd, 1),
                (Text, 1),
            ],
        ),
        (
            r"{\fn$fn}a",
            true,
            &[(BlockStart, 1), (TagStart, 1), (TagName, 2), (KaraokeVariable, 3), (BlockEnd, 1), (Text, 1)],
        ),
        (r"{foo$bar}", true, &[(BlockStart, 1), (Comment, 3), (KaraokeVariable, 4), (BlockEnd, 1)]),
        (r"{foo$bar", true, &[(BlockStart, 1), (Comment, 3), (KaraokeVariable, 4)]),
        (r"!5!", true, &[(KaraokeTemplate, 3)]),
        (r"!5", true, &[(Text, 2)]),
        (r"!x * 10!", true, &[(KaraokeTemplate, 8)]),
        (
            r"{\pos(!x + 1!, $y)}a",
            true,
            &[
                (BlockStart, 1),
                (TagStart, 1),
                (TagName, 3),
                (OpenParen, 1),
                (KaraokeTemplate, 7),
                (ArgSeparator, 1),
                (Whitespace, 1),
                (KaraokeVariable, 2),
                (CloseParen, 1),
                (BlockEnd, 1),
                (Text, 1),
            ],
        ),
        (
            r"{\b1!'}'!a",
            true,
            &[(BlockStart, 1), (TagStart, 1), (TagName, 1), (Arg, 1), (KaraokeTemplate, 5), (Arg, 1)],
        ),
    ];
}

mod highlights {
    use kanisub_core::tags::Highlight::{self, *};

    pub type HighlightCase = (&'static str, bool, &'static [(Highlight, usize)]);

    pub const CASES: &[HighlightCase] = &[
        (r"correct incorrect correct", false, &[(Normal, 8), (Misspelled, 9), (Normal, 8)]),
        (
            r"incorrect{\clip(m 10 10 l 20 20 c)\p1}m 10 10 b 0 0 0 100 100 0{\p}correct",
            false,
            &[
                (Misspelled, 9),
                (Block, 1),
                (Punctuation, 1),
                (Tag, 4),
                (Punctuation, 1),
                (DrawingCommand, 1),
                (Normal, 1),
                (DrawingX, 2),
                (Normal, 1),
                (DrawingY, 2),
                (Normal, 1),
                (DrawingCommand, 1),
                (Normal, 1),
                (DrawingX, 2),
                (Normal, 1),
                (DrawingY, 2),
                (Normal, 1),
                (DrawingCommand, 1),
                (Punctuation, 2),
                (Tag, 1),
                (Parameter, 1),
                (Block, 1),
                (DrawingCommand, 1),
                (Normal, 1),
                (DrawingX, 2),
                (Normal, 1),
                (DrawingY, 2),
                (Normal, 1),
                (DrawingCommand, 1),
                (Normal, 1),
                (DrawingX, 1),
                (Normal, 1),
                (DrawingY, 1),
                (Normal, 1),
                (DrawingX, 1),
                (Normal, 1),
                (DrawingY, 3),
                (Normal, 1),
                (DrawingEndX, 4),
                (DrawingEndY, 1),
                (Block, 1),
                (Punctuation, 1),
                (Tag, 1),
                (Block, 1),
                (Normal, 7),
            ],
        ),
        (
            r"{\p1}l 100 100 0 100",
            false,
            &[
                (Block, 1),
                (Punctuation, 1),
                (Tag, 1),
                (Parameter, 1),
                (Block, 1),
                (Error, 1),
                (Normal, 1),
                (Error, 3),
                (Normal, 1),
                (Error, 3),
                (Normal, 1),
                (Error, 1),
                (Normal, 1),
                (Error, 3),
            ],
        ),
        (
            r"{\t(0, 0, \clip(0,0,10,10)}clipped text",
            false,
            &[
                (Block, 1),
                (Punctuation, 1),
                (Tag, 1),
                (Punctuation, 1),
                (Parameter, 1),
                (Punctuation, 1),
                (Normal, 1),
                (Parameter, 1),
                (Punctuation, 1),
                (Normal, 1),
                (Punctuation, 1),
                (Tag, 4),
                (Punctuation, 1),
                (Parameter, 1),
                (Punctuation, 1),
                (Parameter, 1),
                (Punctuation, 1),
                (Parameter, 2),
                (Punctuation, 1),
                (Parameter, 2),
                (Punctuation, 1),
                (Block, 1),
                (Normal, 12),
            ],
        ),
        (
            r"{\incorrect}{\incorrect",
            false,
            &[(Block, 1), (Punctuation, 1), (Tag, 9), (Block, 1), (Normal, 2), (Misspelled, 9)],
        ),
        (r"abc{def}ghi", false, &[(Normal, 3), (Block, 1), (Comment, 3), (Block, 1), (Normal, 3)]),
        (
            r"a\Nb\nc\hd\N\N",
            false,
            &[
                (Normal, 1),
                (LineBreak, 2),
                (Normal, 1),
                (LineBreak, 2),
                (Normal, 1),
                (LineBreak, 2),
                (Normal, 1),
                (LineBreak, 4),
            ],
        ),
        (r"{\fnComic Sans MS}", false, &[(Block, 1), (Punctuation, 1), (Tag, 2), (Parameter, 13), (Block, 1)]),
        (
            r"{\pos($x, $y)\fs!10 + 10!}abc",
            false,
            &[
                (Block, 1),
                (Punctuation, 1),
                (Tag, 3),
                (Punctuation, 1),
                (Parameter, 2),
                (Punctuation, 1),
                (Normal, 1),
                (Parameter, 2),
                (Punctuation, 2),
                (Tag, 2),
                (Parameter, 9),
                (Block, 1),
                (Normal, 3),
            ],
        ),
        (r"$a", true, &[(KaraokeVariable, 2)]),
        (
            r"{\pos($x,$y)}a",
            true,
            &[
                (Block, 1),
                (Punctuation, 1),
                (Tag, 3),
                (Punctuation, 1),
                (KaraokeVariable, 2),
                (Punctuation, 1),
                (KaraokeVariable, 2),
                (Punctuation, 1),
                (Block, 1),
                (Normal, 1),
            ],
        ),
        (r"{\fn$fn}a", true, &[(Block, 1), (Punctuation, 1), (Tag, 2), (KaraokeVariable, 3), (Block, 1), (Normal, 1)]),
        (r"{foo$bar}", true, &[(Block, 1), (Comment, 3), (KaraokeVariable, 4), (Block, 1)]),
        (r"{foo$bar", true, &[(Normal, 4), (KaraokeVariable, 4)]),
        (r"!5!", true, &[(KaraokeTemplate, 3)]),
        (r"!5", true, &[(Normal, 2)]),
        (r"!x * 10!", true, &[(KaraokeTemplate, 8)]),
        (
            r"{\pos(!x + 1!, $y)}a",
            true,
            &[
                (Block, 1),
                (Punctuation, 1),
                (Tag, 3),
                (Punctuation, 1),
                (KaraokeTemplate, 7),
                (Punctuation, 1),
                (Normal, 1),
                (KaraokeVariable, 2),
                (Punctuation, 1),
                (Block, 1),
                (Normal, 1),
            ],
        ),
        (r"{\b1!'}'!a", true, &[(Normal, 4), (KaraokeTemplate, 5), (Normal, 1)]),
        (r"!1!2!3!", true, &[(KaraokeTemplate, 3), (Normal, 1), (KaraokeTemplate, 3)]),
    ];
}

#[test]
fn tokens_match_aegisub() {
    assert_eq!(tokens::CASES.len(), 29);
    for (line, karaoke, expected) in tokens::CASES {
        let found: Vec<_> = tokenize(line, *karaoke).iter().map(|t| (t.kind, t.end - t.start)).collect();
        assert_eq!(found, *expected, "{line}");
    }
    assert!(tokenize("", false).is_empty());
}

#[test]
fn highlighting_matches_aegisub() {
    assert_eq!(highlights::CASES.len(), 20);
    for (line, karaoke, expected) in highlights::CASES {
        let mut tokens = tokenize(line, *karaoke);
        split_words(line, &mut tokens);
        let runs = highlight(line, &tokens, |word| word == "incorrect");
        let found: Vec<_> = runs.iter().map(|r| (r.highlight, r.end - r.start)).collect();
        assert_eq!(found, *expected, "{line}");
    }
}

fn split(line: &str) -> Vec<(TokenKind, &str)> {
    let mut tokens = tokenize(line, false);
    split_words(line, &mut tokens);
    tokens.into_iter().map(|t| (t.kind, t.text(line))).collect()
}

#[test]
fn words_match_aegisub() {
    use TokenKind::*;
    assert_eq!(split(""), []);
    assert_eq!(split("abc"), [(Word, "abc")]);
    assert_eq!(split("abc def"), [(Word, "abc"), (Text, " "), (Word, "def")]);
    assert_eq!(split("abc\\Ndef"), [(Word, "abc"), (LineBreak, "\\N"), (Word, "def")]);
    assert_eq!(split("abc\u{300a}def"), [(Word, "abc"), (Text, "\u{300a}"), (Word, "def")]);
    let drawing = split("a b{\\p1}m 10{\\p0}c");
    assert_eq!(drawing.len(), 17);
    assert_eq!((drawing[0].0, drawing[2].0, drawing[8].0, drawing[16].0), (Word, Word, DrawingCommand, Word));
    assert_eq!(split("a{\\b"), [(Word, "a"), (Text, "{"), (Text, "\\"), (Word, "b")]);
    assert_eq!(split("{"), [(Text, "{")]);
    let several = split("a bb ccc dd e");
    assert_eq!(several.iter().map(|(_, text)| text.len()).collect::<Vec<_>>(), [1, 1, 2, 1, 3, 1, 2, 1, 1]);
}

#[test]
fn counts_match_aegisub() {
    let (none, blocks) = (Ignore::NOTHING, Ignore::BLOCKS);
    let (spaces, marks) = (Ignore::WHITESPACE, Ignore::PUNCTUATION);
    let zalgo = "\u{1e29}e\u{314}\u{30b}\u{36d}\u{300}\u{346}\u{357}\u{304}l\u{336}\u{308}\u{301}l\u{32b}\u{31c}\u{354}\u{32c}\u{316}\u{31f}\u{332}\u{368}\u{36e}\u{30b}\u{313}o\u{32d}\u{348}\u{31f}\u{31c}\u{354}\u{32b}\u{330}\u{34a}\u{357}";
    for (text, ignore, count) in [
        ("hello", none, 5),
        ("ドングズ", none, 4),
        (zalgo, none, 5),
        ("{asdf}hello", none, 11),
        ("{asdfhello", none, 10),
        ("{asdf}hello", blocks, 5),
        ("{asdfhello", blocks, 10),
        ("he{asdf}llo", blocks, 5),
        ("{}h{}e{}l{}l{}o{}", blocks, 5),
        ("{a}h{a}e{a}l{a}l{a}o{a}", blocks, 5),
        ("hello.", none, 6),
        ("hello.", marks, 5),
        ("h e l l o ", none, 10),
        ("h e l l o ", spaces, 5),
        ("hello world", spaces, 10),
        ("hello\\nworld", spaces, 10),
        ("hello\\Nworld", spaces, 10),
        ("hello\\hworld", spaces, 10),
        ("hello\\Nworld", none, 12),
        ("{asdf}hello.", marks | blocks, 5),
        ("{hello", blocks, 6),
    ] {
        assert_eq!(characters(text, ignore), count, "{text} {ignore:?}");
    }
    for (text, ignore, length) in [
        ("hello", none, 5),
        ("hello\\Nasdf", none, 5),
        ("hello\\nasdf", none, 5),
        ("asdf\\nhello", none, 5),
        ("hello\\hasdf", none, 10),
        ("hello\\hasdf", spaces, 9),
        ("hello asdf", spaces, 9),
        ("{\\p1}m 10 10", none, 0),
    ] {
        assert_eq!(longest_row(text, ignore), length, "{text} {ignore:?}");
    }
    for (text, n, at) in [
        ("", 0, 0),
        ("", 1, 0),
        ("abc", 0, 0),
        ("abc", 1, 1),
        ("abc", 2, 2),
        ("abc", 3, 3),
        ("abc", 4, 3),
        ("ドングズ", 1, 3),
        ("ドングズ", 2, 6),
        ("ドングズ", 3, 9),
    ] {
        assert_eq!(nth_character(text, n), at, "{text} {n}");
    }
}

/// The numbers Aegisub 3.5.1 shows for the same lines two seconds long.
#[test]
fn thai_vowels_and_tone_marks_do_not_count() {
    for (text, speed) in [
        ("น้ำใจที่ให้กันไม่เคยหมดไป", 9),
        ("ผู้ใหญ่ฝึกซ้อมทุกเช้า", 7),
        ("{\\i1}Where are we going?{\\i0}", 7),
        ("กรุงเทพฯ อยู่ที่นี่ ตั้งแต่เมื่อวาน", 10),
        ("ปฏิบัติการครั้งนี้\\Nต้องสำเร็จ", 9),
        ("ก๊วยเตี๋ยวต้มยำน้ำข้น", 6),
    ] {
        assert_eq!(cps(text, 2000, Ignore::ALL), Some(speed), "{text}");
    }
    assert_eq!(longest_row("กรุงเทพฯ อยู่ที่นี่ ตั้งแต่เมื่อวาน", Ignore::ALL), 21);
    assert_eq!(characters("ที่นี่", Ignore::NOTHING), 2);
    assert_eq!(characters("เด็กๆ", Ignore::NOTHING), 4);
    assert_eq!(cps("abc", 100, Ignore::ALL), None);
    assert_eq!(cps("abc", -5, Ignore::ALL), None);
}

/// Aegisub 3.5.1 counts `b` twice: it takes the first `}` for the block's end.
#[test]
fn a_stray_brace_counts_once() {
    assert_eq!(characters("a}b{c}d", Ignore::BLOCKS), 4);
}

#[test]
fn a_tag_in_capitals_is_a_tag() {
    let line = "{\\K20}ka";
    let names: Vec<_> = tokenize(line, false).into_iter().filter(|t| t.kind == TokenKind::TagName).collect();
    assert_eq!(names, [Token { kind: TokenKind::TagName, start: 2, end: 3 }]);
}

fn thai(text: &str) -> String {
    words::split(text).iter().map(|p| &text[p.start..p.end]).collect::<Vec<_>>().join("|")
}

#[test]
fn thai_words() {
    for expected in [
        "น้ำใจ|ที่|ให้|กัน|ไม่|เคย|หมด|ไป",
        "ปฏิบัติการ|ครั้ง|นี้|ต้อง|สำเร็จ",
        "ก๊วยเตี๋ยว|ต้มยำ|น้ำ|ข้น|อร่อย|มาก",
        // A name nobody has added falls apart at its syllables.
        "ซา|สึ|เกะ|กลับ|มา|แล้ว|!",
        "นักเรียน|ไป|โรงเรียน|ทุก|วัน",
        "hello| |world's| |12| |ภาษา|ไทย",
    ] {
        assert_eq!(thai(&expected.replace('|', "")), expected);
    }
}

#[test]
fn the_caret_moves_by_words() {
    let text = "ไปกัน  เถอะ ok";
    let starts: Vec<usize> = ["กัน", "เถอะ", "ok"].iter().map(|w| text.find(w).unwrap()).collect();
    let mut at = 0;
    for &start in &starts {
        at = words::next(text, at);
        assert_eq!(at, start);
    }
    assert_eq!(words::next(text, at), text.len());
    for &start in starts.iter().rev() {
        assert_eq!(words::previous(text, start + 1), start);
    }
    assert_eq!((words::previous(text, starts[0]), words::previous(text, 0)), (0, 0));
    assert_eq!(words::character_start("ที่นี่", 4), 0);
}

#[test]
fn break_hints_only_between_thai_words() {
    assert_eq!(words::with_break_hints("ไปกันเถอะ"), "ไป\u{200B}กัน\u{200B}เถอะ");
    assert_eq!(words::with_break_hints("เด็กๆ go home"), "เด็กๆ go home");
}

/// The rows of `text` in a field `width` letters wide, marks not counted.
fn rows(text: &str, width: usize) -> Vec<&str> {
    let ends = words::row_ends(text);
    let (mut rows, mut start) = (Vec::new(), 0);
    loop {
        let wide = |c: &char| !matches!(c, '\u{E31}' | '\u{E34}'..='\u{E3A}' | '\u{E47}'..='\u{E4E}');
        let mut letters = text[start..].char_indices().filter(|(_, c)| wide(c)).skip(width);
        let Some((full, _)) = letters.find(|(_, c)| !c.is_whitespace()) else {
            rows.push(&text[start..]);
            return rows;
        };
        // Unicode's rules break after spaces.
        let row = start..start + full;
        let space = text[row.clone()].rfind(' ').map(|at| row.start + at + 1);
        let end = words::row_end(text, &ends, row, space).unwrap_or(start + full);
        rows.push(&text[start..end]);
        start = end;
    }
}

#[test]
fn rows_end_between_thai_words() {
    for (width, expected) in [
        (14, "ผมไม่เคยเห็นเธอ|ยิ้มแบบนี้มาก่อนเลย|นะ"),
        (12, "คุณสมชายกับ|ก๊วยเตี๋ยวร้านป้า"),
        (10, "เปิดไฟล์ |Aegisubแล้ว|กด Ctrl+S |ก่อนนะ"),
        (12, "{\\i1}รีบไปกัน|เถอะ\\Nเดี๋ยวก็|สาย{\\i0}"),
        (8, "เด็กๆ วิ่ง|เร็วมาก ๆ"),
        (9, "ฮิโรชิกับ|ซากุระไป|เกียวโต"),
    ] {
        let text = expected.replace('|', "");
        assert_eq!(rows(&text, width).join("|"), expected, "{text}");
    }
}

#[test]
fn rows_of_a_narrow_field_keep_syllables_whole() {
    let text = "เจ้าหน้าที่โรงพยาบาลมหาวิทยาลัยธรรมศาสตร์เฉลิมพระเกียรติประชุมเรื่องอุตสาหกรรมกับคุณเอกอัครราชทูต";
    for width in 3..60 {
        for row in rows(text, width) {
            let first = row.chars().next().unwrap();
            assert!(!matches!(first, 'ะ'..='ฺ' | 'ๅ' | '็'..='๎'), "{width}: {row}");
            assert!(!row.ends_with(['เ', 'แ', 'โ', 'ใ', 'ไ']), "{width}: {row}");
        }
    }
}

#[test]
fn a_double_click_takes_one_word() {
    let run = "ไปโรงเรียนกัน";
    let word = |before: &str| &run[words::word_at(run, before.len())];
    assert_eq!((word(""), word("ไป"), word("ไปโรง"), word(run)), ("ไป", "โรงเรียน", "โรงเรียน", "กัน"));
}

#[test]
fn mistakes_are_found_where_they_are() {
    use ProblemKind::*;
    for (line, expected) in [
        ("{\\b1}a{\\b0}\\N{comment}{\\fnComic Sans MS\\fs20}", &[][..]),
        ("{\\t(0,100,1.5,\\clip(1,m 0 0 l 10 10)\\1c&HFF&)\\pos(1,-2.5)\\fad(1,2)\\r\\K5}", &[]),
        ("{\\fs+5\\c\\alpha&HFF&\\iclip(0,0,5,5)\\ i1}", &[]),
        ("a{\\b1", &[(UnclosedBlock, "{\\b1")]),
        ("a}b{\\i1}", &[(StrayBrace, "}")]),
        ("{\\b1{\\i1}", &[(NestedBlock, "{")]),
        ("{\\pos(1,2}", &[(UnclosedParen, "(")]),
        ("{\\b1)}", &[(StrayParen, ")")]),
        ("{\\b1\\}", &[(EmptyTag, "\\")]),
        ("{\\bold1}", &[(UnknownTag, "bold")]),
        ("{\\pos(1)}", &[(BadArguments, "pos(1)")]),
        ("{\\pos}", &[(BadArguments, "pos")]),
        ("{\\t()}", &[(BadArguments, "t()")]),
        ("{\\bordx}", &[(UnknownTag, "bordx")]),
        ("{\\fsX\\1cRed}", &[(BadArguments, "fsX"), (BadArguments, "1cRed")]),
        ("{\\p1}l 0 0{\\p0}", &[(BadDrawing, "l"), (BadDrawing, "0"), (BadDrawing, "0")]),
        ("{\\clip(m 0 zero)}", &[(BadDrawing, "zero")]),
    ] {
        let found: Vec<_> = problems(line).into_iter().map(|p| (p.kind, &line[p.start..p.end])).collect();
        assert_eq!(found, expected, "{line}");
    }
}

fn assert_covers(line: &str, tokens: &[Token]) {
    let mut at = 0;
    for token in tokens {
        assert_eq!(token.start, at, "{line:?}");
        assert!(token.end > at && line.is_char_boundary(token.end), "{line:?}");
        at = token.end;
    }
    assert_eq!(at, line.len(), "{line:?}");
}

proptest! {
    #[test]
    fn pieces_cover_any_line(line in r"([{}()\\,!$ pclnNbt019&H]|clip|\\p1|\\fn|m 0 0 |[ก-๙]|\PC|\n){0,40}", karaoke: bool) {
        let mut tokens = tokenize(&line, karaoke);
        assert_covers(&line, &tokens);
        mark_drawings(&line, &mut tokens);
        assert_covers(&line, &tokens);
        split_words(&line, &mut tokens);
        assert_covers(&line, &tokens);
        highlight(&line, &tokens, |_| false);
        longest_row(&line, Ignore::ALL);
        for problem in problems(&line) {
            prop_assert!(line.get(problem.start..problem.end).is_some_and(|at| !at.is_empty()), "{:?}", problem);
        }
    }

    #[test]
    fn a_character_is_never_split(text in "[ก-๛ a-z]{0,40}") {
        let ends: Vec<usize> = (0..=text.chars().count()).map(|n| nth_character(&text, n)).collect();
        for piece in words::split(&text) {
            prop_assert!(ends.contains(&piece.start), "{:?}", piece);
        }
        prop_assert_eq!(words::with_break_hints(&text).replace('\u{200B}', ""), text);
    }

    #[test]
    fn ascii_counts_the_short_way(text in r"[ -~]{0,40}", whitespace: bool, punctuation: bool) {
        // A Thai letter sends the same text the long way.
        let ignore = Ignore { whitespace, punctuation, blocks: false };
        let long = characters(&format!("{text}ก"), ignore);
        prop_assert_eq!(characters(&text, ignore) + 1, long);
    }
}
