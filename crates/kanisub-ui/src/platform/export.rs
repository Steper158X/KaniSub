//! Writing files that came out of another one into a folder. Nothing outside
//! of that folder is written, and nothing in it is replaced unasked.

use std::{path::PathBuf, sync::Arc};

use kanisub_core::{attachment, matroska::Attachment};

use super::files::Place;

/// Where the bytes of a file are.
#[derive(Debug, Clone, PartialEq)]
pub enum Contents {
    Bytes(Arc<Vec<u8>>),
    /// A whole file.
    File(PathBuf),
    /// Attached to a video.
    Inside(Place, Attachment),
}

/// A file to write. Its name is safe and in no other of the same list.
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    name: String,
    from: Contents,
}

impl Item {
    /// Names are those strangers gave.
    pub fn list(files: Vec<(String, Contents)>) -> Vec<Item> {
        let names = attachment::safe_names(files.iter().map(|(name, _)| name.as_str()));
        std::iter::zip(names, files).map(|(name, (_, from))| Item { name, from }).collect()
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    /// Its bytes, if they are no more than `most`.
    pub fn read(&self, most: u64) -> std::io::Result<Vec<u8>> {
        self.from.read(most)
    }
}

/// What came of writing files.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Written {
    pub written: usize,
    /// Those that were there with the same bytes, or that are to stay.
    pub kept: usize,
    /// The names of the others and why.
    pub failed: Vec<(String, String)>,
    /// The bytes of all of them, also of those kept.
    pub size: u64,
}

/// Hears how many files are done, and stops the rest when it says no.
pub type GoOn = Box<dyn Fn(usize) -> bool + Send>;

/// For those that take no time to speak of.
pub fn always() -> GoOn {
    Box::new(|_| true)
}

#[cfg(not(target_arch = "wasm32"))]
mod here {
    use std::{
        fs,
        io::{self, Read},
        path::Path,
    };

    use kanisub_core::zip::Zip;

    use super::*;
    use crate::platform::{files::part_of, work};

    /// No font is as large; one that says so is none.
    const LARGEST: u64 = 1 << 30;

    impl Contents {
        fn open(&self) -> io::Result<Box<dyn Read>> {
            Ok(match self {
                Contents::Bytes(bytes) => Box::new(io::Cursor::new(Shared(bytes.clone()))),
                Contents::File(path) => Box::new(fs::File::open(path)?),
                Contents::Inside(video, file) => Box::new(file.open(fs::File::open(video.path())?)?),
            })
        }

        fn size(&self) -> io::Result<u64> {
            Ok(match self {
                Contents::Bytes(bytes) => bytes.len() as u64,
                Contents::File(path) => fs::metadata(path)?.len(),
                Contents::Inside(_, file) => file.size,
            })
        }

        /// All of it, for files that fit into memory. None is more than
        /// `most`.
        pub fn read(&self, most: u64) -> io::Result<Vec<u8>> {
            let size = self.size()?;
            if size > most {
                return Err(io::ErrorKind::FileTooLarge.into());
            }
            let mut bytes = Vec::new();
            self.open()?.take(most).read_to_end(&mut bytes)?;
            Ok(bytes)
        }
    }

    struct Shared(Arc<Vec<u8>>);

    impl AsRef<[u8]> for Shared {
        fn as_ref(&self) -> &[u8] {
            &self.0
        }
    }

    fn is_same(path: &Path, from: &Contents) -> io::Result<bool> {
        let file = fs::File::open(path)?;
        if file.metadata()?.len() != from.size()? {
            return Ok(false);
        }
        let (mut a, mut b) = (io::BufReader::with_capacity(1 << 16, file), from.open()?);
        let (mut one, mut other) = (vec![0; 1 << 16], vec![0; 1 << 16]);
        loop {
            let count = a.read(&mut one)?;
            if count == 0 {
                return Ok(true);
            }
            b.read_exact(&mut other[..count])?;
            if one[..count] != other[..count] {
                return Ok(false);
            }
        }
    }

    /// Writes a file where the user said, who was asked about one there.
    pub async fn write_at(place: Place, item: Item) -> Written {
        let failed = |item: Item| Written { failed: vec![(item.name, String::new())], ..Written::default() };
        let name = place.name();
        match place.folder() {
            Some(folder) if !name.is_empty() => {
                write(folder, Arc::new(vec![Item { name, ..item }]), true, always()).await
            }
            _ => failed(item),
        }
    }

