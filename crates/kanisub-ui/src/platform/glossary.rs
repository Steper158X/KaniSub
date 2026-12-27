//! Where the glossary of a series is: a file beside the script, that several
//! windows may have open at once. How a script finds it, and why, is in
//! docs/decisions/glossary.md.

use std::sync::Arc;

use kanisub_core::glossary::{Glossary, table::Sheet};

/// A glossary as its file had it.
#[derive(Clone)]
pub struct Shelved {
    pub home: Home,
    pub glossary: Arc<Glossary>,
    /// Tells this state of the file from others.
    pub stamp: Stamp,
    /// So many entries could not be read. A copy of the file is kept.
    pub lost: usize,
    /// The same with what could not be written into the file the last time.
    pub mine: Option<Arc<Glossary>>,
}

/// What came of looking for the glossary of a script.
#[derive(Clone, Default)]
pub struct Search {
    pub found: Option<Shelved>,
    /// The name of a file that should be one and is not.
    pub damaged: Option<String>,
}

/// What is known of a script to find its glossary by.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct About {
    /// Where it is, or where the video is that it came out of. A script that
    /// was never saved has none.
    pub place: Option<super::files::Place>,
    pub name: String,
    /// It came out of a recovery copy.
    pub is_restored: bool,
    /// The file the user chose for the series.
    pub chosen: Option<String>,
}

#[cfg(not(target_arch = "wasm32"))]
mod here {
    /// It is in a file already.
    pub fn is_in_a_file(_: &Glossary, _: super::Sheet) {}

    pub fn is_only_here() -> bool {
        false
    }

    use std::{
        collections::HashSet,
        ffi::OsStr,
        fs, io,
        path::{Path, PathBuf},
        sync::{Arc, Mutex, PoisonError},
        time::SystemTime,
    };

    use kanisub_core::glossary::{
        Glossary,
        file::{self, ENDING, LARGEST},
        merge::merge,
        naming,
    };

    use super::{About, Search, Shelved};
    use crate::platform::files::write_whole;

    /// When a file was written, and how large it is; `None` when there is
    /// none.
    pub type Stamp = Option<(SystemTime, u64)>;

    /// How many are kept in the folder of the app.
    const MOST: usize = 50;

    #[derive(Debug, Clone, PartialEq)]
    pub struct Home {
        path: PathBuf,
        /// It is in the folder of the app and not beside a script.
        pub is_inside: bool,
    }

    impl Home {
        /// Only in memory, where the app has no folder of its own.
        pub fn nowhere() -> Self {
            Home { path: PathBuf::new(), is_inside: true }
        }

        /// Each series has its own.
        pub fn is_for_all(&self) -> bool {
            false
        }

        /// What the series is called.
        pub fn name(&self) -> String {
            let name = self.path.file_name().unwrap_or_default().to_string_lossy();
            name.strip_suffix(ENDING).unwrap_or(&name).to_owned()
        }

        /// Where it is, for the user to read.
        pub fn shown(&self) -> String {
            self.path.display().to_string()
        }

        pub fn key(&self) -> Option<String> {
            self.path.to_str().map(str::to_owned)
        }
    }

    /// The folder of the app for glossaries that cannot be beside a script.
    /// Only the thread of the interface knows where it is.
    #[derive(Debug, Clone)]
    pub struct Inside(Option<PathBuf>);

    pub fn inside() -> Inside {
        Inside(nsh_core::prelude::data_dir().map(|folder| folder.join("glossaries")))
    }

    fn is_glossary(path: &Path) -> bool {
        path.file_name().is_some_and(|name| name.to_string_lossy().to_lowercase().ends_with(ENDING))
    }

    fn name_of(path: &Path) -> String {
        path.file_name().unwrap_or_default().to_string_lossy().into_owned()
    }

