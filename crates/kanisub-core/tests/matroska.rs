//! A file FFmpeg made, held against what FFmpeg takes out of it again.
//! `tools/bench/compare_mkv.py` does the same with larger files.

use std::io::Cursor;

use kanisub_core::{Document, Format, matroska};

const FILE: &[u8] = include_bytes!("data/subtitles.mks");

fn lines(document: &Document) -> Vec<(i32, i32, String, String, String)> {
    let line = |(span, line): (kanisub_core::Span, &kanisub_core::Line)| {
        (span.start, span.end, line.style.to_string(), line.actor.to_string(), line.text.to_string())
    };
    document.iter().map(line).collect()
}

fn same_as(at: usize, format: Format, theirs: &str) {
    let track = &matroska::tracks(Cursor::new(FILE)).unwrap()[at];
    assert_eq!(track.format, Some(format));
    let taken = track.take(Cursor::new(FILE), |_| true).unwrap();
    assert!(!taken.is_cut);
    let theirs = format.read(theirs).unwrap().document;
    assert_eq!(lines(&taken.loaded.document), lines(&theirs));
    assert!(theirs.len() > 10);
    assert_eq!(taken.loaded.document.styles().len(), theirs.styles().len());
}

#[test]
fn ass_as_ffmpeg_takes_it() {
    same_as(0, Format::Ass, include_str!("data/ffmpeg.ass"));
}

#[test]
fn srt_as_ffmpeg_takes_it() {
    same_as(1, Format::Srt, include_str!("data/ffmpeg.srt"));
}

/// `variable.mkv` of `kanisub-media` with a script and four files attached by
/// FFmpeg: `box.ttf` twice, once with a name that leads out of its folder,
/// text that says it is a font, and a note.
#[test]
fn files_ffmpeg_attached() {
    const FILE: &[u8] = include_bytes!("data/attached.mkv");
    const FONT: &[u8] = include_bytes!("../../kanisub-media/tests/data/box.ttf");
    let found = matroska::attachments(Cursor::new(FILE), || true).unwrap();
    assert!(!found.is_cut);
    let said: Vec<_> = found.files.iter().map(|f| (f.name.as_str(), f.kind.as_str(), f.is_font())).collect();
    assert_eq!(
        said,
        [
            ("box.ttf", "font/ttf", true),
            ("..\\..\\box.ttf", "application/x-truetype-font", true),
            ("broken.ttf", "font/ttf", true),
            ("note.txt", "text/plain", false)
        ]
    );
    let bytes = |at: usize| found.files[at].read(Cursor::new(FILE)).unwrap();
    assert!(bytes(0) == FONT && bytes(1) == FONT);
    assert_eq!(bytes(3).trim_ascii_end(), b"a note");
}
