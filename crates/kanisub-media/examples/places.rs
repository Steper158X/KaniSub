//! Checks the places of FFmpeg's fields against its headers, for when the
//! version changes. Prints C that only compiles if they are right:
//!
//! ```text
//! cargo run -q -p kanisub-media --example places > places.c
//! clang -fsyntax-only -I .tools/ffmpeg/include places.c
//! ```

use kanisub_media::ffmpeg::abi::{AVCODEC, AVFORMAT, AVUTIL, PLACES, SWRESAMPLE};

fn main() {
    println!("#include <stddef.h>\n#include <libavcodec/avcodec.h>\n#include <libavformat/avformat.h>");
    println!("#include <libswresample/swresample.h>");
    for (name, version) in
        [("LIBAVUTIL", AVUTIL), ("LIBAVCODEC", AVCODEC), ("LIBAVFORMAT", AVFORMAT), ("LIBSWRESAMPLE", SWRESAMPLE)]
    {
        println!("_Static_assert({name}_VERSION_MAJOR == {version}, \"{name}\");");
    }
    for (of, field, at) in PLACES {
        println!("_Static_assert(offsetof({of}, {field}) == {at}, \"{of}.{field}\");");
    }
}
