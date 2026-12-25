//! Every picture of a video: when it is shown, and where decoding can start.

use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use kanisub_core::timecodes::{Framerate, Rounding};

/// The clock of a file: a tick is `num / den` seconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Clock {
    pub num: i64,
    pub den: i64,
}

impl Clock {
    /// Whole milliseconds, cut off as Aegisub's reader does, so that a frame
    /// has the same time in both.
    pub fn milliseconds(self, ticks: i64) -> i64 {
        (i128::from(ticks) * i128::from(self.num) * 1000 / i128::from(self.den.max(1))) as i64
    }

    /// The last tick that still lies in the millisecond `ms`.
    pub fn last_tick(self, ms: i64) -> i64 {
        let (num, den) = (i128::from(self.num.max(1)) * 1000, i128::from(self.den));
        // Cut off towards zero, so the millisecond before zero is the odd one.
        let end = if ms < 0 { i128::from(ms) * den } else { (i128::from(ms) + 1) * den - 1 };
        end.div_euclid(num) as i64
    }

    pub fn seconds(self, ticks: i64) -> f64 {
        ticks as f64 * self.num as f64 / self.den.max(1) as f64
    }

    pub fn ticks(self, seconds: f64) -> i64 {
        (seconds * self.den as f64 / self.num.max(1) as f64) as i64
    }
}

/// A picture that needs no other to be decoded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Key {
    /// Its number, from 0.
    pub number: u32,
    /// When it is shown, in ticks.
    pub time: i64,
    /// Its place in the file: by the order of decoding, and in bytes.
    pub decode: i64,
    pub byte: i64,
}

/// A picture as it lies in the file.
#[derive(Debug, Clone, Copy)]
pub struct Packet {
    pub time: i64,
    pub decode: i64,
    pub byte: i64,
    pub is_key: bool,
}

/// The pictures in the order they are shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Index {
    pub clock: Clock,
    /// In ticks, each later than the one before.
    pub times: Vec<i64>,
    pub keys: Vec<Key>,
    /// Whether the file was read to its end.
    pub whole: bool,
}

impl Index {
    /// From the packets read so far. Pictures shown before `first` cannot be
    /// decoded: the file was cut in front of what they are made from.
    pub fn new(clock: Clock, packets: &[Packet], first: i64, whole: bool) -> Self {
        let mut times: Vec<i64> = packets.iter().map(|p| p.time).filter(|&time| time >= first).collect();
        times.sort_unstable();
        times.dedup();
        let mut keys: Vec<Key> = packets
            .iter()
            .filter(|p| p.is_key && p.time >= first)
            .filter_map(|p| {
                let number = times.binary_search(&p.time).ok()? as u32;
                Some(Key { number, time: p.time, decode: p.decode, byte: p.byte })
            })
            .collect();
        keys.sort_unstable_by_key(|key| key.time);
        keys.dedup_by_key(|key| key.time);
        if !whole {
            // Pictures can still come that are shown before the last key.
            keys.pop();
            let sure = keys.last().map_or(0, |key| key.number as usize);
            times.truncate(sure);
        }
        Index { clock, times, keys, whole }
    }

    /// The picture that is shown at `ticks`.
    pub fn number(&self, ticks: i64) -> Option<u32> {
        let after = self.times.partition_point(|&time| time <= ticks);
        // Beyond what is known so far, only the end of the file is an end.
        (after > 0 && (self.whole || after < self.times.len())).then(|| after as u32 - 1)
    }

    /// The last place at or before `ticks` where decoding can start, or
    /// `back` places further back.
    pub fn key(&self, ticks: i64, back: usize) -> Option<Key> {
        let after = self.keys.partition_point(|key| key.time <= ticks);
        (self.whole || after < self.keys.len()).then_some(())?;
        self.keys.get(after.checked_sub(1 + back)?).copied()
    }

    /// The numbers of the pictures where decoding can start.
    pub fn keyframes(&self) -> Vec<i32> {
        self.keys.iter().map(|key| key.number as i32).collect()
    }

