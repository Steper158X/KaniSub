//! Writes the sound of a file as 32-bit floats: `probe <file> <out> [track]`.
//! tools/bench/compare_audio.py puts that beside what ffmpeg decodes.
use std::io::Write;

use kanisub_media::Sound;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let sound = Sound::open(args[1].as_ref(), args.get(3).and_then(|t| t.parse().ok())).unwrap();
    let mut out = std::io::BufWriter::new(std::fs::File::create(&args[2]).unwrap());
    let mut reader = sound.reader().unwrap();
    let mut buffer = vec![0.0; 65536 * sound.channels()];
    let claimed = sound.length();
    let mut at = 0;
    let end = loop {
        let end = reader.read(at, &mut buffer);
        let count = end.map_or(65536, |end| (end - at).clamp(0, 65536)) as usize * sound.channels();
        buffer[..count].iter().for_each(|s| out.write_all(&s.to_le_bytes()).unwrap());
        if let Some(end) = end {
            break end;
        }
        at += 65536;
    };
    println!("{} {} {} {end} {claimed}", sound.track().codec, sound.rate(), sound.channels());
}
