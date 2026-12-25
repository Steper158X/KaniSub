//! One audio track of a file, decoded by FFmpeg.
//!
//! The times in a file are often rounded, to a millisecond in Matroska, so
//! the place of a piece of sound is where the one before it ended unless the
//! file says it is clearly elsewhere. That needs a reading from the front;
//! the marks it leaves let any later one start in the middle and agree.

use std::ffi::c_int;
use std::path::{Path, PathBuf};
use std::ptr::null;
use std::sync::Arc;

use super::abi::{self, Opaque, Rational, field, frame, packet, parameters, set_field, stream};
use super::input::{BARE, Input, Ptr, kind, samples, start, tag};
use super::{Ffmpeg, text};
use crate::sound::{Decoder, Error, Index, Mark, Track};

/// What is in a file.
pub struct Contents {
    /// With the length the file claims, in samples from time zero.
    pub tracks: Vec<(Track, i64)>,
    /// The one of them the file would play.
    pub preferred: usize,
}

pub struct Source {
    ffmpeg: &'static Ffmpeg,
    path: PathBuf,
    input: Input,
    codec: Ptr,
    frame: Ptr,
    packet: Ptr,
    stream: usize,
    base: Rational,
    rate: u32,
    channels: usize,
    origin: i64,
    /// Whether times are counted here, and the count so far.
    bare: bool,
    clock: i64,
    /// Byte and time of the last packet given to the decoder.
    sent: (i64, i64),
    /// The marks of an earlier reading.
    marks: Option<Arc<Index>>,
    /// Marks of this one, while it goes on from the front.
    learning: Option<Index>,
    /// Where the next piece goes if the file does not disagree.
    next: Option<i64>,
    /// After a seek, the mark that was aimed at.
    from: Option<Mark>,
    at_end: bool,
}

// SAFETY: FFmpeg's structures may move between threads; one uses them at a
// time because everything takes `&mut self`.
unsafe impl Send for Source {}

impl Source {
    /// Lists the sounds in a file.
    pub fn look(ffmpeg: &'static Ffmpeg, path: &Path) -> Result<Contents, Error> {
        let input = Input::open(ffmpeg, path)?;
        let (mut tracks, mut preferred) = (Vec::new(), None);
        for (number, s) in input.streams().into_iter().enumerate() {
            if kind(s) != abi::AUDIO {
                continue;
            }
            // SAFETY: fields of a live stream and its parameters.
            unsafe {
                let of: *const Opaque = field(s, stream::PARAMETERS);
                let track = Track {
                    stream: number,
                    codec: text((ffmpeg.call.avcodec_get_name)(field(of, parameters::CODEC))),
                    language: tag(ffmpeg, s, c"language"),
                    title: tag(ffmpeg, s, c"title"),
                    channels: field::<c_int>(of, parameters::CHANNELS).max(0) as usize,
                    rate: field::<c_int>(of, parameters::RATE).max(0) as u32,
                };
                // Without these there is no decoder for it, or no sound.
                if track.channels == 0 || track.rate == 0 {
                    continue;
                }
                if field::<c_int>(s, stream::DISPOSITION) & abi::IS_DEFAULT != 0 {
                    preferred = preferred.or(Some(tracks.len()));
                }
                let length = input.length(s, track.rate);
                tracks.push((track, length));
            }
        }
        if tracks.is_empty() { Err(Error::Silent) } else { Ok(Contents { tracks, preferred: preferred.unwrap_or(0) }) }
    }

    /// Opens a track by its number in the file, with the marks of an earlier
    /// reading if there was one.
    pub fn open(ffmpeg: &'static Ffmpeg, path: &Path, number: usize, marks: Option<Arc<Index>>) -> Result<Self, Error> {
        let input = Input::open(ffmpeg, path)?;
        let streams = input.streams();
        let &s = streams.get(number).ok_or(Error::Silent)?;
        for &other in &streams {
            if other != s {
                // SAFETY: a field meant to be set by the caller.
                unsafe { set_field(other, stream::DISCARD, abi::DISCARD_ALL) };
            }
        }
        // SAFETY: fields of a live stream, and objects that are allocated
        // here and freed on drop, which copes with null.
        unsafe {
            let of: *const Opaque = field(s, stream::PARAMETERS);
            let base: Rational = field(s, stream::TIME_BASE);
            let rate = field::<c_int>(of, parameters::RATE).max(1) as u32;
            let source = Source {
                ffmpeg,
                path: path.to_owned(),
                codec: start(ffmpeg, s)?,
                frame: (ffmpeg.call.av_frame_alloc)(),
                packet: (ffmpeg.call.av_packet_alloc)(),
                stream: number,
                base,
                rate,
                channels: field::<c_int>(of, parameters::CHANNELS).max(1) as usize,
                origin: input.origin(s, rate),
                bare: BARE.contains(&input.name().as_str()),
                input,
                clock: 0,
                sent: (-1, abi::NO_TIME),
                learning: marks.is_none().then(Vec::new),
                marks,
                next: None,
                from: None,
                at_end: false,
            };
            if source.frame.is_null() || source.packet.is_null() {
                return Err(Error::Unknown("out of memory".into()));
            }
            Ok(source)
        }
    }

