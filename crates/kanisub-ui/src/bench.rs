//! Measurements of the running app, for `tools/measure.py`.
//!
//! `KANISUB_BENCH` names what to do once a script is open; one line of JSON
//! with the results goes to the file `KANISUB_BENCH_OUT` and the app quits.
//! In a browser the page's host module gives the name and takes the result.
//!
//! What was drawn when comes from the host: a native component a point wide
//! notes each frame the window draws and the newest `rev` it was given.

use std::{
    sync::{
        Mutex, OnceLock,
        atomic::{AtomicU32, Ordering},
    },
    time::Duration,
};

use kanisub_core::{
    Edit, Selection, edit,
    visual::{Held, Kind, at},
};
use nsh_core::{
    TouchPhase,
    element::{desktop, native},
    prelude::*,
};
use serde_json::{Value, json};

use crate::{
    editor::{Editor, Status},
    platform::{files, media::Screen, media_extensions},
    tool::Tool,
};

/// The component hosts register to say what they drew.
pub const PROBE: &str = "kanisub.probe";

type Instant = nsh_core::time::Instant;

/// Frames drawn: when, and the revision they showed.
static DRAWN: Mutex<Vec<(Instant, u32)>> = Mutex::new(Vec::new());
static PICTURES: AtomicU32 = AtomicU32::new(0);
/// The pictures of the video drawn: when, and which by their time in it.
static VIDEO: Mutex<Vec<(Instant, i32)>> = Mutex::new(Vec::new());
/// The same of those the window was given.
static GIVEN: Mutex<Vec<(Instant, i32)>> = Mutex::new(Vec::new());
/// When the sound was drawn last.
static LAST_SOUND: Mutex<Option<Instant>> = Mutex::new(None);
static REV: AtomicU32 = AtomicU32::new(0);
static ON: OnceLock<bool> = OnceLock::new();

fn setting(name: &str) -> Option<String> {
    std::env::var(name).ok()
}

/// What to measure, if anything.
async fn wanted() -> Option<String> {
    #[cfg(not(target_arch = "wasm32"))]
    return setting("KANISUB_BENCH");
    #[cfg(target_arch = "wasm32")]
    {
        let name = host_call("bench.name", Value::Null).await.ok()?.as_str()?.to_owned();
        let _ = ON.set(true);
        if let Some(measuring) = MEASURING.get() {
            measuring.set(true);
        }
        Some(name)
    }
}

fn on() -> bool {
    *ON.get_or_init(|| setting("KANISUB_BENCH").is_some())
}

/// A host drew a frame of the window.
pub fn drew(rev: u32) {
    if on() {
        DRAWN.lock().unwrap_or_else(|e| e.into_inner()).push((nsh_core::time::now(), rev));
    }
}

/// A host drew a picture on this screen it had not drawn before.
pub fn drew_picture(screen: &str, time: i32) {
    if on() && screen == Screen::SOUND {
        *LAST_SOUND.lock().unwrap_or_else(|e| e.into_inner()) = Some(nsh_core::time::now());
    }
    if on() && screen == Screen::VIDEO {
        VIDEO.lock().unwrap_or_else(|e| e.into_inner()).push((nsh_core::time::now(), time));
        PICTURES.fetch_add(1, Ordering::Relaxed);
    }
}

/// The window was given this picture of the video.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn gave_picture(time: i32) {
    if on() {
        GIVEN.lock().unwrap_or_else(|e| e.into_inner()).push((nsh_core::time::now(), time));
    }
}

thread_local! {
    static SHOWN_REV: std::cell::Cell<Option<Signal<u32>>> = const { std::cell::Cell::new(None) };
    static MEASURING: std::cell::Cell<Option<Signal<bool>>> = const { std::cell::Cell::new(None) };
}

/// In the window while measuring: the component that notes frames.
pub(crate) fn probe() -> impl IntoElement {
    let rev = signal(0_u32);
    SHOWN_REV.set(Some(rev));
    let measuring = signal(!cfg!(target_arch = "wasm32") && on());
    MEASURING.set(Some(measuring));
    when(
        move || measuring.get(),
        move || {
            native(PROBE)
                // A page's component cannot call `drew`.
                .on_native_event(|event: &NativeEvent| {
                    if let Some(rev) = event.data["rev"].as_u64() {
                        drew(rev as u32);
                    }
                })
                .prop("rev", move || json!(rev.get()))
                .absolute()
                .right_0()
                .bottom_0()
                .size(px(1.0))
        },
    )
}

