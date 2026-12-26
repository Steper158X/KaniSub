//! How AI programs reach this one. The host has a way for the programs of the
//! same user and nobody else, a named pipe or a socket in a folder of theirs;
//! where it tells of none, as a browser and a Flatpak do, there is nothing of
//! this in the interface: docs/decisions/ai-programs.md.

use std::{
    collections::BTreeMap,
    io::{self, BufReader, Read, Write},
    sync::{Arc, OnceLock},
};

/// A line to another program: one side asks, the other answers.
pub trait Talk: Read + Write + Send {}

impl<T: Read + Write + Send> Talk for T {}

/// Is called for every program that comes, on a thread of its own, and leaves
/// when that is gone.
pub type Meet = Arc<dyn Fn(Box<dyn Talk>) + Send + Sync>;

/// Ends the listening and every talk. It waits for nothing.
pub type Closer = Box<dyn FnOnce() + Send>;

/// The windows of KaniSub that are open and let programs in, by names the host
/// gives them.
pub type Windows = BTreeMap<String, BufReader<Box<dyn Talk>>>;

#[derive(Debug, Clone, Copy)]
pub struct Host {
    pub listen: fn(Meet) -> io::Result<Closer>,
    /// The file an AI program has to start to come here.
    pub program: fn() -> Option<String>,
}

static HOST: OnceLock<Host> = OnceLock::new();

/// Said once, before the app starts.
pub fn host_with(host: Host) {
    let _ = HOST.set(host);
}

pub(crate) fn host() -> Option<Host> {
    HOST.get().copied()
}

/// Whether AI programs can come here at all.
pub(crate) fn are_possible() -> bool {
    cfg!(test) || host().is_some()
}

/// The file an AI program has to start, and what it has to say to it.
pub(crate) fn program() -> Option<String> {
    match host() {
        Some(host) => (host.program)(),
        None => cfg!(test).then(|| r"C:\Program Files\KaniSub\KaniSub.exe".to_owned()),
    }
}
