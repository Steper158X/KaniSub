//! Undo gives back the same file after any edits, and holds little.

use std::{
    alloc::{GlobalAlloc, Layout, System},
    sync::atomic::{AtomicUsize, Ordering},
};

use kanisub_core::{Document, Edit, History, Line, Span, Style, ass};

/// Counts the bytes in use.
struct Counting;

static IN_USE: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        IN_USE.fetch_add(layout.size(), Ordering::Relaxed);
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, at: *mut u8, layout: Layout) {
        IN_USE.fetch_sub(layout.size(), Ordering::Relaxed);
        unsafe { System.dealloc(at, layout) }
    }
}

#[global_allocator]
static COUNTING: Counting = Counting;

fn line(n: usize) -> (Span, Line) {
    let start = n as i32 * 100;
    let line = Line { text: format!("line {n}").into(), layer: n as i32 % 7, ..Line::default() };
    (Span { start, end: start + 50 }, line)
}

/// One test, so that nothing else allocates while memory is measured.
#[test]
fn undo_restores_and_is_small() {
    // 10,000 steps back and forth through edits of every kind, each compared
    // with the file as it was written at that point.
    let mut document: Document = (0..300).map(line).collect();
    document.set_value("Script Info", "Title", Some("0"));
    let mut history = History::new(document);
    let mut files = vec![ass::write(history.document())];
    let mut now = 0;
    let mut seed = 11_u32;
    let mut random = |below: usize| {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 8) as usize % below
    };
    let mut undone = 0;
    for step in 0..10_000 {
        match random(5) {
            0 | 1 if history.can_undo() => {
                history.undo();
                now -= 1;
                undone += 1;
            }
            2 if history.can_redo() => {
                history.redo();
                now += 1;
            }
            _ => {
                let count = history.document().len();
                let at = random(count.max(1));
                history.seal();
                let changed = history.edit(Edit::Lines, |d| match random(9) {
                    0 => d.insert(at, (0..random(40)).map(line)),
                    1 => d.remove(at..at + random(40)),
                    2 => d.shift(&[0..at], -(random(5000) as i32)),
                    3 => d.rearrange(0, &(0..at).rev().collect::<Vec<_>>()),
                    4 => d.set_value("Script Info", "Title", Some(&step.to_string())),
                    5 => {
                        let style = Style { size: f64::from(step), ..Style::default() };
                        d.set_style(random(3), &style);
                    }
                    6 => d.set_span(at, Span { start: step, end: step + 10 }),
                    _ => d.update(at, |l| l.text = step.to_string().into()),
                });
                // An edit that changes nothing is no step.
                if changed {
                    now += 1;
                    files.truncate(now);
                    files.push(ass::write(history.document()));
                }
            }
        }
        assert!(ass::write(history.document()) == files[now], "step {step}");
    }
    assert!(undone > 2000);
    while history.undo().is_some() {}
    assert!(ass::write(history.document()) == files[0]);
    drop(files);

    // 1,000 steps in a file of 100,000 lines.
    let mut history = History::new((0..100_000).map(line).collect());
    let before = IN_USE.load(Ordering::Relaxed);
    for step in 0..1000 {
        history.edit(Edit::Typing(step * 97), |d| d.update(step * 97, |l| l.text = "x".into()));
    }
    let more = (IN_USE.load(Ordering::Relaxed) - before) as f64 / f64::from(1 << 20);
    println!("1,000 undo steps: {more:.1} MB");
    assert!(more <= 50.0, "{more} MB");
}