/// Notes a change of the interface about to be committed; the next frame
/// showing it carries the number returned.
fn mark() -> u32 {
    let rev = REV.fetch_add(1, Ordering::Relaxed) + 1;
    if let Some(shown) = SHOWN_REV.get() {
        shown.set(rev);
    }
    rev
}

fn ms(time: Duration) -> f64 {
    time.as_secs_f64() * 1000.0
}

/// Median, 95th and 99th percentile and the largest.
fn spread(mut values: Vec<f64>) -> Value {
    values.sort_by(f64::total_cmp);
    let at = |part: f64| {
        values.get(((values.len() as f64 * part).ceil() as usize).saturating_sub(1)).copied().unwrap_or(0.0)
    };
    let round = |v: f64| (v * 100.0).round() / 100.0;
    // Of the slowest hundredth, the mean: the "1% low" people know.
    let slowest = &values[values.len() - values.len().div_ceil(100)..];
    let mean = slowest.iter().sum::<f64>() / slowest.len().max(1) as f64;
    json!({ "n": values.len(), "p50": round(at(0.5)), "p95": round(at(0.95)), "p99": round(at(0.99)),
        "slowest1%": round(mean), "max": round(at(1.0)) })
}

fn gaps(times: &[Instant]) -> Value {
    spread(times.windows(2).map(|w| ms(w[1] - w[0])).collect())
}

/// Does `step` on every frame of the display for `time`. The gaps between
/// frames as the app's clock saw them, and as the window drew them.
async fn every_frame(time: Duration, mut step: impl FnMut(u32)) -> Value {
    next_frame().await;
    DRAWN.lock().unwrap_or_else(|e| e.into_inner()).clear();
    PICTURES.store(0, Ordering::Relaxed);
    let start = nsh_core::time::now();
    let mut ticks = vec![start];
    let mut count = 0;
    while nsh_core::time::now() - start < time {
        step(count);
        count += 1;
        next_frame().await;
        ticks.push(nsh_core::time::now());
    }
    let seconds = (nsh_core::time::now() - start).as_secs_f64();
    let drawn: Vec<Instant> = DRAWN.lock().unwrap_or_else(|e| e.into_inner()).iter().map(|d| d.0).collect();
    json!({ "ticks": gaps(&ticks), "drawn": gaps(&drawn), "fps": drawn.len() as f64 / seconds,
        "pictures_per_second": f64::from(PICTURES.load(Ordering::Relaxed)) / seconds })
}

/// Between two changes, in ms: a processor that rests in between is slower to
/// answer, as it is for a user.
fn rest() -> u64 {
    setting("KANISUB_BENCH_REST").and_then(|v| v.parse().ok()).unwrap_or(37)
}

/// Does `change` `times` times, each after `before`, and measures until the
/// window has drawn it.
///
/// Also when the first frame with it was drawn, and how many there were: a
/// change that comes to the screen in parts takes more than one.
async fn until_drawn(times: u32, before: impl Fn(u32), change: impl Fn(u32)) -> Value {
    let (mut taken, mut first, mut frames) = (Vec::new(), Vec::new(), 0);
    for n in 0..times {
        before(n);
        DRAWN.lock().unwrap_or_else(|e| e.into_inner()).clear();
        nsh_core::element::timer(Duration::from_millis(rest())).await;
        let start = nsh_core::time::now();
        let rev = batch(|| {
            change(n);
            mark()
        });
        if let Some(at) = until_shown(rev).await {
            taken.push(ms(at - start));
            let drawn = DRAWN.lock().unwrap_or_else(|e| e.into_inner());
            let of_it = drawn.iter().filter(|(when, r)| *r >= rev && *when <= at);
            frames += of_it.clone().count();
            first.extend(of_it.map(|(when, _)| ms(*when - start)).next());
        }
    }
    let each = frames as f64 / taken.len().max(1) as f64;
    let mut result = spread(taken);
    result["first_frame"] = spread(first);
    result["frames"] = json!((each * 100.0).round() / 100.0);
    result
}

