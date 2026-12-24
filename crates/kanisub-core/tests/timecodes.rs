// Copyright 2026 KaniSub contributors
// SPDX-License-Identifier: Apache-2.0 AND ISC
//
// Ported from Aegisub tests/tests/vfr.cpp and keyframe.cpp (commit b8896988).
// Copyright (c) 2010-2011, Thomas Goyne <plorkyeran@aegisub.org>
//
// Permission to use, copy, modify, and distribute this software for any
// purpose with or without fee is hereby granted, provided that the above
// copyright notice and this permission notice appear in all copies.
//
// THE SOFTWARE IS PROVIDED "AS IS" AND THE AUTHOR DISCLAIMS ALL WARRANTIES
// WITH REGARD TO THIS SOFTWARE INCLUDING ALL IMPLIED WARRANTIES OF
// MERCHANTABILITY AND FITNESS. IN NO EVENT SHALL THE AUTHOR BE LIABLE FOR
// ANY SPECIAL, DIRECT, INDIRECT, OR CONSEQUENTIAL DAMAGES OR ANY DAMAGES
// WHATSOEVER RESULTING FROM LOSS OF USE, DATA OR PROFITS, WHETHER IN AN
// ACTION OF CONTRACT, NEGLIGENCE OR OTHER TORTIOUS ACTION, ARISING OUT OF
// OR IN CONNECTION WITH THE USE OR PERFORMANCE OF THIS SOFTWARE.

//! Aegisub's own cases for frame rates and keyframes, and properties that
//! must hold for any input.

use kanisub_core::timecodes::{
    Framerate, KeyframeError, Rounding, Smpte, TimecodeError, parse_keyframes, write_keyframes,
};
use proptest::prelude::*;
use {Rounding::*, TimecodeError as E};

fn file(name: &str) -> String {
    let path = format!("{}/tests/data/{name}", env!("CARGO_MANIFEST_DIR"));
    String::from_utf8_lossy(&std::fs::read(&path).expect(&path)).into_owned()
}

fn load(name: &str) -> Result<Framerate, TimecodeError> {
    Framerate::parse(&file(&format!("vfr/{name}.txt")))
}

fn times(list: &[i32]) -> Framerate {
    Framerate::from_times(list.to_vec()).unwrap()
}

fn one_fps() -> Framerate {
    Framerate::constant(1.0).unwrap()
}

fn ratio(numerator: i64, denominator: i64) -> Framerate {
    Framerate::rational(numerator, denominator, true).unwrap()
}

fn smpte(hours: i32, minutes: i32, seconds: i32, frames: i32) -> Smpte {
    Smpte { hours, minutes, seconds, frames }
}

const UNEVEN: [i32; 7] = [0, 1000, 1500, 2000, 2001, 2002, 2003];

#[test]
fn good_files() {
    for name in ["v1_start_equals_end", "v1_whitespace", "v1_assume_int", "v1_out_of_order"] {
        assert!(load(name).is_ok(), "{name}");
    }
    assert!(Framerate::from_times(vec![0, 10]).is_ok());
}

#[test]
fn bad_rates_and_times() {
    for fps in [-1.0, 0.0, 1000.1, f64::NAN, f64::INFINITY, 1e-300] {
        assert_eq!(Framerate::constant(fps), Err(E::BadRate), "{fps}");
    }
    for (n, d) in [(0, 1), (1, 0), (-1, 1), (1, -1), (1001, 1)] {
        assert_eq!(Framerate::rational(n, d, true), Err(E::BadRate), "{n}/{d}");
    }
    for list in [&[][..], &[0], &[10, 0], &[0, 0]] {
        assert_eq!(Framerate::from_times(list.to_vec()), Err(E::BadTimes));
    }
}

#[test]
fn bad_files() {
    for (name, error) in [
        ("v1_bad_seperators", E::BadLine(3)),
        ("v1_too_few_parts", E::BadLine(3)),
        ("v1_too_many_parts", E::BadLine(3)),
        ("v1_float_frame_number", E::BadLine(3)),
        ("v1_start_end_overlap", E::BadRange),
        ("v1_fully_contained", E::BadRange),
        ("v1_assume_over_1000", E::BadRate),
        ("v1_override_over_1000", E::BadRate),
        ("v1_override_zero", E::BadRate),
        ("v1_negative_start_of_range", E::BadRange),
        ("v1_end_less_than_start", E::BadRange),
        ("v1_range_too_large", E::TooLong),
        ("v1_nan_fps", E::BadRate),
        ("v1_tiny_fps", E::TooLong),
        ("v2_empty", E::BadTimes),
        ("v2_out_of_order", E::BadTimes),
        ("empty", E::UnknownFormat),
    ] {
        assert_eq!(load(name), Err(error), "{name}");
    }
}

