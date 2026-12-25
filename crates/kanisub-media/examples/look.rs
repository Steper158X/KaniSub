//! How quickly a video opens and goes from place to place, in a release
//! build: `look <card|processor> <video>`, or with a time in milliseconds and
//! a file, writes that picture as rows of red, green, blue and 255.
use std::sync::mpsc;
use std::time::{Duration, Instant};

use kanisub_media::video::{Tellers, Video, Want};

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let start = Instant::now();
    let (tell, told) = mpsc::channel();
    let (tell_index, told_index) = mpsc::channel();
    let tellers = Tellers {
        picture: Box::new(move |shown| {
            let _ = tell.send(shown);
        }),
        index: Box::new(move |index| {
            let _ = tell_index.send((index.whole, start.elapsed()));
        }),
        lacking: Box::new(|_| {}),
    };
    let video = match Video::open(arguments[1].as_ref(), arguments[0] == "card", None, tellers) {
        Ok(video) => video,
        Err(error) => return println!("cannot be opened: {error}"),
    };
    let opened = start.elapsed();
    let Ok(first) = told.recv_timeout(Duration::from_secs(5)) else { return println!("no picture") };
    let shown = start.elapsed();
    let info = video.info().clone();
    let picture = |ms: i32| {
        let ticks = info.ticks(ms);
        video.want(Want::At(ms));
        let mut last = None;
        while let Ok(shown) = told.recv_timeout(Duration::from_millis(1500)) {
            let index = video.index();
            let right = index.number(ticks).map(|n| index.times[n as usize]);
            let done = right.is_none_or(|right| right == shown.ticks);
            last = Some(shown);
            if done {
                break;
            }
        }
        last
    };
    if let [_, _, ms, out] = &arguments[..] {
        let shown = picture(ms.parse().unwrap()).unwrap_or(first);
        std::fs::write(out, &shown.pixels[..]).unwrap();
        return println!("{} {} {} ms", shown.width, shown.height, shown.milliseconds);
    }
    let index = std::iter::from_fn(|| told_index.recv_timeout(Duration::from_secs(30)).ok()).find(|told| told.0);
    let of = |time: Duration| time.as_secs_f64() * 1000.0;
    println!(
        "{}x{} {} {}: open {:.0} ms, first picture {:.0} ms, index {:.0} ms",
        info.width,
        info.height,
        info.codec,
        if info.hardware { "card" } else { "processor" },
        of(opened),
        of(shown),
        index.map_or(f64::NAN, |(_, at)| of(at)),
    );
    let index = video.index();
    println!("{} pictures, {} keys", index.times.len(), index.keys.len());
    let length = info.milliseconds(*index.times.last().unwrap());
    let measure = |what: &str, places: Vec<i32>| {
        let number = |ms: &i32| index.number(info.ticks(*ms));
        let mut places = places;
        // What is shown already does not come again.
        places.dedup_by_key(|ms| number(ms));
        let mut times: Vec<f64> = places
            .into_iter()
            .map(|ms| {
                std::thread::sleep(Duration::from_millis(60));
                let start = Instant::now();
                picture(ms);
                of(start.elapsed())
            })
            .collect();
        times.sort_by(f64::total_cmp);
        println!("{what}: {:.1} ms, {:.1} to {:.1}", times[times.len() / 2], times[0], times[times.len() - 1]);
    };
    // Prime steps, so that the places in a group differ.
    measure("anywhere", (1..40).map(|i| ((i64::from(i) * 7919 * 7919) % i64::from(length)) as i32).collect());
    let middle = length / 2;
    measure("2.4 s on", (0..25).map(|i| middle + i * 2400 % length).collect());
    measure("2.4 s back", (0..25).map(|i| (middle - i * 2400).max(0)).collect());
    picture(middle);
    measure("next picture", (1..60).map(|i| middle + i * 42).collect());
    measure("picture before", (1..90).map(|i| middle + 2500 - i * 42).collect());
}
