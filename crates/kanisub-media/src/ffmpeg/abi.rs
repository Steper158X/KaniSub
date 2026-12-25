//! The part of FFmpeg's C interface KaniSub uses, written by hand: a handful
//! of functions, and the fields it reads at the places they have in this one
//! major version. `examples/places.rs` compares these places with the headers.

use std::ffi::{c_char, c_int, c_void};

/// The major versions these places are true for: FFmpeg 9.
pub const AVUTIL: u32 = 61;
pub const AVCODEC: u32 = 63;
pub const AVFORMAT: u32 = 63;
pub const SWRESAMPLE: u32 = 7;

pub const AGAIN: c_int = -11;
pub const END: c_int = -0x2046_4F45;
pub const NO_TIME: i64 = i64::MIN;
/// `AV_TIME_BASE`, of [`format::DURATION`].
pub const MICROSECONDS: i64 = 1_000_000;
pub const VIDEO: c_int = 0;
pub const AUDIO: c_int = 1;
pub const DISCARD_ALL: c_int = 48;
pub const SEEK_BACKWARD: c_int = 1;
pub const SEEK_BYTE: c_int = 2;
pub const LOG_QUIET: c_int = -8;
pub const IS_DEFAULT: c_int = 1;
pub const IS_COVER: c_int = 1 << 10;
/// Of an input format: its clock starts anywhere (MPEG streams).
pub const FREE_CLOCK: c_int = 0x200;

#[derive(Debug, Clone, Copy, PartialEq)]
#[repr(C)]
pub struct Rational {
    pub num: c_int,
    pub den: c_int,
}

/// A structure of FFmpeg's, only ever behind a pointer.
#[repr(C)]
pub struct Opaque([u8; 0]);

/// Byte offsets of fields, by the structure they are in.
macro_rules! places {
    ($($module:ident($c:literal) { $($name:ident = $at:literal, $field:literal;)* })*) => {
        $(pub mod $module { $(pub const $name: usize = $at;)* })*
        /// All of them with their C names.
        pub const PLACES: &[(&str, &str, usize)] = &[$($(($c, $field, $at)),*),*];
    };
}

places! {
    format("AVFormatContext") {
        INPUT = 8, "iformat";
        STREAM_COUNT = 44, "nb_streams";
        STREAMS = 48, "streams";
        DURATION = 104, "duration";
    }
    input("AVInputFormat") {
        NAME = 0, "name";
        FLAGS = 16, "flags";
    }
    stream("AVStream") {
        PARAMETERS = 16, "codecpar";
        TIME_BASE = 32, "time_base";
        START = 40, "start_time";
        DURATION = 48, "duration";
        DISPOSITION = 64, "disposition";
        DISCARD = 68, "discard";
        METADATA = 80, "metadata";
    }
    parameters("AVCodecParameters") {
        KIND = 0, "codec_type";
        CODEC = 4, "codec_id";
        CHANNELS = 132, "ch_layout.nb_channels";
        RATE = 152, "sample_rate";
    }
    codec("AVCodecContext") {
        PACKET_TIME_BASE = 92, "pkt_timebase";
    }
    frame("AVFrame") {
        PLANES = 96, "extended_data";
        SAMPLES = 112, "nb_samples";
        FORMAT = 116, "format";
        RATE = 180, "sample_rate";
        TIME = 304, "best_effort_timestamp";
        CHANNELS = 388, "ch_layout.nb_channels";
    }
    packet("AVPacket") {
        TIME = 8, "pts";
        DECODE_TIME = 16, "dts";
        LENGTH = 64, "duration";
        STREAM = 36, "stream_index";
        POSITION = 72, "pos";
    }
}

/// Reads the field at `place` of the structure at `of`.
///
/// # Safety
/// `of` points to a live structure that has a `T` at `place`.
pub unsafe fn field<T: Copy>(of: *const Opaque, place: usize) -> T {
    // SAFETY: the caller's promise; FFmpeg aligns fields as C does.
    unsafe { of.cast::<u8>().add(place).cast::<T>().read() }
}

/// Writes it.
///
/// # Safety
/// As [`field`], and nothing else reads it meanwhile.
pub unsafe fn set_field<T>(of: *mut Opaque, place: usize, value: T) {
    // SAFETY: the caller's promise.
    unsafe { of.cast::<u8>().add(place).cast::<T>().write(value) }
}

/// The key and the value of an entry of an `AVDictionary`.
#[repr(C)]
pub struct Entry {
    pub key: *const c_char,
    pub value: *const c_char,
}

/// How a function table is written: the C name, then its type.
macro_rules! functions {
    ($($library:ident { $($name:ident: fn($($arg:ty),*) $(-> $out:ty)?;)* })*) => {
        /// FFmpeg's functions, taken from the loaded libraries.
        pub struct Functions { $($(pub $name: unsafe extern "C" fn($($arg),*) $(-> $out)?,)*)* }

        /// The libraries they are in.
        pub struct Libraries { $(pub $library: libloading::Library),* }

        impl Functions {
            /// # Safety
            /// The libraries are FFmpeg's of the versions above, and stay
            /// loaded as long as the functions are used.
            pub unsafe fn of(libraries: &Libraries) -> Result<Self, libloading::Error> {
                // SAFETY: the caller's promise.
                unsafe {
                    Ok(Functions { $($($name: *libraries.$library.get(concat!(stringify!($name), "\0"))?,)*)* })
                }
            }
        }
    };
}

type Ptr = *mut Opaque;

functions! {
    avutil {
        avutil_version: fn() -> u32;
        av_log_set_level: fn(c_int);
        av_strerror: fn(c_int, *mut c_char, usize) -> c_int;
        av_dict_get: fn(*const Opaque, *const c_char, *const Entry, c_int) -> *const Entry;
        av_opt_set: fn(Ptr, *const c_char, *const c_char, c_int) -> c_int;
        av_frame_alloc: fn() -> Ptr;
        av_frame_free: fn(*mut Ptr);
    }
    swresample {
        swresample_version: fn() -> u32;
    }
    avcodec {
        avcodec_version: fn() -> u32;
        avcodec_license: fn() -> *const c_char;
        avcodec_configuration: fn() -> *const c_char;
        avcodec_get_name: fn(c_int) -> *const c_char;
        avcodec_find_decoder_by_name: fn(*const c_char) -> *const Opaque;
        avcodec_find_decoder: fn(c_int) -> *const Opaque;
        avcodec_alloc_context3: fn(*const Opaque) -> Ptr;
        avcodec_free_context: fn(*mut Ptr);
        avcodec_parameters_to_context: fn(Ptr, *const Opaque) -> c_int;
        avcodec_open2: fn(Ptr, *const Opaque, *mut c_void) -> c_int;
        avcodec_send_packet: fn(Ptr, *const Opaque) -> c_int;
        avcodec_receive_frame: fn(Ptr, Ptr) -> c_int;
        avcodec_flush_buffers: fn(Ptr);
        av_packet_alloc: fn() -> Ptr;
        av_packet_free: fn(*mut Ptr);
        av_packet_unref: fn(Ptr);
    }
    avformat {
        avformat_version: fn() -> u32;
        avformat_open_input: fn(*mut Ptr, *const c_char, *const Opaque, *mut c_void) -> c_int;
        avformat_close_input: fn(*mut Ptr);
        avformat_find_stream_info: fn(Ptr, *mut c_void) -> c_int;
        av_read_frame: fn(Ptr, Ptr) -> c_int;
        av_seek_frame: fn(Ptr, c_int, i64, c_int) -> c_int;
    }
}
