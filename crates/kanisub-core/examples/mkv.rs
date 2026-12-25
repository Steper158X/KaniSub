//! Lists the subtitles of a Matroska file, or takes one track out of it:
//!     cargo run --release -p kanisub-core --example mkv film.mkv [number out.ass]
//! `tools/bench/compare_mkv.py` holds what comes out against FFmpeg's.

use std::{env, error::Error, fs, time::Instant};

use kanisub_core::matroska;

fn main() -> Result<(), Box<dyn Error>> {
    let given: Vec<String> = env::args().skip(1).collect();
    let file = || fs::File::open(&given[0]);
    let tracks = matroska::tracks(file()?).map_err(|e| format!("{e:?}"))?;
    let [_, number, out] = given.as_slice() else {
        for t in tracks {
            println!("{}\t{:?}\t{}\t{}\t{}", t.number, t.format, t.codec, t.language, t.name);
        }
        return Ok(());
    };
    let track = tracks.iter().find(|t| t.number.to_string() == *number).ok_or("no such track")?;
    let began = Instant::now();
    let taken = track.take(file()?, |_| true).map_err(|e| format!("{e:?}"))?;
    println!("{} lines in {:.0?}, cut: {}", taken.loaded.document.len(), began.elapsed(), taken.is_cut);
    fs::write(out, track.format.ok_or("not text")?.write(&taken.loaded.document))?;
    Ok(())
}
