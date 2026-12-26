//! An open file and what is in it.

use std::ffi::{CString, c_int};
use std::path::Path;
use std::ptr::{null, null_mut};

use super::abi::{self, Opaque, Rational, codec, field, format, input, parameters, set_field, stream};
use super::lean::Lean;
use super::{Ffmpeg, text};
use crate::sound::Error;

/// Formats that are nothing but packets: the times in them are made up from
/// the start of the file, so they are counted here and found again by byte.
pub const BARE: [&str; 9] = ["aac", "ac3", "ac4", "dts", "dtshd", "eac3", "loas", "mlp", "truehd"];

pub type Ptr = *mut Opaque;

/// An open file.
pub struct Input {
    pub ffmpeg: &'static Ffmpeg,
    pub at: Ptr,
    /// What it is read through, if not by FFmpeg itself.
    _lean: Option<Lean>,
}

impl Input {
    pub fn open(ffmpeg: &'static Ffmpeg, path: &Path) -> Result<Self, Error> {
        // Said to be a file, or a name such as "concat:a" is an instruction.
        let name = CString::new(format!("file:{}", path.display())).map_err(|e| Error::Unknown(e.to_string()))?;
        let lean = Lean::open(ffmpeg, path);
        let mut at = lean.as_ref().map_or(null_mut(), Lean::context);
        // SAFETY: opening allocates `at` where it is null, and frees it on
        // failure. What it is read through is kept as long.
        let result = unsafe { (ffmpeg.call.avformat_open_input)(&mut at, name.as_ptr(), null(), null_mut()) };
        if result < 0 {
            return Err(Error::Unknown(ffmpeg.explain(result)));
        }
        let input = Input { ffmpeg, at, _lean: lean };
        // SAFETY: `at` is open.
        let result = unsafe { (ffmpeg.call.avformat_find_stream_info)(at, null_mut()) };
        if result < 0 { Err(Error::Unknown(ffmpeg.explain(result))) } else { Ok(input) }
    }

    pub fn streams(&self) -> Vec<*mut Opaque> {
        // SAFETY: an open file has this many streams, and they live as long.
        unsafe {
            let count: u32 = field(self.at, format::STREAM_COUNT);
            let streams: *const Ptr = field(self.at, format::STREAMS);
            (0..count as usize).map(|i| streams.add(i).read()).collect()
        }
    }

    pub fn name(&self) -> String {
        // SAFETY: an open file has a format, which has a name.
        unsafe { text(field(field::<*const Opaque>(self.at, format::INPUT), input::NAME)) }
    }

    /// The time that counts as zero, in samples at `rate`: that of the first
    /// picture, for that is what the video shows at zero. Without pictures it
    /// is zero, or the first sample where clocks start anywhere.
    pub fn origin(&self, sound: *const Opaque, rate: u32) -> i64 {
        // SAFETY: fields of live streams.
        let first = |s: *const Opaque| unsafe {
            let start: i64 = field(s, stream::START);
            if start == abi::NO_TIME { 0 } else { samples(start, field(s, stream::TIME_BASE), rate) }
        };
        let picture = self.streams().into_iter().find(|&s| kind(s) == abi::VIDEO && !is_cover(s));
        // SAFETY: as above.
        let flags: c_int = unsafe { field(field::<*const Opaque>(self.at, format::INPUT), input::FLAGS) };
        match picture {
            Some(picture) => first(picture),
            None if flags & abi::FREE_CLOCK != 0 || BARE.contains(&self.name().as_str()) => first(sound),
            None => 0,
        }
    }
}

impl Input {
    /// The length the file claims for a stream, in samples from time zero.
    pub fn length(&self, s: *const Opaque, rate: u32) -> i64 {
        // SAFETY: fields of the live file and stream.
        unsafe {
            let (start, length): (i64, i64) = (field(s, stream::START), field(s, stream::DURATION));
            if length != abi::NO_TIME && length > 0 {
                let start = if start == abi::NO_TIME { 0 } else { start };
                return samples(start + length, field(s, stream::TIME_BASE), rate) - self.origin(s, rate);
            }
            let length: i64 = field(self.at, format::DURATION);
            samples(length.max(0), Rational { num: 1, den: abi::MICROSECONDS as c_int }, rate)
        }
    }
}

impl Drop for Input {
    fn drop(&mut self) {
        // SAFETY: open, and closed only here, before what it is read through.
        unsafe { (self.ffmpeg.call.avformat_close_input)(&mut self.at) }
    }
}

/// `time` in samples at `rate`, to the nearest.
pub fn samples(time: i64, base: Rational, rate: u32) -> i64 {
    let (up, down) = (i128::from(time) * i128::from(base.num) * i128::from(rate), i128::from(base.den.max(1)));
    ((2 * up + down).div_euclid(2 * down)) as i64
}

pub fn kind(s: *const Opaque) -> c_int {
    // SAFETY: every stream has parameters.
    unsafe { field(field::<*const Opaque>(s, stream::PARAMETERS), parameters::KIND) }
}

pub fn is_cover(s: *const Opaque) -> bool {
    // SAFETY: a field of a live stream.
    unsafe { field::<c_int>(s, stream::DISPOSITION) & abi::IS_COVER != 0 }
}

/// A new decoder for a stream.
///
/// # Safety
/// `s` is a live stream.
pub unsafe fn start(ffmpeg: &Ffmpeg, s: *const Opaque) -> Result<Ptr, Error> {
    // SAFETY: the caller's promise; what is allocated is freed on failure.
    unsafe {
        let of: *const Opaque = field(s, stream::PARAMETERS);
        let number = field(of, parameters::CODEC);
        let decoder = (ffmpeg.call.avcodec_find_decoder)(number);
        if decoder.is_null() {
            return Err(Error::Unknown(format!("no decoder for {}", text((ffmpeg.call.avcodec_get_name)(number)))));
        }
        let mut context = (ffmpeg.call.avcodec_alloc_context3)(decoder);
        if context.is_null() {
            return Err(Error::Unknown("out of memory".into()));
        }
        let mut result = (ffmpeg.call.avcodec_parameters_to_context)(context, of);
        if result >= 0 {
            // It takes encoder delay off the times only when told this.
            set_field(context, codec::PACKET_TIME_BASE, field::<Rational>(s, stream::TIME_BASE));
            result = (ffmpeg.call.avcodec_open2)(context, decoder, null_mut());
        }
        if result < 0 {
            (ffmpeg.call.avcodec_free_context)(&mut context);
            return Err(Error::Unknown(ffmpeg.explain(result)));
        }
        Ok(context)
    }
}

/// A tag of a stream; empty if it has none.
///
/// # Safety
/// `s` is a live stream.
pub unsafe fn tag(ffmpeg: &Ffmpeg, s: *const Opaque, key: &std::ffi::CStr) -> String {
    // SAFETY: the caller's promise; a missing dictionary is null, which the
    // lookup accepts.
    unsafe {
        let entry = (ffmpeg.call.av_dict_get)(field(s, stream::METADATA), key.as_ptr(), null(), 0);
        if entry.is_null() { String::new() } else { text((*entry).value) }
    }
}
