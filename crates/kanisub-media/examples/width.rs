//! Whether the lines told to be wider than the picture are those that are,
//! in a release build: `width` makes lines and draws each on the picture as
//! the program does. A line is moved to both sides there with `\pos`, so that
//! nothing in this looks at it as the check does. `width time` measures the
//! check instead.
use std::sync::Arc;
use std::time::Instant;

use kanisub_core::ass;
use kanisub_core::document::{Document, Line, Span};
use kanisub_core::style::Style;
use kanisub_core::width::{margins, style_of};
use kanisub_media::subtitles::{Libass, Ruler, Stage};

const THAI: &str =
    "เมื่อวานนี้ฉันไปเดินเล่นที่ตลาดกับเพื่อนแล้วเจอร้านขายขนมที่อร่อยมากจนต้องกลับไปซื้ออีกครั้งก่อนกลับบ้านเพราะแม่ฝากซื้อไปให้น้องที่รออยู่";
const SPACED: &str = "เมื่อวานนี้ฉันไปเดินเล่นที่ตลาด กับเพื่อนแล้วเจอร้านขายขนม ที่อร่อยมากจนต้องกลับไปซื้ออีกครั้ง ก่อนกลับบ้านเพราะแม่ฝากซื้อ";
const LATIN: &str =
    "Yesterday I went for a walk to the market with a friend and we found a shop that sells very good sweets there";
const JOINED: &str =
    "Donaudampfschifffahrtselektrizitätenhauptbetriebswerkbauunterbeamtengesellschaftsvorsitzenderinnen";

fn styles() -> Vec<Style> {
    let of =
        |name: &str, font: &str, size: f64| Style { name: name.into(), font: font.into(), size, ..Style::default() };
    vec![
        of("Default", "Tahoma", 60.0),
        Style { alignment: 1, margins: [120, 40, 30], ..of("Left", "Tahoma", 60.0) },
        Style { alignment: 9, margins: [40, 120, 30], ..of("Right", "Tahoma", 60.0) },
        Style { bold: true, outline: 6.0, shadow: 5.0, ..of("Bold", "Leelawadee UI", 72.0) },
        Style { italic: true, spacing: 3.0, ..of("Italic", "Arial", 66.0) },
        Style { scale_x: 80.0, border_style: 3, ..of("Narrow", "Tahoma", 60.0) },
        Style { alignment: 5, scale_x: 130.0, ..of("Broad", "Microsoft Sans Serif", 50.0) },
    ]
}

/// The first `count` characters.
fn start(text: &str, count: usize) -> String {
    text.chars().take(count).collect()
}

fn script(size: (i32, i32), wrap: &str, layout: bool) -> Document {
    let mut script = ass::template();
    script.remove(0..script.len());
    let mut set = |key, value: &str| script.set_value("Script Info", key, Some(value));
    set("PlayResX", &size.0.to_string());
    set("PlayResY", &size.1.to_string());
    set("WrapStyle", wrap);
    if layout {
        set("LayoutResX", "1920");
        set("LayoutResY", "1080");
    }
    for (index, mut style) in styles().into_iter().enumerate() {
        let part = f64::from(size.1) / 1080.0;
        style.size = (style.size * part).round();
        style.margins = style.margins.map(|margin| (f64::from(margin) * part) as i32);
        script.set_style(index, &style);
    }
    script
}

fn lines() -> Vec<Line> {
    let mut lines = Vec::new();
    let styles = styles();
    for style in &styles {
        for text in [THAI, SPACED, LATIN, JOINED] {
            let all = text.chars().count();
            for count in (8..=all).step_by(4) {
                let part = start(text, count);
                let half = part.char_indices().nth(count / 2).unwrap().0;
                for text in [
                    part.clone(),
                    format!("{{\\fs52\\b1}}{part}{{\\b0}}"),
                    format!("{{\\fnTahoma}}{}{{\\i1\\fscx120}}{}", &part[..half], &part[half..]),
                    format!("{}\\N{}", &part[..half], &part[half..]),
                    format!("{{\\q2\\blur3}}{part}"),
                    format!("{{\\fad(200,200)\\k20}}{}{{\\kf30}}{}", &part[..half], &part[half..]),
                ] {
                    lines.push(Line { style: style.name.as_str().into(), text: text.into(), ..Line::default() });
                }
                lines.push(Line {
                    style: style.name.as_str().into(),
                    margins: [200, 10, 0],
                    text: part.into(),
                    ..Line::default()
                });
            }
        }
    }
    lines
}

