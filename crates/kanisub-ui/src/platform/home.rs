//! Where the program keeps its data. The host decides that before anything
//! is read, and tells it here for the interface to say.

use std::path::{Path, PathBuf};
#[cfg(not(target_arch = "wasm32"))]
use std::sync::OnceLock;

use super::settings;

/// What a host does not say is as it is for an installed program: the system
/// has a folder for the data, and it can be written to.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Home {
    /// The folder of a program that keeps its data beside itself.
    pub program: Option<PathBuf>,
    /// The folder that was to have the data and cannot be written to.
    pub missed: Option<PathBuf>,
    /// The one that has it instead, if there is any.
    pub instead: Option<PathBuf>,
}

#[cfg(not(target_arch = "wasm32"))]
static HOME: OnceLock<Home> = OnceLock::new();

/// Said once, before the app starts.
#[cfg(not(target_arch = "wasm32"))]
pub fn tell(home: Home) {
    let _ = HOME.set(home);
}

#[cfg(not(target_arch = "wasm32"))]
fn home() -> Home {
    HOME.get().cloned().unwrap_or_default()
}

/// A page has no folders.
#[cfg(target_arch = "wasm32")]
fn home() -> Home {
    Home::default()
}

fn shown(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

/// The folder with the data, for the user to find it.
pub fn folder() -> Option<String> {
    nsh_core::prelude::data_dir().filter(|_| cfg!(not(target_arch = "wasm32"))).map(|folder| shown(&folder))
}

/// The folder that cannot be written to, and what has the data instead. To be
/// said once where the next start finds the data there again, and otherwise
/// every time.
pub fn missed() -> Option<(String, Option<String>)> {
    const TOLD: &str = "told_of_folder";
    let home = home();
    let missed = shown(&home.missed?);
    let instead = home.instead.map(|folder| shown(&folder));
    if instead.is_some() {
        if settings::read(TOLD).as_deref() == Some(&*missed) {
            return None;
        }
        settings::write(TOLD, missed.clone());
    }
    Some((missed, instead))
}

/// The recent files, some of which may have moved together with the program:
/// a stick has another letter on the next computer.
pub fn follow(mut files: Vec<String>) -> Vec<String> {
    const PROGRAM: &str = "program_folder";
    let Some(now) = home().program else { return files };
    let (before, now_text) = (settings::read(PROGRAM), shown(&now));
    if before.as_ref() == Some(&now_text) {
        return files;
    }
    settings::write(PROGRAM, now_text);
    let Some(before) = before else { return files };
    let (from, to) = moved(Path::new(&before), &now);
    for file in &mut files {
        let moved = Path::new(&*file).strip_prefix(from).ok().map(|rest| to.join(rest));
        if let Some(moved) = moved.filter(|moved| moved.is_file()) {
            *file = shown(&moved);
        }
    }
    files
}

/// What of a folder that moved is another now, without the names at the end
/// that are still the same.
fn moved<'a>(mut from: &'a Path, mut to: &'a Path) -> (&'a Path, &'a Path) {
    while let (Some(a), Some(b)) = (from.file_name(), to.file_name())
        && a == b
        && let (Some(above), Some(over)) = (from.parent(), to.parent())
    {
        (from, to) = (above, over);
    }
    (from, to)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tree_that_moved_is_told_by_its_top() {
        let of = |from, to| {
            let (from, to) = moved(Path::new(from), Path::new(to));
            (from.to_str().unwrap().to_owned(), to.to_str().unwrap().to_owned())
        };
        let same = |a: &str, b: &str| (a.to_owned(), b.to_owned());
        assert_eq!(of("/media/a/tools/KaniSub", "/run/b/tools/KaniSub"), same("/media/a", "/run/b"));
        assert_eq!(of("/x/KaniSub-1", "/x/KaniSub-2"), same("/x/KaniSub-1", "/x/KaniSub-2"));
        assert_eq!(of("/x/KaniSub", "/KaniSub"), same("/x", "/"));
        if cfg!(windows) {
            assert_eq!(of(r"E:\tools\KaniSub", r"F:\tools\KaniSub"), same(r"E:\", r"F:\"));
        }
    }
}
