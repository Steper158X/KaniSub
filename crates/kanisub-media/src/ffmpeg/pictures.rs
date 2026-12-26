//! The pictures of a file, decoded by FFmpeg: on the graphics card where it
//! can, otherwise on the processor. Which of the two never shows in the
//! number or the time of a picture.

use std::cmp::Ordering;
use std::ffi::c_int;
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};

use super::abi::{
    self, Opaque, Rational, codec, field, format, frame, packet, parameters, parser, pixels, set_field, stream,
};
use super::input::{Input, Ptr, is_cover, kind};
use super::{Ffmpeg, text};
use crate::video::convert::{Channel, Colours, Image, Matrix, Place, Turn};
use crate::video::index::{Clock, Index, Key, Packet};
use crate::video::{Error, Info};

/// What graphics cards decode through Direct3D 11.
const ON_CARDS: [&str; 7] = ["h264", "hevc", "av1", "vp9", "mpeg2video", "vc1", "wmv3"];

/// The picture track of an open file.
struct Track {
    input: Input,
    stream: *mut Opaque,
    number: c_int,
    clock: Clock,
    /// Ticks from one picture to the next, going by the rate of the file.
    step: i64,
    /// The file does not say when a picture is shown (AVI, bare streams):
    /// they are counted.
    counted: bool,
}

impl Track {
    fn open(ffmpeg: &'static Ffmpeg, path: &Path) -> Result<Self, Error> {
        let input = Input::open(ffmpeg, path).map_err(|e| Error::Unknown(e.to_string()))?;
        let streams = input.streams();
        let found = streams.iter().position(|&s| kind(s) == abi::VIDEO && !is_cover(s)).ok_or(Error::NoPicture)?;
        // SAFETY: fields of live streams.
        unsafe {
            for (number, &other) in streams.iter().enumerate() {
                if number != found {
                    set_field(other, stream::DISCARD, abi::DISCARD_ALL);
                }
            }
            let s = streams[found];
            let base: Rational = field(s, stream::TIME_BASE);
            let clock = Clock { num: base.num.max(1).into(), den: base.den.max(1).into() };
            let rate: Rational = field(s, stream::RATE);
            let seconds = if rate.num > 0 && rate.den > 0 { f64::from(rate.den) / f64::from(rate.num) } else { 0.04 };
            let step = clock.ticks(seconds + 1e-9).max(1);
            Ok(Track { stream: s, number: found as c_int, clock, step, counted: false, input })
        }
    }

    /// Reads on to the next packet of the pictures; false at the end.
    fn read(&self, into: Ptr) -> bool {
        let call = &self.input.ffmpeg.call;
        // SAFETY: the packet is emptied before each use.
        unsafe {
            loop {
                (call.av_packet_unref)(into);
                if (call.av_read_frame)(self.input.at, into) < 0 {
                    return false;
                }
                if field::<c_int>(into, packet::STREAM) == self.number {
                    return true;
                }
            }
        }
    }
}

/// Where a packet lies and when it is shown. No time if the file says none.
fn place(of: *const Opaque) -> (Option<i64>, Packet, bool) {
    // SAFETY: a packet that was read.
    unsafe {
        let (time, decode): (i64, i64) = (field(of, packet::TIME), field(of, packet::DECODE_TIME));
        let flags: c_int = field(of, packet::FLAGS);
        let time = (time != abi::NO_TIME).then_some(time);
        let decode = if decode == abi::NO_TIME { time.unwrap_or(abi::NO_TIME) } else { decode };
        let is_key = flags & abi::IS_KEY != 0;
        let packet = Packet { time: time.unwrap_or(0), decode, byte: field(of, packet::POSITION), is_key };
        (time, packet, flags & abi::IS_HIDDEN != 0)
    }
}

