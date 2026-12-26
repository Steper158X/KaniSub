//! The folder of recovery copies.
//!
//! A browser has none: a page may not write files, and what it can store is
//! the browser's to delete. There [`Folder::at_home`] is `None`.

use kanisub_core::recovery::Session;

use super::files::Place;
use crate::recovery::Copy;

#[cfg(not(target_arch = "wasm32"))]
mod here {
    use std::{
        fs,
        io::{self, ErrorKind},
        path::PathBuf,
        sync::{
            Arc, Mutex,
            atomic::{AtomicU32, Ordering},
        },
    };

    use kanisub_core::{
        Format, charset, original,
        recovery::{self, Kind},
    };

    use super::{super::files, Copy, Place, Session};

    /// Copies whose lines are counted for a list, and shown in it.
    const MOST_LISTED: usize = 60;

    /// The folder, held by this KaniSub under a name of its own. The lock on
    /// its file ends with the process, however that ends.
    #[derive(Debug, Clone)]
    pub struct Folder {
        path: PathBuf,
        owner: String,
        lock: Option<Arc<fs::File>>,
        /// The number of the last session written.
        last: Arc<Mutex<u64>>,
    }

    /// The session of a KaniSub that did not end properly. Nobody else can
    /// take it while this is there.
    #[derive(Debug)]
    pub struct Crashed {
        pub session: Session,
        owner: String,
        _lock: Option<fs::File>,
    }

    impl Folder {
        pub fn at_home() -> Option<Self> {
            let path = nsh_core::prelude::data_dir()?.join("recovery");
            Some(Folder { path, owner: String::new(), lock: None, last: Arc::default() })
        }

        pub fn claim(mut self, now: u64) -> io::Result<Self> {
            fs::create_dir_all(&self.path)?;
            // Each tab has one, and several may be made at the same moment.
            static COUNT: AtomicU32 = AtomicU32::new(0);
            self.owner = format!("{}-{now}-{}", std::process::id(), COUNT.fetch_add(1, Ordering::Relaxed));
            let lock = fs::File::create(self.lock_file(&self.owner))?;
            lock.try_lock()?;
            self.lock = Some(Arc::new(lock));
            Ok(self)
        }

        pub fn owner(&self) -> &str {
            &self.owner
        }

        fn lock_file(&self, owner: &str) -> PathBuf {
            self.path.join(format!("{owner}.lock"))
        }

        fn session_file(&self, owner: &str) -> PathBuf {
            self.path.join(format!("{owner}.session"))
        }

        pub fn write(&self, name: &str, bytes: &[u8]) -> io::Result<()> {
            files::write_whole(&self.path.join(name), bytes)
        }

        /// Copies a file byte for byte. There may be none yet.
        pub fn copy_in(&self, place: &Place, name: &str) -> io::Result<()> {
            match fs::read(place.path()) {
                Ok(bytes) => self.write(name, &bytes),
                Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
                Err(error) => Err(error),
            }
        }

        pub fn read(&self, name: &str) -> io::Result<Vec<u8>> {
            fs::read(self.path.join(name))
        }

        /// Writes the session unless a later one was written.
        pub fn write_session(&self, number: u64, session: &Session) -> io::Result<()> {
            let mut last = self.last.lock().unwrap_or_else(|e| e.into_inner());
            if number < *last {
                return Ok(());
            }
            *last = number;
            files::write_whole(&self.session_file(&self.owner), session.to_text().as_bytes())
        }

        pub fn leave(self) {
            // No session is written after this.
            *self.last.lock().unwrap_or_else(|e| e.into_inner()) = u64::MAX;
            self.remove(&self.owner);
            drop(self.lock);
            let _ = fs::remove_file(self.path.join(format!("{}.lock", self.owner)));
        }

        fn remove(&self, owner: &str) {
            for file in [self.session_file(owner), self.lock_file(owner)] {
                // Windows keeps an open one until it is closed.
                let _ = fs::remove_file(file);
            }
        }

        /// Names and sizes of all files in it.
        fn files(&self) -> Vec<(String, u64)> {
            let entries = fs::read_dir(&self.path).into_iter().flatten().flatten();
            let known = |entry: fs::DirEntry| {
                let size = entry.metadata().ok().filter(fs::Metadata::is_file)?.len();
                Some((entry.file_name().into_string().ok()?, size))
            };
            entries.filter_map(known).collect()
        }

        pub fn crashed(&self) -> Vec<Crashed> {
            let files = self.files();
            let owners = files.iter().filter_map(|(file, _)| file.strip_suffix(".session"));
            let mut crashed = Vec::new();
            for owner in owners.filter(|owner| *owner != self.owner) {
                let lock = fs::File::options().write(true).open(self.lock_file(owner)).ok();
                if lock.as_ref().is_some_and(|lock| lock.try_lock().is_err()) {
                    // It is running.
                    continue;
                }
                let text = fs::read(self.session_file(owner)).unwrap_or_default();
                let session = Session::parse(&String::from_utf8_lossy(&text));
                crashed.push(Crashed { session, owner: owner.to_owned(), _lock: lock });
            }
            crashed
        }

