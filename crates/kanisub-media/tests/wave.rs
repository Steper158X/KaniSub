//! The waveform and the spectrum, made in the background.

mod common;

use std::sync::Arc;
use std::time::{Duration, Instant};

use common::{data, open, whole};
use kanisub_core::peaks::Peaks;
use kanisub_media::spectrum::{ONE, TILE};
use kanisub_media::{Cache, Made, Sound, Spectrum, Wave};

fn wait_until(what: impl Fn() -> bool) {
    let start = Instant::now();
    while !what() {
        assert!(start.elapsed() < Duration::from_secs(20), "it never happened");
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// The peaks of the sound as they should be.
fn expected(name: &str) -> Peaks {
    let sound = open(name);
    let all = whole(&sound);
    let mono = all.chunks(sound.channels()).map(|s| (s.iter().sum::<f32>() * 32_768.0 / s.len() as f32) as i16);
    Peaks::build(&mono.collect::<Vec<_>>())
}

fn folder(name: &str) -> std::path::PathBuf {
    let folder = std::env::temp_dir().join(format!("kanisub-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    folder
}

#[test]
fn the_waveform_is_that_of_the_sound() {
    for name in ["cbr.mp3", "mono.flac", "aac.mp4", "late.ts", "gap.mka"] {
        let wave = Wave::start(Arc::new(open(name)), None);
        wait_until(|| wave.whole());
        let (made, wanted) = (wave.peaks(), expected(name));
        assert_eq!(made.samples(), wanted.samples(), "{name}");
        assert!(made.finest() == wanted.finest(), "{name}");
        assert_eq!(wave.percent(), 100);
        assert!(wave.has(0..made.samples() as i64));
    }
}

#[test]
fn what_is_showing_comes_first() {
    let sound = Arc::new(Sound::made(Made::Noise, 3 * 3600));
    let wave = Wave::start(sound.clone(), None);
    let there = 9000 * 44_100_i64..9020 * 44_100;
    wave.show(there.start);
    wait_until(|| wave.has(there.clone()));
    assert!(wave.percent() < 60, "{}", wave.percent());
    let columns = wave.peaks().columns(there.start as f64, 441.0, 100);
    assert!(columns.iter().all(|p| p.0 < -10_000 && p.1 > 10_000));
}

#[test]
fn a_kept_waveform_is_there_at_once() {
    let folder = folder("cache");
    let cache = Cache::new(folder.clone());
    for name in ["aac.mp4", "cbr.mp3"] {
        let first = Wave::start(Arc::new(open(name)), Some(cache.clone()));
        wait_until(|| first.whole() && cache.load(&open(name)).is_some());
        let again = Arc::new(open(name));
        let wave = Wave::start(again.clone(), Some(cache.clone()));
        assert!(wave.whole());
        assert!(wave.peaks().finest() == first.peaks().finest());
        assert_eq!(again.length(), first.sound().length());
        // The places are known too, so any part is exact.
        assert!(again.exact());
    }
    // Another track of a file is another sound.
    assert!(cache.load(&Sound::open(&data("two.mkv"), Some(0)).unwrap()).is_none());
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_damaged_file_is_not_used() {
    let folder = folder("damaged");
    let cache = Cache::new(folder.clone());
    let sound = open("cbr.mp3");
    cache.save(&sound, &expected("cbr.mp3")).unwrap();
    let file = std::fs::read_dir(&folder).unwrap().next().unwrap().unwrap().path();
    let all = std::fs::read(&file).unwrap();
    assert!(cache.load(&sound).is_some());
    for length in [0, 5, 30, all.len() / 2, all.len() - 1] {
        std::fs::write(&file, &all[..length]).unwrap();
        assert!(cache.load(&sound).is_none(), "{length} bytes");
    }
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn the_folder_stays_small() {
    let folder = folder("small");
    let sounds = [open("cbr.mp3"), open("vbr.mp3"), open("vorbis.ogg")];
    let peaks = expected("cbr.mp3");
    let cache = Cache::new(folder.clone()).with_limit(25_000);
    for sound in &sounds[..2] {
        cache.save(sound, &peaks).unwrap();
        std::thread::sleep(Duration::from_millis(20));
    }
    // The first one is used again, so the second is the oldest.
    assert!(cache.load(&sounds[0]).is_some());
    std::thread::sleep(Duration::from_millis(20));
    cache.save(&sounds[2], &peaks).unwrap();
    let there = sounds.each_ref().map(|sound| cache.load(sound).is_some());
    assert_eq!(there, [true, false, true]);
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_tone_is_bright_where_it_belongs() {
    let sound = Arc::new(open("vorbis.ogg"));
    let spectrum = Spectrum::new(sound.clone());
    wait_until(|| spectrum.tiles(441.0, 0..3, 1).iter().all(Option::is_some));
    let tiles = spectrum.tiles(441.0, 0..3, 1);
    assert_eq!(spectrum.bins(), 512);
    let tile = tiles[1].as_ref().unwrap();
    let pixel = tile.pixel(TILE / 2);
    // The chords go from 150 to 3140 Hz, a bin is 43 Hz.
    let loudest = |bins: std::ops::Range<usize>| f32::from(*pixel[bins].iter().max().unwrap()) / ONE;
    assert!(loudest(3..73) > 0.3, "{}", loudest(3..73));
    assert!(loudest(120..512) < 0.1, "{}", loudest(120..512));
    // Beside what was asked for, too.
    wait_until(|| spectrum.kept(441.0, 3).is_some());
}
