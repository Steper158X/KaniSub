//! Work that must not hold up the interface.

use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
    task::{Poll, Waker},
    time::Duration,
};

#[cfg(not(target_arch = "wasm32"))]
pub use kanisub_media::step_up;
use nsh_core::prelude::*;

/// Runs `task` to its end. `spawn` alone ends it with whatever started it: a
/// save asked for in a dialog would stop when that dialog closes.
pub fn start(task: impl Future<Output = ()> + 'static) {
    Owner::detached().run(|| spawn(task));
}

/// Runs `job` away from the interface where there is a thread for it. `None`
/// when the job panicked.
pub async fn run<T: Send + 'static>(job: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    #[cfg(not(target_arch = "wasm32"))]
    return blocking(job).await.ok();
    #[cfg(target_arch = "wasm32")]
    return Some(job());
}

/// Wakes on time. nsh's timer on Windows is up to 16 ms late, a whole picture
/// of many videos; a thread that sleeps is not.
#[cfg(not(target_arch = "wasm32"))]
pub struct Alarm {
    set: std::sync::mpsc::Sender<Duration>,
    rings: Receiver<()>,
}

#[cfg(not(target_arch = "wasm32"))]
impl Alarm {
    pub fn start() -> Self {
        let (set, waits) = std::sync::mpsc::channel();
        let (ring, rings) = mail();
        let run = move || {
            step_up();
            while let Ok(wait) = waits.recv() {
                std::thread::sleep(wait);
                ring.send(());
            }
        };
        if let Err(error) = std::thread::Builder::new().name("alarm".into()).spawn(run) {
            log::error!("no thread for an alarm: {error}");
        }
        Alarm { set, rings }
    }

    pub async fn after(&mut self, wait: Duration) {
        if self.set.send(wait).is_err() || self.rings.next().await.is_none() {
            timer(wait).await;
        }
    }
}

#[cfg(target_arch = "wasm32")]
pub struct Alarm;

#[cfg(target_arch = "wasm32")]
impl Alarm {
    pub fn start() -> Self {
        Alarm
    }

    pub async fn after(&mut self, wait: Duration) {
        timer(wait).await;
    }
}

/// A way for other threads to tell the interface something: they cannot call
/// it themselves.
pub fn mail<T>() -> (Sender<T>, Receiver<T>) {
    let mail = Arc::new(Mutex::new(Mail { letters: VecDeque::new(), waker: None, senders: 1 }));
    (Sender(mail.clone()), Receiver(mail))
}

struct Mail<T> {
    letters: VecDeque<T>,
    waker: Option<Waker>,
    senders: usize,
}

pub struct Sender<T>(Arc<Mutex<Mail<T>>>);
pub struct Receiver<T>(Arc<Mutex<Mail<T>>>);

impl<T> Mail<T> {
    fn change(mail: &Mutex<Self>, change: impl FnOnce(&mut Self)) {
        let mut mail = mail.lock().unwrap_or_else(|e| e.into_inner());
        change(&mut mail);
        let waker = mail.waker.take();
        drop(mail);
        waker.into_iter().for_each(Waker::wake);
    }
}

impl<T> Sender<T> {
    pub fn send(&self, letter: T) {
        Mail::change(&self.0, |mail| mail.letters.push_back(letter));
    }
}

impl<T> Clone for Sender<T> {
    fn clone(&self) -> Self {
        Mail::change(&self.0, |mail| mail.senders += 1);
        Sender(self.0.clone())
    }
}

impl<T> Drop for Sender<T> {
    fn drop(&mut self) {
        Mail::change(&self.0, |mail| mail.senders -= 1);
    }
}

impl<T> Receiver<T> {
    /// The next letter. `None` when there is nobody left to send one.
    pub async fn next(&mut self) -> Option<T> {
        std::future::poll_fn(|context| {
            let mut mail = self.0.lock().unwrap_or_else(|e| e.into_inner());
            match mail.letters.pop_front() {
                None if mail.senders > 0 => {
                    mail.waker = Some(context.waker().clone());
                    Poll::Pending
                }
                letter => Poll::Ready(letter),
            }
        })
        .await
    }
}
