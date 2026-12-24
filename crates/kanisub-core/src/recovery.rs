// Copyright 2026 KaniSub contributors
// SPDX-License-Identifier: Apache-2.0

//! What keeps work safe between saves: when to write a copy, what to call it,
//! which copies to delete, and what to offer after a crash.
//!
//! The caller has the clock and the files. It keeps one folder for all of it,
//! writes each file under another name first and renames it when it is whole,
//! and never writes to the user's own file from here:
//!
//! - After every edit it calls [`Autosave::edited`], at [`Autosave::due_at`]
//!   it writes a copy named by [`copy_name`], and it writes the [`Session`]
//!   again so that it names the copy.
//! - Before the first save over a file it copies that file, byte for byte, as
//!   [`Kind::Original`].
//! - When it closes in order it deletes its session. A session that is there
//!   at the next start, and whose program is not running, crashed:
//!   [`Session::copy`] is the work to offer.
//! - After it started it deletes what [`outdated`] names.
//!
//! Times are milliseconds since 1970 in UTC.

use std::{cmp::Reverse, collections::BTreeMap};

/// How long work may be without a copy. The minute that may be lost at most
/// also has to do for a timer that is late and a slow disk.
pub const EVERY: u64 = 50_000;
/// How long to wait after a copy could not be written.
const RETRY: u64 = 5_000;

/// Knows when the open script needs a copy.
#[derive(Debug, Clone, Default)]
pub struct Autosave {
    now: u64,
    /// The states of the document ([`History::revision`]) that are in the
    /// user's file and in the last copy.
    ///
    /// [`History::revision`]: crate::History::revision
    in_file: Option<u64>,
    in_copy: Option<u64>,
    /// When the oldest change was made that is in neither.
    since: Option<u64>,
    /// A copy on its way: its state and when it was started.
    writing: Option<(u64, u64)>,
    not_before: u64,
}

impl Autosave {
    /// For a script that was just opened or made.
    pub fn new(revision: u64) -> Self {
        Autosave { now: revision, in_file: Some(revision), ..Autosave::default() }
    }

    /// After every edit, undo and redo.
    pub fn edited(&mut self, revision: u64, time: u64) {
        self.now = revision;
        if self.is_safe() {
            self.since = None;
        } else {
            self.since.get_or_insert(time);
        }
    }

    fn is_safe(&self) -> bool {
        self.in_file == Some(self.now) || self.in_copy == Some(self.now)
    }

    /// When to write the next copy; `None` while there is nothing to write.
    pub fn due_at(&self) -> Option<u64> {
        let since = self.since.filter(|_| self.writing.is_none())?;
        Some(since.saturating_add(EVERY).max(self.not_before))
    }

    /// Whether to write a copy of the present state now. [`written`] has to
    /// follow then.
    ///
    /// [`written`]: Autosave::written
    pub fn start(&mut self, time: u64) -> bool {
        // A clock that was set back must not put the copy off.
        let was_set_back = self.since.is_some_and(|since| time < since);
        let due = self.due_at().is_some_and(|due| time >= due || was_set_back);
        if due {
            self.writing = Some((self.now, time));
        }
        due
    }

    /// The copy is on the disk, or could not be written.
    pub fn written(&mut self, ok: bool, time: u64) {
        let Some((revision, started)) = self.writing.take() else { return };
        if ok {
            self.in_copy = Some(revision);
            // Later changes are at most as old as the copy.
            self.since = (!self.is_safe()).then_some(started);
            self.not_before = 0;
        } else {
            self.not_before = time.saturating_add(RETRY);
        }
    }

    /// The user saved this state.
    pub fn saved(&mut self, revision: u64) {
        self.in_file = Some(revision);
        // The last copy is older than the file, and no longer the work to
        // offer after a crash.
        self.in_copy = None;
        if self.is_safe() {
            self.since = None;
        }
    }
}

