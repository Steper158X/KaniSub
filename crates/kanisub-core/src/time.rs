// Copyright 2026 KaniSub contributors
// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//
// Ported from Aegisub src/timeedit_ctrl.cpp (commit b8896988): typing into a
// time, in `type_over`.
// Copyright (c) 2005, Rodrigo Braz Monteiro
// All rights reserved.
//
// Redistribution and use in source and binary forms, with or without
// modification, are permitted provided that the following conditions are met:
//
//   * Redistributions of source code must retain the above copyright notice,
//     this list of conditions and the following disclaimer.
//   * Redistributions in binary form must reproduce the above copyright notice,
//     this list of conditions and the following disclaimer in the documentation
//     and/or other materials provided with the distribution.
//   * Neither the name of the Aegisub Group nor the names of its contributors
//     may be used to endorse or promote products derived from this software
//     without specific prior written permission.
//
// THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS"
// AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE
// IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE
// ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT OWNER OR CONTRIBUTORS BE
// LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR
// CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF
// SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS
// INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN
// CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE)
// ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE
// POSSIBILITY OF SUCH DAMAGE.
//
// Aegisub Project http://www.aegisub.org/

//! Times in milliseconds, written as ASS writes them: `H:MM:SS.cc`.

/// `H:MM:SS.cc`, rounded to the centisecond as ASS stores it. Negative
/// times show as zero, which is what a player does with them.
pub fn format(ms: i32) -> String {
    let mut out = String::new();
    push(&mut out, ms);
    out
}

/// Writes [`format()`] at the end of `out`.
pub fn push(out: &mut String, ms: i32) {
    // Not rounded past what can be read again.
    let cs = ((ms.max(0).unsigned_abs() + 5) / 10).min(i32::MAX.unsigned_abs() / 10);
    let two = |n: u32| [b'0' + (n / 10) as u8, b'0' + (n % 10) as u8].map(char::from);
    let hours = cs / 360_000;
    if hours < 10 {
        out.push(char::from(b'0' + hours as u8));
    } else {
        out.push_str(&hours.to_string());
    }
    for (mark, n) in [(':', cs / 6_000 % 60), (':', cs / 100 % 60), ('.', cs % 100)] {
        out.push(mark);
        out.extend(two(n));
    }
}

/// Reads `H:MM:SS.cc`, `M:SS.cc`, `S.cc`, with `.` or `,` and one to three
/// decimals. `None` for anything else.
pub fn parse(text: &str) -> Option<i32> {
    let text = text.trim();
    let (whole, fraction) = text.split_once(['.', ',']).map_or((text, ""), |(whole, fraction)| (whole, fraction));
    if fraction.len() > 3 || !fraction.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let mut ms = 0_i64;
    for digit in 0..3 {
        let digit = fraction.as_bytes().get(digit).map_or(0, |b| i64::from(b - b'0'));
        ms = ms * 10 + digit;
    }
    let mut seconds = 0_i64;
    let mut parts = 0;
    for part in whole.split(':') {
        if part.is_empty() || part.len() > 6 || !part.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        seconds = seconds.checked_mul(60)?.checked_add(part.parse().ok()?)?;
        parts += 1;
    }
    if parts > 3 {
        return None;
    }
    i32::try_from(seconds.checked_mul(1000)?.checked_add(ms)?).ok()
}

/// Reads anything with a digit in it: what is not a digit or a mark between
/// numbers is passed over.
pub fn parse_any(text: &str) -> Option<i32> {
    let clean: String = text.chars().filter(|c| matches!(c, '0'..='9' | ':' | '.' | ',')).collect();
    if !clean.contains(|c: char| c.is_ascii_digit()) {
        return None;
    }
    let (whole, fraction) = clean.split_once(['.', ',']).unwrap_or((&clean, ""));
    let mut seconds = 0_i64;
    for part in whole.split(':') {
        let part = if part.is_empty() { 0 } else { part.parse().ok()? };
        seconds = seconds.checked_mul(60)?.checked_add(part)?;
    }
    let mut digits = fraction.bytes().filter(u8::is_ascii_digit).map(|b| i64::from(b - b'0'));
    let ms = (0..3).fold(0, |ms, _| ms * 10 + digits.next().unwrap_or(0));
    i32::try_from(seconds.checked_mul(1000)?.checked_add(ms)?).ok()
}

/// A key typed into a time at byte `at`: a digit goes over the one there, and `:`, `;`, `.` or `,` past the mark there.
/// Returns the time and where the caret goes; `None` when nothing happens.
pub fn type_over(text: &str, at: usize, key: char) -> Option<(String, usize)> {
    let is_mark = |c: char| matches!(c, ':' | ';' | '.' | ',');
    let there = text.get(at..)?.chars().next()?;
    let at = if is_mark(there) { at + 1 } else { at };
    if is_mark(key) {
        return Some((text.to_owned(), at));
    }
    if !key.is_ascii_digit() || !text.get(at..=at)?.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let typed = format!("{}{key}{}", &text[..at], &text[at + 1..]);
    Some((format(parse(&typed)?), at + 1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_round_trip() {
        for text in ["0:00:00.00", "0:01:02.03", "1:59:59.99", "12:00:00.50"] {
            assert_eq!(format(parse(text).unwrap()), text);
        }
        assert_eq!(parse("1:02,5"), Some(62_500));
        assert_eq!(format(1_996), "0:00:02.00");
        assert_eq!(format(-40), "0:00:00.00");
    }

    #[test]
    fn digits_go_over_digits() {
        let typed = |keys: &str| {
            keys.chars()
                .fold(("0:00:00.00".to_owned(), 0), |(text, at), key| type_over(&text, at, key).unwrap_or((text, at)))
        };
        assert_eq!(typed("0012345"), ("0:01:23.45".to_owned(), 10));
        // Nothing after the last digit.
        assert_eq!(typed("00123456"), ("0:01:23.45".to_owned(), 10));
        assert_eq!(typed("1:23"), ("1:23:00.00".to_owned(), 4));
        assert_eq!(typed("x1"), ("1:00:00.00".to_owned(), 1));
        // Ninety minutes are an hour and a half.
        assert_eq!(typed("09"), ("1:30:00.00".to_owned(), 3));
        assert_eq!(type_over("0:00:00.00", 11, '1'), None);
    }

    #[test]
    fn nonsense_is_not_a_time() {
        for text in ["", ":", "1:", "a", "1:2:3:4", "0:00:00.1234", "-1", "99999999999"] {
            assert_eq!(parse(text), None, "{text}");
        }
        assert_eq!(parse_any("-0:00:1a.5x"), Some(1500));
        assert_eq!(parse_any("0:00:01.2345"), Some(1234));
        assert_eq!((parse_any("soon"), parse_any("9999999999999999999:0")), (None, None));
    }
}