        pub fn last_copy(&self, crashed: &Crashed) -> Option<Copy> {
            let session = &crashed.session;
            let file = session.copy.clone()?;
            let scripts = recovery::list([file.as_str()]);
            let script = scripts.first()?;
            let name = if session.name.is_empty() { format!("{}.ass", script.name) } else { session.name.clone() };
            self.described(file, name, session.place.clone(), Kind::Autosave, script.versions[0].time)
        }

        /// Forgets those crashes, or those of the `chosen` copies and those
        /// without one.
        pub fn forget(&self, crashed: Vec<Crashed>, chosen: Option<&[String]>) {
            for Crashed { session, owner, _lock: lock } in crashed {
                if chosen.is_some_and(|chosen| session.copy.as_ref().is_some_and(|copy| !chosen.contains(copy))) {
                    continue;
                }
                // What it was writing when it ended is not whole.
                let process = owner.split('-').next().and_then(|id| id.parse().ok());
                if let Some((process, place)) = process.zip(Place::of(&session.place)) {
                    let _ = fs::remove_file(files::part_of(&files::real(place.path()), process));
                }
                drop(lock);
                self.remove(&owner);
            }
        }

        fn described(&self, file: String, name: String, origin: String, kind: Kind, time: u64) -> Option<Copy> {
            let bytes = self.read(&file).ok()?;
            let text = charset::decode(&bytes, charset::detect(&bytes)?.charset);
            let lines = Format::of(&file)?.read(&text.text).ok()?.document.len();
            Some(Copy { file, name, origin, kind, time: local(time), lines })
        }

        /// All copies, the newest first.
        pub fn copies(&self) -> Vec<Copy> {
            let files = self.files();
            let mut found: Vec<(u64, String, String, Kind)> = Vec::new();
            for script in recovery::list(files.iter().map(|(file, _)| file.as_str())) {
                for version in script.versions {
                    let extension = version.file.rsplit_once('.').map_or("ass", |(_, extension)| extension);
                    let name = format!("{}.{extension}", script.name);
                    found.push((version.time, version.file, name, version.kind));
                }
            }
            found.sort_by(|a, b| b.cmp(a));
            let described = |(time, file, name, kind)| self.described(file, name, String::new(), kind, time);
            found.into_iter().take(MOST_LISTED).filter_map(described).collect()
        }

        pub fn prune(&self, now: u64) {
            let mut files = self.files();
            // The original of a copy counts with it, and goes with it.
            let of_copy = |file: &str| file.strip_suffix(original::EXTENSION)?.strip_suffix('.').map(str::to_owned);
            let originals: Vec<(String, String, u64)> = files
                .iter()
                .filter_map(|(file, size)| Some((file.clone(), of_copy(file)?, *size)))
                .filter(|(_, copy, _)| copy.ends_with(".AUTOSAVE.ass"))
                .collect();
            for (_, copy, size) in &originals {
                if let Some((_, whole)) = files.iter_mut().find(|(file, _)| file == copy) {
                    *whole += size;
                }
            }
            let sessions = files.iter().filter(|(file, _)| file.ends_with(".session"));
            let needed: Vec<String> = sessions
                .filter_map(|(file, _)| Session::parse(&String::from_utf8_lossy(&self.read(file).ok()?)).copy)
                .collect();
            for file in recovery::outdated(&files, &needed, now) {
                let _ = fs::remove_file(self.path.join(file));
            }
            for (file, copy, _) in originals {
                if !self.path.join(copy).exists() {
                    let _ = fs::remove_file(self.path.join(file));
                }
            }
        }
    }

    /// The date and time of day where the user is.
    fn local(time: u64) -> String {
        jiff::Timestamp::from_millisecond(time as i64).map_or_else(
            |_| String::new(),
            |time| time.to_zoned_datetime(jiff::tz::TimeZone::system()).strftime("%Y-%m-%d %H:%M:%S").to_string(),
        )
    }
}

#[cfg(target_arch = "wasm32")]
mod here {
    use std::{convert::Infallible, io};

    use super::{Copy, Place, Session};

    #[derive(Debug, Clone)]
    pub struct Folder(Infallible);
    #[derive(Debug)]
    pub struct Crashed(#[allow(dead_code)] Infallible);

    impl Folder {
        pub fn at_home() -> Option<Self> {
            None
        }

        pub fn claim(self, _: u64) -> io::Result<Self> {
            match self.0 {}
        }

        pub fn owner(&self) -> &str {
            match self.0 {}
        }

        pub fn write(&self, _: &str, _: &[u8]) -> io::Result<()> {
            match self.0 {}
        }

        pub fn copy_in(&self, _: &Place, _: &str) -> io::Result<()> {
            match self.0 {}
        }

        pub fn read(&self, _: &str) -> io::Result<Vec<u8>> {
            match self.0 {}
        }

        pub fn write_session(&self, _: u64, _: &Session) -> io::Result<()> {
            match self.0 {}
        }

        pub fn leave(self) {
            match self.0 {}
        }

        pub fn crashed(&self) -> Vec<Crashed> {
            match self.0 {}
        }

        pub fn last_copy(&self, _: &Crashed) -> Option<Copy> {
            match self.0 {}
        }

        pub fn forget(&self, _: Vec<Crashed>, _: Option<&[String]>) {
            match self.0 {}
        }

        pub fn copies(&self) -> Vec<Copy> {
            match self.0 {}
        }

        pub fn prune(&self, _: u64) {
            match self.0 {}
        }
    }
}

pub use here::{Crashed, Folder};
