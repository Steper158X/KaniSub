//! Other people's libraries, loaded while running from one known folder and
//! never from `PATH`.

use std::path::{Path, PathBuf};

use libloading::Library;

use crate::missing::Missing;

/// Where `name`'s files are: beside the program, or where `variable` says.
pub fn folder(name: &str, variable: &str) -> PathBuf {
    let beside = std::env::current_exe().ok().and_then(|program| Some(program.parent()?.join(name)));
    match (beside, std::env::var_os(variable)) {
        (Some(beside), _) if beside.is_dir() => beside,
        (_, Some(named)) => PathBuf::from(named),
        (beside, None) => beside.unwrap_or_default(),
    }
}

/// Loads the library `name` of this major version out of `folder`, which has
/// to be whole: Windows would look for a mere name on PATH.
pub fn open(folder: &Path, name: &str, version: u32) -> Result<Library, Missing> {
    let file = folder.join(if cfg!(windows) {
        format!("{name}-{version}.dll")
    } else if cfg!(target_os = "macos") {
        format!("lib{name}.{version}.dylib")
    } else {
        format!("lib{name}.so.{version}")
    });
    if !file.is_file() {
        return Err(Missing::Files(folder.to_owned()));
    }
    // SAFETY: those that are asked for here only set up their own tables when
    // loading.
    unsafe { load(&file) }.map_err(|e| Missing::Broken(file, e.to_string()))
}

/// # Safety
/// What the library does on loading is sound.
#[cfg(windows)]
unsafe fn load(file: &Path) -> Result<Library, libloading::Error> {
    use libloading::os::windows::{LOAD_LIBRARY_SEARCH_DEFAULT_DIRS, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR, Library};
    // Its folder and the system's, so not PATH or the current one.
    let places = LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_DEFAULT_DIRS;
    // SAFETY: the caller's promise.
    unsafe { Library::load_with_flags(file, places) }.map(Into::into)
}

/// # Safety
/// What the library does on loading is sound.
#[cfg(not(windows))]
unsafe fn load(file: &Path) -> Result<Library, libloading::Error> {
    // SAFETY: the caller's promise.
    unsafe { Library::new(file) }
}