    /// The times of the pictures for subtitles, the first at zero.
    pub fn framerate(&self) -> Option<Framerate> {
        let times = self.times.iter().map(|&time| self.clock.milliseconds(time).try_into().ok());
        Framerate::from_times(times.collect::<Option<Vec<i32>>>()?).ok()
    }
}

/// How long a video is that has `count` pictures at `rate`, in milliseconds.
pub fn length(rate: &Framerate, count: usize) -> i32 {
    rate.time_at(count as i32, Rounding::Exact)
}

/// Changes with what a file holds, or with what counts as a picture.
const VERSION: &[u8; 8] = b"KSVIDEO1";
/// This many are kept, as in Aegisub.
const KEPT: usize = 20;

/// The folder of indexes made before.
#[derive(Debug, Clone)]
pub struct Indexes(pub PathBuf);

impl Indexes {
    /// Which file it is, as it was when it was read.
    fn name(path: &Path) -> Option<String> {
        let file = fs::metadata(path).ok()?;
        let changed = file.modified().ok()?.duration_since(SystemTime::UNIX_EPOCH).ok()?.as_nanos();
        Some(format!("{}|{}|{changed}", std::path::absolute(path).ok()?.display(), file.len()))
    }

    fn file(&self, name: &str) -> PathBuf {
        self.0.join(format!("{:016x}.pictures", crate::cache::hash(name)))
    }

    pub fn load(&self, path: &Path) -> Option<Index> {
        let name = Self::name(path)?;
        let mut all = Vec::new();
        File::open(self.file(&name)).ok()?.read_to_end(&mut all).ok()?;
        let _ = File::options().append(true).open(self.file(&name)).and_then(|f| f.set_modified(SystemTime::now()));
        // Anything that is not as it was written is as if it was not there.
        let rest = all.strip_prefix(VERSION)?;
        let (length, rest) = rest.split_first_chunk::<8>()?;
        let (found, rest) = rest.split_at_checked(u64::from_le_bytes(*length) as usize)?;
        let (numbers, []) = rest.as_chunks::<8>() else { return None };
        let numbers: Vec<i64> = numbers.iter().map(|&bytes| i64::from_le_bytes(bytes)).collect();
        let [num, den, count, key_count, rest @ ..] = &numbers[..] else { return None };
        let (times, keys) = rest.split_at_checked(*count as usize)?;
        let (keys, []) = keys.as_chunks::<4>() else { return None };
        let right = found == name.as_bytes()
            && keys.len() as i64 == *key_count
            && *num > 0
            && *den > 0
            && times.is_sorted_by(|a, b| a < b);
        let keys: Vec<Key> = keys
            .iter()
            .map(|&[number, time, decode, byte]| Key { number: number as u32, time, decode, byte })
            .collect();
        let right = right && !times.is_empty() && keys.iter().all(|k| times.get(k.number as usize) == Some(&k.time));
        right.then(|| Index { clock: Clock { num: *num, den: *den }, times: times.to_vec(), keys, whole: true })
    }

    pub fn save(&self, path: &Path, index: &Index) -> io::Result<()> {
        let Some(name) = Self::name(path) else { return Ok(()) };
        let mut out = VERSION.to_vec();
        out.extend((name.len() as u64).to_le_bytes());
        out.extend(name.as_bytes());
        let head = [index.clock.num, index.clock.den, index.times.len() as i64, index.keys.len() as i64];
        let keys = index.keys.iter().flat_map(|k| [i64::from(k.number), k.time, k.decode, k.byte]);
        for number in head.into_iter().chain(index.times.iter().copied()).chain(keys) {
            out.extend(number.to_le_bytes());
        }
        fs::create_dir_all(&self.0)?;
        let file = self.file(&name);
        let part = file.with_extension(format!("{}.part", std::process::id()));
        let written = File::create(&part).and_then(|mut f| f.write_all(&out)).and_then(|()| fs::rename(&part, &file));
        if written.is_err() {
            let _ = fs::remove_file(&part);
        }
        self.make_room();
        written
    }

