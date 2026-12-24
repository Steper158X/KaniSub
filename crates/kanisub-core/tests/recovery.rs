//! A program that is killed at any moment loses less than a minute.

use std::collections::BTreeMap;

use kanisub_core::{
    Edit, Format, History, Line, Span, ass,
    recovery::{Autosave, EVERY, Kind, MOST_BYTES, MOST_FILES, Session, copy_name, list, outdated},
};

const START: u64 = 1_798_172_056_789;

struct Random(u64);

impl Random {
    fn below(&mut self, below: u64) -> u64 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) % below
    }
}

/// Runs the way the module's documentation tells the caller to: edits, slow
/// and failing disks, saves, and then a kill. What the next start finds has to
/// be less than a minute old.
#[test]
fn a_kill_loses_less_than_a_minute() {
    let mut random = Random(3);
    let (mut lost_most, mut recovered) = (0, 0);
    for _ in 0..300 {
        let mut script = ass::template();
        script.insert(0, [(Span::default(), Line::default())]);
        let mut history = History::new(script);
        let mut autosave = Autosave::new(history.revision());
        let mut session = Session { owner: "1".into(), name: "a.ass".into(), place: "D:/a.ass".into(), copy: None };
        let mut disk: BTreeMap<String, String> = BTreeMap::new();
        let mut users_file = ass::write(history.document());
        // What each state was, and when.
        let mut states = vec![(START, users_file.clone())];
        let mut writing: Option<(u64, String, String)> = None;
        let mut time = START;
        let killed = START + random.below(600_000);
        while time < killed {
            time += 100 + random.below(400);
            if writing.as_ref().is_some_and(|(done, ..)| *done <= time) {
                let (_, name, text) = writing.take().unwrap();
                let ok = random.below(20) > 0;
                if ok {
                    session.copy = Some(name.clone());
                    disk.insert(name, text);
                }
                disk.insert("session".into(), session.to_text());
                autosave.written(ok, time);
            }
            if random.below(6) == 0 {
                match random.below(12) {
                    0 => drop(history.undo()),
                    1 => drop(history.redo()),
                    _ => {
                        let text = random.below(1000).to_string();
                        history.edit(Edit::Lines, |d| d.update(0, |line| line.text = text.into()));
                    }
                }
                autosave.edited(history.revision(), time);
                states.push((time, ass::write(history.document())));
            }
            if random.below(2000) == 0 {
                users_file = ass::write(history.document());
                autosave.saved(history.revision());
                session.copy = None;
                disk.insert("session".into(), session.to_text());
            }
            if autosave.start(time) {
                let name = copy_name(&session.name, &session.place, Kind::Autosave, time);
                writing = Some((time + random.below(1500), name, ass::write(history.document())));
            }
        }

        let session = disk.get("session").map(|text| Session::parse(text)).unwrap_or_default();
        let found = session.copy.as_ref().map_or(&users_file, |copy| &disk[copy]);
        recovered += usize::from(session.copy.is_some());
        assert!(Format::Ass.read(found).is_ok());
        let found_at = states.iter().rposition(|(_, state)| state == found).unwrap();
        let lost = states.get(found_at + 1).map_or(0, |(since, _)| time - since);
        lost_most = lost_most.max(lost);
    }
    println!("at most {lost_most} ms lost, {recovered} of 300 recovered from a copy");
    assert!(lost_most < 60_000 && recovered > 200, "{lost_most} {recovered}");
}

#[test]
fn a_copy_is_made_only_when_it_is_needed() {
    let mut autosave = Autosave::new(0);
    assert_eq!(autosave.due_at(), None);
    autosave.edited(1, 1000);
    autosave.edited(2, 9000);
    assert_eq!(autosave.due_at(), Some(1000 + EVERY));
    assert!(!autosave.start(1000 + EVERY - 1));
    // Undone to what the file has.
    autosave.edited(0, 10_000);
    assert_eq!(autosave.due_at(), None);
    autosave.edited(3, 20_000);
    autosave.saved(3);
    assert_eq!(autosave.due_at(), None);

    autosave.edited(4, 30_000);
    assert!(autosave.start(30_000 + EVERY));
    assert!(!autosave.start(99_000), "one at a time");
    autosave.edited(5, 80_500);
    autosave.written(true, 81_000);
    assert_eq!(autosave.due_at(), Some(80_000 + EVERY));
    assert!(autosave.start(80_000 + EVERY));
    autosave.written(false, 131_000);
    assert_eq!(autosave.due_at(), Some(136_000), "it tries again");
    assert!(autosave.start(10), "a clock set back does not stop it");
    autosave.written(true, 11);
    assert_eq!(autosave.due_at(), None);
}

