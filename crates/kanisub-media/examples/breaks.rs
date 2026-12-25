//! How often a line is broken inside a word: `breaks <file.conllu>`, text that
//! people have split into words. Each sentence is a subtitle in the style of a
//! new file on a 1080p picture. Prints every wrong place. With `dense` after
//! the file the sentences lose their spaces, which leaves only the words.
use std::collections::HashSet;
use std::sync::Arc;

use kanisub_core::ass;
use kanisub_core::document::Line;
use kanisub_core::spelling::Speller;
use kanisub_media::subtitles::{Fitted, Ruler};

fn main() {
    let file = std::env::args().nth(1).expect("a file in CoNLL-U");
    let text = std::fs::read_to_string(file).unwrap();
    let is_dense = std::env::args().nth(2).is_some();
    let speller = Speller::default();
    let mut ruler = Ruler::new().unwrap_or_else(|e| panic!("{e}"));
    ruler.set(&ass::template(), &Arc::default(), (1920, 1080));
    let (mut lines, mut broken_lines, mut breaks, mut wrong, mut impossible, mut signs) = (0, 0, 0, 0, 0, 0);
    let mut rows_of = [0_usize; 8];
    for sentence in text.split("\n\n").filter(|sentence| !sentence.trim().is_empty()) {
        let mut said = String::new();
        // Counted without spaces, which a break takes the place of.
        let mut edges = HashSet::from([0]);
        let mut letters = 0;
        for row in sentence.lines().filter(|row| !row.starts_with('#')) {
            let columns: Vec<&str> = row.split('\t').collect();
            if columns[0].contains(['-', '.']) {
                continue;
            }
            said.push_str(columns[1]);
            letters += columns[1].chars().filter(|c| !c.is_whitespace()).count();
            edges.insert(letters);
            if !is_dense && !columns[9].contains("SpaceAfter=No") {
                said.push(' ');
            }
        }
        lines += 1;
        let line = Line { style: "Default".into(), text: said.trim().into(), ..Line::default() };
        match ruler.fit(&line, &speller) {
            Fitted::AsItWas => {}
            Fitted::Impossible => impossible += 1,
            Fitted::Broken(text, rows) => {
                broken_lines += 1;
                rows_of[rows.min(7)] += 1;
                let mut at = 0;
                let parts: Vec<&str> = text.split("\\N").collect();
                for pair in parts.windows(2) {
                    at += pair[0].chars().filter(|c| !c.is_whitespace()).count();
                    breaks += 1;
                    signs += usize::from(pair[1].starts_with(['ๆ', 'ฯ', ' ']));
                    if !edges.contains(&at) {
                        wrong += 1;
                        println!("{} | {}", pair[0], pair[1]);
                    }
                }
            }
        }
    }
    println!("{lines} sentences, {broken_lines} broken, {impossible} not possible, rows {rows_of:?}");
    println!(
        "{breaks} breaks, {wrong} inside a word ({:.2} %), {signs} before a sign or a space",
        wrong as f64 * 100.0 / f64::from(breaks.max(1))
    );
}
