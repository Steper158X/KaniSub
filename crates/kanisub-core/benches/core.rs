//! `cargo bench -p kanisub-core`: the operations whose cost a user feels in a
//! very large file, at 10,000 and 100,000 lines.

use std::{hint::black_box, sync::Arc, time::Duration};

use criterion::{BatchSize, BenchmarkId, Criterion, Throughput, criterion_group, criterion_main};
use kanisub_core::{
    Document, Edit, History, Line, Selection, Span, ass, edit,
    edit::{Join, SortBy},
    glossary::{Checker, Glossary, Word},
    peaks::Peaks,
    spelling::Speller,
    tags,
};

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

/// The commands on many lines at once, each on a script a history holds too.
fn line_commands(c: &mut Criterion) {
    type Command = fn(&mut Document, &mut Selection);
    let mut group = c.benchmark_group("lines");
    let lines = 100_000;
    let base = document(lines);
    let mut sung = document(lines);
    for row in 0..lines {
        sung.update(row, |line| line.text = "{\\k20}one {\\k30}two {\\k25}three".into());
    }
    let all = || Selection::of([0..lines], 0);
    let every_other = || Selection::of((0..lines).step_by(2).map(|row| row..row + 1), 0);
    let commands: [(&str, &Document, Selection, Command); 7] = [
        ("split_karaoke_all", &sung, all(), edit::split_karaoke),
        ("duplicate_all", &base, all(), edit::duplicate),
        ("duplicate_every_other", &base, every_other(), edit::duplicate),
        ("delete_every_other", &base, every_other(), edit::delete),
        ("join_every_other", &base, every_other(), |d, s| edit::join(d, s, Join::Texts)),
        ("recombine_every_other", &base, every_other(), edit::recombine),
        ("sort_all", &base, all(), |d, s| edit::sort(d, s, SortBy::Style, false)),
    ];
    for (name, document, selection, command) in commands {
        group.bench_function(name, |b| {
            b.iter_batched_ref(
                || (document.clone(), selection.clone()),
                |(document, selection)| command(document, selection),
                BatchSize::LargeInput,
            );
        });
    }
}

fn source(lines: usize) -> String {
    let mut document = document(lines);
    document.set_value("Script Info", "Title", Some("bench"));
    ass::write(&document)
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
        let document = ass::read(&text).unwrap().document;
        group.throughput(Throughput::Bytes(text.len() as u64));
        group.bench_function(BenchmarkId::new("parse", lines), |b| b.iter(|| ass::read(black_box(&text))));
        group.bench_function(BenchmarkId::new("write", lines), |b| b.iter(|| ass::write(black_box(&document))));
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

/// 2,000 entries, and lines with one of them, with two, and with none.
fn glossary(c: &mut Criterion) {
    let parts = ["ka", "lor", "en", "mi", "dra", "vel", "tho", "ran", "sei", "bur", "os", "ith", "魔王", "城"];
    let name = |n: usize| [n % 14, n / 14 % 14, n / 196].map(|at| parts[at]).concat();
    let word = |n: usize| Word {
        spellings: vec![name(n)], translations: vec!["ลอร์เวล".into()], ..Word::default()
    };
    let all = Arc::new(Glossary { words: (0..2000).map(word).collect(), ..Glossary::default() });
    let mut group = c.benchmark_group("glossary_2000");
    group.bench_function("ready", |b| b.iter(|| Checker::new(black_box(all.clone()))));
    let checker = Checker::new(all);
    for (kind, text) in [
        ("none", "Where are we going? I told you already.".to_owned()),
        ("two", format!("I saw {{\\i1}}{}{{\\i0}} with {} yesterday.", name(700), name(1200))),
    ] {
        group.bench_function(BenchmarkId::new("misses", kind), |b| {
            b.iter(|| checker.misses(black_box(&text), "Ann", "เมื่อวานฉันเห็นลอร์เวลอยู่กับลอร์"));
        });
    }
}

criterion_group! {
    name = benches;
    config = Criterion::default().warm_up_time(Duration::from_millis(500)).measurement_time(Duration::from_secs(2));
    targets = line_commands, editing, files, typing, drawing, glossary
}
criterion_main!(benches);