#[test]
fn copies_are_listed_by_script() {
    let (a, b) = ("D:/one/ตอน 1.ass", "D:/two/ตอน 1.ass");
    let files = [
        copy_name("ตอน 1.ass", a, Kind::Autosave, START),
        copy_name("ตอน 1.ass", b, Kind::Autosave, START + 5),
        copy_name("ตอน 1.ass", a, Kind::Original, START - 9000),
        copy_name("ตอน 1.ass", a, Kind::Autosave, START + 60_000),
        "ตอน 1.ass".into(),
        "x.AUTOSAVE.ass".into(),
        "1.SESSION".into(),
    ];
    let scripts = list(files.iter().map(String::as_str));
    let found: Vec<_> =
        scripts.iter().map(|s| (&*s.name, s.versions.iter().map(|v| (v.kind, v.time)).collect::<Vec<_>>())).collect();
    assert_eq!(
        found,
        [
            ("ตอน 1", vec![(Kind::Autosave, START + 60_000), (Kind::Autosave, START), (Kind::Original, START - 9000)]),
            ("ตอน 1", vec![(Kind::Autosave, START + 5)])
        ]
    );
    assert_eq!(scripts[0].versions[2].file, files[2]);
}

#[test]
fn old_copies_go_and_the_last_ones_stay() {
    let minute = 60_000;
    let now = START + 1000 * minute;
    let copy = |name: &str, kind, ago| copy_name(name, name, kind, now - ago * minute);
    // A day of work on one script, and one left long ago.
    let mut files: Vec<(String, u64)> = (0..500).map(|n| (copy("a.ass", Kind::Autosave, n), 1000)).collect();
    files.push((copy("a.ass", Kind::Original, 501), 1000));
    files.push((copy("old.ass", Kind::Autosave, 900), 1000));
    files.push(("mine.ass".into(), MOST_BYTES * 9));
    let gone = outdated(&files, &[], now);
    let left = files.iter().filter(|(file, _)| !gone.contains(file)).count();
    assert!((60..=65).contains(&left), "11 of the last minutes, 49 or 50 before, and 3 others: {left}");
    assert!(files[..11].iter().chain(&files[500..]).all(|(file, _)| !gone.contains(file)));

    // Too large: the oldest go first, but the last of a script after all others.
    for (_, size) in &mut files {
        *size = MOST_BYTES / 10;
    }
    let needed = [files[499].0.clone()];
    let gone = outdated(&files, &needed, now);
    let left: Vec<usize> = (0..files.len()).filter(|&n| !gone.contains(&files[n].0)).collect();
    assert_eq!(left, [0, 1, 2, 3, 4, 5, 6, 499, 500, 501, 502]);

    let many: Vec<_> = (0..1500).map(|n| (copy(&format!("{n}.ass"), Kind::Autosave, n % 900), 1)).collect();
    assert_eq!(outdated(&many, &[], now).len(), 1500 - MOST_FILES);
}

#[test]
fn a_session_is_read_back_even_when_cut_short() {
    let copy = copy_name("ก.ass", "D:\\new\\ก.ass", Kind::Autosave, START);
    let session = Session {
        owner: "123 456".into(),
        name: "ก=1\n.ass".into(),
        place: "D:\\new\\ก.ass".into(),
        copy: Some(copy.clone()),
    };
    let text = session.to_text();
    assert_eq!(Session::parse(&text), session);
    for end in (0..text.len()).filter(|&end| text.is_char_boundary(end)) {
        let cut = Session::parse(&text[..end]);
        assert!(cut.copy.is_none(), "half a name is none");
        assert!(cut.place.is_empty() || cut.place == session.place);
    }
    // Only a file of the folder it is in.
    assert_eq!(Session::parse(&format!("copy=../{copy}\n")).copy, None);
}
