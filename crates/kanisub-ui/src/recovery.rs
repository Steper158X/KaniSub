//! Recovery copies of the open script: writes them in time, and tells what
//! there is to restore. What to keep and when is decided in
//! [`kanisub_core::recovery`]; the files are [`platform::recovery`]'s.
//!
//! [`platform::recovery`]: crate::platform::recovery

use std::time::Duration;

use kanisub_core::{
    Format, ass, original,
    recovery::{Autosave, Kind, Session, copy_name},
};
use nsh_core::prelude::*;

use crate::{
    editor::Editor,
    platform::{
        files::Place,
        recovery::{Crashed, Folder},
        work,
    },
    scripts::File,
};

/// How long the clock is trusted for: it may be set back, or the computer
/// may sleep.
const PATIENCE: u64 = 10_000;

/// A copy to choose from.
#[derive(Debug, Clone, PartialEq)]
pub struct Copy {
    /// Its file in the recovery folder.
    pub file: String,
    /// What the script was called.
    pub name: String,
    /// Where the script is, if that is known.
    pub origin: String,
    pub kind: Kind,
    /// In the user's time.
    pub time: String,
    pub lines: usize,
}

#[derive(Default)]
struct State {
    folder: Option<Folder>,
    autosave: Autosave,
    session: Session,
    /// How often the session was written, to tell the last.
    written: u64,
    /// A task waits for the next copy to be due.
    waiting: bool,
    crashed: Vec<Crashed>,
}

#[derive(Clone, Copy)]
pub struct Keeper(Stored<State>, Signal<bool>);

impl PartialEq for Keeper {
    /// Each tab has one.
    fn eq(&self, other: &Self) -> bool {
        self.1 == other.1
    }
}

/// The file with the original of a copy.
fn original_of(copy: &str) -> String {
    format!("{copy}.{}", original::EXTENSION)
}

fn now() -> u64 {
    nsh_core::time::unix_ms().max(0.0) as u64
}

impl Keeper {
    pub fn new() -> Self {
        Keeper(stored(State::default()), signal(false))
    }

    /// Whether copies are kept: a browser has no place for them.
    pub fn is_on(self) -> bool {
        self.1.get()
    }

    /// Takes the folder into use. Until then nothing is written.
    pub async fn start(self, editor: Editor) {
        let Some(folder) = Folder::at_home() else { return };
        let folder = work::run(move || folder.claim(now()))
            .await
            .and_then(|claimed| claimed.inspect_err(|error| log::warn!("no recovery copies: {error}")).ok());
        if folder.is_none() {
            editor.status.set(crate::editor::Status::NoCopy);
        }
        self.1.set(folder.is_some());
        self.0.with(|state| state.folder = folder);
        self.write_session().await;
        self.wait(editor);
    }

    /// Another script is open: `copy` is where its unsaved work is.
    pub fn opened(self, file: &File, revision: u64, copy: Option<Copy>) {
        self.0.with(|state| {
            state.autosave = Autosave::new(revision);
            state.session.copy = copy.filter(|copy| copy.kind == Kind::Autosave).map(|copy| copy.file);
        });
        self.now_in(file);
    }

    fn now_in(self, file: &File) {
        self.0.with(|state| {
            state.session.name.clone_from(&file.name);
            state.session.place = file.place.as_ref().and_then(Place::key).unwrap_or_else(|| file.origin.clone());
        });
        work::start(self.write_session());
    }

    /// After every edit, undo and redo.
    pub fn edited(self, editor: Editor, revision: u64) {
        self.0.with(|state| state.autosave.edited(revision, now()));
        self.wait(editor);
    }

    pub fn saved(self, file: &File, revision: u64) {
        self.0.with(|state| {
            state.autosave.saved(revision);
            state.session.copy = None;
        });
        self.now_in(file);
    }

    /// Writes copies when they are due, for as long as there are changes
    /// without one.
    fn wait(self, editor: Editor) {
        let has_to = self.0.with(|state| {
            let has_to = !state.waiting && state.folder.is_some() && state.autosave.due_at().is_some();
            state.waiting |= has_to;
            has_to
        });
        if !has_to {
            return;
        }
        work::start(async move {
            while let Some(due) = self.0.with(|state| state.autosave.due_at()) {
                if self.0.with(|state| state.autosave.start(now())) {
                    self.write_copy(editor).await;
                } else {
                    let left = due.saturating_sub(now()).clamp(1, PATIENCE);
                    timer(Duration::from_millis(left)).await;
                }
            }
            self.0.with(|state| state.waiting = false);
        });
    }

