//! Checks a video against what `ffprobe` and `ffmpeg` say of it:
//! `frames <card|processor> <video> <reference>`. `tools/bench/compare_video.py`
//! makes the files and calls this.
//!
//! A line of the reference is the time of a picture in ticks, whether it is a
//! key, and the Adler-32 of its pixels as `ffmpeg -f framecrc` writes it.

use std::path::Path;
use std::process::ExitCode;
use std::sync::{Arc, mpsc};
use std::time::Duration;

use kanisub_media::ffmpeg;
use kanisub_media::video::convert::{Channel, Image};
use kanisub_media::video::{Pictures, Still, Tellers, Video, Want, index::Index, scan};

struct Adler(u32, u32);

impl Adler {
    fn add(&mut self, bytes: &[u8]) {
        for bytes in bytes.chunks(2048) {
            for &byte in bytes {
                self.0 += u32::from(byte);
                self.1 += self.0;
            }
            (self.0, self.1) = (self.0 % 65521, self.1 % 65521);
        }
    }
}

/// The channels one after the other, as planar formats have them.
fn sum(still: &Still) -> u32 {
    let (image, _) = still.image().expect("known pixels");
    let mut sum = Adler(0, 0);
    let mut add = |channel: Channel, width: usize, height: usize| {
        for y in 0..height {
            sum.add(&row(&image, channel, y, width));
        }
    };
    add(image.channels.0, image.width, image.height);
    for channel in image.channels.1.into_iter().flatten() {
        add(channel, image.width.div_ceil(1 << image.narrow.0), image.height.div_ceil(1 << image.narrow.1));
    }
    sum.1 << 16 | sum.0
}

fn row(image: &Image, channel: Channel, y: usize, width: usize) -> Vec<u8> {
    let start = unsafe { image.planes[channel.plane].offset(y as isize * image.strides[channel.plane]) };
    let bytes = |x: usize| unsafe {
        let at = start.add(channel.offset + x * channel.step);
        if channel.depth > 8 {
            (u16::from_le_bytes([*at, *at.add(1)]) >> channel.shift).to_le_bytes()
        } else {
            [*at, 0]
        }
    };
    (0..width).flat_map(|x| bytes(x).into_iter().take(if channel.depth > 8 { 2 } else { 1 })).collect()
}

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [how, video, reference] = &arguments[..] else { panic!("frames <card|processor> <video> <reference>") };
    let reference: Vec<(i64, bool, u32)> = std::fs::read_to_string(reference)
        .unwrap()
        .lines()
        .map(|line| {
            let parts: Vec<&str> = line.split_whitespace().collect();
            (
                parts[0].parse().unwrap(),
                parts[1] == "1",
                u32::from_str_radix(parts[2].trim_start_matches("0x"), 16).unwrap(),
            )
        })
        .collect();
    let mut wrong = Vec::new();
    let hardware = check(Path::new(video), how == "card", &reference, &mut wrong);
    let by = if hardware { "card" } else { "processor" };
    match &wrong[..] {
        [] => {
            println!("ok {by} {}", reference.len());
            ExitCode::SUCCESS
        }
        [first, ..] => {
            println!("WRONG {by} {} times: {first}", wrong.len());
            ExitCode::FAILURE
        }
    }
}