/// Reads all packets of a file without decoding, telling now and then what
/// is known. Stops when told to.
pub fn scan(
    ffmpeg: &'static Ffmpeg,
    path: &Path,
    first: i64,
    mut tell: impl FnMut(Index) -> bool,
) -> Result<(), Error> {
    let track = Track::open(ffmpeg, path)?;
    let room = Room::new(ffmpeg)?;
    let (mut packets, mut counted) = (Vec::new(), false);
    // Of the ones that are counted: which are shown before the key they
    // follow in the file.
    let (mut kinds, mut between) = (None, Vec::new());
    let mut told = std::time::Instant::now();
    while track.read(room.packet) {
        let (time, found, hidden) = place(room.packet);
        // The first one tells. Later ones without a time were cut off from
        // what they are made from.
        counted |= time.is_none() && packets.is_empty();
        if counted {
            let kinds = kinds.get_or_insert_with(|| Kinds::new(ffmpeg, &track));
            between.push(kinds.is_between(room.packet));
        }
        if !hidden && (counted || time.is_some()) {
            packets.push(found);
        }
        if !counted && packets.len() % 256 == 0 && told.elapsed().as_millis() > 300 {
            if !tell(Index::new(track.clock, &packets, first, false)) {
                return Ok(());
            }
            told = std::time::Instant::now();
        }
    }
    if counted {
        for (number, packet) in packets.iter_mut().enumerate() {
            packet.time = number as i64 * track.step;
        }
        for key in 0..packets.len() {
            if packets[key].is_key {
                let before = between[key + 1..].iter().take_while(|&&between| between).count();
                packets[key].time += before as i64 * track.step;
                packets[key + 1..=key + before].iter_mut().for_each(|packet| packet.time -= track.step);
            }
        }
        tell(Index::new(track.clock, &packets, 0, true));
    } else {
        tell(Index::new(track.clock, &packets, first, true));
    }
    Ok(())
}

/// Finds out how the pictures in packets are made.
struct Kinds {
    ffmpeg: &'static Ffmpeg,
    /// Null for codecs that have no such parser.
    parser: Ptr,
    codec: Ptr,
}

impl Kinds {
    fn new(ffmpeg: &'static Ffmpeg, track: &Track) -> Self {
        // SAFETY: a live stream; what is allocated is freed on drop.
        unsafe {
            let of: *const Opaque = field(track.stream, stream::PARAMETERS);
            let parser = (ffmpeg.call.av_parser_init)(field(of, parameters::CODEC));
            let codec = (ffmpeg.call.avcodec_alloc_context3)(null());
            if !parser.is_null() {
                set_field(parser, parser::FLAGS, abi::WHOLE_PACKETS);
            }
            if !codec.is_null() {
                (ffmpeg.call.avcodec_parameters_to_context)(codec, of);
            }
            Kinds { ffmpeg, parser, codec }
        }
    }

    /// Whether the picture is made from ones shown before and after it.
    fn is_between(&mut self, of: *const Opaque) -> bool {
        if self.parser.is_null() || self.codec.is_null() {
            return false;
        }
        let (mut out, mut length) = (null(), 0);
        // SAFETY: all are live, and packets end in the padding parsers need.
        unsafe {
            let (bytes, size) = (field(of, packet::BYTES), field(of, packet::SIZE));
            let (parser, codec, none) = (self.parser, self.codec, abi::NO_TIME);
            (self.ffmpeg.call.av_parser_parse2)(parser, codec, &mut out, &mut length, bytes, size, none, none, -1);
            field::<c_int>(self.parser, parser::PICTURE) == abi::BETWEEN
        }
    }
}

impl Drop for Kinds {
    fn drop(&mut self) {
        // SAFETY: allocated in `new`.
        unsafe {
            if !self.parser.is_null() {
                (self.ffmpeg.call.av_parser_close)(self.parser);
            }
            (self.ffmpeg.call.avcodec_free_context)(&mut self.codec);
        }
    }
}

/// A packet and a frame to be filled again and again.
struct Room {
    ffmpeg: &'static Ffmpeg,
    packet: Ptr,
    frame: Ptr,
}

