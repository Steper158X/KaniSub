//! Keys that work wherever the keyboard is, taken before a text can have
//! them. nsh does not tell the digits of the number pad from those above the
//! letters while a text is typed, so the host hands them over, where it can.

use std::{
    collections::VecDeque,
    future::poll_fn,
    sync::{
        Mutex, MutexGuard,
        atomic::{AtomicBool, Ordering},
    },
    task::{Poll, Waker},
};

/// A key by the name of its place (`Numpad5`), and whether it is held down.
pub type Key = (&'static str, bool);

static TAKES: AtomicBool = AtomicBool::new(false);
static PRESSED: Mutex<(VecDeque<Key>, Option<Waker>)> = Mutex::new((VecDeque::new(), None));

fn pressed() -> MutexGuard<'static, (VecDeque<Key>, Option<Waker>)> {
    PRESSED.lock().unwrap_or_else(|e| e.into_inner())
}

/// Whether the app wants these keys now.
pub fn take(wants: bool) {
    TAKES.store(wants, Ordering::Relaxed);
}

/// A host tells of a key. When the app takes it, nothing else may have it.
pub fn press(code: &'static str, is_repeat: bool) -> bool {
    let takes = TAKES.load(Ordering::Relaxed);
    if takes {
        let mut pressed = pressed();
        pressed.0.push_back((code, is_repeat));
        let waker = pressed.1.take();
        drop(pressed);
        waker.into_iter().for_each(Waker::wake);
    }
    takes
}

/// The next key the app took.
pub async fn next() -> Key {
    poll_fn(|context| {
        let mut pressed = pressed();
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