/// A tool that works beside the interface: from the press to the screen that
/// has what it did, or says that nothing was found. Undone after each.
async fn tool(editor: Editor, times: u32, run: impl Fn(u32)) -> Value {
    let mut taken = Vec::new();
    for n in 0..times {
        nsh_core::element::timer(Duration::from_millis(rest())).await;
        editor.status.set(Status::Ready);
        let before = editor.revision();
        let start = nsh_core::time::now();
        run(n);
        let is_done = || editor.revision() != before || editor.status.get_untracked() == Status::NotFound;
        while !is_done() {
            nsh_core::element::timer(Duration::from_millis(1)).await;
        }
        if let Some(at) = until_shown(mark()).await {
            taken.push(ms(at - start));
        }
        if editor.revision() != before {
            editor.undo();
        }
    }
    spread(taken)
}

/// The list of what is still wrong: from opening it until it is on the screen,
/// and until the widths are in it too. Each time as if never looked at.
async fn check(editor: Editor, times: u32) -> Value {
    let (mut first, mut whole) = (Vec::new(), Vec::new());
    for n in 0..times {
        editor.close_tool();
        editor.check.check_anew();
        editor.wide.check_anew((1920, 1080 + n as usize));
        nsh_core::element::timer(Duration::from_millis(100)).await;
        let start = nsh_core::time::now();
        editor.open_quietly(Tool::Check);
        while !editor.check.is_up_to_date(editor) {
            nsh_core::element::timer(Duration::from_millis(1)).await;
        }
        if let Some(at) = until_shown(mark()).await {
            first.push(ms(at - start));
        }
        while !editor.wide.is_over() {
            nsh_core::element::timer(Duration::from_millis(5)).await;
        }
        nsh_core::element::timer(Duration::from_millis(300)).await;
        whole.push(ms(nsh_core::time::now() - start) - 300.0);
    }
    let count = editor.check.report.with_untracked(|r| r.as_ref().map_or(0, |r| r.count()));
    let mut result = spread(first);
    result["with_widths"] = spread(whole);
    result["findings"] = json!(count);
    result
}

/// The script of the command line, read anew.
async fn script() -> Option<Result<files::Opened, String>> {
    let mut all = files::at_start().await.into_iter().flatten().filter_map(|file| file.place().cloned());
    let place = all.find(|place| !place.has_one_of(&media_extensions()))?;
    Some(files::read(place).await)
}

/// The same script in so many tabs in all, as files of their own. The first
/// stays in view.
async fn fill(editor: Editor, count: usize) {
    for n in 1..count {
        let Some(Ok(read)) = script().await else { return };
        let read = files::Opened { name: format!("{n} {}", read.name), place: None, ..read };
        let new = editor.window.add(editor);
        new.load(Ok(read), false, new.state()).await;
    }
}

/// Opens the script of the command line again and again, from the disk to the
/// window.
async fn open(editor: Editor, times: u32) -> Value {
    let mut taken = Vec::new();
    for _ in 0..times {
        nsh_core::element::timer(Duration::from_millis(100)).await;
        let start = nsh_core::time::now();
        let Some(read) = script().await else { break };
        editor.load(read, false, editor.state()).await;
        if let Some(at) = until_shown(mark()).await {
            taken.push(ms(at - start));
        }
    }
    spread(taken)
}

/// Saves the script to its file again and again, each time after an edit: from
/// the key press until it is on the disk, whole. The first one also keeps the
/// file as it was. Then the gaps between frames while it saves.
async fn save(editor: Editor, times: u32) -> Value {
    let mut taken = Vec::new();
    for _ in 0..times {
        editor.insert_text("ที่");
        nsh_core::element::timer(Duration::from_millis(200)).await;
        let start = nsh_core::time::now();
        if editor.write(false).await {
            taken.push(ms(nsh_core::time::now() - start));
        }
    }
    let first = taken.first().copied();
    let drawn = while_running(async move {
        for _ in 0..times {
            editor.insert_text("ที่");
            editor.write(false).await;
        }
    });
    let drawn = drawn.await;
    json!({ "first": first, "all": spread(taken), "while_saving": drawn })
}

