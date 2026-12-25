//! Asking the user for a file, reading it, and putting one where they say.
//!
//! In a browser files have no place: one is picked again each time, saving
//! is a download, and there are no recent files.

/// Where a file is and can be saved again without asking.
#[derive(Debug, Clone, PartialEq)]
pub struct Place(here::Inner);

/// A file the user opened.
pub struct Opened {
    pub name: String,
    pub bytes: Vec<u8>,
    /// `None` where files have no place of their own (a browser).
    pub place: Option<Place>,
}

/// A file the user picked: read, or only its place where it is of a kind that
/// may be too large to read whole.
pub enum Picked {
    Read(Opened),
    Large(Place),
}

/// A name for files with one of these extensions.
pub type Kind = (String, Vec<&'static str>);

#[cfg(not(target_arch = "wasm32"))]
mod here {
    use std::{
        fs, io,
        path::{Path, PathBuf},
        time::Duration,
    };

    use nsh_core::prelude::*;

    use super::{Kind, Opened, Picked, Place};
    use crate::platform::work;

    /// Files have a place, and can be read bit by bit.
    pub const HAVE_PLACES: bool = true;

    pub(super) type Inner = PathBuf;

    impl Place {
        /// Text that finds it again at another start.
        pub fn key(&self) -> Option<String> {
            self.0.to_str().map(str::to_owned)
        }

        pub fn of(key: &str) -> Option<Self> {
            (!key.is_empty()).then(|| Place(key.into()))
        }

        pub fn name(&self) -> String {
            self.0.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned())
        }

        pub(crate) fn path(&self) -> &Path {
            &self.0
        }

        pub fn has_one_of(&self, extensions: &[&str]) -> bool {
            has_one_of(&self.0, extensions)
        }

        /// The file beside it that has its name and `extension` after that.
        pub fn beside(&self, extension: &str) -> Self {
            let mut path = self.0.as_os_str().to_owned();
            path.push(".");
            path.push(extension);
            Place(path.into())
        }
    }

    pub(crate) fn failed(error: impl ToString) -> String {
        error.to_string()
    }

    pub async fn read(place: Place) -> Result<Opened, String> {
        let from = place.0.clone();
        let bytes = work::run(move || fs::read(from)).await.ok_or("the file could not be read")?.map_err(failed)?;
        Ok(Opened { name: place.name(), bytes, place: Some(place) })
    }

    /// What is in a file that need not be there. `Err` when it is there and
    /// cannot be read.
    pub async fn read_if_there(place: Place) -> Result<Option<Vec<u8>>, String> {
        let read = work::run(move || match fs::read(place.0) {
            Ok(bytes) => Ok(Some(bytes)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(failed(error)),
        });
        read.await.ok_or("the file could not be read")?
    }

    pub async fn delete(place: Place) -> Result<(), String> {
        let gone = work::run(move || fs::remove_file(place.0));
        gone.await.ok_or("the file could not be deleted")?.map_err(failed)
    }

    fn dialog(kinds: Vec<Kind>) -> FileDialog {
        file_dialog().filters(kinds.into_iter().map(|(name, extensions)| FileFilter::new(name, extensions)))
    }

    /// Files with an extension of `large` are not read yet.
    pub async fn open(kinds: Vec<Kind>, large: &[&str]) -> Result<Option<Picked>, String> {
        match pick(kinds).await? {
            Some(place) if place.has_one_of(large) => Ok(Some(Picked::Large(place))),
            Some(place) => Ok(Some(Picked::Read(read(place).await?))),
            None => Ok(None),
        }
    }

    /// Runs `job` with the file, away from the interface.
    pub async fn with_file<T: Send + 'static>(
        place: Place,
        job: impl FnOnce(fs::File) -> T + Send + 'static,
    ) -> Result<T, String> {
        let done = work::run(move || fs::File::open(place.0).map(job));
        done.await.ok_or("the file could not be read")?.map_err(failed)
    }

    /// Asks for a file that is too large to be read here, or is read bit by
    /// bit.
    pub async fn pick(kinds: Vec<Kind>) -> Result<Option<Place>, String> {
        Ok(dialog(kinds).open_file().await?.map(Place))
    }

    /// Asks where to save, next to `near`. The first of `kinds` is what a
    /// name without an extension gets.
    pub async fn ask_where(
        name: String,
        near: Option<&Place>,
        kinds: Vec<Kind>,
    ) -> Result<Option<(String, Option<Place>)>, String> {
        let mut dialog = dialog(kinds).file_name(name);
        if let Some(folder) = near.and_then(|place| place.0.parent()) {
            dialog = dialog.directory(folder);
        }
        let chosen = dialog.save_file().await?.map(Place);
        Ok(chosen.map(|place| (place.name(), Some(place))))
    }

    /// Writes `bytes` beside `path` and moves them over it: a full disk, a
    /// crash or a power cut never leaves half a file where a whole one was.
    pub(crate) fn write_whole(path: &Path, bytes: &[u8]) -> io::Result<()> {
        let path = &real(path);
        if fs::metadata(path).is_ok_and(|file| file.permissions().readonly()) {
            return Err(io::Error::new(io::ErrorKind::PermissionDenied, "the file is read-only"));
        }
        let part = part_of(path, std::process::id());
        let written = (|| {
            let mut file = fs::File::create(&part)?;
            io::Write::write_all(&mut file, bytes)?;
            file.sync_all()?;
            drop(file);
            // Programs that look at every new file hold it for a moment.
            let mut tries = 0;
            loop {
                match fs::rename(&part, path) {
                    Err(error) if error.kind() == io::ErrorKind::PermissionDenied && tries < 10 => {
                        tries += 1;
                        std::thread::sleep(Duration::from_millis(20));
                    }
                    done => return done,
                }
            }
        })();
        written.inspect_err(|_| {
            let _ = fs::remove_file(&part);
        })
    }

    /// What a link leads to is written, not the link.
    pub(crate) fn real(path: &Path) -> PathBuf {
        fs::canonicalize(path).unwrap_or_else(|_| path.to_owned())
    }

    /// The name of the file KaniSub number `process` writes `path` to at first.
    pub(crate) fn part_of(path: &Path, process: u32) -> PathBuf {
        let mut part = path.as_os_str().to_owned();
        part.push(format!(".{process}.kanisub-part"));
        part.into()
    }

    /// Puts the text in its place, whole or not at all.
    pub async fn write(_name: &str, place: Option<Place>, text: String) -> Result<(), String> {
        let Some(place) = place else { return Err("the file has no place".to_owned()) };
        let written = work::run(move || write_whole(&place.0, text.as_bytes()));
        written.await.ok_or("the file could not be written")?.map_err(failed)
    }

    fn has_one_of(path: &Path, extensions: &[&str]) -> bool {
        let extension = path.extension().and_then(|e| e.to_str());
        extension.is_some_and(|e| extensions.iter().any(|known| known.eq_ignore_ascii_case(e)))
    }

    /// Where the first dropped file with one of the extensions is.
    pub fn dropped_place(event: &FileDropEvent, extensions: &[&str]) -> Option<Place> {
        let mut paths = event.uris.iter().filter_map(|uri| nsh_core::access::file_url_path(uri));
        paths.find(|path| has_one_of(path, extensions)).map(Place)
    }

    /// The first of the dropped files that has one of the extensions, or
    /// the first at all.
    pub fn dropped(
        event: &FileDropEvent,
        extensions: &[&str],
    ) -> Option<impl Future<Output = Result<Opened, String>> + use<>> {
        let mut places = event.uris.iter().filter_map(|uri| nsh_core::access::file_url_path(uri)).collect::<Vec<_>>();
        let first = places.iter().position(|path| has_one_of(path, extensions)).unwrap_or(0);
        (first < places.len()).then(|| read(Place(places.swap_remove(first))))
    }

    /// The files named on the command line.
    fn named() -> impl Iterator<Item = PathBuf> {
        // Others may start it from their folder; recent files must not
        // depend on it.
        std::env::args_os().skip(1).map(|path| std::path::absolute(&path).unwrap_or_else(|_| path.into()))
    }

    /// The first file of the command line without one of `others`.
    pub async fn at_start(others: &[&str]) -> Option<Result<Opened, String>> {
        let path = named().find(|path| !has_one_of(path, others))?;
        Some(read(Place(path)).await)
    }

    /// Where the first file of the command line with one of the extensions is.
    pub fn place_at_start(extensions: &[&str]) -> Option<Place> {
        named().find(|path| has_one_of(path, extensions)).map(Place)
    }
}

