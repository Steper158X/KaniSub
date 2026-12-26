//! Wakes when another window of KaniSub wrote into a folder:
//! `kanisub_ui::platform::others`.

use std::{
    ffi::{CString, c_char, c_int},
    fs::File,
    io::{self, Read},
    os::{fd::FromRawFd, unix::ffi::OsStrExt},
    path::Path,
    sync::Arc,
    thread,
};

const CLOSED_ON_START: c_int = 0o2_000_000;
/// A file was written to its end, or one was moved there.
const WRITTEN: u32 = 0x8 | 0x80;
/// The folder is gone, and nothing more will come.
const OVER: u32 = 0x8000;
/// How long what is said of a file is without its name.
const HEAD: usize = 16;

unsafe extern "C" {
    fn inotify_init1(flags: c_int) -> c_int;
    fn inotify_add_watch(from: c_int, path: *const c_char, mask: u32) -> c_int;
}

pub fn watch(folder: &Path, changed: Arc<dyn Fn() + Send + Sync>) -> io::Result<()> {
    let path = CString::new(folder.as_os_str().as_bytes())?;
    // SAFETY: the number is new and belongs to the file alone, and the path
    // ends with a zero.
    let mut events = unsafe {
        let from = inotify_init1(CLOSED_ON_START);
        if from < 0 {
            return Err(io::Error::last_os_error());
        }
        let events = File::from_raw_fd(from);
        if inotify_add_watch(from, path.as_ptr(), WRITTEN) < 0 {
            return Err(io::Error::last_os_error());
        }
        events
    };
    let wait = move || {
        let mut room = [0_u8; 4096];
        while let Ok(length @ 1..) = events.read(&mut room) {
            if is_over(&room[..length]) {
                return;
            }
            changed();
        }
    };
    thread::Builder::new().name("other windows".into()).spawn(wait).map(drop)
}

/// Each says for whom, what, which belong together, and how long the name is
/// that follows.
fn is_over(mut events: &[u8]) -> bool {
    let number = |events: &[u8], at: usize| events[at..].first_chunk().map_or(0, |four| u32::from_ne_bytes(*four));
    while events.len() >= HEAD {
        if number(events, 4) & OVER != 0 {
            return true;
        }
        let length = HEAD + number(events, 12) as usize;
        events = events.get(length..).unwrap_or_default();
    }
    false
}