impl Room {
    fn new(ffmpeg: &'static Ffmpeg) -> Result<Self, Error> {
        // SAFETY: allocated here and freed on drop, which copes with null.
        let room =
            unsafe { Room { ffmpeg, packet: (ffmpeg.call.av_packet_alloc)(), frame: (ffmpeg.call.av_frame_alloc)() } };
        if room.packet.is_null() || room.frame.is_null() { Err(Error::memory()) } else { Ok(room) }
    }
}

impl Drop for Room {
    fn drop(&mut self) {
        // SAFETY: allocated in `new`.
        unsafe {
            (self.ffmpeg.call.av_packet_free)(&mut self.packet);
            (self.ffmpeg.call.av_frame_free)(&mut self.frame);
        }
    }
}

/// A decoded picture in memory, as the decoder left it.
pub struct Still {
    ffmpeg: &'static Ffmpeg,
    frame: Ptr,
    /// From when it is shown, and until when: in ticks.
    pub time: i64,
    pub until: i64,
}

// SAFETY: the frame is only read, and its memory is counted by FFmpeg with
// atomics, so that any thread may free it.
unsafe impl Send for Still {}
// SAFETY: as above.
unsafe impl Sync for Still {}

impl Drop for Still {
    fn drop(&mut self) {
        // SAFETY: allocated when it was made, and freed only here.
        unsafe { (self.ffmpeg.call.av_frame_free)(&mut self.frame) }
    }
}

impl Still {
    fn number(&self, place: usize) -> c_int {
        // SAFETY: only used for the numbers of a frame.
        unsafe { field(self.frame, place) }
    }

    pub fn size(&self) -> (usize, usize) {
        (self.number(frame::WIDTH).max(0) as usize, self.number(frame::HEIGHT).max(0) as usize)
    }

    /// About how much memory it takes.
    pub fn bytes(&self) -> usize {
        let (_, height) = self.size();
        // SAFETY: a frame has eight of them.
        let strides: [c_int; 8] = unsafe { field(self.frame, frame::STRIDES) };
        let narrow = self.format().map_or(0, |format| format.narrow.1);
        let of = |(plane, stride): (usize, &c_int)| {
            stride.unsigned_abs() as usize * if plane == 0 { height } else { height >> narrow }
        };
        strides.iter().enumerate().map(of).sum()
    }

    /// The colours the file says it has.
    pub fn colours(&self) -> (Option<Matrix>, Option<bool>) {
        let matrix = match self.number(frame::MATRIX) {
            0 => Some(Matrix::Rgb),
            1 => Some(Matrix::Bt709),
            4 => Some(Matrix::Fcc),
            5 | 6 => Some(Matrix::Bt601),
            7 => Some(Matrix::Smpte240),
            8 => Some(Matrix::YCgCo),
            9 | 10 => Some(Matrix::Bt2020),
            _ => None,
        };
        let full = match self.number(frame::RANGE) {
            1 => Some(false),
            2 => Some(true),
            _ => None,
        };
        (matrix, full)
    }

    /// Whether it is brighter or more colourful than a screen is taken to be:
    /// PQ, HLG, or the primaries of BT.2020 and P3.
    pub fn is_wide(&self) -> bool {
        matches!(self.number(frame::TRANSFER), 16 | 18) || matches!(self.number(frame::PRIMARIES), 9 | 11 | 12)
    }

    /// The width of a pixel compared with its height.
    fn shape(&self) -> Option<f64> {
        // SAFETY: a field of a frame.
        let shape: Rational = unsafe { field(self.frame, frame::SHAPE) };
        (shape.num > 0 && shape.den > 0).then(|| f64::from(shape.num) / f64::from(shape.den))
    }

    fn format(&self) -> Option<Format> {
        Format::of(self.ffmpeg, self.number(frame::FORMAT))
    }

