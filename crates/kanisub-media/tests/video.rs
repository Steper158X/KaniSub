//! Whole videos, made by `data/make_video.py`: every picture shows its number.
#![cfg(not(target_arch = "wasm32"))]

mod common;

use std::sync::{Arc, mpsc};
use std::time::Duration;

use kanisub_core::ass;
use kanisub_core::document::{Line, Span};
use kanisub_core::timecodes::{Framerate, Rounding};
use kanisub_media::Missing;
use kanisub_media::subtitles::Lacking;
use kanisub_media::video::index::{Index, Indexes};
use kanisub_media::video::{Blank, Error, Shown, Tellers, Video, Want};

struct Open {
    video: Video,
    pictures: mpsc::Receiver<Shown>,
    indexes: mpsc::Receiver<Arc<Index>>,
    lacking: mpsc::Receiver<Result<Lacking, Missing>>,
}

fn listen(open: impl FnOnce(Tellers) -> Result<Video, Error>) -> Result<Open, Error> {
    let ((tell, pictures), (tell_index, indexes)) = (mpsc::channel(), mpsc::channel());
    let (tell_lacking, lacking) = mpsc::channel();
    let tellers = Tellers {
        picture: Box::new(move |shown| drop(tell.send(shown))),
        index: Box::new(move |index| drop(tell_index.send(index))),
        lacking: Box::new(move |lacking| drop(tell_lacking.send(lacking))),
    };
    let video = open(tellers)?;
    Ok(Open { video, pictures, indexes, lacking })
}

fn try_open(name: &str, hardware: bool, kept: Option<Indexes>) -> Result<Open, Error> {
    listen(|tellers| Video::open(&common::data(name), hardware, kept, tellers))
}

fn open(name: &str, hardware: bool) -> Open {
    try_open(name, hardware, None).unwrap_or_else(|e| panic!("{name}: {e}. Run tools/ffmpeg/fetch.ps1 first."))
}

/// The number a picture shows.
fn number(shown: &Shown) -> u32 {
    (0..8).fold(0, |number, bit| {
        let at = (shown.height / 2 * shown.width + (bit * 2 + 1) * shown.width / 16) * 4;
        number * 2 + u32::from(shown.pixels[at] > 128)
    })
}

impl Open {
    fn whole(&self) -> Arc<Index> {
        loop {
            let index = self.indexes.recv_timeout(Duration::from_secs(20)).expect("an index");
            if index.whole {
                return index;
            }
        }
    }

    /// Waits for the picture at this time, whatever comes before it.
    fn at(&self, ms: i32) -> Shown {
        loop {
            let shown = self.pictures.recv_timeout(Duration::from_secs(20)).expect("a picture");
            if shown.milliseconds == ms {
                return shown;
            }
        }
    }
}

#[test]
fn every_picture_is_found_by_number_and_by_time() {
    let names = ["h264.mp4", "variable.mkv", "hevc.mkv", "av1.mp4", "vp9.mkv", "counted.avi"];
    for name in names.into_iter().chain(["attached.mkv", "attached-last.mkv"]) {
        // Machines without a graphics card check the same thing twice.
        for hardware in [false, true] {
            let open = open(name, hardware);
            let rate = open.whole().framerate().unwrap();
            assert_eq!(open.video.index().times.len(), 90, "{name}");
            assert_eq!(number(&open.at(0)), 0, "{name}");
            for wanted in [1, 2, 45, 44, 43, 12, 89, 30, 29, 41, 42, 0, 71, 72, 73] {
                let ms = rate.time_at(wanted, Rounding::Exact);
                open.video.want(Want::Number(wanted as u32));
                assert_eq!(number(&open.at(ms)), wanted as u32, "{name} {hardware}");
                open.video.want(Want::At(0));
                if wanted > 0 {
                    assert_eq!(number(&open.at(0)), 0, "{name} {hardware}");
                }
                open.video.want(Want::At(rate.time_at(wanted + 1, Rounding::Exact) - 1));
                if wanted > 0 {
                    assert_eq!(number(&open.at(ms)), wanted as u32, "{name} {hardware}");
                }
            }
        }
    }
}

#[test]
fn a_changing_rate_keeps_its_times() {
    let rate = open("variable.mkv", false).whole().framerate().unwrap();
    let times = [28, 29, 30, 31, 40, 41, 42].map(|frame| rate.time_at(frame, Rounding::Exact));
    assert_eq!(times, [1168, 1210, 2251, 2293, 2668, 2670, 2752]);
}

#[test]
fn pictures_that_cannot_be_decoded_do_not_count() {
    let open = open("cut.mkv", false);
    let first = number(&open.at(0));
    let index = open.whole();
    assert_eq!(first % 24, 0, "it starts at a key");
    assert_eq!(index.times.len() as u32, 90 - first);
    let rate = index.framerate().unwrap();
    open.video.want(Want::Number(5));
    assert_eq!(number(&open.at(rate.time_at(5, Rounding::Exact))), first + 5);
}

