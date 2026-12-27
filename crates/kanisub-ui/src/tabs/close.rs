//! Closing tabs and the window. Nothing unsaved goes without a question, and
//! one that could not be saved keeps everything open.

use std::time::Duration;

use kanisub_core::{Document, History, Proposals, Selection};
use nsh_core::{element::desktop, prelude::*};

use super::{Tab, Window};
use crate::{
    editor::{Editor, Modal, Status},
    platform::{glossary, work},
    scripts::File,
};

/// Which of several unsaved files to save, by their tabs. The changes in the
/// others are given up.
pub type Leave = Vec<u32>;

/// Tabs whose changes the user gave up, and what was in them then.
type GivenUp = Vec<(Editor, (u32, u64))>;

impl Window {
    /// Whether these may go: none has unsaved changes, or the user saved them
    /// or let go of them, which is added to `given_up`. What the user writes
    /// while the others are saved is asked about too.
    async fn may_leave(self, these: &[Editor], given_up: &mut GivenUp) -> bool {
        loop {
            for editor in these {
                // Not in the middle of writing a file.
                while editor.saving.get_untracked() {
                    timer(Duration::from_millis(10)).await;
                }
            }
            let is_unsaved = |editor: &Editor| {
                editor.is_there() && editor.dirty.get_untracked() && !given_up.contains(&(*editor, editor.state()))
            };
            let unsaved: Vec<Editor> = these.iter().copied().filter(is_unsaved).collect();
            match unsaved[..] {
                [] => return true,
                [one] => {
                    if !self.show(one) || !one.may_lose().await {
                        return false;
                    }
                    given_up.push((one, one.state()));
                }
                _ => {
                    let (now, given) = (self.editor_now(), unsaved.clone());
                    let Some(chosen) = now.ask(|answer| Modal::Leave { unsaved: given, answer }).await else {
                        return false;
                    };
                    let (saved, others): (Vec<_>, Vec<_>) =
                        unsaved.into_iter().partition(|editor| chosen.contains(&editor.tab));
                    given_up.extend(others.into_iter().map(|editor| (editor, editor.state())));
                    for editor in saved {
                        if editor.is_there() && !self.save_one(editor).await {
                            return false;
                        }
                    }
                }
            }
        }
    }

    /// Saves a tab wherever it is. One that has something to ask comes into
    /// view. Whether all of it is in its file now.
    async fn save_one(self, editor: Editor) -> bool {
        if editor.file.with_untracked(|file| file.place.is_none()) {
            self.show(editor);
        }
        let is_over = signal(false);
        work::start(async move {
            while !is_over.get_untracked() {
                if editor.modal.with_untracked(Option::is_some) {
                    self.show(editor);
                }
                timer(Duration::from_millis(20)).await;
            }
        });
        let is_saved = editor.write(false).await && !editor.dirty.get_untracked();
        is_over.set(true);
        if !is_saved {
            // Why it could not be is said there.
            self.show(editor);
        }
        is_saved
    }

    /// Saves every file with unsaved changes. It stops at the first that could
    /// not be.
    pub fn save_all(self) {
        work::start(async move {
            let from = self.editor_now();
            let unsaved: Vec<Editor> =
                self.editors_now().into_iter().filter(|editor| editor.dirty.get_untracked()).collect();
            let count = unsaved.len();
            for editor in unsaved {
                if editor.is_there() && !self.save_one(editor).await {
                    return;
                }
            }
            if from.is_there() && count > 0 && self.show(from) {
                from.status.set(Status::AllSaved(count));
            }
        });
    }

    /// Any file has changes that are not saved.
    pub fn is_any_unsaved(self) -> bool {
        self.editors().into_iter().any(|editor| editor.dirty.get())
    }

    /// Closes these tabs, after asking about what is not saved in them.
    pub fn close(self, these: Vec<Editor>) {
        if self.is_held() {
            return;
        }
        work::start(async move {
            let mut given_up = GivenUp::new();
            if !self.may_leave(&these, &mut given_up).await {
                return;
            }
            for editor in these {
                // The one before took a moment to go.
                if !self.may_leave(&[editor], &mut given_up).await {
                    return;
                }
                self.remove(editor).await;
            }
        });
    }

    pub fn close_others(self, but: Editor) {
        self.close(self.editors_now().into_iter().filter(|editor| *editor != but).collect());
    }

    /// A dialog is open over the tab in view: no other can be chosen.
    pub fn is_held(self) -> bool {
        self.editor_now().modal.with_untracked(Option::is_some)
    }

    /// Takes a tab away, whatever is in it. There is always one: after the last
    /// comes an empty one.
    pub(super) async fn remove(self, editor: Editor) {
        if !editor.is_there() {
            return;
        }
        editor.remember_view();
        let all = self.editors_now();
        let at = all.iter().position(|one| *one == editor).unwrap_or_default();
        if editor.is_in_view_now() {
            let before = self.before.get_untracked();
            let next = all.iter().find(|one| one.tab == before && **one != editor);
            let next = next.or_else(|| all.get(at + 1)).or_else(|| all.get(at.wrapping_sub(1))).copied();
            let next = next.unwrap_or_else(|| self.add(editor));
            // Its dialogs go with it.
            editor.modal.set(None);
            self.bring(editor, next);
        }
        let mut gone = None;
        self.tabs.update(|tabs| {
            if let Some(at) = tabs.iter().position(|tab| tab.editor == editor) {
                gone = Some(tabs.remove(at));
            }
        });
        let Some(Tab { follows, .. }) = gone else { return };
        editor.modal.set(None);
        editor.video.close(editor);
        editor.audio.close();
        editor.programs.keep(editor).await;
        editor.check.keep(editor).await;
        editor.glossary.keep().await;
        editor.glossary.close();
        editor.keeper.end().await;
        follows.dispose();
        editor.empty();
    }

    // --- The window ---

    pub fn quit(self) {
        let all = self.editors_now();
        self.editor_now().remember_view();
        // A browser lets a page go only when it is told at once.
        let is_free = |editor: &Editor| {
            let is_kept = !untracked(|| editor.keeper.is_on()) && !editor.glossary.is_due();
            !editor.dirty.get_untracked() && !editor.saving.get_untracked() && is_kept
        };
        if all.iter().all(is_free) && !glossary::is_only_here() {
            return desktop::quit();
        }
        // It asks the user itself, and the page stays or is gone. A question of
        // ours would only come after that.
        if cfg!(target_arch = "wasm32") {
            return;
        }
        work::start(async move {
            let mut given_up = GivenUp::new();
            if !self.may_leave(&all, &mut given_up).await {
                return desktop::cancel_quit_request();
            }
            for editor in &all {
                editor.programs.keep(*editor).await;
                editor.check.keep(*editor).await;
                editor.glossary.keep().await;
            }
            // That took a moment too.
            if !self.may_leave(&all, &mut given_up).await {
                return desktop::cancel_quit_request();
            }
            for editor in all {
                editor.dirty.set(false);
                editor.keeper.end().await;
            }
            desktop::quit();
        });
    }
}

impl Editor {
    /// Lets go of all that is large. Work that is still on its way finds an
    /// empty script, and nobody looks at what it does there.
    fn empty(self) {
        batch(|| {
            self.history.update(|now| *now = History::new(Document::default()));
            self.selection.set(Selection::at(0));
            self.file.set(File::default());
            self.programs.proposals.set(Proposals::default());
            self.styles.set(Vec::new());
            self.forget();
        });
    }
}
