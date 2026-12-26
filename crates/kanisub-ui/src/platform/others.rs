//! What one window of KaniSub tells the others that are open. Each is a
//! program of its own, and reads what is kept only when it starts. So what
//! holds for all at once is also written into a small file for each such
//! setting, in the folder `told` of the app's data; the host wakes when
//! something changes in there, and until then this costs nothing. Without a
//! host that can, as in a browser, the others know it when they start.

use std::{
    io,
    path::Path,
    sync::{Arc, OnceLock},
};

/// Calls this, on a thread of its own, each time a file in the folder changed.
pub type Watch = fn(&Path, Arc<dyn Fn() + Send + Sync>) -> io::Result<()>;

static WATCH: OnceLock<Watch> = OnceLock::new();

/// Said once, before the app starts.
pub fn watch_with(watch: Watch) {
    let _ = WATCH.set(watch);
}

/// Hears what the others say of `name`, and the way to tell them. A browser
/// has no others.
#[cfg(target_arch = "wasm32")]
pub fn follow(_: &'static str, _: impl Fn(String) + 'static) -> impl Fn(String) + 'static {
    |_| {}
}

#[cfg(not(target_arch = "wasm32"))]
pub fn follow(name: &'static str, heard: impl Fn(String) + 'static) -> impl Fn(String) + 'static {
    use std::{
        fs,
        hash::{BuildHasher, RandomState},
        sync::Mutex,
    };

    use super::{files::write_whole, work};

    let (tell, mut told) = work::mail::<String>();
    let ways = WATCH.get().zip(nsh_core::prelude::data_dir());
    if let Some((watch, folder)) = ways {
        let folder = folder.join("told");
        let file = folder.join(name);
        let (hear, mut news) = work::mail();
        let (from, last) = (file.clone(), Mutex::new(String::new()));
        // Whoever wrote last is right, also for whoever had told something
        // else in the same moment. A change is told more than once.
        let look = move || {
            let now = fs::read_to_string(&from).unwrap_or_default();
            let mut last = last.lock().unwrap_or_else(|e| e.into_inner());
            if let Some((_, text)) = now.split_once(' ').filter(|_| now != *last) {
                hear.send(text.to_owned());
                *last = now;
            }
        };
        let ready = fs::create_dir_all(&folder).and_then(|()| watch(&folder, Arc::new(look)));
        if let Err(error) = ready {
            log::warn!("the other windows are not heard: {error}");
        }
        work::start(async move {
            while let Some(text) = news.next().await {
                heard(text);
            }
        });
        // One after the other: the last one is what counts.
        work::start(async move {
            while let Some(text) = told.next().await {
                // No two are the same.
                let number = RandomState::new().hash_one(std::process::id());
                let (file, text) = (file.clone(), format!("{number:016x} {text}"));
                if let Some(Err(error)) = work::run(move || write_whole(&file, text.as_bytes())).await {
                    log::warn!("the other windows could not be told: {error}");
                }
            }
        });
    }
    move |text| tell.send(text)
}