    /// The pixels where they are; nothing if they are of a kind KaniSub does
    /// not know. The colours are those to assume where the file says none.
    pub fn image(&self) -> Option<(Image, Option<Colours>)> {
        let format = self.format()?;
        let (width, height) = self.size();
        // SAFETY: fields of a frame.
        let (data, strides): ([*const u8; 8], [c_int; 8]) =
            unsafe { (field(self.frame, frame::DATA), field(self.frame, frame::STRIDES)) };
        let used = std::iter::once(format.channels.0).chain(format.channels.1.into_iter().flatten());
        if used.into_iter().any(|c| data[c.plane].is_null()) {
            return None;
        }
        // `AVChromaLocation`: from left to right, then from top to bottom.
        let places = match self.number(frame::CHROMA_PLACE) {
            2 => (Place::Middle, Place::Middle),
            3 => (Place::First, Place::First),
            4 => (Place::Middle, Place::First),
            5 => (Place::First, Place::Last),
            6 => (Place::Middle, Place::Last),
            _ => (Place::First, Place::Middle),
        };
        let fixed = if format.is_rgb {
            Some(Colours { matrix: Matrix::Rgb, full: true })
        } else if format.is_jpeg {
            let matrix = self.colours().0.unwrap_or(Matrix::Bt601);
            Some(Colours { matrix, full: true })
        } else {
            None
        };
        let image = Image {
            width,
            height,
            channels: format.channels,
            narrow: format.narrow,
            places,
            planes: [data[0], data[1], data[2], data[3]],
            strides: [strides[0] as isize, strides[1] as isize, strides[2] as isize, strides[3] as isize],
        };
        Some((image, fixed))
    }
}

/// How a pixel format lies in memory.
struct Format {
    channels: (Channel, Option<[Channel; 2]>),
    narrow: (u32, u32),
    is_rgb: bool,
    /// One of the old formats whose name says that they use all values.
    is_jpeg: bool,
}

impl Format {
    fn of(ffmpeg: &Ffmpeg, number: c_int) -> Option<Format> {
        // SAFETY: a description is a constant, or null for a number that is
        // not a format.
        unsafe {
            let of = (ffmpeg.call.av_pix_fmt_desc_get)(number);
            if of.is_null() {
                return None;
            }
            let flags: u64 = field(of, pixels::FLAGS);
            let strange = abi::BIG_ENDIAN | abi::PALETTE | abi::BITSTREAM | abi::ON_GPU | abi::BAYER | abi::FLOAT;
            if flags & strange != 0 {
                return None;
            }
            let count: u8 = field(of, pixels::CHANNELS);
            let all: [abi::Channel; 4] = field(of, pixels::CHANNEL);
            let channel = |at: usize| {
                let c = all[at];
                Channel {
                    plane: c.plane as usize,
                    step: c.step as usize,
                    offset: c.offset as usize,
                    shift: c.shift as u32,
                    depth: c.depth as u32,
                }
            };
            let is_rgb = flags & abi::RGB != 0;
            // Like the others with the matrix `Rgb`: green, blue, red.
            let channels = match (count, is_rgb) {
                (1 | 2, _) => (channel(0), None),
                (_, true) => (channel(1), Some([channel(2), channel(0)])),
                (_, false) => (channel(0), Some([channel(1), channel(2)])),
            };
            let depths = std::iter::once(channels.0).chain(channels.1.into_iter().flatten());
            if depths.into_iter().any(|c| c.depth == 0 || c.depth + c.shift > 16) {
                return None;
            }
            let narrow = (field::<u8>(of, pixels::CHROMA_WIDTH).into(), field::<u8>(of, pixels::CHROMA_HEIGHT).into());
            let is_jpeg = text((ffmpeg.call.av_get_pix_fmt_name)(number)).starts_with("yuvj");
            Some(Format { channels, narrow, is_rgb, is_jpeg })
        }
    }
}