#[test]
fn a_damaged_time_is_an_error_not_a_missing_frame() {
    assert_eq!(Framerate::parse("# timecode format v2\n0\n4x\n#c\n?\n80\n"), Err(E::BadLine(5)));
}

#[test]
fn constant_frame_at() {
    let fps = one_fps();
    for (rounding, cases) in [
        (Exact, &[(0, 0), (999, 0), (1000, 1), (1999, 1), (100_000, 100), (-1, -1), (-1000, -1), (-1001, -2)][..]),
        (Start, &[(0, 0), (1, 1), (1000, 1), (1001, 2), (100_000, 100), (-1, 0), (-999, 0), (-1000, -1), (-1999, -1)]),
        (End, &[(0, -1), (1, 0), (1000, 0), (1001, 1), (100_000, 99), (-1, -1), (-999, -1), (-1000, -2), (-1999, -2)]),
    ] {
        for &(ms, frame) in cases {
            assert_eq!(fps.frame_at(ms, rounding), frame, "{ms} {rounding:?}");
        }
    }
}

fn assert_ranges(fps: &Framerate, rounding: Rounding, cases: &[(i32, i32, i32)]) {
    for &(frame, low, high) in cases {
        let time = fps.time_at(frame, rounding);
        assert!((low..=high).contains(&time), "frame {frame} {rounding:?}: {time}");
    }
}

#[test]
fn constant_time_at() {
    let fps = one_fps();
    assert_ranges(&fps, Exact, &[(0, 0, 0), (1, 1000, 1000), (2, 2000, 2000), (-1, -1000, -1000)]);
    assert_ranges(&fps, Start, &[(0, -999, 0), (1, 1, 1000), (2, 1001, 2000), (-1, -1999, -1000)]);
    assert_ranges(&fps, End, &[(0, 1, 1000), (1, 1001, 2000), (2, 2001, 3000), (-1, -999, 0)]);
}

#[test]
fn frames_survive_a_round_trip() {
    for rounding in [Exact, Start, End] {
        for fps in [one_fps(), times(&UNEVEN)] {
            for frame in -10..11 {
                assert_eq!(fps.frame_at(fps.time_at(frame, rounding), rounding), frame);
            }
        }
        let fps = ratio(24_000, 1001);
        for frame in [-100, -10, -1, 0, 1, 10, 100, 6820] {
            assert_eq!(fps.frame_at(fps.time_at(frame, rounding), rounding), frame);
        }
    }
}

#[test]
fn variable_time_at() {
    let fps = times(&UNEVEN);
    for (frame, &time) in UNEVEN.iter().enumerate() {
        assert_eq!(fps.time_at(frame as i32, Exact), time);
    }
    let after = [(4, 2001, 2001), (5, 2002, 2002)];
    assert_ranges(&fps, Start, &[(0, i32::MIN, 0), (1, 1, 1000), (2, 1001, 1500), (3, 1501, 2000)]);
    assert_ranges(&fps, Start, &after);
    assert_ranges(&fps, Start, &[(6, 2003, i32::MAX)]);
    assert_ranges(&fps, End, &[(0, 1, 1000), (1, 1001, 1500), (2, 1501, 2000), (3, 2001, 2001)]);
    assert_ranges(&fps, End, &[(4, 2002, 2002), (5, 2003, 2003), (6, 2004, i32::MAX)]);
}

#[test]
fn variable_time_outside_the_known_frames() {
    let fps = times(&[0, 100, 200]);
    assert!(fps.time_at(-1, Exact) < 0);
    let mut last = 200;
    for frame in 3..10 {
        assert!(fps.time_at(frame, Exact) > last);
        last = fps.time_at(frame, Exact);
    }
}

#[test]
fn variable_frame_at() {
    let fps = times(&UNEVEN);
    let exact =
        [(0, 0), (999, 0), (1000, 1), (1499, 1), (1500, 2), (1999, 2), (2000, 3), (2001, 4), (2002, 5), (2003, 6)];
    for (ms, frame) in exact {
        assert_eq!(fps.frame_at(ms, Exact), frame, "{ms}");
    }
    assert!(fps.frame_at(-1, Exact) < 0 && fps.frame_at(2004, Exact) >= 6);
    let start =
        [(0, 0), (1, 1), (1000, 1), (1001, 2), (1500, 2), (1501, 3), (2000, 3), (2001, 4), (2002, 5), (2003, 6)];
    for (ms, frame) in start {
        assert_eq!(fps.frame_at(ms, Start), frame, "{ms}");
    }
    assert!(fps.frame_at(-1, Start) <= 0 && fps.frame_at(2004, Start) >= 6);
}

