//! Does what tools/bench/compare_karaoke.py asks: for each case of a JSON
//! file what was done to a line in Aegisub, to compare what became of it.

use kanisub_core::{Document, Karaoke, Span, ass, kanji::Session, karaoke::Kind, syllables::cells};
use serde_json::Value;

/// How near the pointer has to be to a border, in pixels, and what the leads
/// add: what both programs have at first.
const NEAR: i32 = 8;
const LEAD: (i32, i32) = (100, 350);

fn number(value: &Value) -> i32 {
    value.as_i64().unwrap_or_default() as i32
}

fn put(document: &mut Document, karaoke: &mut Karaoke) {
    if let Some((row, span, text)) = karaoke.commit() {
        document.set_span(row, span);
        document.update(row, |line| line.text = text);
    }
}

fn syllables(document: &mut Document, case: &Value) {
    let mut karaoke = Karaoke::default();
    karaoke.follow(document, 0);
    let per_pixel = number(&case["ms"]);
    let commits = case["auto"].as_bool().unwrap_or_default();
    for action in case["actions"].as_array().unwrap() {
        let of = |at: usize| number(&action[at]);
        let is_time = match action[0].as_str().unwrap() {
            "split" => {
                let syllable = of(1) as usize;
                let text = &karaoke.syllables()[syllable].text;
                let characters = kanisub_core::tags::nth_character(text, of(2) as usize);
                let at = cells(text).iter().map(|cell| cell.start).find(|at| *at == characters).unwrap_or(text.len());
                karaoke.split(syllable, at);
                false
            }
            "join" => {
                karaoke.join(of(1) as usize);
                false
            }
            "accept" => {
                put(document, &mut karaoke);
                false
            }
            "cancel" => {
                karaoke.revert();
                false
            }
            "commit" => {
                if karaoke.waits() || karaoke.is_split() {
                    put(document, &mut karaoke);
                }
                false
            }
            "length" => {
                karaoke.lengthen(of(1) * 10, action[2].as_bool().unwrap());
                true
            }
            "start" => {
                karaoke.move_start(of(1) * 10);
                true
            }
            "lead" => {
                let Span { start, end } = karaoke.line();
                let is_in = action[1] == "in";
                karaoke.set_line(if is_in {
                    Span { start: start - LEAD.0, end }
                } else {
                    Span { start, end: end + LEAD.1 }
                });
                true
            }
            "choose" => {
                karaoke.press(of(1) * per_pixel, false, NEAR * per_pixel);
                karaoke.release();
                false
            }
            "drag" => {
                if karaoke.press(of(1) * per_pixel, action[3] == "c", NEAR * per_pixel) {
                    karaoke.drag((of(1) + of(2)) / 2 * per_pixel);
                    karaoke.drag(of(2) * per_pixel);
                    karaoke.release();
                }
                true
            }
            "tag" => {
                karaoke.set_kind(Kind::EACH[of(1) as usize]);
                put(document, &mut karaoke);
                false
            }
            other => panic!("{other}"),
        };
        if is_time && commits && karaoke.waits() {
            put(document, &mut karaoke);
        }
    }
}

fn kanji(document: &mut Document, case: &Value) {
    let mut session = Session::default();
    session.guesses = case["guess"].as_bool().unwrap();
    session.start(document, "Romaji", "Kanji");
    for step in case["keys"].as_array().unwrap() {
        match step[0].as_str() {
            Some("skip source") => session.skip_source(document),
            Some("skip text") => session.skip_text(document),
            Some("back") => {
                session.back(document);
            }
            Some("accept") => {
                session.accept(document);
            }
            _ => {
                for key in step.as_str().unwrap().chars() {
                    match key {
                        'R' | 'L' => session.matcher.resize_text(key == 'R'),
                        'U' | 'D' => session.matcher.resize_source(key == 'U'),
                        'B' => session.matcher.unlink(),
                        _ if session.matcher.is_linked() == (true, true) => session.accept(document),
                        _ => session.link(),
                    };
                }
            }
        }
    }
    for (row, text) in session.accepted() {
        document.update(row, |line| line.text = text);
    }
}

fn main() {
    let path = std::env::args().nth(1).expect("the file of the cases");
    let cases: Vec<Value> = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    for case in cases {
        let text = std::fs::read_to_string(case["script"].as_str().unwrap()).unwrap();
        let mut document = ass::read(&text).unwrap().document;
        match case["kind"].as_str().unwrap() {
            "syllables" => syllables(&mut document, &case),
            _ => kanji(&mut document, &case),
        }
        std::fs::write(case["ours"].as_str().unwrap(), ass::write(&document)).unwrap();
    }
}
