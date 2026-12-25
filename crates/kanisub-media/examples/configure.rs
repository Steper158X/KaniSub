//! Prints how the FFmpeg in use was built, for tools/ffmpeg/configure.txt.

fn main() {
    let ffmpeg = kanisub_media::ffmpeg::get().unwrap();
    println!("{}\n\n{}", ffmpeg.license(), ffmpeg.configuration());
}