    /// Gives the decoder the next packet of the track; false at the end.
    fn feed(&mut self) -> bool {
        let call = &self.ffmpeg.call;
        // SAFETY: all objects are live, and the packet is emptied before use.
        unsafe {
            loop {
                (call.av_packet_unref)(self.packet);
                if (call.av_read_frame)(self.input.at, self.packet) < 0 {
                    // No packet asks for what is still held back.
                    (call.avcodec_send_packet)(self.codec, null());
                    return false;
                }
                if field::<c_int>(self.packet, packet::STREAM) as usize == self.stream {
                    break;
                }
            }
            if self.bare {
                let length: i64 = field(self.packet, packet::LENGTH);
                set_field(self.packet, packet::TIME, self.clock);
                set_field(self.packet, packet::DECODE_TIME, self.clock);
                self.clock += length;
            }
            self.sent = (field(self.packet, packet::POSITION), field(self.packet, packet::TIME));
            // A packet that cannot be decoded is silence; the next one says
            // where it belongs.
            (call.avcodec_send_packet)(self.codec, self.packet);
        }
        true
    }

    /// Where a frame with the time `time` belongs.
    /// Nothing if it comes before what was asked for.
    fn place(&mut self, time: i64) -> Option<i64> {
        if time == abi::NO_TIME {
            return match self.from {
                Some(_) => None,
                None => Some(self.next.unwrap_or(0)),
            };
        }
        let said = samples(time, self.base, self.rate) - self.origin;
        if let (Some(from), Some(marks)) = (self.from, &self.marks) {
            if let Ok(i) = marks.binary_search_by_key(&time, |mark| mark.time) {
                self.from = None;
                return Some(marks[i].at);
            }
            if time < from.time {
                return None;
            }
            self.from = None;
            return Some(said);
        }
        match self.next {
            Some(next) if (said - next).abs() <= self.slack() => Some(next),
            _ => Some(said),
        }
    }

    /// How far a time may be off before it means a gap: its rounding, and a
    /// millisecond for files that are written carelessly.
    fn slack(&self) -> i64 {
        2 * samples(1, self.base, self.rate) + i64::from(self.rate) / 1000
    }

    /// Copies the samples of the decoded frame.
    fn copy(&self, out: &mut Vec<f32>) {
        // SAFETY: a decoded frame has this many samples of this format in
        // these planes.
        unsafe {
            let planes: *const *const u8 = field(self.frame, frame::PLANES);
            let count = field::<c_int>(self.frame, frame::SAMPLES).max(0) as usize;
            let channels = field::<c_int>(self.frame, frame::CHANNELS).max(1) as usize;
            macro_rules! take {
                ($sample:ty, $planar:expr, $to:expr) => {
                    if $planar {
                        let planes: Vec<&[$sample]> = (0..channels)
                            .map(|c| std::slice::from_raw_parts(planes.add(c).read().cast::<$sample>(), count))
                            .collect();
                        spread(out, count, channels, self.channels, |i, c| $to(planes[c][i]));
                    } else {
                        let all = std::slice::from_raw_parts(planes.read().cast::<$sample>(), count * channels);
                        spread(out, count, channels, self.channels, |i, c| $to(all[i * channels + c]));
                    }
                };
            }
            // `AVSampleFormat`: the planar ones follow the others.
            match field::<c_int>(self.frame, frame::FORMAT) {
                f @ (0 | 5) => take!(u8, f == 5, |s| (f32::from(s) - 128.0) / 128.0),
                f @ (1 | 6) => take!(i16, f == 6, |s| f32::from(s) / 32768.0),
                f @ (2 | 7) => take!(i32, f == 7, |s| (f64::from(s) / 2_147_483_648.0) as f32),
                f @ (3 | 8) => take!(f32, f == 8, |s| s),
                f @ (4 | 9) => take!(f64, f == 9, |s| s as f32),
                _ => out.resize(out.len() + count * self.channels, 0.0),
            }
        }
    }
}

/// Appends `count` samples of `from` channels as `to` channels: one channel
/// goes to the first two, otherwise the ones that are missing stay silent.
fn spread(out: &mut Vec<f32>, count: usize, from: usize, to: usize, sample: impl Fn(usize, usize) -> f32) {
    out.reserve(count * to);
    if from == to {
        out.extend((0..count).flat_map(|i| (0..to).map(move |c| (i, c))).map(|(i, c)| sample(i, c)));
        return;
    }
    for i in 0..count {
        out.extend((0..to).map(|c| match c {
            _ if c < from => sample(i, c),
            1 if from == 1 => sample(i, 0),
            _ => 0.0,
        }));
    }
}

/// Brings a frame at another rate to the track's, in a straight line between
/// samples. Only for the odd piece in a file that changes its mind.
fn at_rate(piece: &mut Vec<f32>, channels: usize, from: u32, to: u32) {
    let count = piece.len() / channels;
    let new = (count as u64 * u64::from(to) / u64::from(from.max(1))) as usize;
    let step = f64::from(from) / f64::from(to);
    let old = std::mem::take(piece);
    for i in 0..new {
        let place = i as f64 * step;
        let (a, part) = (place as usize, place.fract() as f32);
        let b = (a + 1).min(count - 1);
        piece.extend((0..channels).map(|c| old[a * channels + c] * (1.0 - part) + old[b * channels + c] * part));
    }
}