    async fn write_copy(self, editor: Editor) {
        let time = now();
        let opened = editor.opened.get_untracked();
        let script = editor.document();
        let Some((folder, name)) = self.0.with(|state| {
            let folder = state.folder.clone()?;
            let session = &state.session;
            let name = if session.name.is_empty() { t!("file.untitled") } else { session.name.clone() };
            // Those of different new scripts are not versions of one.
            let place = if session.place.is_empty() { folder.owner() } else { &session.place };
            let name = copy_name(&name, place, Kind::Autosave, time);
            Some((folder, name))
        }) else {
            return;
        };
        let file = name.clone();
        let is_translation = editor.file.with_untracked(|file| file.is_translation);
        let written = work::run(move || {
            // The original first: a copy that is there has all it needs.
            if let Some(original) = original::write(&script, Format::Ass).filter(|_| is_translation) {
                folder.write(&original_of(&file), original.as_bytes())?;
            }
            folder.write(&file, ass::write(&script).as_bytes())
        })
        .await;
        let is_written = matches!(written, Some(Ok(())));
        if !is_written {
            log::warn!("no recovery copy: {written:?}");
            editor.status.set(crate::editor::Status::NoCopy);
        }
        // It is of no use to the script that is open by now.
        if editor.opened.get_untracked() == opened {
            self.0.with(|state| {
                state.autosave.written(is_written, now());
                if is_written {
                    state.session.copy = Some(name);
                }
            });
            self.write_session().await;
        }
        self.prune().await;
    }

    async fn write_session(self) {
        let Some((folder, session, number)) = self.0.with(|state| {
            let folder = state.folder.clone()?;
            folder.owner().clone_into(&mut state.session.owner);
            state.written += 1;
            Some((folder, state.session.clone(), state.written))
        }) else {
            return;
        };
        if let Some(Err(error)) = work::run(move || folder.write_session(number, &session)).await {
            log::warn!("the session could not be kept: {error}");
        }
    }

    /// Copies the file at `place` before KaniSub writes over it. Whether there
    /// is a copy now.
    pub async fn keep_original(self, name: &str, place: Place) -> bool {
        let Some(folder) = self.0.with(|state| state.folder.clone()) else { return false };
        let copy = copy_name(name, &place.key().unwrap_or_default(), Kind::Original, now());
        let kept = work::run(move || folder.copy_in(&place, &copy)).await;
        if let Some(Err(error)) = &kept {
            log::warn!("no copy of the file as it was: {error}");
        }
        matches!(kept, Some(Ok(())))
    }

    /// The program ends as it should.
    pub async fn end(self) {
        if let Some(folder) = self.0.with(|state| state.folder.take()) {
            work::run(move || folder.leave()).await;
        }
    }

    // --- Restoring ---

    pub async fn read(self, file: String) -> Result<Vec<u8>, String> {
        let folder = self.0.with(|state| state.folder.clone()).ok_or("there are no recovery copies")?;
        let bytes = work::run(move || folder.read(&file)).await.ok_or("the copy could not be read")?;
        bytes.map_err(|error| error.to_string())
    }

    /// What a copy is a translation of, if it is one.
    pub async fn read_original(self, copy: &str) -> Option<Vec<u8>> {
        self.read(original_of(copy)).await.ok()
    }

    /// The unsaved work of every KaniSub that did not end properly.
    pub async fn crashed(self) -> Vec<Copy> {
        let Some(folder) = self.0.with(|state| state.folder.clone()) else { return Vec::new() };
        let Some((crashed, copies)) = work::run(move || {
            let crashed = folder.crashed();
            let mut copies = crashed.iter().filter_map(|crashed| folder.last_copy(crashed)).collect::<Vec<_>>();
            // The newest first.
            copies.sort_by(|a, b| b.time.cmp(&a.time));
            (crashed, copies)
        })
        .await
        else {
            return Vec::new();
        };
        self.0.with(|state| state.crashed = crashed);
        if copies.is_empty() {
            self.forget_crashed(None).await;
        }
        copies
    }

    /// They were offered: not again at the next start. The copies stay. When
    /// some were `chosen`, the others are still to be.
    pub async fn forget_crashed(self, chosen: Option<Vec<String>>) {
        let crashed = self.0.with(|state| std::mem::take(&mut state.crashed));
        if let Some(folder) = self.0.with(|state| state.folder.clone()) {
            work::run(move || folder.forget(crashed, chosen.as_deref())).await;
        }
    }

    /// All copies, the newest first.
    pub async fn copies(self) -> Vec<Copy> {
        let Some(folder) = self.0.with(|state| state.folder.clone()) else { return Vec::new() };
        work::run(move || folder.copies()).await.unwrap_or_default()
    }

    /// Deletes the copies that are no longer worth their room.
    pub async fn prune(self) {
        if let Some(folder) = self.0.with(|state| state.folder.clone()) {
            work::run(move || folder.prune(now())).await;
        }
    }
}
