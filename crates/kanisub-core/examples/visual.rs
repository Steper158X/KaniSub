//! Does what tools/bench/compare_visual.py asks: for each case of a JSON file
//! what a hand does with one visual tool, to compare with what Aegisub writes.

use kanisub_core::{
    Selection, ass,
    timecodes::{Framerate, Rounding},
    visual::{Change, Frame, Held, Kind, Mode, Scene, Tool, at},
};
use serde_json::Value;

const KINDS: [(&str, Kind); 7] = [
    ("cross", Kind::Standard),
    ("drag", Kind::Drag),
    ("rotate/z", Kind::RotateZ),
    ("rotate/xy", Kind::RotateXy),
    ("scale", Kind::Scale),
    ("clip", Kind::Clip),
    ("vector_clip", Kind::VectorClip),
];
const MODES: [(&str, Mode); 8] = [
    ("drag", Mode::Drag),
    ("line", Mode::Line),
    ("bicubic", Mode::Bicubic),
    ("convert", Mode::Convert),
    ("insert", Mode::Insert),
    ("remove", Mode::Remove),
    ("freehand", Mode::Freehand),
    ("freehand_smooth", Mode::Smooth),
];

fn number(value: &Value) -> f32 {
    value.as_f64().unwrap() as f32
}

fn main() {
    let path = std::env::args().nth(1).expect("the file of the cases");
    let cases: Vec<Value> = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    for case in cases {
        let text = |name: &str| case[name].as_str().unwrap();
        let mut document = ass::read(&std::fs::read_to_string(text("script")).unwrap()).unwrap().document;
        let mut selection = Selection::at(case["active"].as_u64().unwrap() as usize);
        if case["all"].as_bool().unwrap() {
            let active = selection.active();
            selection = Selection::of(std::iter::once(0..document.len()), active);
        }
        let rate = Framerate::rational(23976, 1000, false).unwrap();
        let number_of = case["frame"].as_i64().unwrap() as i32;
        let pair = |name: &str| at(number(&case[name][0]), number(&case[name][1]));
        let mut frame =
            Frame { start: at(0.0, 0.0), size: pair("shown"), script: pair("res"), panel: pair("shown"), density: 1.0 };
        assert!(rate.time_at(number_of, Rounding::Exact) >= 0);
        let kind = KINDS.iter().find(|(name, _)| *name == text("tool")).unwrap().1;
        let mut tool = Tool::new(kind);
        let mut is_first = true;
        for action in case["actions"].as_array().unwrap() {
            if action[0] == "pan" {
                // As far as crates/kanisub-ui/src/video/zoom.rs lets it go.
                let by = |n: usize, size: f32| number(&action[n]).clamp(-0.9 * size, 0.9 * size);
                frame.start = at(by(1, frame.size.x), by(2, frame.size.y));
                continue;
            }
            let change;
            {
                let scene = Scene { document: &document, selection: &selection, rate: &rate, number: number_of, frame };
                // Between two actions the program looks at the lines again.
                if !tool.is_held() {
                    tool.refresh(&scene);
                }
                if std::mem::take(&mut is_first) && kind == Kind::VectorClip {
                    tool.first_mode();
                }
                let place = || at(number(&action[1]), number(&action[2]));
                let keys = action[3].as_str().unwrap_or_default();
                let held = Held { shift: keys.contains('s'), ctrl: keys.contains('c'), alt: keys.contains('a') };
                change = match action[0].as_str().unwrap() {
                    "press" => {
                        // The pointer comes there before it is pressed.
                        tool.moved(&scene, place(), held);
                        tool.press(&scene, place(), held, false)
                    }
                    "again" => tool.press(&scene, place(), held, true),
                    "move" => tool.moved(&scene, place(), held),
                    "release" => tool.release(&scene, place(), held),
                    "toggle" => tool.toggle_move(&scene),
                    mode => {
                        tool.set_mode(MODES.iter().find(|(name, _)| *name == mode).unwrap().1);
                        Change::default()
                    }
                };
            }
            selection = change.selection.unwrap_or(selection);
            if change.is_done {
                for (row, new) in change.texts {
                    document.update(row, |line| line.text = new);
                }
            }
        }
        std::fs::write(text("ours"), ass::write(&document)).unwrap();
    }
}
