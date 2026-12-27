//! How far lines reach, against the picture itself.
#![cfg(not(target_arch = "wasm32"))]

mod common;

use std::sync::Arc;

use kanisub_core::attachment::Font;
use kanisub_core::document::{Document, Line, Span};
use kanisub_core::spelling::Speller;
use kanisub_media::subtitles::widths::{Fit, News, Sheet, Widths};
use kanisub_media::subtitles::{Fitted, Libass, Ruler, Stage};

const SIZE: (usize, usize) = (640, 360);
/// The name of the font in `tests/data`.
const FONT: &str = "KaniSub Box";

fn script() -> Document {
    let mut script = common::script();
    script.set_value("Script Info", "PlayResX", Some("640"));
    script.set_value("Script Info", "PlayResY", Some("360"));
    script
}

fn line(text: &str) -> Line {
    Line { style: "Default".into(), text: text.into(), ..Line::default() }
}

fn ruler(script: &Document, fonts: &Arc<Vec<Font>>) -> Ruler {
    let mut ruler = Ruler::new().unwrap_or_else(|e| panic!("{e}. Run tools/libass/fetch.ps1 first."));
    assert!(ruler.set(script, fonts, SIZE));
    ruler
}

#[test]
fn as_far_as_on_the_picture() {
    let script = script();
    let none = Arc::default();
    let mut ruler = ruler(&script, &none);
    let mut stage = Stage::new(Box::new(Libass::new().unwrap()));
    for text in
        ["short", "{\\an1}left", "{\\an9\\fs20}right\\Ntwo rows", "one two three four five six seven eight nine ten"]
    {
        let line = line(text);
        let reach = ruler.reach(&line).unwrap();
        assert!(!reach.is_outside(), "{text}");
        let mut drawn = script.clone();
        // Only the letters are drawn.
        drawn.insert(
            0,
            [(Span { start: 0, end: 1000 }, Line { text: format!("{{\\bord0\\shad0}}{text}").into(), ..line })],
        );
        stage.set_script(drawn);
        let layer = stage.draw(500, SIZE);
        let seen = |column: &usize| {
            let mut rows = layer.pixels.chunks_exact(layer.width * 4);
            rows.any(|row| row[column * 4 + 3] >= 64)
        };
        let first = layer.x + (0..layer.width).find(seen).unwrap();
        let last = layer.x + (0..layer.width).rfind(seen).unwrap() + 1;
        let (left, right) = (reach.left * 640.0, reach.right * 640.0);
        assert!((left - first as f64).abs() <= 1.5, "{text}: {left} and {first}");
        assert!((right - last as f64).abs() <= 1.5, "{text}: {right} and {last}");
    }
    // Nothing of it was new.
    assert!(!ruler.set(&script, &none, SIZE));
}

#[test]
fn only_what_cannot_be_broken_is_outside() {
    let mut script = script();
    let mut style = script.styles().remove(0);
    style.size = 24.0;
    script.set_style(0, &style);
    let mut ruler = ruler(&script, &Arc::default());
    let long = "เมื่อวานนี้ฉันไปเดินเล่นที่ตลาดกับเพื่อนแล้วเจอร้านขายขนมที่อร่อยมาก".repeat(2);
    let reach = ruler.reach(&line(&long)).unwrap();
    assert!(reach.left < -0.1 && reach.right > 1.1, "{reach:?}");
    // The same row at one side leaves the picture at the other.
    let reach = ruler.reach(&line(&format!("{{\\an1}}{long}"))).unwrap();
    assert!(reach.left > 0.0 && reach.right > 1.3, "{reach:?}");
    let spaced = long.replace("ที่", " ที่");
    assert!(!ruler.reach(&line(&spaced)).unwrap().is_outside());
    assert!(ruler.reach(&line(&format!("{{\\q2}}{spaced}"))).unwrap().is_outside());
    // Signs, and what does not show.
    assert_eq!(ruler.reach(&line(&format!("{{\\pos(320,100)}}{long}"))), None);
    assert_eq!(ruler.reach(&line("{\\alpha&HFF&\\3a&HFF&}gone")), None);
    // The style, and the resolution.
    style.size = 8.0;
    script.set_style(0, &style);
    assert!(ruler.set(&script, &Arc::default(), SIZE));
    assert!(!ruler.reach(&line(&long)).unwrap().is_outside());
    script.set_value("Script Info", "PlayResX", Some("160"));
    script.set_value("Script Info", "PlayResY", Some("90"));
    assert!(ruler.set(&script, &Arc::default(), SIZE));
    assert!(ruler.reach(&line(&long)).unwrap().is_outside());
}

#[test]
fn a_font_that_is_not_here_is_not_judged() {
    let script = script();
    let mut ruler = ruler(&script, &Arc::default());
    let text = line(&format!("{{\\fn{FONT}}}{}", "a".repeat(200)));
    assert_eq!(ruler.reach(&text), None);
    let font = Font { name: "box.ttf".into(), data: Arc::new(include_bytes!("data/box.ttf").to_vec()) };
    assert!(ruler.set(&script, &Arc::new(vec![font]), SIZE));
    assert!(ruler.reach(&text).unwrap().is_outside());
}