/// Does a command to the selected lines: how long it took, and the gaps
/// between frames meanwhile.
async fn command(editor: Editor, every_other: bool, run: impl FnOnce()) -> Value {
    let rows = editor.document().len();
    editor.select(|selection| {
        *selection = match every_other {
            true => Selection::of((0..rows).step_by(2).map(|row| row..row + 1), 0),
            false => Selection::of([0..rows], 0),
        }
    });
    nsh_core::element::timer(Duration::from_millis(500)).await;
    let before = editor.revision();
    run();
    while_running(async move {
        while editor.revision() == before {
            nsh_core::element::timer(Duration::from_millis(1)).await;
        }
        // It is over when it is on the screen.
        until_shown(mark()).await;
    })
    .await
}

/// The gaps between looks at the interface thread while `work` is done.
async fn while_running(work: impl Future<Output = ()> + 'static) -> Value {
    let over = signal(false);
    let start = nsh_core::time::now();
    spawn(async move {
        work.await;
        over.set(true);
    });
    let mut looks = vec![start];
    while !over.get_untracked() {
        nsh_core::element::timer(Duration::from_millis(1)).await;
        looks.push(nsh_core::time::now());
    }
    json!({ "took": ms(nsh_core::time::now() - start), "gaps": gaps(&looks) })
}

/// Waits until the window shows all of revision `rev`: when the last of its
/// frames was drawn. Rows that scroll in come a frame after the scrolling, so
/// the first frame is not enough; it is over once nothing was drawn for a while.
///
/// It looks by the clock and not by the display's frames, of which there are
/// none while the display sleeps; the window draws what changed all the same.
async fn until_shown(rev: u32) -> Option<Instant> {
    const QUIET: Duration = Duration::from_millis(12);
    let start = nsh_core::time::now();
    while nsh_core::time::now() - start < Duration::from_secs(5) {
        {
            let drawn = DRAWN.lock().unwrap_or_else(|e| e.into_inner());
            let mut frames = drawn.iter().filter(|(_, r)| *r >= rev).map(|(at, _)| *at);
            if let Some(mut last) = frames.next() {
                let more = frames.any(|at| {
                    let over = at - last > QUIET;
                    last = if over { last } else { at };
                    over
                });
                if more || nsh_core::time::now() - last > QUIET {
                    return Some(last);
                }
            }
        }
        nsh_core::element::timer(Duration::from_millis(1)).await;
    }
    None
}

/// When the picture of `time` was drawn, looking no longer than five seconds.
async fn until_picture(time: i32) -> Option<Instant> {
    let start = nsh_core::time::now();
    while nsh_core::time::now() - start < Duration::from_secs(5) {
        let drawn = VIDEO.lock().unwrap_or_else(|e| e.into_inner()).iter().rfind(|d| d.1 == time).map(|d| d.0);
        if drawn.is_some() {
            return drawn;
        }
        nsh_core::element::timer(Duration::from_micros(200)).await;
    }
    None
}

/// Goes to each of these frames, once the last one is on screen: from the
/// change of the time to the drawing of that very picture.
async fn pictures(editor: Editor, frames: impl Iterator<Item = i32>) -> Value {
    let (mut taken, mut lost) = (Vec::new(), 0);
    for frame in frames {
        nsh_core::element::timer(Duration::from_millis(rest())).await;
        VIDEO.lock().unwrap_or_else(|e| e.into_inner()).clear();
        let start = nsh_core::time::now();
        editor.seek_frame(frame);
        match until_picture(untracked(|| editor.video.time_of(frame))).await {
            Some(at) => taken.push(ms(at - start)),
            None => lost += 1,
        }
    }
    let mut result = spread(taken);
    result["lost"] = lost.into();
    result
}

/// Writes in the line that is on the picture: from the change to the drawing
/// of the picture with it.
async fn edits(editor: Editor, times: u32) -> Value {
    if let Some((span, _)) = untracked(|| editor.active_line()) {
        editor.seek_frame(untracked(|| editor.video.frame_at(span.start)) + 1);
    }
    let mut taken = Vec::new();
    for _ in 0..times {
        nsh_core::element::timer(Duration::from_millis(rest())).await;
        VIDEO.lock().unwrap_or_else(|e| e.into_inner()).clear();
        let start = nsh_core::time::now();
        editor.insert_text("ที่");
        if let Some(at) = until_picture(untracked(|| editor.time.get())).await {
            taken.push(ms(at - start));
        }
    }
    spread(taken)
}

