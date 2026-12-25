//! How quickly an edit shows on the picture, in a release build:
//! `draw [lines]` types into the line on a 1080p picture of a script this
//! long and prints how long each letter takes from the document to the layer.
//! `draw <script> <milliseconds> <width> <height> <file> [video.mkv]` writes
//! the subtitles over grey as rows of red, green, blue and 255, with the
//! fonts attached to the video.
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use kanisub_core::ass;
use kanisub_core::attachment::Font;
use kanisub_core::document::{Line, Span};
use kanisub_core::matroska;
use kanisub_media::subtitles::{Libass, Stage};
use kanisub_media::video::{Blank, Tellers, Video, Want};

fn main() {
    env_logger::init();
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    if let [script, ms, width, height, out, video @ ..] = &arguments[..] {
        let mut stage = Stage::new(Box::new(Libass::new().unwrap()));
        stage.set_script(ass::read(&std::fs::read_to_string(script).unwrap()).unwrap().document);
        if let [video] = video {
            let file = || std::fs::File::open(video).unwrap();
            let found = matroska::attachments(file(), || true).unwrap().files;
            let fonts = found.iter().filter(|found| found.is_font());
            let fonts = fonts.map(|font| Font { name: font.name.clone(), data: Arc::new(font.read(file()).unwrap()) });
            stage.set_fonts(Arc::new(fonts.collect()));
        }
        let size = (width.parse().unwrap(), height.parse().unwrap());
        let mut pixels = [128, 128, 128, 255].repeat(size.0 * size.1);
        stage.draw(ms.parse().unwrap(), size).over(&mut pixels, size.0);
        return std::fs::write(out, pixels).unwrap();
    }
    let count: usize = arguments.first().map_or(100_000, |count| count.parse().unwrap());
    let mut script = ass::template();
    script.remove(0..script.len());
    script.set_value("Script Info", "PlayResX", Some("1920"));
    script.set_value("Script Info", "PlayResY", Some("1080"));
    let line = |row: usize| {
        let start = row as i32 * 2000;
        let text = format!("บรรทัดที่ {row} ของบทพูดที่มีความยาวพอสมควร\\Nand a second row of it");
        (Span { start, end: start + 1900 }, Line { style: "Default".into(), text: text.into(), ..Line::default() })
    };
    script.insert(0, (0..count).map(line));
    let (tell, told) = mpsc::channel();
    let (tell_lacking, lacking) = mpsc::channel();
    let tellers = Tellers {
        picture: Box::new(move |shown| drop(tell.send((Instant::now(), shown)))),
        index: Box::new(|_| {}),
        lacking: Box::new(move |lacking| drop(tell_lacking.send((Instant::now(), lacking)))),
    };
    let start = Instant::now();
    let blank =
        Blank { width: 1920, height: 1080, rate: (24, 1), count: 10_000_000, colour: [47, 163, 254], squares: false };
    let video = Video::blank(blank, tellers);
    let row = count / 2;
    video.set_script(script.clone());
    video.want(Want::At(row as i32 * 2000 + 500));
    let wait = Duration::from_secs(20);
    while told.recv_timeout(wait).unwrap().1.subtitles.is_empty() {}
    println!("first subtitles after {:.1} ms", start.elapsed().as_secs_f64() * 1000.0);
    let (at, found) = lacking.recv_timeout(wait).unwrap();
    println!("fonts looked for after {:.1} ms: {found:?}", (at - start).as_secs_f64() * 1000.0);
    let mut times: Vec<f64> = "พิมพ์ข้อความใหม่ลงในบรรทัดนี้ทีละตัวอักษร and then some English too, letter by letter"
        .chars()
        .map(|letter| {
            std::thread::sleep(Duration::from_millis(15));
            script.update(row, |line| line.text = format!("{}{letter}", line.text).into());
            let start = Instant::now();
            video.set_script(script.clone());
            // A blank at the end shows nothing new.
            told.recv_timeout(Duration::from_millis(100)).map_or(0.0, |(at, _)| (at - start).as_secs_f64() * 1000.0)
        })
        .filter(|&time| time > 0.0)
        .collect();
    times.sort_by(f64::total_cmp);
    println!(
        "{} edits of {count} lines: {:.2} ms, {:.2} to {:.2}",
        times.len(),
        times[times.len() / 2],
        times[0],
        times[times.len() - 1]
    );
}