impl Decoder for Source {
    fn next(&mut self, out: &mut Vec<f32>) -> Option<i64> {
        let call = &self.ffmpeg.call;
        loop {
            // SAFETY: both are live.
            let result = unsafe { (call.avcodec_receive_frame)(self.codec, self.frame) };
            if result < 0 {
                if self.at_end {
                    return None;
                }
                self.at_end = !self.feed();
                continue;
            }
            // SAFETY: a decoded frame.
            let (time, count, rate) = unsafe {
                (
                    field::<i64>(self.frame, frame::TIME),
                    i64::from(field::<c_int>(self.frame, frame::SAMPLES)),
                    field::<c_int>(self.frame, frame::RATE).max(0) as u32,
                )
            };
            let rate = if rate == 0 { self.rate } else { rate };
            let length = count * i64::from(self.rate) / i64::from(rate);
            if length <= 0 {
                continue;
            }
            let Some(mut at) = self.place(time) else { continue };
            self.copy(out);
            if rate != self.rate {
                at_rate(out, self.channels, rate, self.rate);
            }
            // Two pieces for the same time: the first is kept.
            if let Some(over) = self.next.map(|next| next - at).filter(|&over| over > 0) {
                if over >= length {
                    out.clear();
                    continue;
                }
                out.drain(..over as usize * self.channels);
                at += over;
            } else if let Some(marks) = &mut self.learning {
                let due = marks.last().is_none_or(|last| at - last.at >= i64::from(self.rate) / 4);
                // By byte only when this packet is the one it came from.
                if due && time != abi::NO_TIME && (!self.bare || (self.sent.1 == time && self.sent.0 >= 0)) {
                    marks.push(Mark { at, time, byte: self.sent.0 });
                }
            }
            self.next = Some(at + (out.len() / self.channels) as i64);
            return Some(at);
        }
    }

    fn seek(&mut self, to: i64) {
        self.learning = None;
        // Codecs need what came before to get a frame right: Opus 80 ms.
        let early = to - i64::from(self.rate) / 5;
        if !self.jump(early) {
            // As if nothing had been read, so the encoder's delay is taken
            // off as it was the first time.
            match Source::open(self.ffmpeg, &self.path, self.stream, self.marks.clone()) {
                Ok(source) => *self = source,
                Err(e) => log::warn!("cannot go back in {}: {e}", self.path.display()),
            }
            self.learning = None;
        }
    }

    fn index(&mut self) -> Option<Index> {
        self.learning.take()
    }
}

impl Source {
    /// Goes to a place shortly before sample `early`. False if only the very
    /// start is, or the file does not let it.
    fn jump(&mut self, early: i64) -> bool {
        let call = &self.ffmpeg.call;
        // SAFETY: the file is open.
        let go = |time, how| unsafe { (call.av_seek_frame)(self.input.at, self.stream as c_int, time, how) >= 0 };
        let gone = match self.marks.as_ref().filter(|marks| !marks.is_empty()) {
            Some(marks) => {
                let i = marks.partition_point(|mark| mark.at <= early);
                if i <= 1 {
                    return false;
                }
                let mark = marks[i - 1];
                (self.from, self.clock) = (Some(mark), mark.time);
                if self.bare {
                    go(mark.byte, abi::SEEK_BYTE)
                } else {
                    go(mark.time - self.ticks(i64::from(self.rate) / 5), abi::SEEK_BACKWARD)
                }
            }
            None => {
                self.from = None;
                early > 0 && !self.bare && go(self.ticks(early + self.origin), abi::SEEK_BACKWARD)
            }
        };
        if !gone {
            return false;
        }
        // A new decoder and not only an emptied one: some remember more than
        // they should, and then a part depends on what was read before it.
        // SAFETY: the stream is live, and nothing of the old one is borrowed.
        unsafe {
            match start(self.ffmpeg, self.input.streams()[self.stream]) {
                Ok(codec) => {
                    (call.avcodec_free_context)(&mut self.codec);
                    self.codec = codec;
                }
                Err(_) => (call.avcodec_flush_buffers)(self.codec),
            }
        }
        self.next = None;
        self.at_end = false;
        true
    }

    /// Samples in the clock of the file.
    fn ticks(&self, count: i64) -> i64 {
        (i128::from(count) * i128::from(self.base.den) / (i128::from(self.base.num.max(1)) * i128::from(self.rate)))
            as i64
    }
}

impl Drop for Source {
    fn drop(&mut self) {
        // SAFETY: allocated in `open` and freed only here; null is fine.
        unsafe {
            (self.ffmpeg.call.avcodec_free_context)(&mut self.codec);
            (self.ffmpeg.call.av_frame_free)(&mut self.frame);
            (self.ffmpeg.call.av_packet_free)(&mut self.packet);
        }
    }
}
