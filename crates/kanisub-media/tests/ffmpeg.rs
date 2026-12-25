//! The build of FFmpeg that KaniSub is used with.

use std::ffi::CString;

use kanisub_media::ffmpeg::{self, Ffmpeg, Missing};

/// Fails without the libraries as well: they are part of what is checked.
fn ffmpeg() -> &'static Ffmpeg {
    ffmpeg::get().unwrap_or_else(|e| panic!("{e}. Run tools/ffmpeg/fetch.ps1 first."))
}

#[test]
fn it_is_under_the_lgpl_with_nothing_else_built_in() {
    let license = ffmpeg().license();
    assert!(license.starts_with("LGPL"), "{license}");
    let options = ffmpeg().configuration();
    for option in options.split_whitespace() {
        assert!(!matches!(option, "--enable-gpl" | "--enable-nonfree"), "{option}");
    }
    // What the repository says about it is what it is.
    let recorded = include_str!("../../../tools/ffmpeg/configure.txt");
    assert!(recorded.contains(options.trim()), "tools/ffmpeg/configure.txt is of another build:\n{options}");
}

#[test]
fn it_opens_the_formats_people_have() {
    let all = ["h264", "hevc", "av1", "vp9", "mpeg4", "aac", "ac3", "eac3", "opus", "dca", "truehd"];
    let missing: Vec<_> = all.into_iter().filter(|name| !ffmpeg().opens(&CString::new(*name).unwrap())).collect();
    assert!(missing.is_empty(), "{missing:?}");
}

#[test]
fn a_folder_without_it_is_named() {
    let folder = std::env::temp_dir().join("kanisub no ffmpeg here");
    let Err(missing) = Ffmpeg::load(&folder) else { panic!("loaded from nowhere") };
    assert_eq!(missing, Missing::Files(folder.clone()));
    assert!(missing.to_string().contains("kanisub no ffmpeg here"));
}

#[test]
fn a_broken_file_is_not_a_crash() {
    let folder = std::env::temp_dir().join(format!("kanisub-broken-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    for name in ["avutil-61.dll", "libavutil.so.61", "libavutil.61.dylib"] {
        std::fs::write(folder.join(name), "not a library").unwrap();
    }
    let result = Ffmpeg::load(&folder);
    std::fs::remove_dir_all(&folder).unwrap();
    assert!(matches!(result, Err(Missing::Broken(..))));
}