/// Drags with a visual tool on the picture: from each move of the pointer to
/// the drawing of the handle there, and to that of the subtitle.
async fn drags(editor: Editor, kind: Kind, times: u32) -> Value {
    let (video, visual) = (editor.video, editor.video.visual);
    editor.edit(Edit::Lines, |document| {
        document.update(0, |line| line.text = r"{\pos(300,300)}ที่นี่มีน้ำ and some more".into());
    });
    if let Some((span, _)) = untracked(|| editor.active_line()) {
        editor.seek_frame(untracked(|| video.frame_at(span.start)) + 1);
    }
    visual.take(editor, kind);
    nsh_core::element::timer(Duration::from_millis(1000)).await;
    let from = visual.tool.with_untracked(|tool| {
        let handle = tool.handles.first().filter(|_| kind == Kind::Drag);
        handle.map_or_else(|| untracked(|| video.frame(editor)).to_panel(at(300.0, 270.0)), |handle| handle.at)
    });
    let act = |phase, place| visual.act(editor, phase, place, Held::default(), 9.0);
    act(TouchPhase::Start, from);
    let (mut handles, mut pictures) = (Vec::new(), Vec::new());
    for n in 0..times {
        nsh_core::element::timer(Duration::from_millis(rest())).await;
        DRAWN.lock().unwrap_or_else(|e| e.into_inner()).clear();
        VIDEO.lock().unwrap_or_else(|e| e.into_inner()).clear();
        let start = nsh_core::time::now();
        let turn = n as f32 / 9.0;
        let rev = batch(|| {
            act(TouchPhase::Move, from + at(80.0 * turn.sin() + 1.0, 60.0 - 60.0 * turn.cos()));
            mark()
        });
        let picture = until_picture(untracked(|| editor.time.get())).await;
        pictures.extend(picture.map(|at| ms(at - start)));
        until_shown(rev).await;
        let drawn = DRAWN.lock().unwrap_or_else(|e| e.into_inner());
        handles.extend(drawn.iter().find(|(_, r)| *r >= rev).map(|(at, _)| ms(*at - start)));
    }
    act(TouchPhase::End, from);
    let mut result = spread(pictures);
    result["handle"] = spread(handles);
    result
}

/// Drags a border between two of many syllables: from each move to the frame
/// that shows it. With `writes` every move goes into the script too, as at the
/// end of a drag.
async fn syllables(editor: Editor, times: u32, writes: bool) -> Value {
    let audio = editor.audio;
    editor.edit(Edit::Lines, |document| {
        let start = document.span(0).unwrap_or_default().start;
        document.set_span(0, kanisub_core::Span { start, end: start + 6000 });
        document.update(0, |line| line.text = r"{\k50}ka{\k50}ra{\k50}o{\k50}ke".repeat(3).into());
    });
    audio.options.commit.set(writes);
    crate::audio::AudioCommand::Karaoke.run(editor);
    nsh_core::element::timer(Duration::from_millis(1000)).await;
    let Some(span) = untracked(|| audio.part()) else { return Value::Null };
    let nothing = |_| {};
    until_drawn(times, nothing, |n| {
        let to = span.end + 10 * (n as i32 * 7 % 45 - 22);
        batch(|| {
            audio.karaoke.update(|karaoke| {
                karaoke.hold(1, false);
                karaoke.drag(to);
            });
            audio.keep_until();
            if writes {
                audio.karaoke.update(kanisub_core::Karaoke::release);
                audio.put_syllables(editor, true);
            }
        });
    })
    .await
}

/// Plays the video. How many of its frames were never drawn, how far the
/// pictures drawn were behind the sound, and the gaps between them; the same
/// of what the window was given to draw, as a display may take fewer.
async fn play(editor: Editor, time: Duration) -> Value {
    for all in [&VIDEO, &GIVEN] {
        all.lock().unwrap_or_else(|e| e.into_inner()).clear();
    }
    editor.play_pause();
    let start = nsh_core::time::now();
    let mut heard = Vec::new();
    while nsh_core::time::now() - start < time && editor.playing.get_untracked() {
        if let Some(clock) = editor.audio.clock() {
            heard.push((nsh_core::time::now(), f64::from(clock)));
        }
        nsh_core::element::timer(Duration::from_millis(2)).await;
    }
    editor.stop_playing();
    let taken = |from: &Mutex<Vec<(Instant, i32)>>| {
        let mut all = std::mem::take(&mut *from.lock().unwrap_or_else(|e| e.into_inner()));
        // The first moments are about starting.
        all.retain(|(at, _)| *at - start > Duration::from_millis(500));
        judged(editor, &all, &heard)
    };
    json!({ "drawn": taken(&VIDEO), "given": taken(&GIVEN) })
}

