//! How often lyrics are split at the syllables a person hears.

use kanisub_core::syllables;

/// Borders found that are right, all found, and all there are.
fn score(lyrics: &str) -> (usize, usize, usize, Vec<String>) {
    let (mut right, mut found, mut all, mut wrong) = (0, 0, 0, Vec::new());
    for line in lyrics.lines() {
        let text = line.replace('|', "");
        let mut at = 0;
        let mut want = Vec::new();
        for part in line.split('|') {
            at += part.len();
            want.push(at);
        }
        want.pop();
        let got = syllables::cuts(&text);
        right += got.iter().filter(|at| want.contains(at)).count();
        found += got.len();
        all += want.len();
        if got != want {
            let mut shown = text.clone();
            got.iter().rev().for_each(|at| shown.insert(*at, '|'));
            wrong.push(format!("{shown}\n{line}"));
        }
    }
    (right, found, all, wrong)
}

#[test]
fn thai_lyrics_are_split_at_syllables() {
    for (name, lyrics) in [
        ("tuned", include_str!("data/lyrics/tuned.txt")),
        ("held", include_str!("data/lyrics/held.txt")),
        ("last", include_str!("data/lyrics/last.txt")),
    ] {
        let (right, found, all, wrong) = score(lyrics);
        println!(
            "{name}: {right} right of {found} found and {all} there are; {} of {} lines",
            lyrics.lines().count() - wrong.len(),
            lyrics.lines().count()
        );
        println!("{}", wrong.join("\n"));
        assert!(right * 100 >= all * 95 && right * 100 >= found * 95);
    }
}