fn numbers(v2: &str) -> Vec<f64> {
    v2.lines().skip(1).map(|row| row.trim().parse().unwrap()).collect()
}

#[test]
fn saved_as_v2() {
    let fps = times(&[0, 100, 200]);
    assert_eq!(numbers(&fps.to_v2(0)), numbers(&file("vfr/v2_nolen.txt")));
    assert_eq!(numbers(&fps.to_v2(10))[..3], numbers(&file("vfr/v2_len_3_10.txt"))[..3]);
    assert_eq!(numbers(&fps.to_v2(10)).len(), 10);
    // The last range of a v1 file may go past the end of the video.
    let expected = numbers(&file("vfr/v2_mode5.txt"));
    assert_eq!(numbers(&load("v1_mode5").unwrap().to_v2(0))[..expected.len()], expected);
    for (v1, v2) in
        [("v1_assume_30", "v2_100_frames_30_fps"), ("v1_assume_30_with_override", "v2_100_frames_30_with_override")]
    {
        assert_eq!(numbers(&load(v1).unwrap().to_v2(100)), numbers(&file(&format!("vfr/{v2}.txt"))), "{v1}");
    }
}

#[test]
fn v2_files() {
    for name in ["v2_1fps", "v2_comments", "v2_number_in_comment"] {
        let fps = load(name).unwrap();
        for frame in 0..30 {
            assert_eq!(fps.time_at(frame, Exact), frame * 1000, "{name}");
        }
    }
}

#[test]
fn the_first_frame_is_at_zero() {
    let fps = times(&[10, 20, 30, 40, 50]);
    assert_eq!((0..5).map(|f| fps.time_at(f, Exact)).collect::<Vec<_>>(), [0, 10, 20, 30, 40]);
    let fps = times(&[-10, 20, 30, 40, 50]);
    assert_eq!((0..5).map(|f| fps.time_at(f, Exact)).collect::<Vec<_>>(), [0, 30, 40, 50, 60]);
}

#[test]
fn ntsc_is_exact_for_a_day() {
    for (rate, whole) in [(30_000, 30), (24_000, 24)] {
        let fps = ratio(rate, 1001);
        for i in 0..100_000 {
            assert_eq!(fps.time_at(i * whole, Exact), i * 1001);
            assert_eq!(fps.frame_at(i * 1001, Exact), i * whole);
        }
    }
}

#[test]
fn no_overflow() {
    let fps = one_fps();
    let last = i32::MAX / 1000;
    assert_eq!(fps.time_at(last, Exact), last * 1000);
    assert_eq!(fps.frame_at(last * 1000, Exact), last);
    for fps in [one_fps(), Framerate::constant(1000.0).unwrap(), ratio(24_000, 1001), times(&UNEVEN)] {
        for at in [i32::MIN, i32::MAX] {
            for rounding in [Exact, Start, End] {
                fps.time_at(at, rounding);
                fps.frame_at(at, rounding);
            }
            fps.smpte_at(at);
            fps.frame_at_smpte(smpte(at, at, at, at));
        }
    }
}

#[test]
fn frames_with_the_same_time() {
    let fps = times(&[0, 0, 1, 2, 2, 3]);
    assert_eq!((0..4).map(|ms| fps.frame_at(ms, Exact)).collect::<Vec<_>>(), [1, 2, 4, 5]);
    assert_eq!((0..6).map(|f| fps.time_at(f, Exact)).collect::<Vec<_>>(), [0, 0, 1, 2, 2, 3]);
    let fps = times(&[0, 100, 100, 200, 300]);
    assert_eq!([0, 99, 100, 199, 200].map(|ms| fps.frame_at(ms, Exact)), [0, 0, 2, 2, 3]);
}

/// Within a second of the clock at every second of ten hours.
fn assert_near_the_clock(fps: &Framerate, error: i32) {
    for second in 0..36_000 {
        let t = fps.smpte_at(second * 1000);
        assert!((second - (t.hours * 3600 + t.minutes * 60 + t.seconds)).abs() <= error, "{second}: {t}");
    }
}