/// Decodes one picture after the other, from anywhere.
pub struct Pictures {
    ffmpeg: &'static Ffmpeg,
    path: PathBuf,
    track: Track,
    codec: Ptr,
    room: Room,
    hardware: bool,
    /// The packet that was read to find a place still has to be decoded.
    waiting: bool,
    ended: bool,
    /// Decoded, but not known yet until when it is shown.
    held: Option<Still>,
    /// The first and the last picture since the last jump.
    began: Option<i64>,
    pub last: Option<i64>,
    /// How many pictures came before the next, where they are counted.
    count: i64,
    /// Counting starts at a key: what is shown before it lacks what it is
    /// made from.
    at_key: bool,
    /// Packets in a row the graphics card did not take.
    refused: u32,
}

// SAFETY: FFmpeg's structures may move between threads; one uses them at a
// time because everything takes `&mut self`.
unsafe impl Send for Pictures {}

impl Pictures {
    /// Opens a file and decodes its first picture.
    pub fn open(ffmpeg: &'static Ffmpeg, path: &Path, hardware: bool) -> Result<(Self, Still, Info), Error> {
        // Through Direct3D, so on Windows alone.
        if hardware && cfg!(windows) {
            match Self::start(ffmpeg, path, true) {
                Ok((pictures, first, info)) if pictures.hardware => return Ok((pictures, first, info)),
                Ok(_) => {}
                Err(error @ Error::NoPicture) => return Err(error),
                Err(error) => log::info!("not decoded by the graphics card: {error}"),
            }
        }
        Self::start(ffmpeg, path, false)
    }

    fn start(ffmpeg: &'static Ffmpeg, path: &Path, hardware: bool) -> Result<(Self, Still, Info), Error> {
        let track = Track::open(ffmpeg, path)?;
        let codec = Self::decoder(ffmpeg, &track, hardware)?;
        let mut pictures = Pictures {
            ffmpeg,
            path: path.to_owned(),
            codec,
            room: Room::new(ffmpeg)?,
            track,
            hardware,
            waiting: false,
            ended: false,
            held: None,
            began: None,
            last: None,
            count: 0,
            at_key: false,
            refused: 0,
        };
        pictures.counts();
        let first = pictures.next(i64::MIN)?.ok_or(Error::Undecodable)?;
        if first.image().is_none() {
            let name = first.number(frame::FORMAT);
            // SAFETY: a constant string, or null.
            let name = unsafe { text((ffmpeg.call.av_get_pix_fmt_name)(name)) };
            return Err(Error::Unknown(format!("pixels of the kind {name:?}")));
        }
        let info = pictures.info(&first);
        Ok((pictures, first, info))
    }

    /// Finds out from the first packet whether the pictures have times.
    fn counts(&mut self) {
        if self.track.read(self.room.packet) {
            self.waiting = true;
            self.track.counted = place(self.room.packet).0.is_none();
        }
    }

    fn info(&self, first: &Still) -> Info {
        let s = self.track.stream;
        // SAFETY: fields of a live stream and its parameters.
        unsafe {
            let of: *const Opaque = field(s, stream::PARAMETERS);
            let turn = self.turn(of);
            let (width, height) = first.size();
            let shape: Rational = field(s, stream::SHAPE);
            let shape =
                if shape.num > 0 && shape.den > 0 { Some(f64::from(shape.num) / f64::from(shape.den)) } else { None };
            // What the file says goes before what the pictures say.
            let shape = shape.or(first.shape()).unwrap_or(1.0);
            let rate: Rational = field(s, stream::RATE);
            let length: i64 = field(s, stream::DURATION);
            let whole: i64 = field(self.track.input.at, format::DURATION);
            let seconds = if length > 0 {
                self.track.clock.seconds(length)
            } else {
                whole.max(0) as f64 / abi::MICROSECONDS as f64
            };
            let (matrix, full) = first.colours();
            let sideways = turn.swaps_sides();
            Info {
                width: if sideways { height } else { width },
                height: if sideways { width } else { height },
                shape: if sideways { 1.0 / shape } else { shape },
                turn,
                clock: self.track.clock,
                first: first.time,
                rate: (rate.num > 0 && rate.den > 0).then_some((rate.num.into(), rate.den.into())),
                seconds,
                codec: text((self.ffmpeg.call.avcodec_get_name)(field(of, parameters::CODEC))),
                hardware: self.hardware,
                matrix,
                full,
                wide: first.is_wide(),
            }
        }
    }

