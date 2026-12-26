//! Copies data from one folder of KaniSub to another, each file only once:
//! docs/decisions/data-folder.md.

use std::{
    collections::BTreeSet,
    fs,
    io::{self, ErrorKind},
    path::Path,
};

use kanisub_core::{original, recovery};

/// The names of all that was copied, so that nothing comes back once it was
/// deleted here.
const LIST: &str = "carried-over.txt";
/// Caches only save time, and these are to cost none.
const MOST_CACHED: u64 = 64 * 1024 * 1024;

/// What to copy besides the recovery copies.
#[derive(Clone, Copy)]
pub struct What {
    /// Only where there are none yet.
    pub settings: bool,
    pub caches: bool,
}

/// Copies what is of use in `from` and never was copied to `to`. What is
/// there already stays, and `from` stays as it is.
pub fn carry_over(from: &Path, to: &Path, what: What) {
    if !from.is_dir() {
        return;
    }
    let list = to.join(LIST);
    let mut carried: BTreeSet<String> = match fs::read_to_string(&list) {
        Ok(text) => text.lines().map(str::to_owned).collect(),
        Err(error) if error.kind() == ErrorKind::NotFound => BTreeSet::new(),
        // Copying again could bring back what was deleted.
        Err(error) => return log::warn!("{}: {error}", list.display()),
    };
    let before = carried.len();
    let mut carry = |folder: &str, file: &str| {
        let name = format!("{folder}{file}");
        if carried.contains(&name) {
            return;
        }
        match copy(&from.join(&name), &to.join(&name)) {
            Ok(()) => _ = carried.insert(name),
            // At the next start again.
            Err(error) => log::warn!("{name} was not carried over: {error}"),
        }
    };

    if what.settings && !["storage.json", "storage.log"].iter().any(|file| to.join(file).exists()) {
        // The log first: a KaniSub that is open there may write all of it to
        // the other file, and then remove it.
        carry("", "storage.log");
        carry("", "storage.json");
    }
    let is_old = |file: &str| file.starts_with("settings-old") && file.ends_with(".json");
    for (file, _) in files(from).iter().filter(|(file, _)| what.settings && is_old(file)) {
        carry("", file);
    }

    let there = from.join("recovery");
    let all = files(&there);
    for (file, _) in all.iter().filter(|(file, _)| is_copy(file)) {
        carry("recovery/", file);
    }
    // Then what names them.
    for owner in all.iter().filter_map(|(file, _)| file.strip_suffix(".session")).filter(|owner| is_owner(owner)) {
        if !is_running(&there, owner) {
            carry("recovery/", &format!("{owner}.session"));
        }
    }

    let mut room = if what.caches { MOST_CACHED } else { 0 };
    for (folder, extension) in [("video-index/", "pictures"), ("audio-cache/", "peaks")] {
        for (file, size) in files(&from.join(folder)) {
            if is_cached(&file, extension) && size <= room {
                room -= size;
                carry(folder, &file);
            }
        }
    }

    if carried.len() > before {
        let text: String = carried.iter().flat_map(|name| [name, "\n"]).collect();
        if let Err(error) = fs::write(&list, text) {
            log::warn!("{}: {error}", list.display());
        }
    }
}

/// Copies a file so that it is there whole or not at all. One that is there
/// is newer, and none to copy is fine too.
fn copy(from: &Path, to: &Path) -> io::Result<()> {
    if to.exists() || !from.exists() {
        return Ok(());
    }
    let folder = to.parent().expect("a file is in a folder");
    fs::create_dir_all(folder)?;
    let part = folder.join(format!("carried-over.{}.part", std::process::id()));
    let done = fs::copy(from, &part).and_then(|_| fs::rename(&part, to));
    done.inspect_err(|_| _ = fs::remove_file(&part))
}

