//! Files opened in a file manager go to a KaniSub that is open, through a
//! socket as AI programs have one: docs/decisions/tabs.md.

use std::{
    fs::{File, TryLockError},
    io,
    path::{Path, PathBuf},
    process,
    sync::{Mutex, PoisonError},
    thread,
    time::{Duration, Instant},
};

use kanisub_ui::platform::{
    given::{self, Host},
    programs::{Closer, Meet, Windows},
};
use nsh_platform_linux::gtk4::{self as gtk, prelude::*};

use super::programs::{find_those, folder, listen_at};
use crate::data;

/// In a Flatpak each start has a room of its own, where no other is seen.
fn is_possible() -> bool {
    !Path::new("/.flatpak-info").exists()
}

pub fn host() -> Option<Host> {
    is_possible().then_some(Host { listen, is_ready, come_forward })
}

fn beginning() -> String {
    format!("files-{}-", data::address())
}

fn listen(meet: Meet) -> io::Result<Closer> {
    listen_at(folder()?.join(format!("{}{}", beginning(), process::id())), meet)
}

/// On Wayland a window comes to the front only with what the desktop gave to
/// the program the user started; without that it only asks for attention.
fn come_forward(token: &str) -> bool {
    // GTK is only for the thread that has the windows.
    let token = token.to_owned();
    gtk::glib::MainContext::default().invoke(move || present(&token));
    true
}

fn present(token: &str) {
    let windows = gtk::Window::list_toplevels();
    let window = windows.into_iter().filter_map(|window| window.downcast::<gtk::Window>().ok()).find(|window| {
        // Not a dialog or a menu of it.
        window.is_visible() && window.transient_for().is_none()
    });
    // A test run leaves the user's window alone.
    let is_background = std::env::var_os("KANISUB_BACKGROUND").is_some();
    if let Some(window) = window.filter(|_| !is_background) {
        if !token.is_empty() {
            window.set_startup_id(token);
        }
        window.present();
    }
}

/// A file manager may start a KaniSub for each of the files that are opened
/// together. The first has this until it listens, and the others wait.
static TURN: Mutex<Option<File>> = Mutex::new(None);
const LONGEST: Duration = Duration::from_secs(10);

fn is_ready() {
    TURN.lock().unwrap_or_else(PoisonError::into_inner).take();
}

/// Takes the turn. One without files does not wait for it.
fn begin(path: &Path, waits: bool) {
    let Ok(file) = File::options().create(true).truncate(false).write(true).open(path) else { return };
    let start = Instant::now();
    loop {
        match file.try_lock() {
            Ok(()) => {
                *TURN.lock().unwrap_or_else(PoisonError::into_inner) = Some(file);
                return;
            }
            Err(TryLockError::WouldBlock) if waits && start.elapsed() < LONGEST => {
                thread::sleep(Duration::from_millis(10));
            }
            Err(_) => return,
        }
    }
}

/// Gives the files to a window that is open and takes them. If there is none,
/// this one opens them.
pub fn give(files: &[PathBuf]) -> bool {
    let Some(folder) = is_possible().then(folder).and_then(Result::ok) else { return false };
    begin(&folder.join(format!("start-{}", data::address())), !files.is_empty());
    if files.is_empty() {
        return false;
    }
    let mut windows = Windows::new();
    find_those(&folder, &beginning(), &mut windows);
    let token = ["XDG_ACTIVATION_TOKEN", "DESKTOP_STARTUP_ID"].iter().find_map(|name| std::env::var(name).ok());
    let is_taken = given::give(windows, files, token.as_deref().unwrap_or_default(), |_| {});
    if is_taken {
        is_ready();
    }
    is_taken
}