// --- Copies ---

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    /// The script as it was while being edited, as ASS.
    Autosave,
    /// The user's file before KaniSub first saved over it.
    Original,
}

impl Kind {
    const ALL: [(Kind, &str); 2] = [(Kind::Autosave, "AUTOSAVE"), (Kind::Original, "ORIGINAL")];
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Version {
    /// The copy's file name.
    pub file: String,
    pub kind: Kind,
    pub time: u64,
}

/// All copies of one script.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Script {
    /// Its file name without the extension.
    pub name: String,
    /// Tells scripts of the same name in different folders apart.
    tag: String,
    /// The newest first; never empty.
    pub versions: Vec<Version>,
}

/// The file name of a copy: `name.folder.time.KIND.ext`. `name` is the
/// script's file name (or what a new one is called) and `place` its full path
/// or whatever else the caller finds it by.
pub fn copy_name(name: &str, place: &str, kind: Kind, time: u64) -> String {
    let (stem, extension) = match name.rsplit_once('.') {
        Some((stem, extension)) if !stem.is_empty() => (stem, extension),
        _ => (name, "ass"),
    };
    let extension = if kind == Kind::Autosave || !extension.chars().all(char::is_alphanumeric) || extension.len() > 8 {
        "ass"
    } else {
        extension
    };
    let mark = Kind::ALL[kind as usize].1;
    format!("{}.{:08x}.{}.{mark}.{extension}", file_safe(stem), hash(place), format_time(time))
}

/// A name that Windows, macOS and Linux take, with room for the rest.
fn file_safe(name: &str) -> String {
    let forbidden = |c: char| c.is_control() || "<>:\"/\\|?*".contains(c);
    let mut safe: String = name.chars().map(|c| if forbidden(c) { '_' } else { c }).collect();
    safe.truncate(safe.floor_char_boundary(150));
    let safe = safe.trim();
    let device = safe.split('.').next().unwrap_or("").trim_end().to_ascii_uppercase();
    let numbered =
        |name: &str| device.strip_prefix(name).is_some_and(|n| n.len() == 1 && n.as_bytes()[0].is_ascii_digit());
    if ["", "CON", "PRN", "AUX", "NUL"].contains(&&*device) || numbered("COM") || numbered("LPT") {
        return format!("_{safe}");
    }
    safe.to_owned()
}

/// FNV-1a: only to tell places apart, and the same in every version.
fn hash(text: &str) -> u32 {
    text.bytes().fold(0x811C_9DC5, |hash, byte| (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193))
}

/// What a copy's file name says: the script's name and tag, and the version.
fn parse(file: &str) -> Option<(&str, &str, Version)> {
    let mut parts = file.rsplitn(5, '.');
    let _extension = parts.next()?;
    let mark = parts.next()?;
    let time = parse_time(parts.next()?)?;
    let tag = parts.next()?;
    let name = parts.next()?;
    let (kind, _) = Kind::ALL.into_iter().find(|(_, known)| *known == mark)?;
    let is_tag = tag.len() == 8 && tag.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
    is_tag.then(|| (name, tag, Version { file: file.to_owned(), kind, time }))
}

/// The scripts there are copies of, the one copied last first. Files that are
/// no copies are left out.
pub fn list<'a>(files: impl IntoIterator<Item = &'a str>) -> Vec<Script> {
    let mut scripts: BTreeMap<(&str, &str), Vec<Version>> = BTreeMap::new();
    for (name, tag, version) in files.into_iter().filter_map(parse) {
        scripts.entry((name, tag)).or_default().push(version);
    }
    let mut scripts: Vec<Script> = scripts
        .into_iter()
        .map(|((name, tag), mut versions)| {
            versions.sort_by_key(|version| Reverse((version.time, version.kind)));
            Script { name: name.to_owned(), tag: tag.to_owned(), versions }
        })
        .collect();
    scripts.sort_by_key(|script| Reverse(script.versions[0].time));
    scripts
}