/// Names and sizes of the files in a folder, the newest first.
fn files(folder: &Path) -> Vec<(String, u64)> {
    let entries = fs::read_dir(folder).into_iter().flatten().flatten();
    let mut found: Vec<_> = entries
        .filter_map(|entry| {
            let about = entry.metadata().ok().filter(fs::Metadata::is_file)?;
            Some((about.modified().ok()?, entry.file_name().into_string().ok()?, about.len()))
        })
        .collect();
    found.sort_by(|a, b| b.cmp(a));
    found.into_iter().map(|(_, name, size)| (name, size)).collect()
}

fn is_copy(file: &str) -> bool {
    let copy = file.strip_suffix(original::EXTENSION).and_then(|file| file.strip_suffix('.')).unwrap_or(file);
    !recovery::list([copy]).is_empty()
}

/// A process and when it started.
fn is_owner(name: &str) -> bool {
    let is_number = |text: &str| !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
    name.split_once('-').is_some_and(|(process, time)| is_number(process) && is_number(time))
}

/// Its session is its own until it ends.
fn is_running(folder: &Path, owner: &str) -> bool {
    let lock = fs::File::open(folder.join(format!("{owner}.lock")));
    lock.is_ok_and(|lock| lock.try_lock().is_err())
}

fn is_cached(file: &str, extension: &str) -> bool {
    file.rsplit_once('.')
        .is_some_and(|(name, its)| its == extension && name.len() == 16 && name.bytes().all(|b| b.is_ascii_hexdigit()))
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    const COPY: &str = "ไม่มีชื่อ.4b990c1f.2026-12-26-02-33-20-880.AUTOSAVE.ass";
    const PEAKS: &str = "c1a2c633f37a9f1f.peaks";

    struct Folders(PathBuf, PathBuf, PathBuf);

    impl Folders {
        fn new(name: &str) -> Self {
            let all = std::env::temp_dir().join(format!("kanisub-test-before-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&all);
            let (from, to) = (all.join("theirs"), all.join("own"));
            for folder in ["recovery", "video-index", "audio-cache", "of-another"] {
                fs::create_dir_all(from.join(folder)).unwrap();
            }
            Folders(all, from, to)
        }

        fn write(&self, files: &[(&str, &str)]) {
            files.iter().for_each(|(name, text)| fs::write(self.1.join(name), text).unwrap());
        }

        fn carry(&self) {
            carry_over(&self.1, &self.2, What { settings: true, caches: true });
        }

        fn read(&self, name: &str) -> Option<String> {
            fs::read_to_string(self.2.join(name)).ok()
        }
    }

    impl Drop for Folders {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    /// Every file of a folder with what is in it and when it changed.
    fn all_of(folder: &Path) -> Vec<(PathBuf, Vec<u8>, std::time::SystemTime)> {
        let mut found = Vec::new();
        for entry in fs::read_dir(folder).unwrap().flatten() {
            match entry.path() {
                path if path.is_dir() => found.extend(all_of(&path)),
                path => {
                    found.push((path.clone(), fs::read(&path).unwrap(), entry.metadata().unwrap().modified().unwrap()))
                }
            }
        }
        found.sort();
        found
    }

    #[test]
    fn what_is_of_use_is_carried_and_nothing_changes_there() {
        let folders = Folders::new("ours");
        let (copy, original) = (format!("recovery/{COPY}"), format!("recovery/{COPY}.kanisub"));
        let peaks = format!("audio-cache/{PEAKS}");
        folders.write(&[
            ("storage.log", "[\"set\",\"settings_version\",\"1\"]\n"),
            ("settings-old.json", "{}"),
            (&copy, "script"),
            (&original, "original"),
            ("recovery/12-34.session", "session"),
            ("recovery/12-34.lock", ""),
            (&peaks, "wave"),
            ("video-index/459efe54a2b153a0.pictures", "index"),
            // It carried over once itself: that list is not one of ours.
            (LIST, "storage.log\nsettings-old.json\nrecovery/12-34.session\n"),
            ("notes.txt", "no part of it"),
            ("recovery/letter.ass", "no part of it"),
            ("recovery/work.session", "no part of it"),
            ("audio-cache/song.peaks", "no part of it"),
            ("of-another/storage.json", "no part of it"),
        ]);
        let before = all_of(&folders.1);
        folders.carry();
        assert_eq!(all_of(&folders.1), before);
        let mut names: Vec<_> = all_of(&folders.2)
            .iter()
            .map(|(path, ..)| path.strip_prefix(&folders.2).unwrap().to_str().unwrap().replace('\\', "/"))
            .collect();
        names.sort();
        let mut expected = vec![
            LIST,
            "storage.log",
            "settings-old.json",
            &copy,
            &original,
            "recovery/12-34.session",
            &peaks,
            "video-index/459efe54a2b153a0.pictures",
        ];
        expected.sort_unstable();
        assert_eq!(names, expected);
        assert_eq!(folders.read(&copy).as_deref(), Some("script"));
    }

    #[test]
    fn only_work_is_carried_when_no_more_is_wanted() {
        let folders = Folders::new("work");
        let (copy, peaks) = (format!("recovery/{COPY}"), format!("audio-cache/{PEAKS}"));
        folders.write(&[("storage.json", "{}"), ("settings-old.json", "{}"), (&copy, "script"), (&peaks, "wave")]);
        carry_over(&folders.1, &folders.2, What { settings: false, caches: false });
        assert_eq!(folders.read(LIST).as_deref(), Some(&*format!("{copy}\n")));
        assert_eq!(all_of(&folders.2).len(), 2);
    }

    #[test]
    fn what_is_newer_here_stays_and_what_was_deleted_does_not_come_back() {
        let folders = Folders::new("newer");
        let copy = format!("recovery/{COPY}");
        folders.write(&[
            ("storage.json", r#"{"settings_version":"1"}"#),
            (&copy, "old"),
            ("recovery/1-2.session", "old"),
        ]);
        fs::create_dir_all(folders.2.join("recovery")).unwrap();
        fs::write(folders.2.join("storage.log"), "new").unwrap();
        fs::write(folders.2.join(&copy), "new").unwrap();
        folders.carry();
        assert_eq!((folders.read("storage.log").as_deref(), folders.read("storage.json")), (Some("new"), None));
        assert_eq!(folders.read(&copy).as_deref(), Some("new"));
        assert!(folders.read("recovery/1-2.session").is_some());
        fs::remove_file(folders.2.join("recovery/1-2.session")).unwrap();
        fs::remove_file(folders.2.join(&copy)).unwrap();
        folders.carry();
        assert_eq!((folders.read(&copy), folders.read("recovery/1-2.session")), (None, None));
    }

    /// As for everybody who starts with 0.1.0.
    #[test]
    fn without_an_old_folder_nothing_is_made() {
        let folders = Folders::new("none");
        fs::remove_dir_all(&folders.1).unwrap();
        folders.carry();
        assert!(!folders.1.exists() && !folders.2.exists());
        fs::create_dir_all(&folders.2).unwrap();
        fs::write(folders.2.join("storage.json"), "new").unwrap();
        folders.carry();
        assert_eq!(all_of(&folders.2).len(), 1);
        assert_eq!(folders.read("storage.json").as_deref(), Some("new"));
    }

    /// The first start may be while the old KaniSub is still open.
    #[test]
    fn the_session_of_a_running_one_waits_until_it_ends() {
        let folders = Folders::new("running");
        let copy = format!("recovery/{COPY}");
        folders.write(&[(&copy, "script"), ("recovery/1-2.session", "session"), ("recovery/1-2.lock", "")]);
        let lock = fs::File::options().write(true).open(folders.1.join("recovery/1-2.lock")).unwrap();
        lock.try_lock().unwrap();
        folders.carry();
        assert_eq!((folders.read(&copy).as_deref(), folders.read("recovery/1-2.session")), (Some("script"), None));
        drop(lock);
        folders.carry();
        assert_eq!(folders.read("recovery/1-2.session").as_deref(), Some("session"));
    }
}
