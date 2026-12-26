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
/// What a file is asked besides where to go: its size. The other is a hint.
pub const SEEK_SIZE: c_int = 0x10000;
pub const SEEK_FORCE: c_int = 0x20000;
pub const LOG_QUIET: c_int = -8;
pub const IS_DEFAULT: c_int = 1;
pub const IS_COVER: c_int = 1 << 10;
/// Of a packet: decoding can start here.
pub const IS_KEY: c_int = 1;
/// Of a packet: it is decoded for the others and not shown.
pub const IS_HIDDEN: c_int = 4;
/// Of a parser: what it gets are whole packets.
pub const WHOLE_PACKETS: c_int = 1;
/// `pict_type`: made from pictures shown before and after it.
pub const BETWEEN: c_int = 3;
/// `skip_frame`: nothing, or pictures no other is made from.
pub const SKIP_NOTHING: c_int = 0;
pub const SKIP_UNUSED: c_int = 8;
pub const D3D11: c_int = 7;
pub const DISPLAY_MATRIX: c_int = 5;
pub const CROP_UNALIGNED: c_int = 1;
/// Flags of a pixel format.
pub const BIG_ENDIAN: u64 = 1;
pub const PALETTE: u64 = 1 << 1;
pub const BITSTREAM: u64 = 1 << 2;
pub const ON_GPU: u64 = 1 << 3;
pub const RGB: u64 = 1 << 5;
pub const BAYER: u64 = 1 << 8;
pub const FLOAT: u64 = 1 << 9;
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
        READER = 32, "pb";
        STREAM_COUNT = 44, "nb_streams";
        STREAMS = 48, "streams";
        DURATION = 104, "duration";
    }
    reader("AVIOContext") {
        BUFFER = 8, "buffer";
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
        RATE = 88, "avg_frame_rate";
        SHAPE = 72, "sample_aspect_ratio";
    }
    parameters("AVCodecParameters") {
        KIND = 0, "codec_type";
        CODEC = 4, "codec_id";
        SIDE_DATA = 32, "coded_side_data";
        SIDE_DATA_COUNT = 40, "nb_coded_side_data";
        WIDTH = 72, "width";
        HEIGHT = 76, "height";
        CHANNELS = 132, "ch_layout.nb_channels";
        RATE = 152, "sample_rate";
    }
    codec("AVCodecContext") {
        PACKET_TIME_BASE = 92, "pkt_timebase";
        DEVICE = 560, "hw_device_ctx";
        THREADS = 656, "thread_count";
        SKIP = 704, "skip_frame";
    }
    frame("AVFrame") {
        DATA = 0, "data";
        STRIDES = 64, "linesize";
        WIDTH = 104, "width";
        HEIGHT = 108, "height";
        SHAPE = 124, "sample_aspect_ratio";
        RANGE = 280, "color_range";
        PRIMARIES = 284, "color_primaries";
        TRANSFER = 288, "color_trc";
        PICTURE = 120, "pict_type";
        MATRIX = 292, "colorspace";
        CHROMA_PLACE = 296, "chroma_location";
        PLANES = 96, "extended_data";
        SAMPLES = 112, "nb_samples";
        FORMAT = 116, "format";
        RATE = 180, "sample_rate";
        TIME = 304, "best_effort_timestamp";
        CHANNELS = 388, "ch_layout.nb_channels";
    }
    packet("AVPacket") {
        BYTES = 24, "data";
        SIZE = 32, "size";
        TIME = 8, "pts";
        DECODE_TIME = 16, "dts";
        FLAGS = 40, "flags";
        LENGTH = 64, "duration";
        STREAM = 36, "stream_index";
        POSITION = 72, "pos";
    }
    parser("AVCodecParserContext") {
        PICTURE = 40, "pict_type";
        FLAGS = 184, "flags";
    }
    pixels("AVPixFmtDescriptor") {
        CHANNELS = 8, "nb_components";
        CHROMA_WIDTH = 9, "log2_chroma_w";
        CHROMA_HEIGHT = 10, "log2_chroma_h";
        FLAGS = 16, "flags";
        CHANNEL = 24, "comp";
    }
    side_data("AVPacketSideData") {
        DATA = 0, "data";
        SIZE = 8, "size";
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

/// `AVComponentDescriptor`: where a pixel format keeps one of its channels.
#[derive(Debug, Clone, Copy)]
#[repr(C)]
pub struct Channel {
    pub plane: c_int,
    /// Bytes from one pixel to the next.
    pub step: c_int,
    pub offset: c_int,
    /// Bits below the value, and in it.
    pub shift: c_int,
    pub depth: c_int,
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
/// How FFmpeg reads what is not a file of its own, and goes elsewhere in it.
pub type Read = unsafe extern "C" fn(*mut c_void, *mut u8, c_int) -> c_int;
pub type Seek = unsafe extern "C" fn(*mut c_void, i64, c_int) -> i64;

functions! {
    avutil {
        avutil_version: fn() -> u32;
        av_log_set_level: fn(c_int);
        av_malloc: fn(usize) -> *mut c_void;
        av_free: fn(*mut c_void);
        av_strerror: fn(c_int, *mut c_char, usize) -> c_int;
        av_dict_get: fn(*const Opaque, *const c_char, *const Entry, c_int) -> *const Entry;
        av_opt_set: fn(Ptr, *const c_char, *const c_char, c_int) -> c_int;
        av_frame_alloc: fn() -> Ptr;
        av_frame_free: fn(*mut Ptr);
        av_frame_move_ref: fn(Ptr, Ptr);
        av_frame_unref: fn(Ptr);
        av_frame_copy_props: fn(Ptr, *const Opaque) -> c_int;
        av_frame_apply_cropping: fn(Ptr, c_int) -> c_int;
        av_hwdevice_ctx_create: fn(*mut Ptr, c_int, *const c_char, Ptr, c_int) -> c_int;
        av_hwframe_transfer_data: fn(Ptr, *const Opaque, c_int) -> c_int;
        av_buffer_ref: fn(*const Opaque) -> Ptr;
        av_buffer_unref: fn(*mut Ptr);
        av_pix_fmt_desc_get: fn(c_int) -> *const Opaque;
        av_get_pix_fmt_name: fn(c_int) -> *const c_char;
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
        av_parser_init: fn(c_int) -> Ptr;
        av_parser_parse2: fn(Ptr, Ptr, *mut *const u8, *mut c_int, *const u8, c_int, i64, i64, i64) -> c_int;
        av_parser_close: fn(Ptr);
        av_packet_side_data_get: fn(*const Opaque, c_int, c_int) -> *const Opaque;
    }
    avformat {
        avformat_version: fn() -> u32;
        avformat_alloc_context: fn() -> Ptr;
        avio_alloc_context: fn(*mut c_void, c_int, c_int, *mut c_void, Read, *const c_void, Seek) -> Ptr;
        avio_context_free: fn(*mut Ptr);
        avformat_open_input: fn(*mut Ptr, *const c_char, *const Opaque, *mut c_void) -> c_int;
        avformat_close_input: fn(*mut Ptr);
        avformat_find_stream_info: fn(Ptr, *mut c_void) -> c_int;
        av_read_frame: fn(Ptr, Ptr) -> c_int;
        av_seek_frame: fn(Ptr, c_int, i64, c_int) -> c_int;
    }
}
