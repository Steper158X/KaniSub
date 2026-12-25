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

use kanisub_core::{Selection, edit};
use nsh_core::{element::desktop, element::native, prelude::*};
use serde_json::{Value, json};

use crate::{
    editor::Editor,
    platform::{files, media::Screen, sound},
};

/// The component hosts register to say what they drew.
pub const PROBE: &str = "kanisub.probe";

type Instant = nsh_core::time::Instant;

/// Frames drawn: when, and the revision they showed.
static DRAWN: Mutex<Vec<(Instant, u32)>> = Mutex::new(Vec::new());
static PICTURES: AtomicU32 = AtomicU32::new(0);
static LAST_PICTURE: Mutex<Option<Instant>> = Mutex::new(None);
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
pub fn drew_picture(screen: &str) {
    if on() && screen == Screen::SOUND {
        *LAST_SOUND.lock().unwrap_or_else(|e| e.into_inner()) = Some(nsh_core::time::now());
    }
    if on() && screen == Screen::VIDEO {
        *LAST_PICTURE.lock().unwrap_or_else(|e| e.into_inner()) = Some(nsh_core::time::now());
        PICTURES.fetch_add(1, Ordering::Relaxed);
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
async fn until_drawn(times: u32, before: impl Fn(u32), change: impl Fn(u32)) -> Value {
    let mut taken = Vec::new();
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
        }
    }
    spread(taken)
}

/// Opens the script of the command line again and again, from the disk to the
/// window.
async fn open(editor: Editor, times: u32) -> Value {
    let mut taken = Vec::new();
    for _ in 0..times {
        nsh_core::element::timer(Duration::from_millis(100)).await;
        let start = nsh_core::time::now();
        let Some(opened) = files::at_start(&sound::EXTENSIONS).await else { break };
        editor.load(opened).await;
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

/// Shows `times` pictures of the video, each once the last one is on screen.
async fn pictures(editor: Editor, times: u32) -> Value {
    let mut taken = Vec::new();
    for n in 0..times {
        let before = PICTURES.load(Ordering::Relaxed);
        let start = nsh_core::time::now();
        editor.seek(1000 + n as i32 * 42);
        while PICTURES.load(Ordering::Relaxed) == before && nsh_core::time::now() - start < Duration::from_secs(1) {
            nsh_core::element::timer(Duration::from_micros(200)).await;
        }
        // Not when this looked: a timer may sleep for 15 ms.
        if let Some(at) = *LAST_PICTURE.lock().unwrap_or_else(|e| e.into_inner()) {
            taken.push(ms(at.saturating_duration_since(start)));
        }
    }
    spread(taken)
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
    let at_once = what.starts_with("sound_") || what == "type_loading";
    if what != "start" && !at_once {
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
    // Aegisub's own way is to wait for a commit.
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
        "save" => save(editor, 15).await,
        "split_karaoke" => command(editor, false, || editor.run(edit::split_karaoke)).await,
        "duplicate_every_other" => command(editor, true, || editor.run(edit::duplicate)).await,
        "type" => until_drawn(100, nothing, type_one).await,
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
        "drag" | "drag_waits" => until_drawn(100, nothing, drag).await,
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
        "picture" => pictures(editor, 200).await,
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
            editor.dirty.set(false);
            editor.keeper.end().await;
            desktop::quit();
        }
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = desktop::quit;
        let _ = host_call("bench.done", json!(line)).await;
    }
}
