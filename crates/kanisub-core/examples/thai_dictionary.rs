//! Builds `data/thai.fst` from PyThaiNLP's `words_th.txt` and `tnc_freq.txt`
//! (both CC0): `thai_dictionary <words> <frequencies> <output>`.
//!
//! A key is a word with one byte a character. Its value is how unlikely the
//! word is, in bits.

use std::{collections::BTreeMap, env, fs};

fn main() {
    let paths: Vec<String> = env::args().skip(1).collect();
    let read = |path: &str| fs::read_to_string(path).expect(path);
    let (words, frequencies) = (read(&paths[0]), read(&paths[1]));
    let counts: BTreeMap<&str, f64> = frequencies
        .lines()
        .filter_map(|row| row.trim_start_matches('\u{feff}').split_once('\t'))
        .filter_map(|(word, count)| Some((word.trim(), count.trim().parse().ok()?)))
        .collect();
    let total: f64 = counts.values().sum();
    let mut map = BTreeMap::new();
    for word in words.lines().map(str::trim) {
        let Some(key) = kanisub_core::spelling::thai_key(word) else { continue };
        // A word the corpus lacks is rarer than any it has.
        let count = counts.get(word).copied().unwrap_or(0.5);
        map.insert(key, (total / count).log2().round() as u64);
    }
    let count = map.len();
    let bytes = fst::Map::from_iter(map).unwrap().into_fst().into_inner();
    println!("{count} words, {} bytes", bytes.len());
    fs::write(&paths[2], bytes).unwrap();
}
