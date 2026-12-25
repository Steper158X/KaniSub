//! Every sample is where it belongs, whichever format it comes from and
//! wherever reading starts.

mod common;

use common::{data, first_channel, open, shift, signal, whole};
use kanisub_media::Sound;

/// Name, rate, and how much later than the picture the sound was put.
const FILES: [(&str, u32, f64); 14] = [
    ("pcm.wav", 44100, 0.0),
    ("mono.flac", 22050, 0.0),
    ("cbr.mp3", 44100, 0.0),
    ("vbr.mp3", 44100, 0.0),
    ("vorbis.ogg", 44100, 0.0),
    ("opus.opus", 48000, 0.0),
    ("aac.m4a", 44100, 0.0),
    // Nothing in a bare AAC file says how much the encoder put before it.
    ("aac.aac", 44100, 1024.0 / 44100.0),
    ("ac3.ac3", 48000, 256.0 / 48000.0),
    ("two.mkv", 48000, 0.0),
    ("aac.mp4", 44100, 0.0),
    ("late.mkv", 44100, 0.7),
    ("late.ts", 48000, 0.7),
    ("gap.mka", 44100, 0.0),
];

#[test]
fn the_sound_is_where_it_was_put() {
    for (name, rate, late) in FILES {
        let sound = open(name);
        assert_eq!(sound.rate(), rate, "{name}");
        let heard = first_channel(&whole(&sound), sound.channels());
        let places: &[f64] = if name == "pcm.wav" { &[0.02] } else { &[0.42, 1.22, 2.82, 3.62] };
        for &at in places {
            let shift = shift(&heard, rate, at, late);
            // Matroska rounds the time a sound starts at to a millisecond.
            let rounded = if matches!(name, "late.mkv" | "gap.mka") && at + late > 0.6 { 22 } else { 0 };
            assert!(shift.abs() <= rounded, "{name} at {at} is {shift} late");
        }
    }
}

#[test]
fn any_part_is_the_same_as_in_the_whole() {
    for (name, rate, _) in FILES {
        let sound = open(name);
        let (channels, all) = (sound.channels(), whole(&sound));
        assert!(sound.exact());
        // Decoders of AC-3 add noise at random, far below what it hides.
        let noise = if sound.track().codec == "ac3" { 2e-2 } else { 1e-4 };
        let mut reader = sound.reader().unwrap();
        let length = sound.length();
        // Back and forth, across every boundary, and off both ends.
        let mut place = 12_345_u64;
        let mut starts: Vec<i64> = vec![-700, 0, 1, length - 900, 500, length + 10];
        for _ in 0..40 {
            place = place.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            starts.push((place >> 33) as i64 % length);
        }
        for from in starts {
            let mut part = vec![0.0; 1500 * channels];
            reader.read(from, &mut part);
            for (i, &sample) in part.iter().enumerate() {
                let at = from * channels as i64 + i as i64;
                let expected = usize::try_from(at).ok().and_then(|at| all.get(at)).copied().unwrap_or(0.0);
                assert!(
                    (sample - expected).abs() < noise,
                    "{name}: {sample} for {expected}, {i} after {from} of {rate}"
                );
            }
        }
    }
}

#[test]
fn lengths_do_not_count_what_encoders_add() {
    for (name, rate, _) in FILES {
        if !matches!(name, "cbr.mp3" | "vbr.mp3" | "mono.flac" | "vorbis.ogg" | "opus.opus" | "aac.m4a") {
            continue;
        }
        let sound = open(name);
        whole(&sound);
        assert_eq!(sound.length(), i64::from(rate) * 4, "{name}");
    }
}

#[test]
fn lossless_is_lossless() {
    let sound = open("pcm.wav");
    for (i, sample) in first_channel(&whole(&sound), 2).into_iter().enumerate() {
        let expected = signal(i as f64 / 44100.0);
        assert!((sample - expected).abs() < 1.0 / 16384.0, "{sample} for {expected} at {i}");
    }
}

#[test]
fn a_part_that_is_missing_is_silent() {
    let sound = open("gap.mka");
    let heard = first_channel(&whole(&sound), sound.channels());
    let loudest = |from: f64, to: f64| {
        heard[(from * 44100.0) as usize..(to * 44100.0) as usize].iter().fold(0.0_f32, |a, s| a.max(s.abs()))
    };
    assert_eq!(loudest(1.55, 2.45), 0.0);
    assert!(loudest(1.2, 1.4) > 0.05 && loudest(2.6, 2.8) > 0.05);
}

#[test]
fn a_file_offers_all_its_tracks() {
    let sound = open("two.mkv");
    let names: Vec<_> = sound.tracks().iter().map(|t| (&*t.codec, &*t.language, &*t.title, t.channels)).collect();
    assert_eq!(names, [("aac", "jpn", "", 2), ("opus", "tha", "พากย์ไทย", 1)]);
    assert_eq!(sound.chosen(), 1);
    let other = Sound::open(&data("two.mkv"), Some(0)).unwrap();
    assert_eq!((other.chosen(), other.rate()), (0, 44100));
    let heard = first_channel(&whole(&other), 2);
    assert!(shift(&heard, 44100, 1.22, 0.0) == 0);
}

#[test]
fn what_is_no_sound_says_so() {
    assert!(Sound::open(&data("make.py"), None).is_err());
    assert!(Sound::open(&data("not there.wav"), None).is_err());
}