fn judged(editor: Editor, pictures: &[(Instant, i32)], heard: &[(Instant, f64)]) -> Value {
    let mut numbers: Vec<i32> = pictures.iter().map(|p| untracked(|| editor.video.frame_at(p.1))).collect();
    numbers.sort_unstable();
    numbers.dedup();
    let all = numbers.last().zip(numbers.first()).map_or(0, |(last, first)| last - first + 1);
    let behind = pictures.iter().filter_map(|(at, time)| {
        // The clock is asked in between, so it is taken from both sides.
        let next = heard.partition_point(|h| h.0 < *at);
        let (before, after) = (heard.get(next.checked_sub(1)?)?, heard.get(next)?);
        let part = (*at - before.0).as_secs_f64() / (after.0 - before.0).as_secs_f64().max(1e-9);
        Some(before.1 + (after.1 - before.1) * part - f64::from(*time))
    });
    let behind: Vec<f64> = behind.collect();
    let ahead = behind.iter().copied().fold(0.0, f64::min);
    // Where in the video some were left out, in seconds, and how many there.
    let mut lost: Vec<(i32, i32)> = Vec::new();
    for pair in numbers.windows(2).filter(|pair| pair[1] - pair[0] > 1) {
        let second = untracked(|| editor.video.time_of(pair[0])) / 1000;
        match lost.last_mut() {
            Some(last) if last.0 == second => last.1 += pair[1] - pair[0] - 1,
            _ => lost.push((second, pair[1] - pair[0] - 1)),
        }
    }
    json!({ "frames": all, "missing": all - numbers.len() as i32, "lost": lost, "behind": spread(behind), "ahead": ahead,
        "gaps": gaps(&pictures.iter().map(|p| p.0).collect::<Vec<_>>()) })
}

/// When the video of the command line showed first, and when all its frames
/// were known, as times of day.
async fn video_start(editor: Editor) -> Value {
    let start = nsh_core::time::now();
    let day = |at: Instant| nsh_core::time::unix_ms() - ms(nsh_core::time::now() - at);
    let (mut first, mut whole) = (None, None);
    while (first.is_none() || whole.is_none()) && nsh_core::time::now() - start < Duration::from_secs(60) {
        first = first.or_else(|| VIDEO.lock().unwrap_or_else(|e| e.into_inner()).first().map(|d| day(d.0)));
        whole = whole.or_else(|| {
            let known = editor.video.is_open_now() && editor.video.known.with_untracked(|known| known.whole);
            known.then(nsh_core::time::unix_ms)
        });
        nsh_core::element::timer(Duration::from_millis(1)).await;
    }
    json!({ "first": first, "whole": whole })
}

/// When the sound of the command line showed first, and when all of it was
/// there, as times of day.
async fn sounds(editor: Editor) -> Value {
    let last = || *LAST_SOUND.lock().unwrap_or_else(|e| e.into_inner());
    let start = nsh_core::time::now();
    let (mut first, mut whole) = (None, None);
    while whole.is_none() && nsh_core::time::now() - start < Duration::from_secs(60) {
        // Before it is asked what is there: only a later drawing has it.
        let before = nsh_core::time::now();
        let (shows, all) = editor.audio.has_sound();
        let seen = async || {
            while last().is_none_or(|at| at < before) && nsh_core::time::now() - before < Duration::from_millis(100) {
                nsh_core::element::timer(Duration::from_millis(1)).await;
            }
            let at = last().map_or(before, |at| at.max(before));
            nsh_core::time::unix_ms() - ms(nsh_core::time::now() - at)
        };
        if shows && first.is_none() {
            first = Some(seen().await);
        }
        if all {
            whole = Some(nsh_core::time::unix_ms() - ms(nsh_core::time::now() - before));
        }
        nsh_core::element::timer(Duration::from_millis(1)).await;
    }
    json!({ "first": first, "whole": whole })
}