    /// How the file wants its pictures turned.
    ///
    /// # Safety
    /// `of` are the parameters of a live stream.
    unsafe fn turn(&self, of: *const Opaque) -> Turn {
        // SAFETY: the caller's promise; a matrix is nine numbers.
        unsafe {
            let (all, count) = (field(of, parameters::SIDE_DATA), field(of, parameters::SIDE_DATA_COUNT));
            let found = (self.ffmpeg.call.av_packet_side_data_get)(all, count, abi::DISPLAY_MATRIX);
            if found.is_null() || field::<usize>(found, abi::side_data::SIZE) < 36 {
                return Turn::NONE;
            }
            Turn::of(&field::<*const [i32; 9]>(found, abi::side_data::DATA).read_unaligned())
        }
    }

    fn decoder(ffmpeg: &'static Ffmpeg, track: &Track, hardware: bool) -> Result<Ptr, Error> {
        let call = &ffmpeg.call;
        // SAFETY: a live stream; what is allocated is freed on failure.
        unsafe {
            let of: *const Opaque = field(track.stream, stream::PARAMETERS);
            let number: c_int = field(of, parameters::CODEC);
            let name = text((call.avcodec_get_name)(number));
            // Starting the card takes longer than finding out that it cannot.
            if hardware && !ON_CARDS.contains(&name.as_str()) {
                return Err(Error::Unknown(format!("cards do not decode {name}")));
            }
            // Only FFmpeg's own decoder of AV1 knows the graphics card, and
            // it is not the first one found.
            let own =
                if hardware && name == "av1" { (call.avcodec_find_decoder_by_name)(c"av1".as_ptr()) } else { null() };
            let decoder = if own.is_null() { (call.avcodec_find_decoder)(number) } else { own };
            if decoder.is_null() {
                return Err(Error::NoDecoder(name));
            }
            let mut context = (call.avcodec_alloc_context3)(decoder);
            if context.is_null() {
                return Err(Error::memory());
            }
            let mut result = (call.avcodec_parameters_to_context)(context, of);
            set_field(context, codec::PACKET_TIME_BASE, field::<Rational>(track.stream, stream::TIME_BASE));
            if result >= 0 && hardware {
                let mut device = null_mut();
                result = (call.av_hwdevice_ctx_create)(&mut device, abi::D3D11, null(), null_mut(), 0);
                if result >= 0 {
                    // The context frees it.
                    set_field(context, codec::DEVICE, device);
                }
            }
            if result >= 0 {
                // The card decodes by itself; the processor on all its cores.
                set_field::<c_int>(context, codec::THREADS, if hardware { 1 } else { 0 });
                result = (call.avcodec_open2)(context, decoder, null_mut());
            }
            if result < 0 {
                (call.avcodec_free_context)(&mut context);
                return Err(Error::Unknown(ffmpeg.explain(result)));
            }
            Ok(context)
        }
    }

    pub fn is_hardware(&self) -> bool {
        self.hardware
    }

    /// Goes on without the graphics card, from the start of the file.
    pub fn give_up_hardware(&mut self) -> Result<(), Error> {
        let (pictures, first, _) = Self::start(self.ffmpeg, &self.path, false)?;
        *self = pictures;
        // The first one is decoded again if it is wanted.
        drop(first);
        Ok(())
    }