    /// Whether something is at a place already.
    pub async fn is_there(place: Place) -> bool {
        work::run(move || fs::symlink_metadata(place.path()).is_ok()).await.unwrap_or(false)
    }

    /// Makes a folder unless it is there.
    pub async fn make_folder(folder: Place) -> Result<(), String> {
        let made = work::run(move || fs::create_dir_all(folder.path())).await;
        made.ok_or_else(String::new)?.map_err(|error| error.to_string())
    }

    /// Writes the files as one archive, without those that cannot be read.
    /// There is none when it is stopped or would be empty.
    pub async fn write_zip(place: Option<Place>, items: Vec<Item>, go_on: GoOn) -> Result<Written, String> {
        let Some(place) = place else { return Err(String::new()) };
        let write = move || -> io::Result<Written> {
            if let Some(folder) = place.path().parent() {
                fs::create_dir_all(folder)?;
            }
            let part = part_of(place.path(), std::process::id());
            let _ = fs::remove_file(&part);
            let written = (|| {
                let file = fs::OpenOptions::new().write(true).create_new(true).open(&part)?;
                let mut zip = Zip::new(io::BufWriter::new(file));
                let mut written = Written::default();
                for item in &items {
                    if !go_on(written.written) {
                        return Err(io::ErrorKind::Interrupted.into());
                    }
                    let bytes = match item.from.read(LARGEST) {
                        Ok(bytes) => bytes,
                        Err(error) => {
                            written.failed.push((item.name.clone(), error.to_string()));
                            continue;
                        }
                    };
                    zip.add(&item.name, &bytes)?;
                    written.written += 1;
                    written.size += bytes.len() as u64;
                }
                let file = zip.finish()?;
                if written.written == 0 {
                    drop(file);
                    fs::remove_file(&part)?;
                    return Ok(written);
                }
                file.into_inner().map_err(io::IntoInnerError::into_error)?.sync_all()?;
                fs::rename(&part, place.path())?;
                Ok(written)
            })();
            written.inspect_err(|_| {
                let _ = fs::remove_file(&part);
            })
        };
        work::run(write).await.ok_or_else(String::new)?.map_err(|error| error.to_string())
    }

    /// Only a browser has downloads.
    pub async fn download(_: Vec<Item>) -> Written {
        Written::default()
    }

    /// Those that would replace something else in the folder.
    pub async fn in_the_way(folder: Place, items: Arc<Vec<Item>>) -> Vec<String> {
        let look = move || {
            let is_other = |item: &&Item| {
                let path = folder.path().join(&item.name);
                fs::symlink_metadata(&path).is_ok() && !is_same(&path, &item.from).unwrap_or(false)
            };
            items.iter().filter(is_other).map(|item| item.name.clone()).collect()
        };
        work::run(look).await.unwrap_or_default()
    }

