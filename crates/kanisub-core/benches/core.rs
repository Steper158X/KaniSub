//! `cargo bench -p kanisub-core`: the operations whose cost a user feels in a
//! very large file, at 10,000 and 100,000 lines.

use std::{hint::black_box, time::Duration};

use criterion::{BatchSize, BenchmarkId, Criterion, Throughput, criterion_group, criterion_main};
use kanisub_core::{Document, Edit, History, Line, Span, ass::Script, peaks::Peaks, spelling::Speller, tags};

const SIZES: [usize; 2] = [10_000, 100_000];
const TEXTS: [&str; 4] =
    ["น้ำใจที่ให้กันไม่เคยหมดไป", "{\\i1}Where are we going?{\\i0}", "ปฏิบัติการครั้งนี้\\Nต้องสำเร็จ", "I told you already."];

fn document(lines: usize) -> Document {
    (0..lines)
        .map(|i| {
            let start = i as i32 * 2500;
            let line = Line { text: TEXTS[i % TEXTS.len()].into(), ..Line::default() };
            (Span { start, end: start + 2000 }, line)
        })
        .collect()
}

fn source(lines: usize) -> String {
    Script {
        before: "[Script Info]\nTitle: bench\n\n".into(),
        events: document(lines),
        other_events: Vec::new(),
        after: String::new(),
    }
    .write()
}

fn editing(c: &mut Criterion) {
    let mut group = c.benchmark_group("edit");
    for lines in SIZES {
        // Every iteration edits a document whose chunks a history also holds,
        // as in the program: nothing can be changed in place.
        let base = document(lines);
        let history = || {
            let mut history = History::new(base.clone());
            history.edit(Edit::Lines, |_| {});
            history
        };
        group.bench_function(BenchmarkId::new("keystroke", lines), |b| {
            b.iter_batched_ref(
                history,
                |h| h.edit(Edit::Typing(lines / 2), |d| d.update(lines / 2, |l| l.text = "ก".into())),
                BatchSize::SmallInput,
            );
        });
        group.bench_function(BenchmarkId::new("shift_all", lines), |b| {
            b.iter_batched_ref(history, |h| h.edit(Edit::Times, |d| d.shift(&[0..lines], 40)), BatchSize::SmallInput);
        });
        group.bench_function(BenchmarkId::new("undo_shift_all", lines), |b| {
            b.iter_batched_ref(
                || {
                    let mut h = history();
                    h.edit(Edit::Times, |d| d.shift(&[0..lines], 40));
                    h
                },
                History::undo,
                BatchSize::SmallInput,
            );
        });
        group.bench_function(BenchmarkId::new("insert_line", lines), |b| {
            b.iter_batched_ref(
                history,
                |h| h.edit(Edit::Lines, |d| d.insert(lines / 2, [(Span::default(), Line::default())])),
                BatchSize::SmallInput,
            );
        });
    }
}

fn files(c: &mut Criterion) {
    let mut group = c.benchmark_group("file");
    group.sample_size(20);
    for lines in SIZES {
        let text = source(lines);
        let script = Script::parse(&text).unwrap();
        group.throughput(Throughput::Bytes(text.len() as u64));
        group.bench_function(BenchmarkId::new("parse", lines), |b| b.iter(|| Script::parse(black_box(&text))));
        group.bench_function(BenchmarkId::new("write", lines), |b| b.iter(|| black_box(&script).write()));
    }
}

/// What the edit box does to a line at every keystroke, on 1,000 characters.
fn typing(c: &mut Criterion) {
    let speller = Speller::with_english();
    let mut group = c.benchmark_group("line_1000");
    for (name, text) in [
        ("tags", r"{\pos(12.5,40)\fnTH Sarabun\1c&HFF00FF&\t(0,100,\clip(1,m 0 0 l 10 10))}น้ำใจที่ให้กัน\N"),
        ("thai", "น้ำใจที่ให้กันไม่เคยหมดไป เราจะไปที่ไหนกัน "),
        ("unknown_words", "ก๊วยเตี๋ยวซาสึเกะ "),
        ("english", "Where are we going? I told you already. "),
    ] {
        let line: String = text.chars().cycle().take(1000).collect();
        let marked = |line: &str| {
            let mut tokens = tags::tokenize(line, false);
            tags::mark_drawings(line, &mut tokens);
            tokens
        };
        group.bench_function(BenchmarkId::new("tokenize", name), |b| b.iter(|| marked(black_box(&line))));
        group.bench_function(BenchmarkId::new("problems", name), |b| b.iter(|| tags::problems(black_box(&line))));
        group.bench_function(BenchmarkId::new("misspellings", name), |b| {
            b.iter(|| speller.misspellings(black_box(&line)));
        });
    }
    group.finish();
    let slip = |line: &str| speller.misspellings(line).remove(0);
    for (name, line) in [("suggest_thai", "นักเรียรไปโรงเรียน"), ("suggest_english", "I recieved it")]
    {
        let at = slip(line);
        c.bench_function(name, |b| b.iter(|| speller.suggest(black_box(line), at.clone())));
    }
    c.bench_function("load_english", |b| b.iter(Speller::with_english));
}

fn drawing(c: &mut Criterion) {
    c.bench_function("cps", |b| b.iter(|| tags::cps(black_box(TEXTS[0]), 2000, tags::Ignore::ALL)));
    // Ten minutes of 48 kHz sound.
    let samples: Vec<i16> = (0..28_800_000_i32).map(|i| (i.wrapping_mul(7919) >> 8) as i16).collect();
    let mut group = c.benchmark_group("waveform");
    group.sample_size(10);
    group.bench_function("build_10min", |b| b.iter(|| Peaks::build(black_box(&samples))));
    let peaks = Peaks::build(&samples);
    group.sample_size(100);
    for per_pixel in [480.0, 14_400.0] {
        group.bench_function(BenchmarkId::new("columns_1900px", per_pixel), |b| {
            b.iter(|| peaks.columns(black_box(1000.0), per_pixel, 1900));
        });
    }
}

criterion_group! {
    name = benches;
    config = Criterion::default().warm_up_time(Duration::from_millis(500)).measurement_time(Duration::from_secs(2));
    targets = editing, files, typing, drawing
}
criterion_main!(benches);