    fn files_in(folder: &Path) -> Vec<PathBuf> {
        let mut files: Vec<PathBuf> =
            fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.path()).collect();
        files.sort();
        files
    }

    pub(super) fn stamp_of(path: &Path) -> Stamp {
        let file = fs::metadata(path).ok()?;
        Some((file.modified().ok()?, file.len()))
    }

    enum Unread {
        NotOne,
        Failed(io::Error),
    }

    fn read(path: &Path) -> Result<(Glossary, usize, Stamp), Unread> {
        let stamp = stamp_of(path);
        if stamp.is_some_and(|(_, length)| length > LARGEST) {
            return Err(Unread::NotOne);
        }
        let bytes = fs::read(path).map_err(Unread::Failed)?;
        // An editor may have saved it in another charset: what is no UTF-8
        // cannot be read, though the entry around it can.
        let is_broken = |row: &&[u8]| std::str::from_utf8(row).is_err();
        let broken = bytes.split(|byte| *byte == b'\n').filter(is_broken).count();
        let read = file::read(&String::from_utf8_lossy(&bytes)).map_err(|_| Unread::NotOne)?;
        Ok((read.glossary, read.lost + broken, stamp))
    }

    /// Where what could not be written into a glossary is kept: as the file was
    /// before, and as it would be.
    type Aside = [PathBuf; 2];

    /// Those that this KaniSub knows of: what is in them is in its glossary.
    static TAKEN: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

    fn taken<T>(of: impl FnOnce(&mut Vec<PathBuf>) -> T) -> T {
        of(&mut TAKEN.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// What is in there, on top of `theirs`.
    fn with_aside([base, mine]: &Aside, theirs: &Glossary) -> Option<Glossary> {
        let (mine, ..) = read(mine).ok()?;
        let base = read(base).map(|(base, ..)| base).unwrap_or_default();
        Some(merge(&base, &mine, theirs))
    }

    impl Inside {
        fn aside(&self, path: &Path) -> Option<Aside> {
            let folder = self.0.as_ref().filter(|folder| !path.starts_with(folder))?.join("unwritten");
            let sum = kanisub_core::glossary::sum(&path.to_string_lossy().to_lowercase());
            Some(["before", "after"].map(|part| folder.join(format!("{sum}.{part}{ENDING}"))))
        }

        /// The file cannot be written: what was changed waits here until it can,
        /// even if that is another day.
        fn set_aside(&self, path: &Path, base: &Glossary, mine: &Glossary) -> io::Result<()> {
            let Some(aside) = self.aside(path) else { return Ok(()) };
            // Another window may have put something there.
            let is_known = taken(|taken| taken.contains(&aside[1]));
            let both = if is_known { None } else { with_aside(&aside, mine) };
            if let Some(folder) = aside[0].parent() {
                fs::create_dir_all(folder)?;
            }
            write_whole(&aside[0], file::write(base).as_bytes())?;
            write_whole(&aside[1], file::write(both.as_ref().unwrap_or(mine)).as_bytes())?;
            // What another put there is in no glossary of this one.
            if !is_known && both.is_none() {
                taken(|taken| taken.push(aside[1].clone()));
            }
            Ok(())
        }

        fn shelved(&self, path: PathBuf) -> Result<Shelved, Unread> {
            let (glossary, lost, stamp) = read(&path)?;
            if lost > 0 {
                self.keep_copy(&path);
            }
            let is_inside = self.0.as_ref().is_some_and(|folder| path.starts_with(folder));
            let mine = self.aside(&path).and_then(|aside| {
                let mine = with_aside(&aside, &glossary)?;
                taken(|taken| {
                    if !taken.contains(&aside[1]) {
                        taken.push(aside[1].clone());
                    }
                });
                Some(Arc::new(mine))
            });
            Ok(Shelved { home: Home { path, is_inside }, glossary: Arc::new(glossary), stamp, lost, mine })
        }

        /// A damaged file is written again without what was not understood:
        /// all of it stays here.
        fn keep_copy(&self, path: &Path) {
            let Some(folder) = self.0.as_ref().map(|folder| folder.join("damaged")) else { return };
            let done = fs::create_dir_all(&folder).and_then(|()| fs::read(path)).and_then(|bytes| {
                // Not over another one with this name, and no second time.
                let name = name_of(path);
                let series = name.strip_suffix(ENDING).unwrap_or(&name);
                let more = (2..).map(|number| folder.join(naming::file_name(&format!("{series} {number}"))));
                let mut places = std::iter::once(folder.join(&name)).chain(more);
                let place = places.find(|place| fs::read(place).map_or(true, |there| there == bytes));
                place.map_or(Ok(()), |place| fs::write(place, &bytes))
            });
            if let Err(error) = done {
                log::warn!("no copy of a damaged glossary could be kept: {error}");
            }
            prune(&folder);
        }

        /// The glossary of a script. The order is that of the decision.
        pub fn find(&self, about: &About) -> Search {
            let mut search = Search::default();
            let mut take = |path: PathBuf| match self.shelved(path.clone()) {
                Ok(shelved) => {
                    search.found = Some(shelved);
                    true
                }
                Err(Unread::NotOne) => {
                    search.damaged = Some(name_of(&path));
                    false
                }
                Err(Unread::Failed(error)) => {
                    if error.kind() != io::ErrorKind::NotFound {
                        log::warn!("a glossary could not be read: {error}");
                    }
                    false
                }
            };
            // One that is gone, or on a drive that is not there, holds up
            // nothing.
            if about.chosen.as_ref().is_some_and(|chosen| take(chosen.into())) {
                return search;
            }
            let paths = match &about.place {
                Some(place) => beside(place.path()),
                None if about.is_restored => {
                    let mut kept: Vec<_> = self.0.iter().flat_map(|folder| files_in(folder)).collect();
                    kept.retain(|path| is_glossary(path) && name_of(path).starts_with(UNSAVED));
                    kept.sort_by_key(|path| std::cmp::Reverse(stamp_of(path)));
                    kept
                }
                None => Vec::new(),
            };
            let _ = paths.into_iter().any(&mut take);
            search
        }

        /// A new one, not written yet: beside the script if its folder can be
        /// written to.
        pub fn found(&self, about: &About) -> Option<Home> {
            let Some(place) = &about.place else {
                let path = free(&self.0.clone()?, &format!("{UNSAVED}{}", std::process::id()));
                return Some(Home { path, is_inside: true });
            };
            let folder = place.path().parent()?;
            let mut series = naming::series(&about.name);
            if series.is_empty() {
                series = naming::series(&name_of(folder));
            }
            if series.is_empty() {
                series = name_of(folder);
            }
            let path = free(folder, &series);
            if can_write(folder) {
                return Some(Home { path, is_inside: false });
            }
            Some(Home { path: free(&self.0.clone()?, &series), is_inside: true })
        }

        /// A glossary the user chose. `Err` has its name.
        pub fn open(&self, path: &Path) -> Result<Shelved, String> {
            self.shelved(path.to_owned()).map_err(|_| name_of(path))
        }

        /// Where what programs propose for the glossary of a series waits.
        pub fn offers(&self, series: &str) -> Option<Home> {
            let sum = kanisub_core::glossary::sum(series);
            let path = self.0.as_ref()?.join("offers").join(format!("{sum}{ENDING}"));
            Some(Home { path, is_inside: true })
        }

        pub fn read(&self, home: &Home) -> Option<Shelved> {
            self.shelved(home.path.clone()).ok()
        }

        /// Writes what became of `base` here, together with what others wrote
        /// meanwhile, and gives back both. What cannot be written is kept until
        /// it can.
        pub fn write(&self, home: &Home, base: &Glossary, mine: &Glossary) -> io::Result<(Arc<Glossary>, Stamp)> {
            let done = self.write_now(home, base, mine);
            if done.is_err()
                && let Err(error) = self.set_aside(&home.path, base, mine)
            {
                log::warn!("nor can a glossary be kept until it can be written: {error}");
            }
            done
        }

        fn write_now(&self, home: &Home, base: &Glossary, mine: &Glossary) -> io::Result<(Arc<Glossary>, Stamp)> {
            if home.path.as_os_str().is_empty() {
                return Ok((Arc::new(merge(base, mine, base)), None));
            }
            let _held = self.hold(home);
            let theirs = match read(&home.path) {
                Ok((theirs, lost, _)) => {
                    if lost > 0 {
                        self.keep_copy(&home.path);
                    }
                    Some(theirs)
                }
                Err(Unread::Failed(error)) if error.kind() == io::ErrorKind::NotFound => None,
                Err(Unread::Failed(error)) => return Err(error),
                // Somebody else's by now, or broken: nothing of it is lost.
                Err(Unread::NotOne) => {
                    return Err(io::Error::new(io::ErrorKind::InvalidData, "the file is no glossary any more"));
                }
            };
            let aside = self.aside(&home.path).filter(|aside| aside[1].exists());
            let unknown = aside.as_ref().filter(|aside| taken(|taken| !taken.contains(&aside[1])));
            // One that is gone is written again whole.
            let merged = theirs.as_ref().map_or_else(|| mine.clone(), |theirs| merge(base, mine, theirs));
            let merged = unknown.and_then(|aside| with_aside(aside, &merged)).unwrap_or(merged);
            if theirs.as_ref() != Some(&merged) {
                if let Some(folder) = home.path.parent().filter(|_| home.is_inside) {
                    fs::create_dir_all(folder)?;
                }
                write_whole(&home.path, file::write(&merged).as_bytes())?;
                if let Some(folder) = home.path.parent().filter(|_| home.is_inside) {
                    prune(folder);
                }
            }
            for file in aside.iter().flatten().rev() {
                let _ = fs::remove_file(file);
            }
            Ok((Arc::new(merged), stamp_of(&home.path)))
        }

        /// Until it is dropped no other KaniSub here writes that glossary.
        /// The lock is in the folder of the app: beside the script it would
        /// be one more file to wonder about.
        fn hold(&self, home: &Home) -> Option<fs::File> {
            let folder = self.0.as_ref()?.join("locks");
            fs::create_dir_all(&folder).ok()?;
            let path = fs::canonicalize(&home.path).unwrap_or_else(|_| home.path.clone());
            let name = kanisub_core::glossary::sum(&path.to_string_lossy().to_lowercase());
            let file = fs::File::create(folder.join(&name[..2])).ok()?;
            file.lock().ok()?;
            Some(file)
        }

        /// The app's own copy goes when it was moved beside the script.
        pub fn remove(&self, home: &Home) {
            if home.is_inside
                && let Err(error) = fs::remove_file(&home.path)
                && error.kind() != io::ErrorKind::NotFound
            {
                log::warn!("a glossary could not be removed: {error}");
            }
        }
    }

    const UNSAVED: &str = "Unsaved ";

    pub fn stamp(home: &Home) -> Stamp {
        stamp_of(&home.path)
    }

    /// `name` in `folder`, or the first name after it that is free.
    fn free(folder: &Path, name: &str) -> PathBuf {
        let of = |name: &str| folder.join(naming::file_name(name));
        let more = (2..1000).map(|number| of(&format!("{name} {number}")));
        std::iter::once(of(name)).chain(more).find(|path| !path.exists()).unwrap_or_else(|| of(name))
    }

    fn can_write(folder: &Path) -> bool {
        let probe = folder.join(format!(".{}.kanisub-part", std::process::id()));
        let is_possible = fs::File::create(&probe).is_ok();
        let _ = fs::remove_file(probe);
        is_possible
    }

    /// The glossaries that may be the one of the script at `place`, the best
    /// one first.
    fn beside(place: &Path) -> Vec<PathBuf> {
        let name = name_of(place);
        let Some(folder) = place.parent() else { return Vec::new() };
        let files = files_in(folder);
        let (own, others): (Vec<_>, Vec<_>) = files.into_iter().partition(|path| is_glossary(path));
        let fitting = |all: &[PathBuf], names: &[&str]| {
            let fits = |path: &PathBuf| names.iter().filter_map(|name| naming::fits(&name_of(path), name)).max();
            let mut fitting: Vec<(usize, PathBuf)> =
                all.iter().filter_map(|path| Some((fits(path)?, path.clone()))).collect();
            fitting.sort_by_key(|(length, _)| std::cmp::Reverse(*length));
            fitting.into_iter().map(|(_, path)| path).collect::<Vec<_>>()
        };
        let mut found = fitting(&own, &[&name]);
        if let ([only], true) = (&own[..], found.is_empty()) {
            let is_script = |path: &&PathBuf| {
                let extension = path.extension().and_then(OsStr::to_str).unwrap_or_default().to_lowercase();
                ["ass", "ssa", "srt"].contains(&&*extension) && path.as_path() != place
            };
            let glossary = name_of(only);
            if !others.iter().filter(is_script).any(|path| naming::fits(&glossary, &name_of(path)).is_some()) {
                found.push(only.clone());
            }
        }
        let own_folder = name_of(folder);
        for above in folder.ancestors().skip(1).take(2) {
            let mut there = files_in(above);
            there.retain(|path| is_glossary(path));
            found.extend(fitting(&there, &[&name, &own_folder]));
        }
        let mut seen = HashSet::new();
        found.retain(|path| seen.insert(path.clone()));
        found
    }

    /// The oldest of the app's own go first.
    fn prune(folder: &Path) {
        let mut files: Vec<_> = files_in(folder).into_iter().filter(|path| is_glossary(path)).collect();
        files.sort_by_key(|path| stamp_of(path));
        for file in files.iter().take(files.len().saturating_sub(MOST)) {
            let _ = fs::remove_file(file);
        }
    }

    #[cfg(test)]
    mod tests {
        use kanisub_core::glossary::Word;

        use super::*;
        use crate::platform::files::Place;

        struct Folder(PathBuf);

        impl Folder {
            fn new(name: &str) -> Self {
                let path = std::env::temp_dir().join(format!("kanisub-test-glossary-{name}-{}", std::process::id()));
                let _ = fs::remove_dir_all(&path);
                fs::create_dir_all(&path).unwrap();
                Folder(path)
            }

            fn with(&self, files: &[&str]) {
                for file in files {
                    let path = self.0.join(file);
                    fs::create_dir_all(path.parent().unwrap()).unwrap();
                    fs::write(path, if file.ends_with(ENDING) { file::write(&one(file)) } else { String::new() })
                        .unwrap();
                }
            }

            fn inside(&self) -> Inside {
                Inside(Some(self.0.join("data")))
            }

            fn about(&self, script: &str) -> About {
                let place = Place::of(self.0.join(script).to_str().unwrap());
                About { place, name: name_of(Path::new(script)), ..About::default() }
            }

            /// Which glossary a script finds, by its path from here.
            fn found(&self, script: &str) -> Option<String> {
                let found = self.inside().find(&self.about(script)).found?;
                let path = found.home.path.strip_prefix(&self.0).unwrap();
                Some(path.to_string_lossy().replace('\\', "/").trim_end_matches(ENDING).to_owned())
            }
        }

        impl Drop for Folder {
            fn drop(&mut self) {
                let _ = fs::remove_dir_all(&self.0);
            }
        }

        fn one(name: &str) -> Glossary {
            let word = Word { spellings: vec![name.to_owned()], ..Word::default() };
            Glossary { words: vec![word], ..Glossary::default() }
        }

        #[test]
        fn the_next_episode_finds_it() {
            let folder = Folder::new("next");
            folder.with(&[
                "a/Frieren.glossary.kanisub",
                "a/Other.glossary.kanisub",
                "a/03.ass",
                "b/Whatever.glossary.kanisub",
                "c/Frieren.glossary.kanisub",
                "c/Frieren - 01.ass",
                "Kaiju No. 8.glossary.kanisub",
                "Kaiju No. 8/Season 1/01/x.ass",
            ]);
            let found = |script: &str| folder.found(script);
            assert_eq!(found("a/[Group] Frieren - 04 [1080p].ass").as_deref(), Some("a/Frieren"));
            assert_eq!(found("a/Frieren.S01E05.th.ass").as_deref(), Some("a/Frieren"));
            assert_eq!(found("a/03.ass"), None, "one of two, and nobody knows which");
            assert_eq!(found("b/03.ass").as_deref(), Some("b/Whatever"));
            assert_eq!(found("c/Mushishi - 01.ass"), None, "that of another series");
            assert_eq!(found("Kaiju No. 8/Season 1/01.ass"), None);
            assert_eq!(found("Kaiju No. 8/01.ass").as_deref(), Some("Kaiju No. 8"));
        }

        #[test]
        fn what_the_user_chose_comes_first() {
            let folder = Folder::new("chosen");
            folder.with(&["Frieren.glossary.kanisub", "far/Mine.glossary.kanisub"]);
            let mut about = folder.about("Frieren - 01.ass");
            about.chosen = Some(folder.0.join("far/Mine.glossary.kanisub").to_str().unwrap().to_owned());
            assert_eq!(folder.inside().find(&about).found.unwrap().home.name(), "Mine");
            about.chosen = Some(folder.0.join("gone.glossary.kanisub").to_str().unwrap().to_owned());
            assert_eq!(folder.inside().find(&about).found.unwrap().home.name(), "Frieren");
        }

        #[test]
        fn a_new_one_is_named_after_the_series_and_replaces_nothing() {
            let folder = Folder::new("named");
            folder.with(&["Frieren/03.ass", "x/Frieren - 03.ass"]);
            let name = |script: &str| folder.inside().found(&folder.about(script)).unwrap().name();
            assert_eq!(name("Frieren/03.ass"), "Frieren");
            assert_eq!(name("x/Frieren - 03.ass"), "Frieren");
            fs::write(folder.0.join("x/Frieren.glossary.kanisub"), "something else").unwrap();
            assert_eq!(name("x/Frieren - 03.ass"), "Frieren 2");
            let search = folder.inside().find(&folder.about("x/Frieren - 03.ass"));
            assert_eq!(search.damaged.as_deref(), Some("Frieren.glossary.kanisub"));
            let unsaved = folder.inside().found(&About::default()).unwrap();
            assert!(unsaved.is_inside);
        }

        #[test]
        fn two_that_write_lose_nothing() {
            let folder = Folder::new("two");
            let inside = folder.inside();
            let home = inside.found(&folder.about("Frieren - 03.ass")).unwrap();
            let empty = Glossary::default();
            let (base, _) = inside.write(&home, &empty, &one("first")).unwrap();
            let and = |word: &str| {
                let mut more = Glossary::clone(&base);
                more.words.extend(one(word).words);
                more
            };
            let threads: Vec<_> = (0..8)
                .map(|number| {
                    let (inside, home, base) = (inside.clone(), home.clone(), base.clone());
                    let mine = and(&format!("word {number}"));
                    std::thread::spawn(move || inside.write(&home, &base, &mine).unwrap())
                })
                .collect();
            for thread in threads {
                thread.join().unwrap();
            }
            assert_eq!(inside.read(&home).unwrap().glossary.words.len(), 9);
        }

        #[test]
        fn what_two_windows_could_not_write_is_there_the_next_time() {
            let folder = Folder::new("unwritten");
            folder.with(&["Frieren.glossary.kanisub"]);
            let path = folder.0.join("Frieren.glossary.kanisub");
            let (inside, about) = (folder.inside(), folder.about("Frieren - 03.ass"));
            let found = inside.find(&about).found.unwrap();
            let base = found.glossary.clone();
            let and = |word: &str| {
                let mut more = Glossary::clone(&base);
                more.words.extend(one(word).words);
                more
            };
            let read_only = |on: bool| {
                let mut rights = fs::metadata(&path).unwrap().permissions();
                rights.set_readonly(on);
                fs::set_permissions(&path, rights).unwrap();
            };
            read_only(true);
            for (word, is_other) in [("Moon", true), ("Sun", true), ("Sun", false)] {
                // Another window knows nothing of what the first put there.
                if is_other {
                    taken(Vec::clear);
                }
                assert!(inside.write(&found.home, &base, &and(word)).is_err());
            }
            read_only(false);
            let again = inside.find(&about).found.unwrap();
            let mine = again.mine.unwrap();
            assert!(["Moon", "Sun"].iter().all(|word| mine.word(word).is_some()), "{mine:?}");
            // One that did not read it does not write over it either.
            taken(Vec::clear);
            let (written, _) = inside.write(&found.home, &base, &and("Star")).unwrap();
            assert!(["Moon", "Sun", "Star"].iter().all(|word| written.word(word).is_some()), "{written:?}");
            assert!(inside.find(&about).found.unwrap().mine.is_none());
        }

        #[test]
        fn a_damaged_one_is_copied_before_anything_is_written() {
            let folder = Folder::new("damaged");
            folder.with(&["Frieren.glossary.kanisub"]);
            let path = folder.0.join("Frieren.glossary.kanisub");
            let text = fs::read_to_string(&path).unwrap().replace("\"words\": [", "\"words\": [\n  7,");
            fs::write(&path, &text).unwrap();
            let found = folder.inside().find(&folder.about("Frieren - 03.ass")).found.unwrap();
            assert_eq!((found.lost, found.glossary.words.len()), (1, 1), "{text}");
            let copy = folder.0.join("data/glossaries/damaged/Frieren.glossary.kanisub");
            let copy = if copy.exists() { copy } else { folder.0.join("data/damaged/Frieren.glossary.kanisub") };
            assert_eq!(fs::read_to_string(copy).unwrap(), text);
            // One that became something else is not written over.
            fs::write(&path, "a letter").unwrap();
            assert!(folder.inside().write(&found.home, &found.glossary, &one("new")).is_err());
            assert_eq!(fs::read_to_string(&path).unwrap(), "a letter");
        }

        /// An editor that saves in the charset of Windows makes other bytes of
        /// every Thai letter.
        #[test]
        fn one_in_another_charset_is_damaged() {
            let folder = Folder::new("charset");
            let path = folder.0.join("Frieren.glossary.kanisub");
            let mut bytes = file::write(&one("Moon")).into_bytes();
            let at = bytes.windows(4).position(|part| part == b"Moon").unwrap();
            bytes[at] = 0xA1;
            fs::write(&path, &bytes).unwrap();
            let found = folder.inside().find(&folder.about("Frieren - 03.ass")).found.unwrap();
            assert_eq!(found.lost, 1);
            let copy = folder.0.join("data/damaged/Frieren.glossary.kanisub");
            assert_eq!(fs::read(&copy).unwrap(), bytes);
            // The copy stays when another file of the same name is damaged.
            bytes[at + 1] = 0xA2;
            fs::write(&path, &bytes).unwrap();
            folder.inside().find(&folder.about("Frieren - 03.ass"));
            folder.inside().find(&folder.about("Frieren - 03.ass"));
            assert_ne!(fs::read(&copy).unwrap(), bytes);
            assert_eq!(files_in(&folder.0.join("data/damaged")).len(), 2);
        }

        #[test]
        fn one_that_was_damaged_meanwhile_is_copied_before_it_is_written_over() {
            let folder = Folder::new("meanwhile");
            folder.with(&["Frieren.glossary.kanisub"]);
            let path = folder.0.join("Frieren.glossary.kanisub");
            let found = folder.inside().find(&folder.about("Frieren - 03.ass")).found.unwrap();
            let text = fs::read_to_string(&path).unwrap().replace("\"words\": [", "\"words\": [\n  7,");
            fs::write(&path, &text).unwrap();
            let mut mine = Glossary::clone(&found.glossary);
            mine.words.extend(one("Moon").words);
            folder.inside().write(&found.home, &found.glossary, &mine).unwrap();
            assert_eq!(fs::read_to_string(folder.0.join("data/damaged/Frieren.glossary.kanisub")).unwrap(), text);
        }
    }
}

/// The glossary of a page. There is one for all scripts that are opened in it,
/// and it is gone with the page unless the user takes it out.
#[cfg(any(target_arch = "wasm32", test))]
#[derive(Default)]
struct Page {
    now: Arc<Glossary>,
    /// What the user has in files of their own.
    taken: Glossary,
}

#[cfg(any(target_arch = "wasm32", test))]
impl Page {
    fn write(&mut self, base: &Glossary, mine: &Glossary) -> Arc<Glossary> {
        self.now = Arc::new(kanisub_core::glossary::merge::merge(base, mine, &self.now));
        self.now.clone()
    }

    fn take(&mut self, of: &Glossary, sheet: Sheet) {
        match sheet {
            Sheet::Words => self.taken.words = of.words.clone(),
            Sheet::Characters => self.taken.characters = of.characters.clone(),
        }
    }

    /// Entries that were deleted are no loss.
    fn is_only_here(&self) -> bool {
        let (now, taken) = (&self.now, &self.taken);
        now.words.iter().any(|word| !taken.words.contains(word))
            || now.characters.iter().any(|character| !taken.characters.contains(character))
    }
}

#[cfg(target_arch = "wasm32")]
mod here {
    use std::{cell::RefCell, io, path::Path, sync::Arc};

    use kanisub_core::glossary::Glossary;

    use super::{About, Page, Search, Sheet, Shelved};

    thread_local! {
        static PAGE: RefCell<Page> = RefCell::default();
    }

    /// The user has this table of `glossary` in a file now.
    pub fn is_in_a_file(glossary: &Glossary, sheet: Sheet) {
        PAGE.with_borrow_mut(|page| page.take(glossary, sheet));
    }

    /// Whether something of it is gone when the program ends.
    pub fn is_only_here() -> bool {
        PAGE.with_borrow(Page::is_only_here)
    }

    pub type Stamp = Option<()>;

    /// A page keeps it in its own memory.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Home {
        pub is_inside: bool,
    }

    impl Home {
        pub fn nowhere() -> Self {
            Home { is_inside: true }
        }

        /// All scripts have the same.
        pub fn is_for_all(&self) -> bool {
            true
        }

        pub fn name(&self) -> String {
            String::new()
        }

        pub fn shown(&self) -> String {
            String::new()
        }

        pub fn key(&self) -> Option<String> {
            Some("page".to_owned())
        }
    }

    #[derive(Debug, Clone)]
    pub struct Inside;

    pub fn inside() -> Inside {
        Inside
    }

    pub fn stamp(_: &Home) -> Stamp {
        None
    }

    impl Inside {
        pub fn find(&self, _: &About) -> Search {
            let glossary = PAGE.with_borrow(|page| page.now.clone());
            let there = Shelved { home: Home::nowhere(), glossary, stamp: None, lost: 0, mine: None };
            Search { found: Some(there).filter(|there| !there.glossary.is_empty()), damaged: None }
        }

        pub fn found(&self, _: &About) -> Option<Home> {
            Some(Home { is_inside: true })
        }

        pub fn open(&self, _: &Path) -> Result<Shelved, String> {
            Err(String::new())
        }

        pub fn offers(&self, _: &str) -> Option<Home> {
            None
        }

        pub fn read(&self, _: &Home) -> Option<Shelved> {
            None
        }

        pub fn write(&self, _: &Home, base: &Glossary, mine: &Glossary) -> io::Result<(Arc<Glossary>, Stamp)> {
            Ok((PAGE.with_borrow_mut(|page| page.write(base, mine)), None))
        }

        pub fn remove(&self, _: &Home) {}
    }
}