#[test]
fn a_line_is_broken_so_that_it_fits() {
    let mut script = script();
    let mut style = script.styles().remove(0);
    // Letters of Noto Sans are smaller at the same size.
    let [size, large, small] = if cfg!(windows) { [30, 44, 20] } else { [35, 51, 23] };
    style.size = f64::from(size);
    script.set_style(0, &style);
    let mut ruler = ruler(&script, &Arc::default());
    let speller = Speller::default();
    let mut fit = |text: &str| ruler.fit(&line(text), &speller);
    assert_eq!(fit("สั้นๆ"), Fitted::AsItWas);
    assert_eq!(fit(&"W".repeat(200)), Fitted::Impossible);
    let long = "เมื่อวานนี้ฉันไปซื้อขนมที่ตลาดกับเพื่อนแล้วเจอร้านขายของเล่นที่เคยไปตอนเด็กๆ";
    let Fitted::Broken(text, 2) = fit(long) else { panic!("{:?}", fit(long)) };
    assert_eq!(text.replace("\\N", ""), long);
    // Tags change how wide a part is, not what is kept.
    let long = format!(
        "{{\\fs{large}\\k20}}เมื่อวานนี้ฉันไปซื้อขนม{{\\fs{small}\\c&HFF&}}ที่ตลาดกับเพื่อน{{\\r}}แล้วเจอร้านขายของเล่นที่เคยไปตอนเด็กๆ"
    );
    let long = long.as_str();
    let Fitted::Broken(text, 2) = fit(long) else { panic!("{:?}", fit(long)) };
    assert_eq!(text.replace("\\N", ""), long);
    let Fitted::Broken(_, rows) = fit(&long.repeat(3)) else { panic!() };
    assert!((5..=7).contains(&rows), "{rows}");
}

/// What the thread tells until every line has its answer.
fn wait(news: &std::sync::mpsc::Receiver<News>) {
    while !matches!(news.recv_timeout(std::time::Duration::from_secs(20)).unwrap(), News::Over) {}
}

#[test]
fn a_thread_goes_through_the_script() {
    let mut script = script();
    let long = "เมื่อวานนี้ฉันไปซื้อขนมที่ตลาดกับเพื่อน".repeat(5);
    let texts = ["short".to_owned(), long.clone(), format!("{{\\pos(1,1)}}{long}")];
    script.insert(0, (0..999).map(|n| (Span { start: 0, end: 1000 }, line(&texts[n % 3]))));
    let (tell, news) = std::sync::mpsc::channel();
    let widths = Widths::start(move |one| drop(tell.send(one)));
    let sheet =
        |script: &Document, size, is_plain| Sheet { script: script.clone(), fonts: Arc::default(), size, is_plain };
    assert_eq!(widths.answer(&line("short")), None);
    widths.set(sheet(&script, SIZE, false));
    wait(&news);
    let answers = |script: &Document| script.iter().take(3).map(|(_, line)| widths.answer(line)).collect::<Vec<_>>();
    assert_eq!(answers(&script), [Some(false), Some(true), Some(false)]);
    assert_eq!(widths.left(), 0);
    // Only the line that changed.
    script.update(0, |line| line.text = format!("x{long}").into());
    widths.set(sheet(&script, SIZE, false));
    wait(&news);
    assert_eq!(answers(&script), [Some(true), Some(true), Some(false)]);

    let fit = |rows: Option<Vec<std::ops::Range<usize>>>| {
        let (tell, fitted) = std::sync::mpsc::channel();
        let done = Box::new(move |found| drop(tell.send(found)));
        let (speller, stop) = (Arc::default(), Arc::default());
        widths.fit(Fit { sheet: sheet(&script, SIZE, false), rows, speller, stop, done });
        fitted.recv().unwrap()
    };
    let one = fit(Some(vec![0..1, 2..4]));
    assert!(matches!(&one[..], [(0, Fitted::Broken(..))]), "{one:?}");
    assert_eq!(fit(None).len(), 334);

    // The letters of players are smaller than those of the style.
    let short = "เมื่อวานนี้ฉันไปซื้อขนมที่ตลาดกับเพื่อน";
    script.update(0, |line| line.text = short.into());
    widths.set(sheet(&script, SIZE, false));
    wait(&news);
    assert_eq!(answers(&script)[0], Some(true));
    widths.set(sheet(&script, SIZE, true));
    wait(&news);
    assert_eq!(answers(&script)[..2], [Some(false), Some(true)]);

    // It waits while something else needs the machine, but not with a line
    // that somebody sees.
    widths.rest(true);
    widths.set(sheet(&script, SIZE, false));
    widths.see(script.line(0).unwrap());
    assert!(matches!(news.recv_timeout(std::time::Duration::from_secs(20)), Ok(News::Found)));
    std::thread::sleep(std::time::Duration::from_millis(400));
    assert_eq!(answers(&script), [Some(true), None, None]);
    widths.rest(false);
    wait(&news);
    assert_eq!(answers(&script), [Some(true), Some(true), Some(false)]);
}

#[test]
fn a_script_that_is_only_passed_through_is_not_measured() {
    let mut script = script();
    script.insert(0, [(Span { start: 0, end: 1000 }, line("short"))]);
    let (tell, news) = std::sync::mpsc::channel();
    let widths = Widths::start(move |one| drop(tell.send(one)));
    widths.leave(true);
    widths.set(Sheet { script: script.clone(), fonts: Arc::default(), size: SIZE, is_plain: false });
    for _ in 0..4 {
        widths.leave(false);
        widths.see(&line("short"));
        std::thread::sleep(std::time::Duration::from_millis(40));
        widths.leave(true);
    }
    std::thread::sleep(std::time::Duration::from_millis(400));
    assert_eq!(widths.answer(&line("short")), None);
    // Who stays gets it.
    widths.leave(false);
    wait(&news);
    assert_eq!(widths.answer(&line("short")), Some(false));
}
