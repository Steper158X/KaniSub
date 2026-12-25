//! MP3, decoded by Symphonia. The file has no table of where its frames are,
//! so the headers are read once, which is quick, and after that any part can
//! be read at once. The encoder's delay and padding are taken off as the
//! encoder's own tag says.

use std::fs::File;
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::Path;
use std::sync::Arc;

use symphonia::core::codecs::audio::well_known::CODEC_ID_MP3;
use symphonia::core::codecs::audio::{AudioCodecParameters, AudioDecoder, AudioDecoderOptions};
use symphonia::core::packet::Packet;
use symphonia::core::units::{Duration, Timestamp};
use symphonia::default::codecs::MpaDecoder;

use crate::sound::{Decoder, Error, Track};

/// Every decoder adds this to the delay of the encoder.
const DECODER_DELAY: i64 = 529;
/// The most a frame borrows from the ones before it, in bytes.
const RESERVOIR: usize = 511;
/// The most of a frame that is not sound: its header, checksum and side data.
const HEAD: usize = 38;
/// Junk between frames that is looked through before giving up.
const LOST: usize = 64 * 1024;

/// Where the frames of a file are.
pub struct Frames {
    /// Byte and size of each.
    at: Vec<(u64, u16)>,
    /// Samples in a frame.
    size: i64,
    rate: u32,
    channels: usize,
    /// Samples at the start that the encoder added.
    delay: i64,
    /// Samples left when those at both ends are gone.
    length: i64,
}

/// What the four bytes at the start of a frame say.
#[derive(Clone, Copy, PartialEq)]
struct Header {
    /// 0 for MPEG 1, 1 for 2, 2 for 2.5.
    version: usize,
    rate: u32,
    mono: bool,
    bytes: usize,
}

impl Header {
    fn read(b: [u8; 4]) -> Option<Self> {
        const KBPS: [[u32; 15]; 2] = [
            [0, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320],
            [0, 8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160],
        ];
        if b[0] != 0xFF || b[1] & 0xE0 != 0xE0 || (b[1] >> 1) & 3 != 1 {
            return None;
        }
        let version = match (b[1] >> 3) & 3 {
            3 => 0,
            2 => 1,
            0 => 2,
            _ => return None,
        };
        let kbps = *KBPS[version.min(1)].get(usize::from(b[2] >> 4))?;
        let rate = *[44_100, 48_000, 32_000].get(usize::from(b[2] >> 2) & 3)? >> version;
        let samples = if version == 0 { 144 } else { 72 };
        let bytes = (samples * kbps * 1000 / rate) as usize + usize::from(b[2] >> 1 & 1);
        (kbps > 0).then_some(Header { version, rate, mono: b[3] >> 6 == 3, bytes })
    }

    fn samples(self) -> i64 {
        if self.version == 0 { 1152 } else { 576 }
    }

    /// Whether both can be of one file.
    fn goes_with(self, other: Self) -> bool {
        self.version == other.version && self.rate == other.rate
    }
}

/// The delay and the padding the encoder says it added.
type Gaps = Option<(i64, i64)>;

/// The encoder's tag, if that is what the first frame holds.
fn tag(frame: &[u8], header: Header) -> Option<Gaps> {
    let side = match (header.version, header.mono) {
        (0, false) => 32,
        (0, true) | (_, false) => 17,
        (_, true) => 9,
    };
    let at = 4 + side;
    if matches!(frame.get(at..at + 4)?, b"Xing" | b"Info") {
        // Which of the fields before the encoder's part are there.
        let has = *frame.get(at + 7)?;
        let fields: usize = [4, 4, 100, 4].iter().enumerate().filter(|(i, _)| has >> i & 1 != 0).map(|(_, n)| n).sum();
        let encoder = at + 8 + fields;
        return Some(frame.get(encoder..encoder + 24).filter(|e| e[0] != 0).map(|e| {
            let (a, b, c) = (i64::from(e[21]), i64::from(e[22]), i64::from(e[23]));
            (a << 4 | b >> 4, (b & 15) << 8 | c)
        }));
    }
    (frame.get(36..40)? == b"VBRI").then_some(None)
}

