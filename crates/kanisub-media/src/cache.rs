//! Waveforms of sounds that were open before, kept on disk so that they are
//! there at once the next time.

use std::fs::{self, File};
use std::io::{self, BufWriter, Read, Write};
use std::path::PathBuf;
use std::time::SystemTime;

use kanisub_core::peaks::{Peak, Peaks};

use crate::Sound;
use crate::sound::Mark;

/// Changes with what a file holds, or with how sound is decoded.
const VERSION: &[u8; 8] = b"KSPEAKS1";
/// All files together are smaller than this; the ones used longest ago go.
const LIMIT: u64 = 500 * 1024 * 1024;

/// A folder of waveforms.
#[derive(Debug, Clone)]
pub struct Cache {
    folder: PathBuf,
    limit: u64,
}

/// Which file a sound is, as it was when it was read.
fn name(sound: &Sound) -> Option<String> {
    let file = fs::metadata(sound.path()).ok()?;
    let changed = file.modified().ok()?.duration_since(SystemTime::UNIX_EPOCH).ok()?.as_nanos();
    let path = std::path::absolute(sound.path()).ok()?;
    Some(format!("{}|{}|{changed}|{}", path.display(), file.len(), sound.track().stream))
}

/// FNV-1a: the same in every version of KaniSub.
pub(crate) fn hash(name: &str) -> u64 {
    name.bytes().fold(0xCBF2_9CE4_8422_2325, |hash, b| (hash ^ u64::from(b)).wrapping_mul(0x100_0000_01B3))
}

fn number(from: &mut impl Read) -> io::Result<u64> {
    let mut bytes = [0; 8];
    from.read_exact(&mut bytes)?;
    Ok(u64::from_le_bytes(bytes))
}

impl Cache {
    pub fn new(folder: PathBuf) -> Self {
        Cache { folder, limit: LIMIT }
    }

    /// With another limit than the usual one, in bytes.
    pub fn with_limit(self, limit: u64) -> Self {
        Cache { limit, ..self }
    }

    fn file(&self, name: &str) -> PathBuf {
        self.folder.join(format!("{:016x}.peaks", hash(name)))
    }

    /// The whole waveform of `sound`, which learns its places as well.
    pub fn load(&self, sound: &Sound) -> Option<Peaks> {
        let name = name(sound)?;
        let mut file = File::open(self.file(&name)).ok()?;
        let mut all = Vec::new();
        file.read_to_end(&mut all).ok()?;
        // Used now, so it goes last.
        let _ = File::options().append(true).open(self.file(&name)).and_then(|f| f.set_modified(SystemTime::now()));
        let mut rest = all.as_slice();
        // Anything that is not as it was written is as if it was not there.
        let mut read = || -> io::Result<Option<Peaks>> {
            let mut version = [0; 8];
            rest.read_exact(&mut version)?;
            let length = number(&mut rest)? as usize;
            if &version != VERSION || length > rest.len() || rest[..length] != *name.as_bytes() {
                return Ok(None);
            }
            rest = &rest[length..];
            let (samples, marks) = (number(&mut rest)?, number(&mut rest)?);
            let mut index = Vec::new();
            for _ in 0..marks {
                let mut next = || Ok::<_, io::Error>(number(&mut rest)? as i64);
                index.push(Mark { at: next()?, time: next()?, byte: next()? });
            }
            let mut peaks = Peaks::silent(0);
            if rest.len() as u64 != samples.div_ceil(kanisub_core::peaks::BASE as u64) * 4 {
                return Ok(None);
            }
            let finest: Vec<Peak> = rest
                .as_chunks::<4>()
                .0
                .iter()
                .map(|&[a, b, c, d]| (i16::from_le_bytes([a, b]), i16::from_le_bytes([c, d])))
                .collect();
            peaks.resize(samples as usize);
            peaks.fill(0, &finest);
            sound.learn(index, samples as i64);
            Ok(Some(peaks))
        };
        read().ok().flatten()
    }

    /// Keeps the whole waveform of `sound`.
    pub fn save(&self, sound: &Sound, peaks: &Peaks) -> io::Result<()> {
        let Some(name) = name(sound) else { return Ok(()) };
        fs::create_dir_all(&self.folder)?;
        let file = self.file(&name);
        let part = file.with_extension(format!("{}.part", std::process::id()));
        let write = || -> io::Result<()> {
            let mut out = BufWriter::with_capacity(1 << 20, File::create(&part)?);
            out.write_all(VERSION)?;
            out.write_all(&(name.len() as u64).to_le_bytes())?;
            out.write_all(name.as_bytes())?;
            out.write_all(&(peaks.samples() as u64).to_le_bytes())?;
            let index = sound.index().map_or(&[][..], Vec::as_slice);
            out.write_all(&(index.len() as u64).to_le_bytes())?;
            for mark in index {
                for number in [mark.at, mark.time, mark.byte] {
                    out.write_all(&number.to_le_bytes())?;
                }
            }
            for &(low, high) in peaks.finest() {
                out.write_all(&low.to_le_bytes())?;
                out.write_all(&high.to_le_bytes())?;
            }
            out.into_inner()?.sync_all()?;
            fs::rename(&part, &file)
        };
        let result = write();
        if result.is_err() {
            let _ = fs::remove_file(&part);
        }
        self.make_room();
        result
    }

    /// Removes the files used longest ago until the rest is small enough.
    fn make_room(&self) {
        let Ok(folder) = fs::read_dir(&self.folder) else { return };
        let mut files: Vec<_> = folder
            .flatten()
            .filter(|f| f.path().extension().is_some_and(|e| e == "peaks" || e == "part"))
            .filter_map(|f| f.metadata().ok().map(|m| (m.modified().ok(), m.len(), f.path())))
            .collect();
        files.sort();
        let mut size: u64 = files.iter().map(|f| f.1).sum();
        // The newest stays even when it is too large alone.
        for (_, length, path) in files.iter().take(files.len().saturating_sub(1)) {
            if size <= self.limit {
                break;
            }
            if fs::remove_file(path).is_ok() {
                size -= length;
            }
        }
    }
}
