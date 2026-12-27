//! AI programs come through a socket in a folder that only this user can
//! enter: docs/decisions/ai-programs.md. Each window of KaniSub has one, with
//! its process in the name.

use std::{
    collections::HashMap,
    fs::{self, DirBuilder},
    io::{self, BufReader},
    net::Shutdown,
    os::unix::{
        fs::{DirBuilderExt, MetadataExt},
        net::{UnixListener, UnixStream},
    },
    path::{Path, PathBuf},
    process,
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicBool, Ordering::Relaxed},
    },
    thread,
};

use kanisub_ui::platform::programs::{Closer, Host, Meet, Windows};

use crate::data;

/// Nothing outside of a Flatpak can start what is in it, or see its sockets:
/// what that would need is in the note above.
pub fn host() -> Option<Host> {
    let is_boxed = Path::new("/.flatpak-info").exists();
    (!is_boxed).then_some(Host { listen, program })
}

/// Programs that can be here at once. Nobody has more.
const MOST: usize = 16;

/// An AppImage is unpacked at another place each time: what is started is the
/// file itself.
fn program() -> Option<String> {
    let image = std::env::var_os("APPIMAGE").filter(|path| !path.is_empty()).map(PathBuf::from);
    Some(image.or_else(|| std::env::current_exe().ok())?.to_string_lossy().into_owned())
}

fn beginning() -> String {
    format!("{}-", data::address())
}

fn user() -> io::Result<u32> {
    Ok(fs::metadata("/proc/self")?.uid())
}

/// Where the sockets of a user can be, the best first. More than one, because
/// many AI programs start KaniSub without `XDG_RUNTIME_DIR` (`told`).
fn places(user: u32, told: Option<PathBuf>) -> Vec<PathBuf> {
    let own = told.into_iter().chain([PathBuf::from(format!("/run/user/{user}"))]).filter(|path| path.is_dir());
    let own = own.map(|path| path.join("kanisub"));
    let mut places: Vec<_> = own.chain([PathBuf::from(format!("/tmp/kanisub-{user}"))]).collect();
    places.dedup();
    places
}

fn told() -> Option<PathBuf> {
    std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from)
}

/// In `/tmp` somebody else may have made it, or a link to elsewhere.
fn is_alone_in(folder: &Path, user: u32) -> io::Result<()> {
    let made = fs::symlink_metadata(folder)?;
    if made.is_dir() && made.uid() == user && made.mode() & 0o077 == 0 {
        return Ok(());
    }
    Err(io::Error::new(io::ErrorKind::PermissionDenied, format!("{} is open to others", folder.display())))
}

/// The folder for the sockets, if it is this user's alone.
pub(super) fn folder() -> io::Result<PathBuf> {
    let user = user()?;
    let mut last = io::Error::from(io::ErrorKind::NotFound);
    for folder in places(user, told()) {
        let made = match DirBuilder::new().mode(0o700).create(&folder) {
            Err(error) if error.kind() != io::ErrorKind::AlreadyExists => Err(error),
            _ => is_alone_in(&folder, user),
        };
        match made {
            Ok(()) => return Ok(folder),
            Err(error) => last = error,
        }
    }
    Err(last)
}

fn listen(meet: Meet) -> io::Result<Closer> {
    listen_at(folder()?.join(format!("{}{}", beginning(), process::id())), meet)
}

pub(super) fn listen_at(path: PathBuf, meet: Meet) -> io::Result<Closer> {
    // Left by one with the same number that crashed.
    let _ = fs::remove_file(&path);
    let door = UnixListener::bind(&path)?;
    let ends = Arc::new(AtomicBool::new(false));
    let talks = Arc::new(Mutex::new(HashMap::<u64, UnixStream>::new()));
    let (is_over, all) = (ends.clone(), talks.clone());
    thread::Builder::new().name("programs".into()).spawn(move || {
        for (id, talk) in (0..).zip(door.incoming()) {
            // Under the lock, so that none comes in while all are sent away.
            let mut open = all.lock().unwrap_or_else(PoisonError::into_inner);
            if is_over.load(Relaxed) {
                return;
            }
            let Ok(talk) = talk else { continue };
            let Some(copy) = talk.try_clone().ok().filter(|_| open.len() < MOST) else { continue };
            open.insert(id, copy);
            let (meet, all) = (meet.clone(), all.clone());
            let talking = move || {
                meet(Box::new(talk));
                all.lock().unwrap_or_else(PoisonError::into_inner).remove(&id);
            };
            if thread::Builder::new().name("program".into()).spawn(talking).is_err() {
                open.remove(&id);
            }
        }
    })?;
    Ok(Box::new(move || {
        let open = talks.lock().unwrap_or_else(PoisonError::into_inner);
        ends.store(true, Relaxed);
        for talk in open.values() {
            let _ = talk.shutdown(Shutdown::Both);
        }
        drop(open);
        // Wakes the one that waits for the next to come.
        let _ = UnixStream::connect(&path);
        let _ = fs::remove_file(&path);
    }))
}