impl Frames {
    /// Finds the frames, if this is an MP3 file.
    pub fn scan(path: &Path) -> Option<Self> {
        let file = File::open(path).ok()?;
        let end = file.metadata().ok()?.len();
        let mut file = BufReader::with_capacity(256 * 1024, file);
        let mut head = [0; 10];
        file.read_exact(&mut head).ok()?;
        // The size of an ID3 tag, seven bits to a byte.
        let mut place = 0;
        if &head[..3] == b"ID3" {
            place = 10 + head[6..10].iter().fold(0, |size, b| size << 7 | u64::from(b & 127));
            if head[5] & 16 != 0 {
                place += 10;
            }
        }
        let mut found = Frames { at: Vec::new(), size: 0, rate: 0, channels: 0, delay: 0, length: 0 };
        let mut first: Option<Header> = None;
        let mut gaps = None;
        let mut lost = 0;
        file.seek(SeekFrom::Start(place)).ok()?;
        let mut four = [0; 4];
        while place + 4 <= end && file.read_exact(&mut four).is_ok() {
            let header = Header::read(four).filter(|h| first.is_none_or(|f| f.goes_with(*h)));
            let Some(header) = header else {
                // Elsewhere, but only a little further on: a file of another
                // kind has something like a header somewhere too.
                lost += 1;
                if lost > if first.is_none() { 0 } else { LOST } {
                    break;
                }
                place += 1;
                file.seek_relative(-3).ok()?;
                continue;
            };
            if place + header.bytes as u64 > end {
                break;
            }
            if first.is_none() {
                let mut frame = four.to_vec();
                file.by_ref().take(header.bytes as u64 - 4).read_to_end(&mut frame).ok()?;
                // One header is chance, two are a file.
                let mut next = [0; 4];
                if place + header.bytes as u64 + 4 <= end {
                    file.read_exact(&mut next).ok()?;
                    Header::read(next).filter(|h| header.goes_with(*h))?;
                    file.seek_relative(-4).ok()?;
                }
                first = Some(header);
                (found.size, found.rate) = (header.samples(), header.rate);
                found.channels = if header.mono { 1 } else { 2 };
                match tag(&frame, header) {
                    // It sounds like silence, but it is not part of the sound.
                    Some(said) => gaps = said,
                    None => found.at.push((place, header.bytes as u16)),
                }
            } else {
                found.at.push((place, header.bytes as u16));
                file.seek_relative(header.bytes as i64 - 4).ok()?;
            }
            lost = 0;
            place += header.bytes as u64;
        }
        let whole = found.at.len() as i64 * found.size;
        let (delay, padding) =
            gaps.map_or((0, 0), |(delay, padding)| (delay + DECODER_DELAY, (padding - DECODER_DELAY).max(0)));
        found.delay = delay;
        found.length = whole - delay - padding;
        (found.length > 0).then_some(found)
    }

    pub fn track(&self) -> Track {
        Track { codec: "mp3".into(), channels: self.channels, rate: self.rate, ..Track::default() }
    }

    pub fn length(&self) -> i64 {
        self.length
    }
}

pub struct Mp3 {
    file: BufReader<File>,
    /// Where `file` is.
    place: u64,
    frames: Arc<Frames>,
    next: usize,
    decoder: MpaDecoder,
    data: Vec<u8>,
}

impl Mp3 {
    pub fn open(path: &Path, frames: Arc<Frames>) -> Result<Self, Error> {
        let mut params = AudioCodecParameters::new();
        params.for_codec(CODEC_ID_MP3).with_sample_rate(frames.rate);
        let decoder =
            MpaDecoder::try_new(&params, &AudioDecoderOptions::default()).map_err(|e| Error::Unknown(e.to_string()))?;
        let file = BufReader::with_capacity(128 * 1024, File::open(path).map_err(Error::File)?);
        Ok(Mp3 { file, place: 0, frames, next: 0, decoder, data: Vec::new() })
    }

    /// The bytes of the next frame.
    fn load(&mut self) -> std::io::Result<()> {
        let (at, size) = self.frames.at[self.next];
        self.file.seek_relative(at as i64 - self.place as i64)?;
        self.data.resize(usize::from(size), 0);
        self.file.read_exact(&mut self.data)?;
        self.place = at + u64::from(size);
        Ok(())
    }
}

impl Decoder for Mp3 {
    fn next(&mut self, out: &mut Vec<f32>) -> Option<i64> {
        while self.next < self.frames.at.len() {
            if let Err(e) = self.load() {
                log::warn!("the sound stops early: {e}");
                return None;
            }
            let at = self.next as i64 * self.frames.size;
            self.next += 1;
            let packet =
                Packet::new(0, Timestamp::from(at), Duration::from(self.frames.size as u64), self.data.as_slice());
            match self.decoder.decode(&packet) {
                Ok(samples) if samples.frames() > 0 => {
                    samples.copy_to_vec_interleaved(out);
                    let at = at - self.frames.delay;
                    // The padding at the end is not part of the sound.
                    let left = (self.frames.length - at).max(0) as usize;
                    out.truncate(left * self.frames.channels);
                    return (!out.is_empty()).then_some(at);
                }
                Ok(_) => {}
                Err(e) => log::debug!("skipped a frame: {e}"),
            }
        }
        None
    }

    fn seek(&mut self, to: i64) {
        let wanted = (((to + self.frames.delay) / self.frames.size) as usize).min(self.frames.at.len());
        // Two frames overlap into the next, and those borrow bytes as well.
        let mut first = wanted.saturating_sub(2);
        let mut borrowed = 0;
        while first > 0 && borrowed < RESERVOIR {
            first -= 1;
            borrowed += usize::from(self.frames.at[first].1).saturating_sub(HEAD);
        }
        self.next = first;
        self.decoder.reset();
    }
}