/// How much the copies may take together, as in Aegisub.
pub const MOST_BYTES: u64 = 100 << 20;
pub const MOST_FILES: usize = 1000;
/// Of autosaves older than this there is one for each stretch as long.
const CLOSE: u64 = 10 * 60_000;

/// Which of `files` (names and sizes) to delete at `now`: autosaves that
/// others are close to, and then the oldest while there are too many. The last
/// autosave and the last original of a script go after all others, and those
/// in `needed` never. No file is named that is not a copy.
pub fn outdated(files: &[(String, u64)], needed: &[String], now: u64) -> Vec<String> {
    let sizes: BTreeMap<&str, u64> = files.iter().map(|(file, size)| (file.as_str(), *size)).collect();
    let mut gone = Vec::new();
    // Whether it is the last of its kind, its time, and its name.
    let mut left: Vec<(bool, u64, String)> = Vec::new();
    for script in list(sizes.keys().copied()) {
        for (kind, _) in Kind::ALL {
            let mut kept = None;
            for version in script.versions.iter().filter(|version| version.kind == kind) {
                let stretch = version.time / CLOSE;
                let is_old = now.saturating_sub(version.time) > CLOSE;
                if kind == Kind::Autosave && is_old && kept == Some(stretch) && !needed.contains(&version.file) {
                    gone.push(version.file.clone());
                    continue;
                }
                left.push((kept.is_none(), version.time, version.file.clone()));
                kept = Some(stretch);
            }
        }
    }
    left.sort();
    let size = |file: &str| sizes.get(file).copied().unwrap_or(0);
    let mut bytes: u64 = left.iter().map(|(_, _, file)| size(file)).sum();
    let mut count = left.len();
    for (_, _, file) in left {
        if bytes <= MOST_BYTES && count <= MOST_FILES {
            break;
        }
        if !needed.contains(&file) {
            bytes -= size(&file);
            count -= 1;
            gone.push(file);
        }
    }
    gone
}

// --- Crashes ---

/// What a running KaniSub leaves in a file of its own while a script is open,
/// for the next start should it crash.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Session {
    /// What the caller can tell by whether that KaniSub still runs.
    pub owner: String,
    /// The script's file name, empty while it has none.
    pub name: String,
    /// Where its file is, empty while there is none.
    pub place: String,
    /// The copy of changes that are not in that file.
    pub copy: Option<String>,
}

impl Session {
    pub fn to_text(&self) -> String {
        let escaped = |text: &str| text.replace('\\', "\\\\").replace('\n', "\\n").replace('\r', "\\r");
        let copy = self.copy.as_deref().unwrap_or("");
        [("owner", &*self.owner), ("name", &self.name), ("place", &self.place), ("copy", copy)]
            .map(|(key, value)| format!("{key}={}\n", escaped(value)))
            .concat()
    }

    /// Whatever can be read of it: a session may be cut short by the crash.
    pub fn parse(text: &str) -> Self {
        let value = |key: &str| {
            let rows = text.split_inclusive('\n').filter_map(|row| row.strip_suffix('\n'));
            let value = rows.filter_map(|row| row.split_once('=')).find(|(name, _)| *name == key)?.1;
            let mut plain = String::with_capacity(value.len());
            let mut letters = value.chars();
            while let Some(letter) = letters.next() {
                plain.push(match letter {
                    '\\' => match letters.next()? {
                        'n' => '\n',
                        'r' => '\r',
                        other => other,
                    },
                    other => other,
                });
            }
            Some(plain)
        };
        let text = |key| value(key).unwrap_or_default();
        let copy = value("copy").filter(|copy| parse(copy).is_some() && !copy.contains(['/', '\\']));
        Session { owner: text("owner"), name: text("name"), place: text("place"), copy }
    }
}

// --- Dates ---

const DAY: u64 = 86_400_000;