/// The first and the last column with letters on the picture. Only they are
/// red.
fn seen(stage: &mut Stage, script: &Document, line: &Line, size: (usize, usize)) -> Option<(i32, i32)> {
    let mut script = script.clone();
    script.insert(0, [(Span { start: 0, end: 10_000 }, line.clone())]);
    stage.set_script(script);
    let layer = stage.draw(5000, size);
    if layer.is_empty() {
        return None;
    }
    let mut found: Option<(i32, i32)> = None;
    for row in layer.pixels.chunks_exact(layer.width * 4) {
        let red = |pixel: &[u8]| pixel[0] >= 64;
        let at = |place: usize| (layer.x + place) as i32;
        let pixels = || row.as_chunks::<4>().0.iter();
        if let Some(first) = pixels().position(|pixel| red(pixel)) {
            let last = pixels().rposition(|pixel| red(pixel)).unwrap_or(first);
            let (left, right) = found.unwrap_or((i32::MAX, 0));
            found = Some((left.min(at(first)), right.max(at(last) + 1)));
        }
    }
    found
}

fn main() {
    let new_ruler = || Ruler::new().unwrap_or_else(|e| panic!("{e}"));
    let attached = Arc::default();
    if std::env::args().nth(1).as_deref() == Some("time") {
        let mut ruler = new_ruler();
        let height: usize = std::env::args().nth(2).map_or(1080, |height| height.parse().unwrap());
        ruler.set(&script((1920, 1080), "0", false), &attached, (height * 16 / 9, height));
        let lines = lines();
        for round in 0..3 {
            let start = Instant::now();
            let outside = lines.iter().filter(|line| ruler.reach(line).is_some_and(|reach| reach.is_outside())).count();
            let each = start.elapsed().as_secs_f64() * 1e6 / lines.len() as f64;
            println!("round {round}: {} lines, {outside} too wide, {each:.0} us each", lines.len());
        }
        return;
    }
    let cases = [
        ((1920, 1080), (1920, 1080), "0", false),
        ((640, 360), (1280, 720), "2", false),
        ((384, 288), (1920, 1080), "0", false),
        ((1280, 720), (1440, 1080), "0", true),
    ];
    let threads = cases.map(|(play, size, wrap, layout)| {
        let attached = Arc::clone(&attached);
        std::thread::spawn(move || {
            let mut ruler = new_ruler();
            let mut stage = Stage::new(Box::new(Libass::new().unwrap()));
            let mut script = script(play, wrap, layout);
            ruler.set(&script, &attached, size);
            // What is not a letter is not red.
            let styles = script.styles();
            for (index, style) in styles.iter().enumerate() {
                script.set_style(index, &Style { primary: kanisub_core::Colour(0xFF), ..style.clone() });
            }
            let (mut wide, mut wrong, mut missed, mut most) = (0, 0, 0, 0.0_f64);
            let lines = lines();
            for line in &lines {
                let style = style_of(&styles, &line.style).unwrap();
                let [left, right] = margins(line, style);
                let anchor = match style.alignment % 3 {
                    1 => left,
                    2 => (left + play.0 - right) / 2,
                    _ => play.0 - right,
                };
                // Where no row is above or below the picture.
                let height = match style.alignment {
                    1..=3 => play.1,
                    4..=6 => play.1 / 2,
                    _ => 0,
                };
                // Far to the right, to see where it begins, and the reverse.
                let moved = |by: i32| {
                    let mut line = line.clone();
                    line.text = format!("{{\\an{}\\pos({},{})}}{}", style.alignment, anchor + by, height, line.text).into();
                    line
                };
                let part = f64::from(play.0) / size.0 as f64;
                let mut find = |left: bool| {
                    // As little as shows the end that is looked for.
                    for step in 0..24 {
                        let by = play.0 / 4 * step * if left { 1 } else { -1 };
                        let found = seen(&mut stage, &script, &moved(by), size);
                        let Some((first, last)) = found else { continue };
                        // A gap at the side may be one between two words.
                        let gap = size.0 as i32 / 20;
                        let shown = if left { first > gap } else { last < size.0 as i32 - gap };
                        if shown {
                            return Some(f64::from(if left { first } else { last }) - f64::from(by) / part);
                        }
                    }
                    None
                };
                let (Some(first), Some(last)) = (find(true), find(false)) else {
                    println!("not found: {} {}", line.style, line.text);
                    continue;
                };
                let edge = size.0 as f64 * 0.001;
                let truly = first < -edge || last > size.0 as f64 + edge;
                let Some(reach) = ruler.reach(line) else {
                    println!("not judged: {} {}", line.style, line.text);
                    continue;
                };
                let off = (reach.left * size.0 as f64 - first).abs().max((reach.right * size.0 as f64 - last).abs());
                if off > 2.0 {
                    println!("{off:.0} pixels off: {first} {last} {reach:?} {} {}", line.style, line.text);
                }
                most = most.max(off);
                let told = reach.is_outside();
                wide += usize::from(truly);
                if told != truly {
                    if told { wrong += 1 } else { missed += 1 }
                    println!("{told} instead of {truly}: {first} {last} {reach:?} {} {}", line.style, line.text);
                }
            }
            format!("{play:?} on {size:?}, wrap {wrap}: {} lines, {wide} too wide, {wrong} wrong warnings, {missed} missed, at most {most:.1} pixels off", lines.len())
        })
    });
    for thread in threads {
        println!("{}", thread.join().unwrap());
    }
}