#[test]
fn keys_are_known() {
    assert_eq!(open("h264.mp4", false).whole().keyframes(), [0, 24, 48, 72]);
}

#[test]
fn a_picture_on_its_side_is_turned() {
    let open = open("sideways.mp4", false);
    let info = open.video.info().clone();
    assert_eq!((info.width, info.height), (96, 160));
    open.video.want(Want::At(1100));
    // The columns lie on top of each other now, the first one above.
    let shown = open.at(1084);
    let number = (0..8)
        .fold(0, |number, bit| number * 2 + u32::from(shown.pixels[((bit * 20 + 10) * shown.width + 48) * 4] > 128));
    assert_eq!(number, 26);
}

#[test]
fn asking_for_many_brings_the_last() {
    let open = open("h264.mp4", false);
    for ms in (0..3500).step_by(7).chain([2000]) {
        open.video.want(Want::At(ms));
    }
    assert_eq!(number(&open.at(1960)), 47);
}

#[test]
fn an_index_is_kept_for_the_next_time() {
    let folder = std::env::temp_dir().join(format!("kanisub-video-{}", std::process::id()));
    let kept = || Some(Indexes(folder.clone()));
    let first = try_open("hevc.mkv", false, kept()).unwrap().whole();
    let again = try_open("hevc.mkv", false, kept()).unwrap();
    // It is there before anything was read.
    assert_eq!(again.video.index(), first);
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn files_without_pictures_say_so() {
    assert!(matches!(try_open("opus.opus", true, None), Err(Error::NoPicture)));
    assert!(matches!(try_open("make_video.py", true, None), Err(Error::Unknown(_))));
    assert!(matches!(try_open("not there", true, None), Err(Error::File(_))));
}

#[test]
fn a_blank_video_has_the_times_of_its_rate() {
    let blank = Blank { width: 64, height: 32, rate: (24000, 1001), count: 100, colour: [10, 20, 30], squares: true };
    let open = listen(|tellers| Ok(Video::blank(blank, tellers))).unwrap();
    let index = open.whole();
    let rate = index.framerate().unwrap();
    assert_eq!((index.times.len(), rate.time_at(24, Rounding::Exact)), (100, 1001));
    let first = open.at(0);
    assert_eq!((&first.pixels[..4], &first.pixels[8 * 4..8 * 4 + 4]), (&[10, 20, 30, 255][..], &[34, 44, 54, 255][..]));
    open.video.want(Want::At(1001));
    let next = open.at(1001);
    assert!(Arc::ptr_eq(&next.pixels, &first.pixels));
    open.video.want(Want::Number(5000));
    assert_eq!(open.pictures.recv_timeout(Duration::from_secs(20)).unwrap().ticks, 99);
}

#[test]
fn subtitles_go_by_other_times_when_told() {
    let open = open("variable.mkv", false);
    let mut script = ass::template();
    script.remove(0..script.len());
    script.insert(0, [(Span { start: 5000, end: 6000 }, Line { text: "late".into(), ..Line::default() })]);
    open.video.set_script(script);
    let index = open.whole();
    open.video.want(Want::Number(5));
    let own = open.at(open.video.info().milliseconds(index.times[5]));
    assert!(own.subtitles.is_empty());
    // A picture a second: the fifth is there when the line is.
    let slow = Framerate::from_times((0..100).map(|second| second * 1000).collect()).unwrap();
    open.video.set_rate(Some(Arc::new(slow)));
    let late = open.at(5000);
    assert!(Arc::ptr_eq(&late.pixels, &own.pixels) && !late.subtitles.is_empty());
    open.video.set_rate(None);
    assert!(open.at(own.milliseconds).subtitles.is_empty());
}

#[test]
fn subtitles_come_with_their_picture_and_an_edit_with_the_same() {
    let open = open("h264.mp4", false);
    let mut script = ass::template();
    script.remove(0..script.len());
    let text = "{\\fnThere is no such font}ภาพนี้".into();
    script.insert(0, [(Span { start: 200, end: 5000 }, Line { style: "Default".into(), text, ..Line::default() })]);
    open.video.set_script(script.clone());
    assert!(open.at(0).subtitles.is_empty());
    let info = open.video.info();
    let late = info.milliseconds(open.whole().times[12]);
    open.video.want(Want::At(late));
    let shown = open.at(late);
    assert!(late > 200 && !shown.subtitles.is_empty());
    let lacking = open.lacking.recv_timeout(Duration::from_secs(20)).unwrap().unwrap();
    assert_eq!(lacking.fonts, ["There is no such font"]);
    script.update(0, |line| line.text = "ภาพนี้เป็นภาพเดิม".into());
    open.video.set_script(script);
    let again = open.at(late);
    assert!(Arc::ptr_eq(&again.pixels, &shown.pixels) && again.subtitles.width > shown.subtitles.width / 2);
    assert_eq!(open.lacking.recv_timeout(Duration::from_secs(20)).unwrap().unwrap(), Lacking::default());
}