/// `2026-12-25-04-14-16-123`, in UTC.
fn format_time(time: u64) -> String {
    let (year, month, day) = date(time / DAY);
    let ms = time % DAY;
    let (hour, minute, second) = (ms / 3_600_000, ms / 60_000 % 60, ms / 1000 % 60);
    format!("{year:04}-{month:02}-{day:02}-{hour:02}-{minute:02}-{second:02}-{:03}", ms % 1000)
}

fn parse_time(text: &str) -> Option<u64> {
    if text.len() > 32 || !text.bytes().all(|b| b.is_ascii_digit() || b == b'-') {
        return None;
    }
    let parts: Vec<u64> = text.split('-').map(|part| part.parse().ok()).collect::<Option<_>>()?;
    let [year, month, day, hour, minute, second, ms] = parts[..] else { return None };
    // Only what `format_time` writes.
    let days = days(year, month, day).filter(|_| (1970..=9999).contains(&year))?;
    let time = days * DAY + hour.min(24) * 3_600_000 + minute.min(60) * 60_000 + second.min(60) * 1000 + ms.min(1000);
    (format_time(time) == text).then_some(time)
}

/// The day this many days after 1 January 1970.
fn date(days: u64) -> (u64, u64, u64) {
    // Years from March on, so that a leap day is a year's last.
    let days = days + 719_468;
    let (era, day) = (days / 146_097, days % 146_097);
    let year = (day - day / 1460 + day / 36_524 - day / 146_096) / 365;
    let day = day - (365 * year + year / 4 - year / 100);
    let month = (5 * day + 2) / 153;
    let day = day - (153 * month + 2) / 5 + 1;
    let month = if month < 10 { month + 3 } else { month - 9 };
    (era * 400 + year + u64::from(month <= 2), month, day)
}

fn days(year: u64, month: u64, day: u64) -> Option<u64> {
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) || !(1970..=9999).contains(&year) {
        return None;
    }
    let year = year - u64::from(month <= 2);
    let (era, year) = (year / 400, year % 400);
    let month = if month > 2 { month - 3 } else { month + 9 };
    let day = (153 * month + 2) / 5 + day - 1;
    (era * 146_097 + year * 365 + year / 4 - year / 100 + day).checked_sub(719_468)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_are_right() {
        assert_eq!(format_time(0), "1970-01-01-00-00-00-000");
        assert_eq!(format_time(951_782_400_000), "2000-02-29-00-00-00-000");
        assert_eq!(format_time(1_798_172_056_789), "2026-12-25-04-14-16-789");
        for day in 0..80_000 {
            let (year, month, of_month) = date(day);
            assert_eq!(days(year, month, of_month), Some(day));
            let time = day * DAY + day * 1_237 % DAY;
            assert_eq!(parse_time(&format_time(time)), Some(time));
        }
        for bad in
            ["", "2026-13-01-00-00-00-000", "2026-02-30-00-00-00-000", "2026-1-1-0-0-0-0", "2026-01-01-24-00-00-000"]
        {
            assert_eq!(parse_time(bad), None, "{bad}");
        }
    }

    #[test]
    fn names_fit_every_system() {
        let name = |name: &str| copy_name(name, "D:/x", Kind::Autosave, 0);
        assert_eq!(name("ตอน 1.v2.srt"), format!("ตอน 1.v2.{:08x}.1970-01-01-00-00-00-000.AUTOSAVE.ass", hash("D:/x")));
        assert!(name("a/b:c?.ass").starts_with("a_b_c_."));
        for device in ["con.ass", "COM1.x.ass", "", " "] {
            assert!(name(device).starts_with('_'), "{device}");
        }
        assert!(name(&"ก".repeat(300)).len() < 255);
        let original = copy_name("a.srt", "", Kind::Original, 5);
        assert!(original.ends_with(".ORIGINAL.srt"));
        assert!(copy_name("a.s/t", "", Kind::Original, 5).ends_with(".ORIGINAL.ass"));
        for file in [original, name("ตอน 1.v2.srt"), name("")] {
            assert_eq!(parse(&file).unwrap().2.file, file);
        }
    }
}
