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
    /// It is read by whoever shows it.
    There(Place),
    Large(Place),
}

/// What came of looking for a file that a script names.
#[derive(Debug, Clone, PartialEq)]
pub enum Found {
    There(Place),
    /// On another machine than the script. It was not asked for: that alone
    /// tells the machine who opened the script.
    Far(Place),
    Missing(String),
}

/// Why a file was not taken.
#[derive(Debug, Clone, PartialEq)]
pub enum Unread {
    TooLarge,
    Empty,
    /// It is of another kind than its name says.
    Other,
    Why(String),
}

/// A name for files with one of these extensions.
pub type Kind = (String, Vec<&'static str>);

/// Tells one content of a file from another, while this program runs.
pub fn sum(bytes: &[u8]) -> u64 {
    use std::hash::{DefaultHasher, Hash as _, Hasher as _};
    let mut hasher = DefaultHasher::new();
    bytes.hash(&mut hasher);
    hasher.finish()
}

#[cfg(not(target_arch = "wasm32"))]
mod here {
    use std::{
        fs, io,
        path::{Component, Path, PathBuf, Prefix},
        time::Duration,
    };

    use nsh_core::prelude::*;

    use super::{Found, Kind, Opened, Picked, Place, Unread};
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

        /// The folder it is in.
        pub(crate) fn folder(&self) -> Option<Self> {
            self.0.parent().map(|folder| Place(folder.to_owned()))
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

        /// The file that `text` in this script means.
        pub fn named(&self, text: &str) -> Option<Self> {
            let path = self.0.parent()?.join(text.trim());
            // Without `..`, but not looked at.
            std::path::absolute(path).ok().map(Place)
        }

        /// What a path means that was typed: from the folder of `script`
        /// unless it says where it starts. `None` when nobody can tell.
        pub(crate) fn typed(path: &str, script: Option<&Place>) -> Option<Self> {
            let path = Path::new(path.trim());
            let from = script.and_then(|script| script.0.parent()).unwrap_or(Path::new(""));
            let whole = from.join(path);
            let is_known = !path.as_os_str().is_empty() && whole.is_absolute();
            // Without `..`, but not looked at.
            std::path::absolute(whole).ok().filter(|_| is_known).map(Place)
        }

        /// How it is written in `script`: from the script's folder, unless
        /// that is on another drive. With `/`, which works everywhere.
        pub fn written_in(&self, script: &Place) -> String {
            let whole = || self.0.to_string_lossy().into_owned();
            let Some(folder) = script.0.parent() else { return whole() };
            let (own, from): (Vec<_>, Vec<_>) = (self.0.components().collect(), folder.components().collect());
            let common = std::iter::zip(&own, &from).take_while(|(a, b)| is_same(a.as_os_str(), b.as_os_str())).count();
            // A drive and its root are two parts.
            let least = own.iter().take_while(|part| matches!(part, Component::Prefix(_) | Component::RootDir)).count();
            if common < least.max(1) {
                return whole();
            }
            let up = std::iter::repeat_n("..".to_owned(), from.len() - common);
            let down = own[common..].iter().map(|part| part.as_os_str().to_string_lossy().into_owned());
            up.chain(down).collect::<Vec<_>>().join("/")
        }

        pub fn is_same(&self, other: &Place) -> bool {
            is_same(self.0.as_os_str(), other.0.as_os_str())
        }

        /// Whether `text`, a path that means this file, says who uses this
        /// computer; or unless `only_own`, who uses any. The name of the file
        /// itself does not count: that is what somebody called it.
        pub(crate) fn names_a_user(&self, text: &str, only_own: bool) -> bool {
            let own =
                |name| std::env::var_os(name).and_then(|value| Some(PathBuf::from(value).file_name()?.to_owned()));
            let own = ["USERPROFILE", "USERNAME", "HOME", "USER"].map(own);
            let own = own.iter().flatten().filter_map(|name| name.to_str()).filter(|name| *name != "root");
            names_one_of(&self.0, text, &own.collect::<Vec<_>>(), only_own)
        }
    }

    pub(super) fn names_one_of(path: &Path, text: &str, own: &[&str], only_own: bool) -> bool {
        let is_same = |a: &str, b: &str| if cfg!(windows) { a.eq_ignore_ascii_case(b) } else { a == b };
        let mut parts: Vec<&str> = text.split(|c| c == '/' || (cfg!(windows) && c == '\\')).collect();
        parts.pop();
        if own.iter().any(|own| parts.iter().any(|part| is_same(part, own))) {
            return true;
        }
        // The folder of a user is in one of these, at the top of a drive. A
        // way there from another folder begins with `..`.
        fn user_in<'a>(parts: &[&'a str]) -> Option<&'a str> {
            let parts = if let ["var", rest @ ..] = parts { rest } else { parts };
            let [homes, name, ..] = parts else { return None };
            let is_one = |name: &str, of: &[&str]| of.iter().any(|one| one.eq_ignore_ascii_case(name));
            let are_homes = is_one(homes, &["Users", "home", "Documents and Settings"]);
            (are_homes && !is_one(name, &["Public", "Shared", "Default", "All Users"])).then_some(*name)
        }
        let whole = path.components().filter_map(|part| match part {
            Component::Normal(name) => name.to_str(),
            _ => None,
        });
        let whole: Vec<_> = whole.collect();
        let from_top = user_in(&whole[..whole.len().saturating_sub(1)]);
        let server = usize::from(text.starts_with("\\\\")) * 3;
        let below: Vec<_> = parts
            .iter()
            .skip(server)
            .copied()
            .skip_while(|part| matches!(*part, "" | "..") || part.ends_with(':'))
            .collect();
        let is_from_elsewhere = below.len() < parts.len();
        !only_own
            && (from_top.is_some_and(|user| parts.iter().any(|part| is_same(part, user)))
                || is_from_elsewhere && user_in(&below).is_some())
    }

    fn is_same(a: &std::ffi::OsStr, b: &std::ffi::OsStr) -> bool {
        if cfg!(windows) { a.eq_ignore_ascii_case(b) } else { a == b }
    }

    /// Looks for the files that `script` names. One that moved with the
    /// script is found beside it.
    pub async fn find(texts: Vec<String>, script: Place) -> Vec<Found> {
        let machine = |path: &Path| match path.components().next() {
            Some(Component::Prefix(prefix)) => match prefix.kind() {
                Prefix::UNC(server, _) | Prefix::VerbatimUNC(server, _) => Some(server.to_ascii_lowercase()),
                _ => None,
            },
            _ => None,
        };
        let is_device = |path: &Path| matches!(path.components().next(), Some(Component::Prefix(prefix)) if matches!(prefix.kind(), Prefix::DeviceNS(_)));
        let look = move |text: String| {
            let Some(place) = script.named(&text) else { return Found::Missing(text) };
            if is_device(&place.0) {
                return Found::Missing(text);
            }
            if machine(&place.0).is_some_and(|server| machine(&script.0) != Some(server)) {
                return Found::Far(place);
            }
            let beside = place.0.file_name().and_then(|name| Some(Place(script.0.parent()?.join(name))));
            let there = [Some(place), beside].into_iter().flatten().find(|place| place.0.is_file());
            there.map_or(Found::Missing(text), Found::There)
        };
        work::run(move || texts.into_iter().map(look).collect()).await.unwrap_or_default()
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

    /// The [`sum`](super::sum) of what is in a file, if it is there.
    pub async fn sum_of(place: Place) -> Option<u64> {
        work::run(move || fs::read(place.0).ok().map(|bytes| super::sum(&bytes))).await.flatten()
    }

    pub async fn delete(place: Place) -> Result<(), String> {
        let gone = work::run(move || fs::remove_file(place.0));
        gone.await.ok_or("the file could not be deleted")?.map_err(failed)
    }

    fn dialog(kinds: Vec<Kind>) -> FileDialog {
        file_dialog().filters(kinds.into_iter().map(|(name, extensions)| FileFilter::new(name, extensions)))
    }

    /// Files with an extension of `large` are not read yet.
    pub async fn open_or_find(kinds: Vec<Kind>, large: &[&str]) -> Result<Option<Picked>, String> {
        match pick(kinds).await? {
            Some(place) if place.has_one_of(large) => Ok(Some(Picked::Large(place))),
            Some(place) => Ok(Some(Picked::Read(read(place).await?))),
            None => Ok(None),
        }
    }

    /// Asks for one file or, if `many`, for several. None is read yet.
    pub async fn choose(kinds: Vec<Kind>, many: bool) -> Result<Vec<Picked>, String> {
        let chosen = match many {
            true => dialog(kinds).open_files().await?,
            false => dialog(kinds).open_file().await?.into_iter().collect(),
        };
        Ok(chosen.into_iter().map(|path| Picked::There(Place(path))).collect())
    }

    /// Shows the file in the program for files.
    pub async fn show(place: Place) -> Result<(), String> {
        nsh_core::element::reveal_path(place.0).await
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

    /// Asks for files and reads those that have no more than `most` bytes.
    pub async fn pick_many(kinds: Vec<Kind>, most: u64) -> Result<Vec<(String, Result<Vec<u8>, Unread>)>, String> {
        let paths = dialog(kinds).open_files().await?;
        let read = move || {
            let one = |path: PathBuf| {
                let bytes = match fs::metadata(&path) {
                    Ok(file) if file.len() > most => Err(Unread::TooLarge),
                    Ok(_) => fs::read(&path).map_err(|error| Unread::Why(failed(error))),
                    Err(error) => Err(Unread::Why(failed(error))),
                };
                (Place(path).name(), bytes)
            };
            paths.into_iter().map(one).collect()
        };
        work::run(read).await.ok_or_else(|| "the files could not be read".to_owned())
    }

    /// Asks for a folder, starting `near` a file.
    pub async fn pick_folder(near: Option<&Place>) -> Result<Option<Place>, String> {
        let mut dialog = file_dialog();
        if let Some(folder) = near.and_then(|place| place.0.parent()) {
            dialog = dialog.directory(folder);
        }
        Ok(dialog.open_folder().await?.map(Place))
    }

    /// Where Aegisub keeps what is this user's.
    fn aegisub() -> Option<PathBuf> {
        let set = |name| std::env::var_os(name).map(PathBuf::from).filter(|path| path.is_absolute());
        if cfg!(windows) {
            return Some(set("APPDATA")?.join("Aegisub"));
        }
        let home = set("HOME")?;
        let old = home.join(".aegisub");
        // A Flatpak is given a folder of its own under the usual name.
        let named = if std::env::var_os("FLATPAK_ID").is_some() { "HOST_XDG_CONFIG_HOME" } else { "XDG_CONFIG_HOME" };
        let new = || set(named).unwrap_or_else(|| home.join(".config")).join("aegisub");
        Some(if old.is_dir() { old } else { new() })
    }

    /// Aegisub's own file of keys, only to be read: the one it has for this
    /// user, or where the user says it is.
    pub async fn aegisubs_hotkeys() -> Result<Option<Vec<u8>>, String> {
        if let Some(kept) = aegisub().map(|folder| folder.join("hotkey.json"))
            && let Some(found) = read_if_there(Place(kept)).await?
        {
            return Ok(Some(found));
        }
        match pick(vec![("hotkey.json".to_owned(), vec!["json"])]).await? {
            Some(place) => Ok(Some(read(place).await?.bytes)),
            None => Ok(None),
        }
    }

    /// The styles Aegisub stores for this user, only to be read: the name of
    /// each `.sty` file and what is in it.
    pub async fn aegisubs_styles() -> Result<Vec<(String, Vec<u8>)>, String> {
        let Some(folder) = aegisub().map(|folder| folder.join("catalog")) else { return Ok(Vec::new()) };
        work::run(move || styles_in(&folder)).await.ok_or("the styles could not be read")?
    }

    pub(super) fn styles_in(folder: &Path) -> Result<Vec<(String, Vec<u8>)>, String> {
        let files = match fs::read_dir(folder) {
            Ok(files) => files,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(failed(error)),
        };
        let mut paths: Vec<_> = files.filter_map(|file| Some(file.ok()?.path())).collect();
        paths.retain(|path| has_one_of(path, &["sty"]));
        paths.sort();
        let read = |path: PathBuf| {
            let name = path.file_stem()?.to_string_lossy().into_owned();
            Some(fs::read(&path).map(|bytes| (name, bytes)).map_err(failed))
        };
        paths.into_iter().filter_map(read).collect()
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

    pub fn dropped(event: &FileDropEvent) -> Vec<Picked> {
        let paths = event.uris.iter().filter_map(|uri| nsh_core::access::file_url_path(uri));
        paths.map(|path| Picked::There(Place(path))).collect()
    }

    /// The files of the command line.
    pub async fn at_start() -> Vec<Result<Picked, String>> {
        // Others may start it from their folder; recent files must not
        // depend on it.
        let paths = std::env::args_os().skip(1);
        let whole = paths.map(|path| std::path::absolute(&path).unwrap_or_else(|_| path.into()));
        whole.map(|path| Ok(Picked::There(Place(path)))).collect()
    }
}

#[cfg(target_arch = "wasm32")]
mod here {
    use nsh_core::{
        picker::{FilePickRequest, PickedFile},
        prelude::*,
    };

    use super::{Found, Kind, Opened, Picked, Place, Unread};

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

        pub(crate) fn folder(&self) -> Option<Self> {
            None
        }

        pub(crate) fn typed(_: &str, _: Option<&Place>) -> Option<Self> {
            None
        }

        pub fn has_one_of(&self, _: &[&str]) -> bool {
            match self.0 {}
        }

        pub fn beside(&self, _: &str) -> Self {
            match self.0 {}
        }

        pub fn named(&self, _: &str) -> Option<Self> {
            match self.0 {}
        }

        pub fn written_in(&self, _: &Place) -> String {
            match self.0 {}
        }

        pub fn is_same(&self, _: &Place) -> bool {
            match self.0 {}
        }

        pub(crate) fn names_a_user(&self, _: &str, _: bool) -> bool {
            match self.0 {}
        }
    }

    pub async fn find(_: Vec<String>, script: Place) -> Vec<Found> {
        match script.0 {}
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

    pub async fn sum_of(place: Place) -> Option<u64> {
        match place.0 {}
    }

    pub async fn delete(place: Place) -> Result<(), String> {
        match place.0 {}
    }

    pub async fn with_file<T>(place: Place, _: impl FnOnce(std::io::Empty) -> T) -> Result<T, String> {
        match place.0 {}
    }

    pub async fn open_or_find(kinds: Vec<Kind>, large: &[&str]) -> Result<Option<Picked>, String> {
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

    pub async fn aegisubs_hotkeys() -> Result<Option<Vec<u8>>, String> {
        Ok(None)
    }

    pub async fn aegisubs_styles() -> Result<Vec<(String, Vec<u8>)>, String> {
        Ok(Vec::new())
    }

    pub async fn pick(_: Vec<Kind>) -> Result<Option<Place>, String> {
        Ok(None)
    }

    pub async fn pick_many(kinds: Vec<Kind>, most: u64) -> Result<Vec<(String, Result<Vec<u8>, Unread>)>, String> {
        let kinds = kinds.into_iter().map(|(name, extensions)| FileFilter::new(name, extensions));
        let request = kinds.fold(FilePickRequest::new(true, 100), FilePickRequest::filter);
        let picked = pick_files(request).await;
        let one = |file: &PickedFile| {
            let is_large = file.data.len() as u64 > most;
            (file.name.clone(), if is_large { Err(Unread::TooLarge) } else { Ok(file.data.to_vec()) })
        };
        Ok(picked.iter().map(one).collect())
    }

    pub async fn pick_folder(_: Option<&Place>) -> Result<Option<Place>, String> {
        Ok(None)
    }

    pub async fn choose(kinds: Vec<Kind>, many: bool) -> Result<Vec<Picked>, String> {
        let kinds = kinds.into_iter().map(|(name, extensions)| FileFilter::new(name, extensions));
        let most = if many { 100 } else { 1 };
        let request = kinds.fold(FilePickRequest::new(many, most), FilePickRequest::filter);
        Ok(pick_files(request).await.iter().map(|file| Picked::Read(opened(file))).collect())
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

    /// A page knows of no folders.
    pub async fn show(_: Place) -> Result<(), String> {
        Ok(())
    }

    pub fn dropped(event: &FileDropEvent) -> Vec<Picked> {
        event.files.iter().map(|file| Picked::Read(opened(file))).collect()
    }

    /// The script the page's address names, if any.
    pub async fn at_start() -> Vec<Result<Picked, String>> {
        match host_call("file.at_start", serde_json::Value::Null).await {
            Ok(file) => {
                let part = |name: &str| file[name].as_str().map(str::to_owned);
                let found = part("name").zip(part("text"));
                let read = |(name, text): (String, String)| Opened { name, bytes: text.into_bytes(), place: None };
                found.map(|found| Ok(Picked::Read(read(found)))).into_iter().collect()
            }
            Err(error) => vec![Err(error.to_string())],
        }
    }
}

pub use here::{
    HAVE_PLACES, aegisubs_hotkeys, aegisubs_styles, ask_where, at_start, choose, delete, dropped, find, open_or_find,
    pick, pick_folder, pick_many, read, read_if_there, show, sum_of, with_file, write,
};

impl Picked {
    pub fn name(&self) -> String {
        match self {
            Picked::Read(file) => file.name.clone(),
            Picked::There(place) | Picked::Large(place) => place.name(),
        }
    }

    pub fn place(&self) -> Option<&Place> {
        match self {
            Picked::Read(file) => file.place.as_ref(),
            Picked::There(place) | Picked::Large(place) => Some(place),
        }
    }
}

/// Asks for a file and reads it.
pub async fn open(kinds: Vec<Kind>) -> Result<Option<Opened>, String> {
    Ok(open_or_find(kinds, &[]).await?.and_then(|picked| match picked {
        Picked::Read(file) => Some(file),
        Picked::Large(_) | Picked::There(_) => None,
    }))
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) use here::{part_of, real, write_whole};

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn a_script_names_files_from_its_own_folder() {
        let place = |path: &str| Place::of(path).unwrap();
        let script = place("D:\\subs\\ep 1\\a.ass");
        let written = |path: &str| place(path).written_in(&script);
        assert_eq!(written("D:\\subs\\ep 1\\a.mkv"), "a.mkv");
        assert_eq!(written("d:\\Subs\\video\\a.mkv"), "../video/a.mkv");
        assert_eq!(written("E:\\a.mkv"), "E:\\a.mkv");
        assert_eq!(written("\\\\nas\\share\\a.mkv"), "\\\\nas\\share\\a.mkv");
        for path in ["D:\\subs\\ep 1\\a.mkv", "D:\\a.mkv", "E:\\x\\a.mkv"] {
            assert_eq!(script.named(&written(path)), Some(place(path)));
        }
    }

    #[test]
    fn a_path_that_says_who_uses_a_computer_is_known() {
        let script = |path: &str| Place::of(path).unwrap();
        let says = |script: &Place, path: &str, only_own| {
            let file = Place::of(path).unwrap();
            here::names_one_of(file.path(), &file.written_in(script), &["Person One"], only_own)
        };
        let (here, own) = (script(r"D:\subs\a.ass"), script(r"C:\Users\Person One\subs\a.ass"));
        for (path, is_own) in [
            (r"C:\Users\person one\Videos\a.mkv", true),
            (r"D:\Person One\a.mkv", true),
            (r"C:\Users\Person Two\a.mkv", false),
            (r"D:\Users\Person Two\Videos\a.mkv", false),
            (r"\\nas\home\Ann\a.mkv", false),
            (r"C:\Documents and Settings\Ann\a.mkv", false),
        ] {
            assert_eq!((says(&here, path, false), says(&here, path, true)), (true, is_own), "{path}");
        }
        let fine = [
            r"D:\raw\a.mkv",
            r"D:\subs\home\films\a.mkv",
            r"C:\Users\Public\Videos\a.mkv",
            r"C:\Users\person one.mkv",
            r"D:\subs\Person One.mkv",
            r"\\nas\films\show\a.mkv",
        ];
        fine.into_iter().for_each(|path| assert!(!says(&here, path, false), "{path}"));
        // From a script that is in the same folder of a user no path has the name.
        assert!(!says(&own, r"C:\Users\Person One\Videos\a.mkv", false));
        assert!(says(&own, r"C:\Users\Person Two\Videos\a.mkv", false));
    }

    #[test]
    fn a_folder_gives_its_styles_by_name() {
        let folder = std::env::temp_dir().join(format!("kanisub-test-catalog-{}", std::process::id()));
        assert_eq!(here::styles_in(&folder), Ok(Vec::new()));
        std::fs::create_dir_all(&folder).unwrap();
        for (name, text) in [("Signs.sty", "b"), ("Default.STY", "a"), ("notes.txt", "c")] {
            std::fs::write(folder.join(name), text).unwrap();
        }
        let found = here::styles_in(&folder);
        std::fs::remove_dir_all(&folder).unwrap();
        assert_eq!(found, Ok(vec![("Default".to_owned(), b"a".to_vec()), ("Signs".to_owned(), b"b".to_vec())]));
    }
}