    /// Gives the decoder one more packet. Pictures before `from` that no
    /// other needs are left out.
    fn feed(&mut self, from: i64) -> Result<(), Error> {
        let call = &self.ffmpeg.call;
        // SAFETY: all objects are live.
        unsafe {
            if !std::mem::take(&mut self.waiting) && !self.track.read(self.room.packet) {
                self.ended = true;
                // No packet asks for what is still held back.
                (call.avcodec_send_packet)(self.codec, null());
                return Ok(());
            }
            let time = place(self.room.packet).0;
            let useless = !self.track.counted && time.is_some_and(|time| time < from);
            set_field(self.codec, codec::SKIP, if useless { abi::SKIP_UNUSED } else { abi::SKIP_NOTHING });
            let result = (call.avcodec_send_packet)(self.codec, self.room.packet);
            // What cannot be decoded is left out, unless the card is at fault.
            self.refused = if result < 0 { self.refused + 1 } else { 0 };
            if self.hardware && self.refused > 0 {
                return Err(Error::Unknown(self.ffmpeg.explain(result)));
            }
        }
        Ok(())
    }

    /// The next picture that is shown at `from` or later; none at the end.
    pub fn next(&mut self, from: i64) -> Result<Option<Still>, Error> {
        let call = &self.ffmpeg.call;
        loop {
            // SAFETY: both are live.
            let result = unsafe { (call.avcodec_receive_frame)(self.codec, self.room.frame) };
            if result < 0 {
                if self.ended {
                    if let Some(mut still) = self.held.take() {
                        still.until = i64::MAX;
                        return Ok(Some(still));
                    }
                    return Ok(None);
                }
                if result != abi::AGAIN && self.hardware {
                    return Err(Error::Unknown(self.ffmpeg.explain(result)));
                }
                self.feed(from)?;
                continue;
            }
            // SAFETY: a decoded frame.
            let mut time = unsafe { field::<i64>(self.room.frame, frame::TIME) };
            if self.track.counted {
                // SAFETY: as above.
                let kind: c_int = unsafe { field(self.room.frame, frame::PICTURE) };
                if self.at_key && kind == abi::BETWEEN {
                    continue;
                }
                self.at_key = false;
                time = self.count * self.track.step;
                self.count += 1;
            } else if time == abi::NO_TIME {
                time = self.last.map_or(0, |last| last + self.track.step);
            }
            // Never back: what a broken file shows twice is shown once.
            if self.last.is_some_and(|last| time <= last) {
                continue;
            }
            self.began.get_or_insert(time);
            self.last = Some(time);
            let done = self.held.take().map(|mut still| {
                still.until = time;
                still
            });
            if time >= from {
                self.held = Some(self.take(time)?);
            }
            if done.is_some() {
                return Ok(done);
            }
        }
    }

    /// Moves the decoded picture to a new frame, and to memory if it is still
    /// on the graphics card.
    fn take(&mut self, time: i64) -> Result<Still, Error> {
        let call = &self.ffmpeg.call;
        // SAFETY: the frame was just filled; the new one is freed by `Still`.
        unsafe {
            let still = Still { ffmpeg: self.ffmpeg, frame: (call.av_frame_alloc)(), time, until: i64::MAX };
            if still.frame.is_null() {
                return Err(Error::memory());
            }
            let of = (call.av_pix_fmt_desc_get)(field(self.room.frame, frame::FORMAT));
            if !of.is_null() && field::<u64>(of, pixels::FLAGS) & abi::ON_GPU != 0 {
                let mut result = (call.av_hwframe_transfer_data)(still.frame, self.room.frame, 0);
                if result >= 0 {
                    result = (call.av_frame_copy_props)(still.frame, self.room.frame);
                }
                (call.av_frame_unref)(self.room.frame);
                if result < 0 {
                    return Err(Error::Unknown(self.ffmpeg.explain(result)));
                }
                // The decoder leaves this to whoever fetches the pixels.
                (call.av_frame_apply_cropping)(still.frame, abi::CROP_UNALIGNED);
            } else {
                // Without the card after all: then with all processors.
                self.hardware = false;
                (call.av_frame_move_ref)(still.frame, self.room.frame);
            }
            Ok(still)
        }
    }

