//! How long the waveform of a whole file takes: `load <file> [folder]`, the
//! folder being where to keep it. In a release build.
use std::sync::Arc;
use std::time::{Duration, Instant};

use kanisub_media::{Cache, Sound, Wave};

fn main() {
    env_logger::init();
    let args: Vec<String> = std::env::args().collect();
    let start = Instant::now();
    let sound = Arc::new(Sound::open(args[1].as_ref(), None).unwrap());
    let opened = start.elapsed();
    let wave = Wave::start(sound.clone(), args.get(2).map(|folder| Cache::new(folder.into())));
    while !wave.has(0..i64::from(sound.rate()) * 10) {
        std::thread::sleep(Duration::from_millis(1));
    }
    let first = start.elapsed();
    while !wave.whole() {
        std::thread::sleep(Duration::from_millis(1));
    }
    println!("{}: open {opened:.1?}, first {first:.1?}, whole {:.1?}", args[1], start.elapsed());
}
