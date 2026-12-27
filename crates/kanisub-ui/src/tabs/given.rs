//! Files from Explorer or a file manager come into this window, as long as the
//! user has them in tabs.

use std::{cell::RefCell, rc::Rc};

use nsh_core::{element::desktop, prelude::*};

use super::Window;
use crate::{
    platform::{
        files,
        given::{self, Given, Host},
        programs::Closer,
        work,
    },
    settings::OpenIn,
};

fn end(closer: &RefCell<Option<Closer>>) {
    let closer = closer.borrow_mut().take();
    if let Some(close) = closer {
        close();
    }
}

/// Called where the window is: there it can be brought forward.
pub fn follow(window: Window) {
    let Some(host) = given::host() else { return };
    let here = desktop::current_window();
    given::is_used_now();
    let (tell, told) = work::mail::<Given>();
    let meet = given::meet(move |given| tell.send(given));
    // No signal: it is closed also when the window ends, and they are gone then.
    let closer = Rc::new(RefCell::new(None::<Closer>));
    let last = closer.clone();
    effect(move || {
        let is_on = window.settings.open_in.get() == OpenIn::Tabs;
        end(&closer);
        if is_on {
            match (host.listen)(meet.clone()) {
                Ok(new) => *closer.borrow_mut() = Some(new),
                Err(error) => log::warn!("files opened elsewhere cannot come here: {error}"),
            }
        }
        (host.is_ready)();
    });
    cleanup(move || end(&last));
    let told = RefCell::new(Some(told));
    let seen = here.clone();
    effect(move || {
        let Some(state) = seen.state() else { return };
        if state.focused {
            given::is_used_now();
        }
        // What asks a window to come forward before it was ever seen can keep
        // it from showing at all. Until then they wait in the letters.
        if state.visible
            && let Some(told) = told.take()
        {
            work::start(take(window, here.clone(), host, told));
        }
    });
}

async fn take(window: Window, here: desktop::WindowRef, host: Host, mut told: work::Receiver<Given>) {
    while let Some(Given { files, token, taken }) = told.next().await {
        // It may have waited too long and opened them itself.
        if taken.try_send(()).is_err() {
            continue;
        }
        if !(host.come_forward)(&token) {
            here.focus();
        }
        let files = files.into_iter().filter_map(|file| files::Place::of(file.to_str()?));
        let files = files.map(files::Picked::There).collect();
        work::start(async move { window.open_together(window.editor_now(), files).await });
    }
}
