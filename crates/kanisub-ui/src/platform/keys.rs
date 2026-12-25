//! Keys that nsh cannot tell of: it takes those of the number pad for the
//! digits above the letters and has Ctrl+Q for itself. A host that sees them
//! first hands them over, by the names of [`crate::hotkeys`]: `num5`,
//! `mod+numadd`. Elsewhere there are no such keys.

use std::{
    collections::VecDeque,
    future::poll_fn,
    sync::{
        Mutex, MutexGuard,
        atomic::{AtomicBool, Ordering},
    },
    task::{Poll, Waker},
};

/// A key, and whether it is held down.
type Key = (String, bool);

struct Wants {
    keys: Vec<String>,
    /// Ctrl+Q is what nsh takes it for.
    quits: bool,
    /// The next key is asked for, whatever it is.
    asks: bool,
}

/// The component a host registers to be told of the window's thread, where the
/// keys come in. It shows nothing.
pub const LISTENER: &str = "kanisub.keys";

static HERE: AtomicBool = AtomicBool::new(false);
static WANTS: Mutex<Wants> = Mutex::new(Wants { keys: Vec::new(), quits: true, asks: false });
static PRESSED: Mutex<(VecDeque<Key>, Option<Waker>)> = Mutex::new((VecDeque::new(), None));

fn lock<T>(of: &Mutex<T>) -> MutexGuard<'_, T> {
    of.lock().unwrap_or_else(|e| e.into_inner())
}

/// A host says, before the app starts, that it hands these keys over from
/// when its [`LISTENER`] is made.
pub fn promise() {
    HERE.store(true, Ordering::Relaxed);
}

/// Whether the host hands them over.
pub fn are_here() -> bool {
    HERE.load(Ordering::Relaxed)
}

/// The keys the app wants from now on.
pub fn take(keys: Vec<String>, quits: bool) {
    let mut wants = lock(&WANTS);
    (wants.keys, wants.quits) = (keys, quits);
}

/// The user is asked for a key, until they are not.
pub fn ask(asks: bool) {
    lock(&WANTS).asks = asks;
}

/// A host tells of a key. Whether nothing else may have it.
pub fn press(key: &str, is_repeat: bool) -> bool {
    let wants = lock(&WANTS);
    let is_wanted = wants.asks || wants.keys.iter().any(|one| one == key);
    let quits = wants.quits;
    drop(wants);
    if is_wanted {
        let mut pressed = lock(&PRESSED);
        pressed.0.push_back((key.to_owned(), is_repeat));
        let waker = pressed.1.take();
        drop(pressed);
        waker.into_iter().for_each(Waker::wake);
    }
    // With Ctrl it would be a digit's key for nsh.
    let is_misread = key.starts_with("mod+") && !key.starts_with("mod+alt+") && !(key == "mod+q" && quits);
    is_wanted || is_misread
}

/// The next key the app took.
pub async fn next() -> Key {
    poll_fn(|context| {
        let mut pressed = lock(&PRESSED);
        match pressed.0.pop_front() {
            Some(key) => Poll::Ready(key),
            None => {
                pressed.1 = Some(context.waker().clone());
                Poll::Pending
            }
        }
    })
    .await
}