    /// Removes the ones used longest ago.
    fn make_room(&self) {
        let Ok(folder) = fs::read_dir(&self.0) else { return };
        let mut files: Vec<_> = folder
            .flatten()
            .filter(|f| f.path().extension().is_some_and(|e| e == "pictures"))
            .filter_map(|f| Some((f.metadata().ok()?.modified().ok()?, f.path())))
            .collect();
        files.sort();
        for (_, path) in files.iter().rev().skip(KEPT) {
            let _ = fs::remove_file(path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MATROSKA: Clock = Clock { num: 1, den: 1000 };
    const MPEG: Clock = Clock { num: 1, den: 90_000 };

    fn packet(time: i64, is_key: bool) -> Packet {
        Packet { time, decode: time, byte: time, is_key }
    }

    #[test]
    fn the_last_tick_is_the_last_of_its_millisecond() {
        for clock in [MATROSKA, MPEG, Clock { num: 1001, den: 24_000 }, Clock { num: 1, den: 1_000_000 }] {
            for ms in -40..200 {
                let last = clock.last_tick(ms);
                assert!(clock.milliseconds(last) <= ms, "{clock:?} {ms}");
                assert!(clock.milliseconds(last + 1) > ms, "{clock:?} {ms}");
            }
        }
    }

    #[test]
    fn pictures_are_counted_in_the_order_they_are_shown() {
        let packets = [packet(0, true), packet(120, false), packet(40, false), packet(80, false), packet(240, true)];
        let index = Index::new(MATROSKA, &packets, 0, true);
        assert_eq!(index.times, [0, 40, 80, 120, 240]);
        assert_eq!(index.keyframes(), [0, 4]);
        assert_eq!((index.number(-1), index.number(79), index.number(999)), (None, Some(1), Some(4)));
        assert_eq!(index.key(239, 0).unwrap().number, 0);
        assert_eq!((index.key(240, 0).unwrap().number, index.key(240, 1).unwrap().number), (4, 0));
    }

    #[test]
    fn pictures_before_the_first_that_can_be_decoded_do_not_count() {
        let packets = [packet(80, true), packet(0, false), packet(40, false), packet(120, false)];
        let index = Index::new(MATROSKA, &packets, 80, true);
        assert_eq!(index.times, [80, 120]);
        assert_eq!(index.framerate().unwrap().time_at(1, Rounding::Exact), 40);
    }

    #[test]
    fn what_is_known_early_stays_true() {
        // An open group: two pictures after the key are shown before it.
        let packets: Vec<Packet> = (0..10)
            .flat_map(|group| {
                let at = group * 160;
                [packet(at, true), packet(at - 80, false), packet(at - 40, false), packet(at + 40, false)]
            })
            .collect();
        let whole = Index::new(MATROSKA, &packets, 0, true);
        for read in 0..packets.len() {
            let part = Index::new(MATROSKA, &packets[..read], 0, false);
            assert!(whole.times.starts_with(&part.times), "{read}");
            for ticks in 0..1600 {
                if let Some(number) = part.number(ticks) {
                    assert_eq!(Some(number), whole.number(ticks), "{read} {ticks}");
                }
                if let Some(key) = part.key(ticks, 0) {
                    assert_eq!(Some(key), whole.key(ticks, 0), "{read} {ticks}");
                }
            }
        }
    }

    #[test]
    fn indexes_are_kept_for_the_same_file_only() {
        let folder = std::env::temp_dir().join(format!("kanisub-index-{}", std::process::id()));
        let kept = Indexes(folder.join("kept"));
        fs::create_dir_all(&folder).unwrap();
        let video = folder.join("a.mkv");
        fs::write(&video, "one").unwrap();
        let index = Index::new(MPEG, &[packet(3000, true), packet(6000, false)], 0, true);
        assert_eq!(kept.load(&video), None);
        kept.save(&video, &index).unwrap();
        assert_eq!(kept.load(&video), Some(index));
        // Cut short, it is as if it was not there.
        let file = fs::read_dir(&kept.0).unwrap().next().unwrap().unwrap().path();
        let all = fs::read(&file).unwrap();
        for length in 0..all.len() {
            fs::write(&file, &all[..length]).unwrap();
            assert_eq!(kept.load(&video), None, "{length}");
        }
        fs::write(&file, &all).unwrap();
        fs::write(&video, "other").unwrap();
        assert_eq!(kept.load(&video), None);
        fs::remove_dir_all(&folder).unwrap();
    }
}