    /// Whether it was written; not when there is one that stays.
    fn put(folder: &Path, item: &Item, replaces: bool) -> io::Result<bool> {
        let path = folder.join(&item.name);
        // The name is safe already; this is the one thing that must not go
        // wrong.
        if path.parent() != Some(folder) || path.file_name().is_none_or(|name| name != item.name.as_str()) {
            return Err(io::ErrorKind::InvalidFilename.into());
        }
        if fs::symlink_metadata(&path).is_ok() && (!replaces || is_same(&path, &item.from).unwrap_or(false)) {
            return Ok(false);
        }
        let (mut from, size) = (item.from.open()?, item.from.size()?);
        let part = part_of(&path, std::process::id());
        let _ = fs::remove_file(&part);
        let written = (|| {
            let mut file = fs::OpenOptions::new().write(true).create_new(true).open(&part)?;
            if io::copy(&mut from, &mut file)? != size {
                return Err(io::ErrorKind::UnexpectedEof.into());
            }
            file.sync_all()?;
            drop(file);
            if replaces {
                // A link is replaced, not what it leads to.
                fs::rename(&part, &path)?;
                return Ok(true);
            }
            // Another program may have put one there meanwhile.
            match fs::hard_link(&part, &path) {
                Ok(()) => fs::remove_file(&part)?,
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                    fs::remove_file(&part)?;
                    return Ok(false);
                }
                // Some disks have no such links.
                Err(_) if fs::symlink_metadata(&path).is_err() => fs::rename(&part, &path)?,
                Err(error) => return Err(error),
            }
            Ok(true)
        })();
        written.inspect_err(|_| {
            let _ = fs::remove_file(&part);
        })
    }

    /// Writes the files, each whole or not at all.
    pub async fn write(folder: Place, items: Arc<Vec<Item>>, replaces: bool, go_on: GoOn) -> Written {
        let count = items.len();
        let write = move || {
            let mut written = Written::default();
            for (done, item) in items.iter().enumerate() {
                if !go_on(done) {
                    break;
                }
                written.size += item.from.size().unwrap_or(0);
                match put(folder.path(), item, replaces) {
                    Ok(true) => written.written += 1,
                    Ok(false) => written.kept += 1,
                    Err(error) => written.failed.push((item.name.clone(), error.to_string())),
                }
            }
            written
        };
        let stopped = || Written { failed: vec![(String::new(), String::new()); count], ..Written::default() };
        work::run(write).await.unwrap_or_else(stopped)
    }
}

/// A browser has no folders to write to.
#[cfg(target_arch = "wasm32")]
mod here {
    use kanisub_core::zip::Zip;

    use super::*;

    /// The browser puts each with the downloads, under a name that is free.
    pub async fn download(items: Vec<Item>) -> Written {
        let mut written = Written::default();
        for item in items {
            let Contents::Bytes(bytes) = &item.from else { continue };
            let args = serde_json::json!({ "name": item.name, "base64": base64(bytes) });
            match nsh_core::prelude::host_call("file.save", args).await {
                Ok(_) => written.written += 1,
                Err(error) => written.failed.push((item.name, error.to_string())),
            }
        }
        written
    }

    fn base64(bytes: &[u8]) -> String {
        const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
        for part in bytes.chunks(3) {
            let bits = part.iter().chain(&[0, 0]).take(3).fold(0, |bits, byte| bits << 8 | u32::from(*byte));
            for n in 0..4 {
                let is_there = n <= part.len();
                out.push(if is_there { char::from(LETTERS[(bits >> (18 - 6 * n) & 63) as usize]) } else { '=' });
            }
        }
        out
    }

    pub async fn write_at(_: Place, _: Item) -> Written {
        Written::default()
    }

    pub async fn in_the_way(_: Place, _: Arc<Vec<Item>>) -> Vec<String> {
        Vec::new()
    }

    pub async fn write(_: Place, _: Arc<Vec<Item>>, _: bool, _: GoOn) -> Written {
        Written::default()
    }

    pub async fn is_there(_: Place) -> bool {
        false
    }

    pub async fn make_folder(_: Place) -> Result<(), String> {
        Ok(())
    }

    /// It goes to the downloads, as `fonts.zip`.
    pub async fn write_zip(_: Option<Place>, items: Vec<Item>, go_on: GoOn) -> Result<Written, String> {
        let mut zip = Zip::new(Vec::new());
        let mut written = Written::default();
        for item in &items {
            if !go_on(written.written) {
                break;
            }
            let bytes = item.from.read(u64::MAX).map_err(|error| error.to_string())?;
            zip.add(&item.name, &bytes).map_err(|error| error.to_string())?;
            written.written += 1;
            written.size += bytes.len() as u64;
        }
        let bytes = zip.finish().map_err(|error| error.to_string())?;
        let sent = download(vec![Item { name: "fonts.zip".into(), from: Contents::Bytes(Arc::new(bytes)) }]).await;
        match sent.failed.into_iter().next() {
            Some((_, why)) => Err(why),
            None => Ok(written),
        }
    }

    impl Contents {
        pub fn read(&self, _: u64) -> std::io::Result<Vec<u8>> {
            match self {
                Contents::Bytes(bytes) => Ok(bytes.to_vec()),
                _ => Err(std::io::ErrorKind::Unsupported.into()),
            }
        }
    }
}

pub use here::{download, in_the_way, is_there, make_folder, write, write_at, write_zip};
