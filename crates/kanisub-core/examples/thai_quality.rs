//! How often the speller is wrong about real Thai: `thai_quality <file>...`,
//! a sentence a row, taken to be spelled right. Then it breaks one letter in
//! each sentence and counts how often that is found.

use std::collections::BTreeMap;

use kanisub_core::{spelling::Speller, tags::words};

fn main() {
    let speller = Speller::with_english();
    for path in std::env::args().skip(1) {
        let text = std::fs::read_to_string(&path).unwrap();
        let rows: Vec<&str> = text.lines().filter(|row| !row.is_empty()).collect();
        let mut wrong: BTreeMap<&str, usize> = BTreeMap::new();
        let (mut words_seen, mut flagged, mut flagged_rows) = (0, 0, 0);
        for row in &rows {
            words_seen += words::split(row).iter().filter(|word| word.is_word).count();
            let found = speller.misspellings(row);
            flagged += found.len();
            flagged_rows += usize::from(!found.is_empty());
            found.into_iter().for_each(|at| *wrong.entry(&row[at]).or_default() += 1);
        }
        println!(
            "{path}: {} sentences, {flagged_rows} with a false alarm; {flagged} of {words_seen} words ({:.2} %)",
            rows.len(),
            flagged as f64 * 100.0 / words_seen as f64
        );
        let mut wrong: Vec<_> = wrong.into_iter().collect();
        wrong.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
        println!("  {:?}", &wrong[..wrong.len().min(60)]);

        let mut seed = 1_u32;
        let mut random = |below: usize| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 8) as usize % below
        };
        let (mut made, mut found, mut fixed) = (0, 0, 0);
        for row in rows.iter().filter(|row| speller.misspellings(row).is_empty()) {
            let mut letters: Vec<char> = row.chars().collect();
            let thai: Vec<usize> = (0..letters.len()).filter(|&at| ('ก'..='์').contains(&letters[at])).collect();
            if thai.len() < 4 {
                continue;
            }
            let at = thai[random(thai.len() - 1)];
            match random(4) {
                0 => drop(letters.remove(at)),
                1 => letters.insert(at, letters[thai[random(thai.len())]]),
                2 => letters.swap(at, at + 1),
                _ => letters[at] = letters[thai[random(thai.len())]],
            }
            let broken: String = letters.into_iter().collect();
            if broken == **row {
                continue;
            }
            made += 1;
            let alarms = speller.misspellings(&broken);
            found += usize::from(!alarms.is_empty());
            fixed += usize::from(alarms.into_iter().any(|at| {
                speller.suggest(&broken, at).into_iter().any(|fix| {
                    format!("{}{}{}", &broken[..fix.replaces.start], fix.word, &broken[fix.replaces.end..]) == **row
                })
            }));
        }
        println!("  {made} sentences with a slip: found {found}, the right word among the suggestions {fixed}");
    }
}