pub(crate) async fn start(editor: Editor) {
    let Some(what) = wanted().await else { return };
    mark();
    // The first frame that shows the opened script.
    // The time of day of that frame; the script knows when it began.
    let first = until_shown(1).await;
    let ready = first.map(|at| nsh_core::time::unix_ms() - ms(nsh_core::time::now() - at));
    let rows = editor.document().len();
    // While the sound is still read.
    let at_once = what.starts_with("sound_") || what == "video_start" || what == "type_loading";
    let tabs = setting("KANISUB_BENCH_TABS").and_then(|v| v.parse().ok());
    fill(editor, tabs.unwrap_or(if what == "tabs" { 2 } else { 1 })).await;
    if what != "start" && !at_once {
        nsh_core::element::timer(Duration::from_millis(1500)).await;
    }
    // With the list of what is still wrong beside the work.
    if setting("KANISUB_BENCH_LIST").is_some() {
        editor.open_quietly(Tool::Check);
        nsh_core::element::timer(Duration::from_millis(1500)).await;
    }
    let time = Duration::from_secs(4);
    let nothing = |_| {};
    let type_one = |_| editor.insert_text("ที่");
    // One page of the grid at a time, or a turn of the wheel. Not to the top,
    // which it may be at already.
    let page = |n: u32| editor.scroll_grid(px((n + 1) as f32 * 380.0));
    let scroll = |n: u32| editor.scroll_grid(px((n + 1) as f32 * 57.0));
    let audio = editor.audio;
    let drag = |n: u32| {
        if let Some((span, _)) = untracked(|| editor.active_line()) {
            audio.end_at(editor, span.start + 1000 + (n as i32 * 8 % 1500));
        }
    };
    let by = |pixels: i64| audio.sight.update(|s| *s = s.by(pixels));
    let zoom = |n: u32| audio.zoom([0, 1, 2, 3, 4, 3, 2, 1][n as usize % 8]);
    let view = |is_spectrum: bool| audio.options.spectrum.set(is_spectrum);
    if what.contains("wave_") {
        view(false);
    } else if what.contains("spectrum_") {
        view(true);
    }
    // Otherwise nothing changes until a commit.
    if what == "drag" || what == "paced_drag" {
        audio.options.commit.set(true);
    }
    log::info!("bench {what} begins");
    let result = match what.as_str() {
        "idle" => {
            nsh_core::element::timer(time).await;
            Value::Null
        }
        "page" => until_drawn(150, nothing, page).await,
        "scroll" => until_drawn(150, nothing, scroll).await,
        // These follow the display, so they need one that is on.
        "paced_page" => every_frame(time, page).await,
        "paced_scroll" => every_frame(time, scroll).await,
        "paced_drag" => every_frame(time, drag).await,
        "paced_video" => {
            editor.play_pause();
            every_frame(time, |_| {}).await
        }
        "open" => open(editor, 7).await,
        "tabs" => until_drawn(40, nothing, |_| editor.window.step(1)).await,
        "save" => save(editor, 15).await,
        "split_karaoke" => command(editor, false, || editor.run(edit::split_karaoke)).await,
        "duplicate_every_other" => command(editor, true, || editor.run(edit::duplicate)).await,
        // With every word checked, and one with misspelled words in the line.
        "type" | "type_wrong" => {
            if editor.spelling.marks.get_untracked() {
                editor.spelling.ready().await;
            }
            if what == "type_wrong" {
                editor.insert_text("เราไปโรงเรีนยกับ evryone ");
                nsh_core::element::timer(Duration::from_millis(1000)).await;
            }
            until_drawn(setting("KANISUB_BENCH_TIMES").and_then(|v| v.parse().ok()).unwrap_or(100), nothing, type_one)
                .await
        }
        // The line is not on the picture, which stays as it is.
        "type_away" => {
            editor.seek(600_000);
            nsh_core::element::timer(Duration::from_millis(1000)).await;
            until_drawn(100, nothing, type_one).await
        }
        "undo_type" => {
            let before = |n| {
                editor.seal();
                type_one(n);
            };
            until_drawn(40, before, |_| editor.undo()).await
        }
        "select" => until_drawn(100, nothing, |n| editor.go_to(n as usize * 3 % rows)).await,
        "next" | "wave_next" | "spectrum_next" => until_drawn(100, nothing, |n| editor.go_to(n as usize % rows)).await,
        "shift" => until_drawn(40, nothing, |_| editor.shift(10, true)).await,
        "undo_shift" => until_drawn(40, |_| editor.shift(1000, true), |_| editor.undo()).await,
        // Nowhere, so in all lines and then in the first again.
        "find" => {
            editor.finding.find.set("nowhere to be found".to_owned());
            tool(editor, 20, |_| editor.find_next()).await
        }
        "replace_all" => {
            editor.finding.find.set("e".to_owned());
            tool(editor, 20, |n| {
                editor.finding.with.set(n.to_string());
                editor.replace_all();
            })
            .await
        }
        // All lines, when no word is wrong.
        "spell" => {
            editor.spelling.ready().await;
            let mut taken = Vec::new();
            for _ in 0..5 {
                nsh_core::element::timer(Duration::from_millis(rest())).await;
                let start = nsh_core::time::now();
                editor.check_spelling();
                while !editor.spelling.is_over() {
                    nsh_core::element::timer(Duration::from_millis(1)).await;
                }
                taken.push(ms(nsh_core::time::now() - start));
            }
            spread(taken)
        }
        "check" => check(editor, 10).await,
        // How wide all lines are, each time for another picture.
        "wide" => {
            let mut taken = Vec::new();
            for n in 0..3 {
                let start = nsh_core::time::now();
                editor.wide.check_anew((1920, 1080 + n));
                nsh_core::element::timer(Duration::from_millis(50)).await;
                while !editor.wide.is_over() {
                    nsh_core::element::timer(Duration::from_millis(5)).await;
                }
                taken.push(ms(nsh_core::time::now() - start));
            }
            spread(taken)
        }
        "shift_frames" => tool(editor, 20, |n| editor.shift_by_frames(n as i32 + 1)).await,
        "post" => tool(editor, 20, |_| crate::post::process(editor, Default::default())).await,
        "drag" | "drag_waits" => until_drawn(100, nothing, drag).await,
        "syllable_drag" => syllables(editor, 200, false).await,
        "syllable_write" => syllables(editor, 100, true).await,
        "sound_start" => sounds(editor).await,
        "type_loading" => {
            let typed = until_drawn(20, nothing, type_one).await;
            log::info!("the sound is whole: {}", audio.has_sound().1);
            typed
        }
        "wave_scroll" | "spectrum_scroll" => until_drawn(100, nothing, |_| by(97)).await,
        "wave_zoom" | "spectrum_zoom" => until_drawn(100, nothing, zoom).await,
        "wave_switch" => until_drawn(50, |_| view(true), |_| view(false)).await,
        "spectrum_switch" => until_drawn(50, |_| view(false), |_| view(true)).await,
        "paced_wave_scroll" | "paced_spectrum_scroll" => every_frame(time, |_| by(7)).await,
        "picture" => pictures(editor, 24..224).await,
        "picture_near" => pictures(editor, (1..=20).map(|n| n * 58)).await,
        // Everywhere in the video, never near the last one.
        "picture_far" => {
            let count = i64::from(untracked(|| editor.video.last_frame()));
            pictures(editor, (1..=20).map(move |n| (n * 7919 % 20 * count / 20 + n * 37) as i32)).await
        }
        "picture_edit" => edits(editor, 60).await,
        "visual_drag" => drags(editor, Kind::Drag, 100).await,
        "visual_turn" => drags(editor, Kind::RotateXy, 100).await,
        "visual_clip" => drags(editor, Kind::Clip, 100).await,
        "video_start" => video_start(editor).await,
        "video_play" => {
            let seconds = setting("KANISUB_BENCH_SECONDS").and_then(|v| v.parse().ok()).unwrap_or(20);
            play(editor, Duration::from_secs(seconds)).await
        }
        "all" => until_drawn(30, |_| editor.go_to(0), |_| editor.select(|s| s.select_all(rows))).await,
        _ => Value::Null,
    };
    log::info!("bench {what} ends");
    let line = json!({ "bench": what, "rows": rows, "ready_at": ready, "result": result }).to_string();
    log::info!("{line}");
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(path) = setting("KANISUB_BENCH_OUT") {
        let _ = std::fs::write(path, line);
        if setting("KANISUB_BENCH_STAY").is_none() {
            for editor in editor.window.editors_now() {
                editor.dirty.set(false);
                editor.keeper.end().await;
            }
            desktop::quit();
        }
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = desktop::quit;
        let _ = host_call("bench.done", json!(line)).await;
    }
}