/// Looks which windows of KaniSub let programs in, and goes to those that are
/// not among the known ones.
pub fn find(windows: &mut Windows) {
    let Ok(user) = user() else { return };
    for folder in places(user, told()).into_iter().filter(|folder| is_alone_in(folder, user).is_ok()) {
        find_those(&folder, &beginning(), windows);
    }
}

pub(super) fn find_those(folder: &Path, beginning: &str, windows: &mut Windows) {
    let sockets = fs::read_dir(folder).into_iter().flatten().flatten();
    for name in sockets.filter_map(|socket| socket.file_name().into_string().ok()) {
        if !name.starts_with(beginning) || windows.contains_key(&name) {
            continue;
        }
        match UnixStream::connect(folder.join(&name)) {
            Ok(talk) => drop(windows.insert(name, BufReader::new(Box::new(talk)))),
            // Its KaniSub is gone.
            Err(error) if error.kind() == io::ErrorKind::ConnectionRefused => {
                let _ = fs::remove_file(folder.join(&name));
            }
            Err(_) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io::{BufRead, Write};

    use super::*;

    /// The SDK of the protocol, and so most AI programs, hand on `HOME` and
    /// `PATH` but not `XDG_RUNTIME_DIR`.
    #[test]
    fn it_looks_where_a_window_listens_that_had_more_of_the_environment() {
        let own = std::env::temp_dir().join(format!("kanisub-test-run-{}", process::id()));
        fs::create_dir_all(&own).unwrap();
        let user = user().unwrap();
        let (with, without) = (places(user, Some(own.clone())), places(user, None));
        assert_eq!(with[0], own.join("kanisub"));
        assert!(without.iter().all(|place| with.contains(place)), "{without:?}");
        assert_eq!(without.last().unwrap(), Path::new(&format!("/tmp/kanisub-{user}")));
        let system = PathBuf::from(format!("/run/user/{user}"));
        assert_eq!(without.contains(&system.join("kanisub")), system.is_dir());
        assert_eq!(places(user, Some(own.join("not there"))), without);
        assert_eq!(places(user, Some(system)), without);
        fs::remove_dir_all(&own).unwrap();
    }

    #[test]
    fn programs_come_through_the_socket_until_it_is_closed() {
        let folder = std::env::temp_dir().join(format!("kanisub-test-socket-{}", process::id()));
        fs::create_dir_all(&folder).unwrap();
        let echo: Meet = Arc::new(|talk| {
            let mut talk = BufReader::new(talk);
            let mut line = String::new();
            while talk.read_line(&mut line).is_ok_and(|length| length > 0) {
                write!(talk.get_mut(), "heard {line}").unwrap();
                line.clear();
            }
        });
        let close = listen_at(folder.join("a-1"), echo).unwrap();
        // One whose KaniSub crashed.
        drop(UnixListener::bind(folder.join("a-2")).unwrap());
        let mut windows = Windows::new();
        find_those(&folder, "a-", &mut windows);
        assert_eq!((windows.len(), folder.join("a-2").exists()), (1, false));
        let window = windows.values_mut().next().unwrap();
        let mut say = |text: &str| {
            let _ = writeln!(window.get_mut(), "{text}");
            let mut answer = String::new();
            window.read_line(&mut answer).ok().filter(|length| *length > 0).map(|_| answer)
        };
        assert_eq!(say("ก").as_deref(), Some("heard ก\n"));
        close();
        assert_eq!(say("x"), None);
        assert!(!folder.join("a-1").exists());
        fs::remove_dir_all(&folder).unwrap();
    }
}