#[cfg(target_arch = "wasm32")]
mod here {
    use nsh_core::{
        picker::{FilePickRequest, PickedFile},
        prelude::*,
    };

    use super::{Kind, Opened, Picked, Place};

    pub const HAVE_PLACES: bool = false;

    /// There are none.
    pub(super) type Inner = std::convert::Infallible;

    impl Place {
        pub fn key(&self) -> Option<String> {
            match self.0 {}
        }

        pub fn of(_: &str) -> Option<Self> {
            None
        }

        pub fn name(&self) -> String {
            match self.0 {}
        }

        pub fn has_one_of(&self, _: &[&str]) -> bool {
            match self.0 {}
        }

        pub fn beside(&self, _: &str) -> Self {
            match self.0 {}
        }
    }

    fn opened(file: &PickedFile) -> Opened {
        Opened { name: file.name.clone(), bytes: file.data.to_vec(), place: None }
    }

    pub async fn read(place: Place) -> Result<Opened, String> {
        match place.0 {}
    }

    pub async fn read_if_there(place: Place) -> Result<Option<Vec<u8>>, String> {
        match place.0 {}
    }

    pub async fn delete(place: Place) -> Result<(), String> {
        match place.0 {}
    }

    pub async fn with_file<T>(place: Place, _: impl FnOnce(std::io::Empty) -> T) -> Result<T, String> {
        match place.0 {}
    }