#[test]
fn smpte_ntsc() {
    let fps = ratio(30_000, 1001);
    assert!(fps.drops_frames());
    for (frame, time) in [
        (0, smpte(0, 0, 0, 0)),
        (1, smpte(0, 0, 0, 1)),
        (29, smpte(0, 0, 0, 29)),
        (30, smpte(0, 0, 1, 0)),
        (1799, smpte(0, 0, 59, 29)),
        (1800, smpte(0, 1, 0, 2)),
        (3597, smpte(0, 1, 59, 29)),
        (3598, smpte(0, 2, 0, 2)),
        (5396, smpte(0, 3, 0, 2)),
        (7194, smpte(0, 4, 0, 2)),
        (107_892, smpte(1, 0, 0, 0)),
    ] {
        assert_eq!(fps.smpte_at_frame(frame), time);
        assert_eq!(fps.frame_at_smpte(time), frame);
    }
    for (time, frame) in [((1, 0, 0), 1800), ((1, 0, 1), 1800), ((2, 0, 0), 3598), ((2, 0, 1), 3598)] {
        assert_eq!(fps.frame_at_smpte(smpte(0, time.0, time.1, time.2)), frame);
    }
    assert_near_the_clock(&fps, 1);
}

#[test]
fn smpte_double_ntsc() {
    let fps = ratio(60_000, 1001);
    assert!(fps.drops_frames());
    for (frame, time) in [
        (0, smpte(0, 0, 0, 0)),
        (1, smpte(0, 0, 0, 1)),
        (59, smpte(0, 0, 0, 59)),
        (60, smpte(0, 0, 1, 0)),
        (3599, smpte(0, 0, 59, 59)),
        (3600, smpte(0, 1, 0, 4)),
        (7195, smpte(0, 1, 59, 59)),
        (7196, smpte(0, 2, 0, 4)),
        (10_793, smpte(0, 3, 0, 5)),
        (215_784, smpte(1, 0, 0, 0)),
    ] {
        assert_eq!(fps.smpte_at_frame(frame), time);
        assert_eq!(fps.frame_at_smpte(time), frame);
    }
    for frame in 0..5 {
        assert_eq!(fps.frame_at_smpte(smpte(0, 3, 0, frame)), 10_792);
    }
    assert_near_the_clock(&fps, 1);
}

#[test]
fn smpte_pal() {
    let fps = ratio(25, 1);
    assert!(!fps.drops_frames());
    for (frame, time) in [
        (0, smpte(0, 0, 0, 0)),
        (1, smpte(0, 0, 0, 1)),
        (24, smpte(0, 0, 0, 24)),
        (25, smpte(0, 0, 1, 0)),
        (1499, smpte(0, 0, 59, 24)),
        (1500, smpte(0, 1, 0, 0)),
        (25 * 3600, smpte(1, 0, 0, 0)),
    ] {
        assert_eq!(fps.smpte_at_frame(frame), time);
        assert_eq!(fps.frame_at_smpte(time), frame);
    }
    assert_near_the_clock(&fps, 0);
}

#[test]
fn smpte_other_rates_stay_close() {
    for (fps, whole, frames) in [(ratio(24_000, 1001), 24.0, 100_000), (ratio(24, 11), 3.0, 1000)] {
        assert!(fps.drops_frames());
        assert_eq!(fps.smpte_at_frame(1), smpte(0, 0, 0, 1));
        for frame in 0..frames {
            let t = fps.smpte_at_frame(frame);
            let seconds = f64::from(t.hours * 3600 + t.minutes * 60 + t.seconds) + f64::from(t.frames) / whole;
            let error = f64::from(fps.time_at(frame, Exact)) - (seconds * 1000.0).trunc();
            assert!(error.abs() <= 600.0 / fps.fps(), "{frame}: {error}");
        }
    }
}

#[test]
fn smpte_round_trips() {
    for (fps, frames) in [
        (ratio(30_000, 1001), 100_000),
        (ratio(25, 1), 100_000),
        (ratio(20, 11), 10_000),
        (ratio(24_000, 1001), 100_000),
    ] {
        for frame in 0..frames {
            assert_eq!(fps.frame_at_smpte(fps.smpte_at_frame(frame)), frame);
        }
    }
}

#[test]
fn smpte_without_drops() {
    let fps = Framerate::rational(30_000, 1001, false).unwrap();
    for frame in 0..1_080_000 {
        let t = fps.smpte_at_frame(frame);
        assert_eq!(((t.hours * 60 + t.minutes) * 60 + t.seconds) * 30 + t.frames, frame);
        assert_eq!(fps.frame_at_smpte(t), frame);
    }
}

/// From tests/tests/time.cpp.
#[test]
fn smpte_text() {
    let fps = Framerate::constant(25.0).unwrap();
    assert_eq!(fps.time_at_smpte("1:23:45:11".parse().unwrap()), 5_025_440);
    assert!("1:23:45.11".parse::<Smpte>().is_err());
    assert_eq!(fps.smpte_at(5_025_440).to_string(), "01:23:45:11");
}