    /// Goes to a place from which the picture shown at `ticks` can be
    /// decoded, and on to it. `tries` counts the times it went too far.
    pub fn seek(&mut self, ticks: i64, index: &Index, tries: usize) -> Result<(), Error> {
        self.held = None;
        (self.began, self.last) = (None, None);
        (self.waiting, self.ended) = (false, false);
        let gone = if self.track.counted {
            // Without all of it there is no telling which picture is which.
            index.whole && tries < 3 && index.key(ticks, tries).is_some_and(|key| self.go_to(key))
        } else if let Some(key) = index.key(ticks, tries) {
            tries < 6 && self.go_to(key)
        } else if index.whole {
            false
        } else {
            let earlier = [0.0, 1.0, 5.0, 25.0].get(tries).map(|&seconds| ticks - self.track.clock.ticks(seconds));
            earlier.is_some_and(|ticks| {
                self.jump(ticks, abi::SEEK_BACKWARD)
                    && self.find(|p| if p.is_key { Ordering::Equal } else { Ordering::Less })
            })
        };
        if gone {
            // SAFETY: the decoder is live, and nothing of it is borrowed.
            unsafe { (self.ffmpeg.call.avcodec_flush_buffers)(self.codec) };
            return Ok(());
        }
        let hardware = self.hardware;
        let counted = self.track.counted;
        self.track = Track::open(self.ffmpeg, &self.path)?;
        self.track.counted = counted;
        (self.count, self.at_key) = (0, false);
        let decoder = Self::decoder(self.ffmpeg, &self.track, hardware)?;
        // SAFETY: the old one is not used again.
        unsafe { (self.ffmpeg.call.avcodec_free_context)(&mut self.codec) };
        self.codec = decoder;
        Ok(())
    }

    /// Whether the first picture after the last jump is already later.
    pub fn is_too_far(&self, ticks: i64) -> bool {
        self.began.is_some_and(|began| began > ticks)
    }

    fn jump(&mut self, to: i64, how: c_int) -> bool {
        // SAFETY: the file is open.
        unsafe { (self.ffmpeg.call.av_seek_frame)(self.track.input.at, self.track.number, to, how) >= 0 }
    }

    /// Reads on to the packet that is wanted; false if there is none, or it
    /// is already past.
    fn find(&mut self, compare: impl Fn(&Packet) -> Ordering) -> bool {
        while self.track.read(self.room.packet) {
            match compare(&place(self.room.packet).1) {
                Ordering::Less => {}
                Ordering::Equal => {
                    self.waiting = true;
                    return true;
                }
                Ordering::Greater => return false,
            }
        }
        false
    }

    /// Reads up to the packet of `key`.
    fn go_to(&mut self, key: Key) -> bool {
        self.count = i64::from(key.number);
        self.at_key = true;
        let second = self.track.clock.ticks(1.0);
        // Only what is sure to be the same however one got there: the times
        // of decoding are guessed anew after a jump.
        let compare = |p: &Packet| {
            if key.byte >= 0 && p.byte >= 0 { p.byte.cmp(&key.byte) } else { p.decode.cmp(&key.decode) }
        };
        // Some files are searched by the one time, some by the other.
        let places = [(!self.track.counted).then_some(key.time), Some(key.decode), Some(key.decode - 2 * second)];
        for to in places.into_iter().flatten() {
            if self.jump(to, abi::SEEK_BACKWARD) && self.find(compare) {
                return true;
            }
        }
        key.byte >= 0 && self.jump(key.byte, abi::SEEK_BYTE) && self.find(compare)
    }
}

impl Drop for Pictures {
    fn drop(&mut self) {
        // SAFETY: allocated in `decoder`, and freed only here.
        unsafe { (self.ffmpeg.call.avcodec_free_context)(&mut self.codec) }
    }
}
