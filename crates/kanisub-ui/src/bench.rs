//! Measurements of the running app, for `tools/measure.ps1`.
//!
//! `KANISUB_BENCH` names what to do once a script is open; one line of JSON
//! with the results goes to the file `KANISUB_BENCH_OUT` and the app quits.
//! In a browser the name is read from the local storage and the result goes
//! back there.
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

use kanisub_core::Selection;
use nsh_core::{element::desktop, element::native, prelude::*};
use serde_json::{Value, json};

use crate::editor::Editor;
#[cfg(target_arch = "wasm32")]
use crate::platform::settings;

/// The component hosts register to say what they drew.
pub const PROBE: &str = "kanisub.probe";

type Instant = nsh_core::time::Instant;

/// Frames drawn: when, and the revision they showed.
static DRAWN: Mutex<Vec<(Instant, u32)>> = Mutex::new(Vec::new());
static PICTURES: AtomicU32 = AtomicU32::new(0);
static REV: AtomicU32 = AtomicU32::new(0);
static ON: OnceLock<bool> = OnceLock::new();

fn setting(name: &str) -> Option<String> {
    #[cfg(not(target_arch = "wasm32"))]
    return std::env::var(name).ok();
    #[cfg(target_arch = "wasm32")]
    return settings::read(name);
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

/// A host drew a picture of the video it had not drawn before.
pub fn drew_picture() {
    PICTURES.fetch_add(1, Ordering::Relaxed);
}

thread_local! {
    static SHOWN_REV: std::cell::Cell<Option<Signal<u32>>> = const { std::cell::Cell::new(None) };
}

/// In the window while measuring: the component that notes frames.
pub(crate) fn probe() -> impl IntoElement {
    let rev = signal(0_u32);
    SHOWN_REV.set(Some(rev));
    when(on(), move || {
        native(PROBE).prop("rev", move || json!(rev.get())).absolute().right_0().bottom_0().size(px(1.0))
    })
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

/// Does `change` `times` times and measures until the window has drawn it.
async fn until_drawn(times: u32, change: impl Fn(u32)) -> Value {
    let mut taken = Vec::new();
    for n in 0..times {
        nsh_core::element::timer(Duration::from_millis(37)).await;
        let start = nsh_core::time::now();
        let rev = batch(|| {
            change(n);
            mark()
        });
        loop {
            next_frame().await;
            let drawn = DRAWN.lock().unwrap_or_else(|e| e.into_inner());
            if let Some((at, _)) = drawn.iter().rev().take_while(|(_, r)| *r >= rev).last() {
                taken.push(ms(*at - start));
                break;
            }
            if nsh_core::time::now() - start > Duration::from_secs(5) {
                break;
            }
        }
    }
    spread(taken)
}

pub(crate) async fn start(editor: Editor) {
    let Some(what) = setting("KANISUB_BENCH") else { return };
    mark();
    // The first frame that shows the opened script.
    let mut ready = Value::Null;
    for _ in 0..600 {
        next_frame().await;
        let first = DRAWN.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|d| d.1 > 0).map(|d| d.0);
        if let Some(first) = first {
            // The time of day of that frame; the script knows when it began.
            #[cfg(not(target_arch = "wasm32"))]
            {
                let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
                ready = json!(ms(since.saturating_sub(nsh_core::time::now() - first)));
            }
            let _ = first;
            break;
        }
    }
    let rows = editor.document().len();
    if what != "start" {
        nsh_core::element::timer(Duration::from_millis(1500)).await;
    }
    let time = Duration::from_secs(6);
    let result = match what.as_str() {
        "scroll" => every_frame(time, |_| editor.scroll_grid(px(57.0))).await,
        "jump" => every_frame(time, |n| editor.scroll_grid(px(((n * 7919) % 5000) as f32 - 2500.0))).await,
        "type" => until_drawn(120, |_| editor.insert_text("ที่")).await,
        "select" => until_drawn(120, |n| editor.go_to(n as usize * 3 % rows)).await,
        "undo" => until_drawn(60, |n| if n % 2 == 0 { editor.shift(1000, true) } else { editor.undo() }).await,
        "drag" => {
            every_frame(time, |n| {
                if let Some((span, _)) = untracked(|| editor.active_line()) {
                    let end = span.start + 1000 + (n as i32 * 8 % 1500);
                    editor.drag_span(kanisub_core::Span { end, ..span });
                }
            })
            .await
        }
        "video" => {
            editor.play_pause();
            every_frame(time, |_| {}).await
        }
        "all" => {
            editor.select(|s| *s = Selection::at(0));
            until_drawn(30, |_| editor.select(|s| s.select_all(rows))).await
        }
        _ => Value::Null,
    };
    let line = json!({ "bench": what, "rows": rows, "ready_at": ready, "result": result }).to_string();
    log::info!("{line}");
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(path) = setting("KANISUB_BENCH_OUT") {
        let _ = std::fs::write(path, line);
        if setting("KANISUB_BENCH_STAY").is_none() {
            editor.dirty.set(false);
            desktop::quit();
        }
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = desktop::quit;
        settings::write("KANISUB_BENCH_RESULT", line);
    }
}