fn check(path: &Path, hardware: bool, reference: &[(i64, bool, u32)], wrong: &mut Vec<String>) -> bool {
    let ffmpeg = ffmpeg::get().unwrap();
    // From front to back.
    let (mut pictures, first, info) = Pictures::open(ffmpeg, path, hardware).unwrap();
    let mut all = vec![(first.time, sum(&first))];
    while let Some(still) = pictures.next(i64::MIN).unwrap() {
        all.push((still.time, sum(&still)));
    }
    if all.len() != reference.len() {
        wrong.push(format!("{} pictures, not {}", all.len(), reference.len()));
    }
    for (number, (found, wanted)) in all.iter().zip(reference).enumerate() {
        if found.0 != wanted.0 || found.1 != wanted.2 {
            wrong.push(format!("picture {number} is {found:x?}, not {wanted:x?}"));
        }
    }
    // The index.
    let mut index = None;
    scan(ffmpeg, path, info.first, |found| {
        index = Some(found);
        true
    })
    .unwrap();
    let index: Index = index.unwrap();
    let times: Vec<i64> = reference.iter().map(|r| r.0).collect();
    if index.times != times {
        let at = index.times.iter().zip(&times).position(|(a, b)| a != b);
        wrong.push(format!("index: {} times, not {}, first other one {at:?}", index.times.len(), times.len()));
    }
    let keys: Vec<i32> = (0..).zip(reference).filter(|(_, r)| r.1).map(|(number, _)| number).collect();
    if index.keyframes() != keys {
        wrong.push(format!("keys {:?}, not {keys:?}", index.keyframes()));
    }
    // Any picture by its number and by its time, as the app asks for them.
    let (tell, told) = mpsc::channel();
    let (tell_index, told_index) = mpsc::channel();
    let tellers = Tellers {
        picture: Box::new(move |shown| {
            let _ = tell.send((shown.ticks, crc(&shown.pixels)));
        }),
        index: Box::new(move |index: Arc<Index>| {
            let _ = tell_index.send(index.whole);
        }),
        lacking: Box::new(|_| {}),
    };
    let video = Video::open(path, hardware, None, tellers).unwrap();
    let get = |want: Want, ticks: i64| {
        video.want(want);
        loop {
            match told.recv_timeout(Duration::from_secs(5)) {
                Ok((found, sum)) if found == ticks => return Some(sum),
                Ok(_) => {}
                Err(_) => return None,
            }
        }
    };
    let mut seen = std::collections::HashMap::new();
    let Some(sum) = get(Want::At(0), times[0]) else {
        wrong.push("the first picture never came".into());
        return info.hardware;
    };
    seen.insert(times[0], sum);
    let mut look = |want: Want, number: usize, how: &str, wrong: &mut Vec<String>| {
        // Waiting for each of many that never come takes minutes.
        if wrong.len() > 3 {
            return;
        }
        let before = seen.get(&times[number]).copied();
        let current = LAST.with(|last| last.replace(times[number]));
        if current == times[number] {
            return;
        }
        match (get(want, times[number]), before) {
            (None, _) => wrong.push(format!("{how}: {want:?}, picture {number}, never came")),
            (Some(sum), None) => {
                seen.insert(times[number], sum);
            }
            (Some(sum), Some(before)) if sum != before => {
                wrong.push(format!("{how}: picture {number} is another one the second time"));
            }
            _ => {}
        }
    };
    LAST.with(|last| last.set(times[0]));
    // Before the index is there, by time.
    let ms = |number: usize| info.milliseconds(times[number]);
    look(Want::At(ms(times.len() / 2)), times.len() / 2, "early", wrong);
    while told_index.recv_timeout(Duration::from_secs(10)) == Ok(false) {}
    for number in 0..times.len() {
        look(Want::Number(number as u32), number, "forwards", wrong);
    }
    for number in (0..times.len()).rev() {
        look(Want::At(ms(number)), number, "backwards", wrong);
    }
    let mut at = 7;
    for _ in 0..150 {
        at = (at * 7919 + 104_729) % (times.len() * 10);
        let number = at / 10;
        let next = times.get(number + 1).map_or(ms(number), |_| ms(number + 1) - 1);
        look(Want::At(next.max(ms(number))), number, "anywhere", wrong);
    }
    info.hardware
}

thread_local! {
    /// Asking for the picture that is shown brings none.
    static LAST: std::cell::Cell<i64> = const { std::cell::Cell::new(0) };
}

/// Any sum will do to tell pictures apart.
fn crc(pixels: &[u8]) -> u64 {
    pixels
        .as_chunks::<8>()
        .0
        .iter()
        .fold(0, |sum, &eight| (sum ^ u64::from_le_bytes(eight)).wrapping_mul(0x9E37_79B9_7F4A_7C15).rotate_left(29))
}
