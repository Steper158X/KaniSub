//! Checks the places of FFmpeg's fields against its headers, for when the
//! version changes. Prints C that only compiles if they are right:
//!
//! ```text
//! cargo run -q -p kanisub-media --example places > places.c
//! clang -fsyntax-only -I .tools/ffmpeg/include places.c
//! ```

use kanisub_media::ffmpeg::abi::{self, AVCODEC, AVFORMAT, AVUTIL, PLACES, SWRESAMPLE};

fn main() {
    println!("#include <stddef.h>\n#include <libavcodec/avcodec.h>\n#include <libavformat/avformat.h>");
    println!("#include <libavutil/hwcontext.h>\n#include <libavutil/pixdesc.h>");
    println!("#include <libswresample/swresample.h>");
    for (name, version) in
        [("LIBAVUTIL", AVUTIL), ("LIBAVCODEC", AVCODEC), ("LIBAVFORMAT", AVFORMAT), ("LIBSWRESAMPLE", SWRESAMPLE)]
    {
        println!("_Static_assert({name}_VERSION_MAJOR == {version}, \"{name}\");");
    }
    let numbers = [
        ("AVSEEK_SIZE", abi::SEEK_SIZE),
        ("AVSEEK_FORCE", abi::SEEK_FORCE),
        ("AV_PKT_FLAG_KEY", abi::IS_KEY),
        ("AV_PKT_FLAG_DISCARD", abi::IS_HIDDEN),
        ("PARSER_FLAG_COMPLETE_FRAMES", abi::WHOLE_PACKETS),
        ("AV_PICTURE_TYPE_B", abi::BETWEEN),
        ("AVDISCARD_DEFAULT", abi::SKIP_NOTHING),
        ("AVDISCARD_NONREF", abi::SKIP_UNUSED),
        ("AV_HWDEVICE_TYPE_D3D11VA", abi::D3D11),
        ("AV_PKT_DATA_DISPLAYMATRIX", abi::DISPLAY_MATRIX),
        ("AV_FRAME_CROP_UNALIGNED", abi::CROP_UNALIGNED),
        ("AV_PIX_FMT_FLAG_BE", abi::BIG_ENDIAN as i32),
        ("AV_PIX_FMT_FLAG_PAL", abi::PALETTE as i32),
        ("AV_PIX_FMT_FLAG_BITSTREAM", abi::BITSTREAM as i32),
        ("AV_PIX_FMT_FLAG_HWACCEL", abi::ON_GPU as i32),
        ("AV_PIX_FMT_FLAG_RGB", abi::RGB as i32),
        ("AV_PIX_FMT_FLAG_BAYER", abi::BAYER as i32),
        ("AV_PIX_FMT_FLAG_FLOAT", abi::FLOAT as i32),
        ("sizeof(AVComponentDescriptor)", size_of::<abi::Channel>() as i32),
        ("offsetof(AVComponentDescriptor, step)", std::mem::offset_of!(abi::Channel, step) as i32),
        ("offsetof(AVComponentDescriptor, shift)", std::mem::offset_of!(abi::Channel, shift) as i32),
        ("offsetof(AVComponentDescriptor, depth)", std::mem::offset_of!(abi::Channel, depth) as i32),
    ];
    for (name, number) in numbers {
        println!("_Static_assert({name} == {number}, \"{name}\");");
    }
    for (of, field, at) in PLACES {
        println!("_Static_assert(offsetof({of}, {field}) == {at}, \"{of}.{field}\");");
    }
}
