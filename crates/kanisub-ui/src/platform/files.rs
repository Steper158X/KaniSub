//! Asking the user for a script, and putting one where they say.

use std::path::PathBuf;

/// Where a script came from and can be saved again without asking.
#[derive(Debug, Clone, PartialEq)]
pub struct Place(PathBuf);

/// A script the user opened.
pub struct Opened {
    pub name: String,
    pub bytes: Vec<u8>,
    /// `None` where files have no place of their own (a browser).
    pub place: Option<Place>,
}

#[cfg(not(target_arch = "wasm32"))]
fn name_of(path: &std::path::Path) -> String {
    path.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned())
}

#[cfg(not(target_arch = "wasm32"))]
mod here {
    use nsh_core::prelude::*;

    use super::{Opened, PathBuf, Place, name_of};
    use crate::platform::work;

    fn failed(error: impl ToString) -> String {
        error.to_string()
    }

    async fn read(path: PathBuf) -> Result<Opened, String> {
        let name = name_of(&path);
        let from = path.clone();
        let bytes =
            work::run(move || std::fs::read(from)).await.ok_or("the file could not be read")?.map_err(failed)?;
        Ok(Opened { name, bytes, place: Some(Place(path)) })
    }

    pub async fn open(filter: String) -> Result<Option<Opened>, String> {
        match file_dialog().filter(FileFilter::new(filter, ["ass"])).open_file().await? {
            Some(path) => read(path).await.map(Some),
            None => Ok(None),
        }
    }

    pub async fn save(
        place: Option<Place>,
        name: String,
        filter: String,
        text: String,
    ) -> Result<Option<(String, Option<Place>)>, String> {
        let path = match place {
            Some(Place(path)) => path,
            None => match file_dialog().filter(FileFilter::new(filter, ["ass"])).file_name(name).save_file().await? {
                Some(path) if path.extension().is_none() => path.with_extension("ass"),
                Some(path) => path,
                None => return Ok(None),
            },
        };
        let to = path.clone();
        // Written beside it and moved over it: a full disk or a crash never
        // leaves half a script where a whole one was.
        let written = work::run(move || {
            let mut part = to.clone().into_os_string();
            part.push(".part");
            std::fs::write(&part, text).and_then(|()| std::fs::rename(&part, &to)).inspect_err(|_| {
                let _ = std::fs::remove_file(&part);
            })
        });
        written.await.ok_or("the file could not be written")?.map_err(failed)?;
        Ok(Some((name_of(&path), Some(Place(path)))))
    }

    /// The script named on the command line, if any.
    pub async fn at_start() -> Option<Result<Opened, String>> {
        let path = std::env::args_os()
            .skip(1)
            .map(PathBuf::from)
            .find(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("ass")))?;
        Some(read(path).await)
    }
}

#[cfg(target_arch = "wasm32")]
mod here {
    use nsh_core::{picker::FilePickRequest, prelude::*};

    use super::{Opened, Place};

    pub async fn open(filter: String) -> Result<Option<Opened>, String> {
        let request = FilePickRequest::new(false, 1).filter(FileFilter::new(filter, ["ass"]));
        Ok(pick_files(request).await.into_iter().next().map(|file| Opened {
            name: file.name.clone(),
            bytes: file.data.to_vec(),
            place: None,
        }))
    }

    pub async fn save(
        _: Option<Place>,
        name: String,
        _: String,
        text: String,
    ) -> Result<Option<(String, Option<Place>)>, String> {
        let args = serde_json::json!({ "name": name, "text": text });
        host_call("file.save", args).await.map_err(|e| e.to_string())?;
        Ok(Some((name, None)))
    }

    /// The script the page's address names, if any.
    pub async fn at_start() -> Option<Result<Opened, String>> {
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

pub use here::{at_start, open, save};
