//! What the tests of whole files share. The files are made by `data/make.py`.
#![allow(dead_code)]

use std::f64::consts::TAU;
use std::path::PathBuf;

use kanisub_core::ass;
use kanisub_core::document::Document;
use kanisub_media::Sound;

/// Whose files are on the computers KaniSub is tested on.
pub const INSTALLED: &[&str] = if cfg!(windows) {
    &["Tahoma", "Arial", "Wingdings", "Leelawadee UI", "MS Gothic"]
} else {
    &["Noto Sans", "DejaVu Sans", "Noto Looped Thai", "Liberation Serif", "Noto Sans Symbols"]
};

/// The template without its lines, in a font that is installed.
pub fn script() -> Document {
    let mut script = ass::template();
    for (at, mut style) in script.styles().into_iter().enumerate() {
        style.font = INSTALLED[0].into();
        script.set_style(at, &style);
    }
    script.remove(0..script.len());
    script
}

pub fn data(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/data").join(name)
}

pub fn open(name: &str) -> Sound {
    Sound::open(&data(name), None).unwrap_or_else(|e| panic!("{name}: {e}. Run tools/ffmpeg/fetch.ps1 first."))
}

/// The left channel of what the files were made from.
pub fn signal(seconds: f64) -> f32 {
    if !(0.0..4.0).contains(&seconds) {
        return 0.0;
    }
    let loud = if (seconds * 5.0) as i64 % 2 == 0 { 0.07 } else { 0.03 };
    let sound = |k: f64| (TAU * (150.0 + 237.77 * k + 3.1 * k * k) * seconds).sin();
    (loud * (0..12).map(|k| sound(f64::from(k))).sum::<f64>()) as f32
}

/// The first channel of a whole sound, read once from front to back as the
/// app does it, so that afterwards any part can be read exactly.
pub fn whole(sound: &Sound) -> Vec<f32> {
    let channels = sound.channels();
    let mut reader = sound.reader().unwrap();
    let (mut all, mut buffer) = (Vec::new(), vec![0.0; 4096 * channels]);
    let end = loop {
        let end = reader.read((all.len() / channels) as i64, &mut buffer);
        all.extend_from_slice(&buffer);
        if let Some(end) = end {
            break end;
        }
    };
    if !sound.exact() {
        sound.learn(reader.index(), end);
    }
    assert_eq!(sound.length(), end);
    all.truncate(end as usize * channels);
    all
}

pub fn first_channel(all: &[f32], channels: usize) -> Vec<f32> {
    all.iter().step_by(channels).copied().collect()
}

/// By how many samples the signal in `heard` is late, compared around
/// `at` seconds of the signal, which should be `late` seconds into it.
pub fn shift(heard: &[f32], rate: u32, at: f64, late: f64) -> i64 {
    let rate = f64::from(rate);
    let count = (rate * 0.17) as i64;
    let from = ((at + late) * rate).round() as i64;
    let wanted: Vec<f32> = (0..count).map(|i| signal((from + i) as f64 / rate - late)).collect();
    let score = |by: i64| -> f32 {
        let start = (from + by).max(0) as usize;
        // By how loud it is, or a shift into a louder part would win.
        heard.get(start..start + wanted.len()).map_or(0.0, |part| {
            let alike: f32 = part.iter().zip(&wanted).map(|(a, b)| a * b).sum();
            alike / part.iter().map(|s| s * s).sum::<f32>().max(1e-6).sqrt()
        })
    };
    (-1500..=1500).max_by(|&a, &b| score(a).total_cmp(&score(b))).unwrap()
}
