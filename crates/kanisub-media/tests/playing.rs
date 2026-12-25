//! Playing, into an output that goes nowhere: which samples it is given, and
//! what the clock says meanwhile.

mod common;

use std::sync::Arc;
use std::thread::sleep;
use std::time::{Duration, Instant};

use common::{data, open};
use kanisub_media::{Output, Player, Sound};

fn player(sound: &Arc<Sound>) -> Player {
    Player::new(sound.clone(), Output::Nowhere)
}

fn wait_until(what: impl Fn() -> bool) {
    let start = Instant::now();
    while !what() {
        assert!(start.elapsed() < Duration::from_secs(5), "it never happened");
        sleep(Duration::from_millis(1));
    }
}

fn part(sound: &Sound, from: i64, until: i64) -> Vec<[f32; 2]> {
    let mut samples = vec![0.0; (until - from) as usize * sound.channels()];
    sound.reader().unwrap().read(from, &mut samples);
    samples.chunks(2).map(|s| [s[0], s[1]]).collect()
}

#[test]
fn it_plays_exactly_the_part_that_was_asked_for() {
    let sound = Arc::new(Sound::open(&data("cbr.mp3"), None).unwrap());
    let player = player(&sound);
    player.record();
    player.play(30_001, 48_333);
    let start = Instant::now();
    wait_until(|| player.position().is_none());
    let took = start.elapsed().as_secs_f64();
    let length = f64::from(48_333 - 30_001) / 44_100.0;
    assert!((length - 0.005..length + 0.1).contains(&took), "{took} for {length}");
    assert!(player.recorded() == part(&sound, 30_001, 48_333));
}

#[test]
fn the_clock_goes_with_the_sound() {
    let sound = Arc::new(open("cbr.mp3"));
    let player = player(&sound);
    player.play(1000, 100_000);
    assert_eq!(player.position(), Some(1000));
    wait_until(|| player.start().is_some());
    sleep(Duration::from_millis(50));
    let (first, at) = (player.position().unwrap(), Instant::now());
    sleep(Duration::from_millis(300));
    let went = (player.position().unwrap() - first) as f64 / 44_100.0;
    let real = at.elapsed().as_secs_f64();
    assert!((went - real).abs() < 0.03, "{went} in {real}");
}

#[test]
fn the_end_can_move_while_it_plays() {
    let sound = Arc::new(open("cbr.mp3"));
    let player = player(&sound);
    player.record();
    player.play(0, 8820);
    player.play_until(17_640);
    wait_until(|| player.position().is_none());
    assert!(player.recorded() == part(&sound, 0, 17_640));
    // To before what was heard already: it stops.
    player.play(0, 100_000);
    wait_until(|| player.position().is_some_and(|at| at > 4410));
    player.play_until(100);
    assert_eq!(player.position(), None);
}

#[test]
fn it_stops_and_starts_elsewhere() {
    let sound = Arc::new(open("aac.m4a"));
    let player = player(&sound);
    player.play(0, 100_000);
    wait_until(|| player.counted().0 > 0);
    player.stop();
    assert_eq!(player.position(), None);
    let given = player.counted().0;
    sleep(Duration::from_millis(60));
    assert_eq!(player.counted().0, given, "it went on after the stop");
    // The last of many wishes is the one that is played.
    player.record();
    for from in [5000, 70_000, 20_000] {
        player.play(from, from + 4000);
    }
    wait_until(|| player.position().is_none());
    let heard = player.recorded();
    let wanted = part(&sound, 20_000, 24_000);
    let end = &heard[heard.len() - wanted.len()..];
    assert!(end.iter().zip(&wanted).all(|(a, b)| (a[0] - b[0]).abs() < 0.001));
}

#[test]
fn past_the_end_of_the_file_is_silence() {
    let sound = Arc::new(open("cbr.mp3"));
    let player = player(&sound);
    player.record();
    player.play(176_000, 178_000);
    wait_until(|| player.position().is_none());
    let heard = player.recorded();
    assert_eq!(heard.len(), 2000);
    assert!(heard[400..].iter().all(|s| *s == [0.0, 0.0]));
}

#[test]
fn nothing_to_play_is_over_at_once() {
    let player = player(&Arc::new(open("pcm.wav")));
    player.play(500, 500);
    assert_eq!(player.position(), None);
}

#[test]
fn a_start_right_after_a_stop_goes_on() {
    let sound = Arc::new(open("cbr.mp3"));
    for _ in 0..5 {
        let player = player(&sound);
        sleep(Duration::from_millis(20));
        player.stop();
        player.play(0, i64::MAX);
        // Longer than what is decoded ahead.
        wait_until(|| player.position() > Some(44_100 / 2));
    }
}
