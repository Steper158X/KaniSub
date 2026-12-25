//! Does what tools/bench/compare_tools.py asks: for each case of a JSON file
//! one tool on one script, to compare with what Aegisub made of it.

use kanisub_core::{
    Document, Selection, ass, edit,
    post::{Adjacent, Post, Scenes, Snap, apply, process},
    search::{Choose, Finder, Kinds, Part, Query, Template, Way, replace_all, rows},
    shift::{By, Ends, Which, shift},
    timecodes::{Framerate, parse_keyframes},
};
use serde_json::Value;

fn number(case: &Value, name: &str) -> i32 {
    case[name].as_i64().unwrap_or_default() as i32
}

fn is(case: &Value, name: &str) -> bool {
    case[name].as_bool().unwrap_or_default()
}

fn text(case: &Value, name: &str) -> String {
    case[name].as_str().unwrap_or_default().to_owned()
}

fn choose(document: &Document, case: &Value) -> Selection {
    let query = Query {
        find: text(case, "text"),
        part: Part::EACH[number(case, "field") as usize],
        way: [Way::Exact, Way::Contains, Way::Regex][number(case, "mode") as usize],
        match_case: is(case, "case"),
        ..Query::default()
    };
    let kinds = Kinds { dialogues: is(case, "dialogue"), comments: is(case, "comment") };
    let finder = Finder::new(query).expect("a pattern that is right");
    let found = rows(document, &finder, kinds, !is(case, "not"), || true).unwrap();
    Choose::EACH[number(case, "action") as usize].apply(&Selection::at(0), found).0
}

fn main() {
    let path = std::env::args().nth(1).expect("the file of the cases");
    let cases: Vec<Value> = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    for case in cases {
        let read = |name: &str| std::fs::read_to_string(text(&case, name)).unwrap();
        let mut document = ass::read(&read("script")).unwrap().document;
        let rate = case["timecodes"].as_str().map(|_| Framerate::parse(&read("timecodes")).unwrap());
        // That of the dummy video.
        let rate = rate.unwrap_or_else(|| Framerate::rational(23976, 1000, false).unwrap());
        let mut selection =
            if case["select"].is_null() { Selection::at(0) } else { choose(&document, &case["select"]) };
        let of = &case["options"];
        match case["tool"].as_str().unwrap() {
            "select" => edit::delete(&mut document, &mut selection),
            "replace" => {
                let query = Query {
                    find: text(of, "find"),
                    part: Part::EACH[number(of, "field") as usize],
                    way: if is(of, "regex") { Way::Regex } else { Way::Contains },
                    match_case: is(of, "case"),
                    skip_comments: is(of, "skip_comments"),
                    skip_tags: is(of, "skip_tags"),
                };
                let with = Template::new(&text(of, "with"), &query);
                let finder = Finder::new(query).expect("a pattern that is right");
                let within = (number(of, "limit") == 1).then_some(&selection);
                replace_all(&mut document, &finder, &with, within, || true).unwrap();
            }
            "shift" => {
                let rows = Which::EACH[number(of, "affect") as usize].rows(selection.ranges(), document.len());
                let sign = if is(of, "backward") { -1 } else { 1 };
                let by = match is(of, "by_time") {
                    true => By::Time(sign * number(of, "time")),
                    false => By::Frames(sign * number(of, "frames"), &rate),
                };
                shift(&mut document, &rows, Ends::EACH[number(of, "type") as usize], by);
            }
            _ => {
                let keys = case["keyframes"].as_str().map(|_| parse_keyframes(&read("keyframes")).unwrap());
                let post = Post {
                    lead_in: is(of, "in").then(|| number(of, "lead_in")),
                    lead_out: is(of, "out").then(|| number(of, "lead_out")),
                    adjacent: is(of, "adjacent").then(|| Adjacent {
                        gap: number(of, "gap"),
                        overlap: number(of, "overlap"),
                        bias: of["bias"].as_f64().unwrap(),
                    }),
                    snap: is(of, "keys").then(|| Snap {
                        start_before: number(of, "start_before"),
                        start_after: number(of, "start_after"),
                        end_before: number(of, "end_before"),
                        end_after: number(of, "end_after"),
                    }),
                };
                let last = case["last"].as_i64().map(|last| last as i32);
                let scenes = keys.as_ref().map(|keys| Scenes { keys, rate: &rate, last });
                let only_selected = is(of, "only_selected");
                let takes = |row: usize, _: &_| !only_selected || selection.contains(row);
                let changes = process(&document, &post, scenes, takes).unwrap();
                apply(&mut document, &changes);
            }
        }
        std::fs::write(text(&case, "ours"), ass::write(&document)).unwrap();
    }
}
