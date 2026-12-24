//! Times in milliseconds, written as ASS writes them: `H:MM:SS.cc`.

/// `H:MM:SS.cc`, rounded to the centisecond as ASS stores it. Negative
/// times show as zero, which is what a player does with them.
pub fn format(ms: i32) -> String {
    let cs = (i64::from(ms.max(0)) + 5) / 10;
    format!("{}:{:02}:{:02}.{:02}", cs / 360_000, cs / 6_000 % 60, cs / 100 % 60, cs % 100)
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
    fn nonsense_is_not_a_time() {
        for text in ["", ":", "1:", "a", "1:2:3:4", "0:00:00.1234", "-1", "99999999999"] {
            assert_eq!(parse(text), None, "{text}");
        }
    }
}