#[test]
fn keyframe_files() {
    let expected: Vec<i32> = file("keyframe/xvid.expected.txt").lines().map(|row| row.parse().unwrap()).collect();
    assert_eq!(parse_keyframes(&file("keyframe/xvid.txt")).unwrap(), expected);
    let every = |count: i32| (0..count).map(|i| i * 250).collect::<Vec<_>>();
    assert_eq!(parse_keyframes(&file("keyframe/x264.log")).unwrap(), every(41));
    assert_eq!(parse_keyframes(&file("keyframe/aegi.txt")).unwrap(), every(135));
    for name in ["empty", "garbage"] {
        assert_eq!(parse_keyframes(&file(&format!("keyframe/{name}.txt"))), Err(KeyframeError::UnknownFormat));
    }
}

/// Aegisub reads these too but has no cases for them.
#[test]
fn keyframe_files_without_a_case_in_aegisub() {
    assert_eq!(parse_keyframes("##map version 1\nframe 1 I\nx P\nx B\nx I\n").unwrap(), [0, 3]);
    assert_eq!(parse_keyframes("# ffmpeg 2-pass log file, using xvid codec\r\ni 2\r\np 1\r\nI 3\r\n").unwrap(), [0, 2]);
    let wwxd = "# WWXD log file, using qpfile format\n\n0 I -1\n5 K -1\n12 I -1\n";
    assert_eq!(parse_keyframes(wwxd).unwrap(), [0, 12]);
    assert_eq!(parse_keyframes(&(wwxd.to_owned() + "x I")), Err(KeyframeError::BadLine(6)));
}

/// The untrimmed files, on a machine that has Aegisub's source.
#[test]
#[ignore = "needs AEGISUB_SOURCE"]
fn keyframe_files_in_full() {
    let source = std::env::var("AEGISUB_SOURCE").unwrap();
    for name in ["xvid.txt", "x264.log"] {
        let full = std::fs::read_to_string(format!("{source}/tests/keyframe/{name}")).unwrap();
        assert_eq!(parse_keyframes(&full), parse_keyframes(&file(&format!("keyframe/{name}"))));
    }
}

proptest! {
    #[test]
    fn keyframes_round_trip(frames in prop::collection::vec(0..i32::MAX, 0..50)) {
        prop_assert_eq!(parse_keyframes(&write_keyframes(&frames)).unwrap(), frames);
    }

    /// Any rate: a frame's time leads back to it, and frames go forward.
    #[test]
    fn any_rate_round_trips(steps in prop::collection::vec(1..100_i32, 1..60), frame in -200..400_i32) {
        let list: Vec<i32> = std::iter::once(0).chain(steps.iter().scan(0, |sum, step| { *sum += step; Some(*sum) })).collect();
        let fps = times(&list);
        for rounding in [Exact, Start, End] {
            prop_assert!(fps.time_at(frame, rounding) <= fps.time_at(frame + 1, rounding));
            if (0..list.len() as i32 - 1).contains(&frame) {
                prop_assert_eq!(fps.frame_at(fps.time_at(frame, rounding), rounding), frame);
            }
        }
        prop_assert_eq!(Framerate::parse(&fps.to_v2(0)).unwrap(), fps);
    }

    #[test]
    fn no_file_makes_it_panic(body in "(Assume )?[-0-9.,eE \n#naif:+]{0,80}") {
        for header in ["", "# timecode format v1\n", "# timecode format v2\n"] {
            if let Ok(fps) = Framerate::parse(&format!("{header}{body}")) {
                fps.smpte_at(fps.time_at(1000, Start));
            }
        }
        for header in ["# keyframe format v1\n", "# WWXD log file, using qpfile format\n", "#options:\n", "##map version\n"] {
            let _ = parse_keyframes(&format!("{header}{body}"));
        }
    }
}

/// The first rows of logs ffmpeg 9.0.1 wrote with each encoder, for a video of
/// seven scenes. The frames are those `ffprobe` found to be I-frames in the
/// video from the same run.
#[test]
fn logs_of_encoders_name_the_frames_of_the_video() {
    for (name, log, frames) in [
        ("x264", include_str!("data/keyframes/x264.log"), &[0, 32, 92, 119][..]),
        ("x265", include_str!("data/keyframes/x265.log"), &[0, 32, 92, 97]),
        ("xvid", include_str!("data/keyframes/xvid.log"), &[0, 32, 92, 97, 119]),
    ] {
        assert_eq!(parse_keyframes(log).unwrap(), frames, "{name}");
    }
}