    pub async fn open(kinds: Vec<Kind>, large: &[&str]) -> Result<Option<Picked>, String> {
        // The page would get such a file whole.
        let kinds = kinds.into_iter().map(|(name, mut extensions)| {
            extensions.retain(|extension| !large.contains(extension));
            (name, extensions)
        });
        let kinds = kinds
            .filter(|(_, extensions)| !extensions.is_empty())
            .map(|(name, extensions)| FileFilter::new(name, extensions));
        let request = kinds.fold(FilePickRequest::new(false, 1), FilePickRequest::filter);
        Ok(pick_files(request).await.first().map(|file| Picked::Read(opened(file))))
    }

    pub async fn pick(_: Vec<Kind>) -> Result<Option<Place>, String> {
        Ok(None)
    }

    pub fn dropped_place(_: &FileDropEvent, _: &[&str]) -> Option<Place> {
        None
    }

    pub fn place_at_start(_: &[&str]) -> Option<Place> {
        None
    }

    /// The browser asks, or puts it with the downloads.
    pub async fn ask_where(
        name: String,
        _: Option<&Place>,
        _: Vec<Kind>,
    ) -> Result<Option<(String, Option<Place>)>, String> {
        Ok(Some((name, None)))
    }

    pub async fn write(name: &str, _: Option<Place>, text: String) -> Result<(), String> {
        let args = serde_json::json!({ "name": name, "text": text });
        host_call("file.save", args).await.map(|_| ()).map_err(|e| e.to_string())
    }

    pub fn dropped(event: &FileDropEvent, _: &[&str]) -> Option<impl Future<Output = Result<Opened, String>> + use<>> {
        let file = opened(event.files.first()?);
        Some(async { Ok(file) })
    }

    /// The script the page's address names, if any.
    pub async fn at_start(_: &[&str]) -> Option<Result<Opened, String>> {
        match host_call("file.at_start", serde_json::Value::Null).await {
            Ok(file) => {
                let part = |name: &str| file[name].as_str().map(str::to_owned);
                let (name, text) = part("name").zip(part("text"))?;
                Some(Ok(Opened { name, bytes: text.into_bytes(), place: None }))
            }
            Err(error) => Some(Err(error.to_string())),
        }
    }
}

pub use here::{
    HAVE_PLACES, ask_where, at_start, delete, dropped, dropped_place, open, pick, place_at_start, read, read_if_there,
    with_file, write,
};
#[cfg(not(target_arch = "wasm32"))]
pub(crate) use here::{part_of, real, write_whole};
