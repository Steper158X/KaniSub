//! How long a whole file takes to decode on one thread, and to start in the
//! middle: `speed <file>...`, in a release build.
use std::time::Instant;

use kanisub_media::Sound;

fn main() {
    for path in std::env::args().skip(1) {
        let start = Instant::now();
        let sound = Sound::open(path.as_ref(), None).unwrap();
        let opened = start.elapsed();
        let mut reader = sound.reader().unwrap();
        let mut buffer = vec![0.0; 65536 * sound.channels()];
        let mut at = 0;
        let end = loop {
            if let Some(end) = reader.read(at, &mut buffer) {
                break end;
            }
            at += 65536;
        };
        let decoded = start.elapsed();
        if !sound.exact() {
            sound.learn(reader.index(), end);
        }
        let mut reader = sound.reader().unwrap();
        let seeks = (0..50).map(|i| {
            let start = Instant::now();
            reader.read(end * (i * 7 % 50) / 50, &mut buffer[..1024 * sound.channels()]);
            start.elapsed()
        });
        let mut seeks: Vec<_> = seeks.collect();
        seeks.sort();
        let of = |e: std::time::Duration| e.as_secs_f64() * 1000.0;
        println!(
            "{path}: open {:.1} ms, decode {:.0} ms, anywhere {:.1} ms, at most {:.1} ms",
            of(opened),
            of(decoded - opened),
            of(seeks[25]),
            of(seeks[49])
        );
    }
}
