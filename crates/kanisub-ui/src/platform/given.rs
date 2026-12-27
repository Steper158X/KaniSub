//! Files that the user opens elsewhere, in Explorer or a file manager: the
//! KaniSub that is started for them gives them to one that is open, if that
//! opens files in tabs, and ends. Each window listens in a place of its own,
//! which is found as those for AI programs are: docs/decisions/tabs.md.

use std::{
    io::{self, BufReader, Write},
    path::PathBuf,
    sync::{
        Arc, OnceLock,
        atomic::{AtomicU64, Ordering::Relaxed},
        mpsc,
    },
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use serde_json::{Value, json};

use super::programs::{Closer, Meet, Talk, Windows};
use crate::programs::mcp::read_line;

/// How long the interface may take to say that it has them. It may stand still
/// for something else, and then they are opened by the one that was started.
const PATIENCE: Duration = Duration::from_secs(5);
/// How long the one that was started tries.
const LONGEST: Duration = Duration::from_secs(8);

#[derive(Debug, Clone, Copy)]
pub struct Host {
    pub listen: fn(Meet) -> io::Result<Closer>,
    /// This one listens now, or never will: the next that is started may look
    /// who is there.
    pub is_ready: fn(),
    /// Brings the window forward, with what the system gave to the one that
    /// was started for it. `false` where the window can do so itself.
    pub come_forward: fn(&str) -> bool,
}

static HOST: OnceLock<Host> = OnceLock::new();

/// Said once, before the app starts.
pub fn host_with(host: Host) {
    let _ = HOST.set(host);
}

pub(crate) fn host() -> Option<Host> {
    HOST.get().copied()
}

/// When the user was last in this window, in milliseconds since 1970: files go
/// where that is latest.
static USED: AtomicU64 = AtomicU64::new(0);

pub(crate) fn is_used_now() {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    USED.store(now.as_millis() as u64, Relaxed);
}

/// What another KaniSub was started for.
pub struct Given {
    pub files: Vec<PathBuf>,
    /// What the system lets a window come forward with.
    pub token: String,
    /// Is told whether they are taken. Nobody listens any more when it took
    /// too long.
    pub taken: mpsc::SyncSender<()>,
}

/// Lets others give files, on a thread for each.
pub(crate) fn meet(take: impl Fn(Given) + Send + Sync + 'static) -> Meet {
    Arc::new(move |talk| {
        let mut talk = BufReader::new(talk);
        while let Some(line) = read_line(&mut talk) {
            let Ok(asked) = serde_json::from_str::<Value>(&line) else { return };
            let answer = match asked["files"].as_array() {
                None => json!({ "used": USED.load(Relaxed) }),
                Some(files) => {
                    let files = files.iter().filter_map(|file| file.as_str().map(PathBuf::from)).collect();
                    let token = asked["token"].as_str().unwrap_or_default().to_owned();
                    let (taken, is_taken) = mpsc::sync_channel(1);
                    take(Given { files, token, taken });
                    json!({ "taken": is_taken.recv_timeout(PATIENCE).is_ok() })
                }
            };
            if writeln!(talk.get_mut(), "{answer}").and_then(|()| talk.get_mut().flush()).is_err() {
                return;
            }
        }
    })
}

fn ask(window: &mut BufReader<Box<dyn Talk>>, question: &Value) -> Option<Value> {
    writeln!(window.get_mut(), "{question}").and_then(|()| window.get_mut().flush()).ok()?;
    serde_json::from_str(&read_line(window)?).ok()
}

/// Gives files to the one of these windows that was used last; `before` is
/// told which that is. Whether it took them.
pub fn give(windows: Windows, files: &[PathBuf], token: &str, before: impl Fn(&str) + Send + 'static) -> bool {
    let names: Option<Vec<&str>> = files.iter().map(|file| file.to_str()).collect();
    let Some(names) = names.filter(|names| !names.is_empty() && !windows.is_empty()) else { return false };
    let question = json!({ "files": names, "token": token });
    let (tell, told) = mpsc::channel();
    // Not here: a window that hangs would keep this one waiting for good.
    let giving = move || {
        let mut all: Vec<_> = windows
            .into_iter()
            .filter_map(|(name, mut window)| Some((ask(&mut window, &json!({}))?["used"].as_u64()?, name, window)))
            .collect();
        all.sort_by_key(|(used, ..)| std::cmp::Reverse(*used));
        let is_taken = all.iter_mut().any(|(_, name, window)| {
            before(name);
            ask(window, &question).is_some_and(|answer| answer["taken"] == true)
        });
        let _ = tell.send(is_taken);
    };
    thread::Builder::new().name("give".into()).spawn(giving).is_ok() && told.recv_timeout(LONGEST) == Ok(true)
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;

    #[test]
    fn a_window_that_hangs_gets_nothing_and_opens_nothing_later() {
        let given = Arc::new(Mutex::new(None));
        let kept = given.clone();
        let meet = meet(move |new| *kept.lock().unwrap() = Some(new));
        let (to_window, to_other) = (io::pipe().unwrap(), io::pipe().unwrap());
        /// Both ends as one.
        struct End(io::PipeReader, io::PipeWriter);
        impl io::Read for End {
            fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
                self.0.read(into)
            }
        }
        impl Write for End {
            fn write(&mut self, from: &[u8]) -> io::Result<usize> {
                self.1.write(from)
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }
        thread::spawn(move || meet(Box::new(End(to_window.0, to_other.1))));
        let window: Box<dyn Talk> = Box::new(End(to_other.0, to_window.1));
        let windows = Windows::from([("a-1".to_owned(), BufReader::new(window))]);
        assert!(!give(windows, &["a.srt".into()], "", |name| assert_eq!(name, "a-1")));
        let late = given.lock().unwrap().take().unwrap();
        assert_eq!(late.files, [PathBuf::from("a.srt")]);
        assert!(late.taken.try_send(()).is_err(), "it would be open twice");
    }
}
