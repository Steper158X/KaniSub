//! Files opened in Explorer go to a KaniSub that is open, through a named pipe
//! as AI programs have one: docs/decisions/tabs.md.

use std::{
    io,
    os::windows::io::OwnedHandle,
    path::PathBuf,
    process,
    sync::{Mutex, PoisonError},
    thread,
    time::{Duration, Instant},
};

use kanisub_ui::platform::{
    given::{self, Host},
    programs::{Closer, Meet, Windows},
};
use windows::{Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow, core::HSTRING};

use super::programs::{FOLDER, end, find_those, listen_at, user};
use crate::data;

#[allow(clippy::unnecessary_wraps, reason = "on Linux there may be none")]
pub fn host() -> Option<Host> {
    // nsh brings the window forward itself.
    Some(Host { listen, is_ready, come_forward: |_| false })
}

fn beginning() -> String {
    format!("KaniSub-files-{}-", data::address())
}

fn listen(meet: Meet) -> io::Result<Closer> {
    listen_at(&format!("{FOLDER}{}{}", beginning(), process::id()), meet)
}

/// Explorer starts a KaniSub for each of the files that are opened together.
/// The first has this until it listens, and the others wait for that: only one
/// can make the first end of a pipe, and it goes with who made it.
static TURN: Mutex<Option<OwnedHandle>> = Mutex::new(None);
const LONGEST: Duration = Duration::from_secs(10);

fn is_ready() {
    TURN.lock().unwrap_or_else(PoisonError::into_inner).take();
}

/// Takes the turn. One without files does not wait for it.
fn begin(name: &str, waits: bool) {
    let Ok(user) = user() else { return };
    let (name, start) = (HSTRING::from(name), Instant::now());
    loop {
        if let Ok(turn) = end(&name, &user, true) {
            *TURN.lock().unwrap_or_else(PoisonError::into_inner) = Some(turn);
            return;
        }
        if !waits || start.elapsed() > LONGEST {
            return;
        }
        thread::sleep(Duration::from_millis(10));
    }
}

/// Gives the files to a window that is open and takes them. If there is none,
/// this one opens them.
pub fn give(files: &[PathBuf]) -> bool {
    begin(&format!("{FOLDER}KaniSub-start-{}", data::address()), !files.is_empty());
    if files.is_empty() {
        return false;
    }
    let mut windows = Windows::new();
    find_those(&beginning(), &mut windows);
    let may_come_forward = |name: &str| {
        // The user is with this one now, which may let another come forward.
        if let Some(process) = name.rsplit('-').next().and_then(|number| number.parse().ok()) {
            // SAFETY: a plain call.
            let _ = unsafe { AllowSetForegroundWindow(process) };
        }
    };
    let is_taken = given::give(windows, files, "", may_come_forward);
    if is_taken {
        is_ready();
    }
    is_taken
}