pub use here::{Home, Inside, Stamp, inside, is_in_a_file, is_only_here, stamp};

#[cfg(test)]
mod page_tests {
    use kanisub_core::glossary::{Character, Glossary, Word};

    use super::{Page, Sheet};

    #[test]
    fn a_page_keeps_one_glossary_and_knows_what_is_in_no_file() {
        let word = |term: &str| Word { spellings: vec![term.to_owned()], ..Word::default() };
        let (empty, mut page) = (Glossary::default(), Page::default());
        assert!(!page.is_only_here());

        let first = Glossary { words: vec![word("captain")], ..Glossary::default() };
        let now = page.write(&empty, &first);
        assert!(page.is_only_here());
        page.take(&now, Sheet::Words);
        assert!(!page.is_only_here());

        // Another script brings a character: the word stays.
        let ann = Character { names: vec!["Ann".to_owned()], ..Character::default() };
        let second = Glossary { characters: vec![ann], ..Glossary::default() };
        let now = page.write(&empty, &second);
        assert_eq!((now.words.len(), now.characters.len()), (1, 1));
        assert!(page.is_only_here());
        page.take(&now, Sheet::Words);
        assert!(page.is_only_here());
        page.take(&now, Sheet::Characters);
        assert!(!page.is_only_here());

        // A change is in no file, a word that was deleted needs none.
        let changed = Glossary { words: vec![word("skipper")], ..Glossary::clone(&now) };
        let now = page.write(&now, &changed);
        assert!(page.is_only_here());
        page.take(&now, Sheet::Words);
        page.write(&now, &Glossary::default());
        assert!(!page.is_only_here());
    }
}
