//! Files that say more of a video than it does itself: when its frames are,
//! and where its scenes begin.

use std::{sync::Arc, time::Duration};

use kanisub_core::timecodes::{Framerate, parse_keyframes};
use nsh_core::prelude::*;

use super::{Stage, Video};
use crate::{
    editor::{Editor, Status},
    platform::{
        files::{self, Opened, Place},
        work,
    },
};

/// What such a file says.
#[derive(Clone)]
pub struct Table<T> {
    pub name: String,
    pub place: Option<Place>,
    pub what: Arc<T>,
}

/// Which of the two is wanted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TableKind {
    Timecodes,
    Keyframes,
}

use TableKind::{Keyframes, Timecodes};

/// The extensions Aegisub offers for them.
pub const EXTENSIONS: [&str; 4] = ["txt", "log", "pass", "stats"];

enum Parsed {
    Timecodes(Framerate),
    Keyframes(Vec<i32>),
}

fn parse(bytes: &[u8], wanted: Option<TableKind>) -> Option<Parsed> {
    let text = String::from_utf8_lossy(bytes);
    let timecodes = || Framerate::parse(&text).ok().map(Parsed::Timecodes);
    let keyframes = || parse_keyframes(&text).ok().map(Parsed::Keyframes);
    match wanted {
        Some(Timecodes) => timecodes(),
        Some(Keyframes) => keyframes(),
        // Their names do not tell them apart.
        None => timecodes().or_else(keyframes),
    }
}

impl Video {
    /// Asks for a file and uses it.
    pub fn choose_table(self, editor: Editor, kind: TableKind) {
        work::start(async move {
            let (name, extensions) = match kind {
                Timecodes => (t!("timecodes.files"), vec!["txt"]),
                Keyframes => (t!("keyframes.files"), EXTENSIONS.to_vec()),
            };
            match files::open(vec![(name, extensions), (t!("file.any"), vec!["*"])]).await {
                Ok(Some(file)) => {
                    let name = file.name.clone();
                    if self.use_table(editor, file, Some(kind)).await.is_some() {
                        editor.status.set(Status::NoTable(kind, name));
                    }
                }
                Ok(None) => {}
                Err(error) => editor.status.set(Status::Failed(error.into())),
            }
        });
    }

    /// Uses a file, or gives it back when it is none of the `wanted` kind, or
    /// of either.
    pub(crate) async fn use_table(self, editor: Editor, file: Opened, wanted: Option<TableKind>) -> Option<Opened> {
        let turn = self.turn.get_untracked();
        let done = work::run(move || (parse(&file.bytes, wanted), file)).await;
        let (parsed, file) = done?;
        let Some(parsed) = parsed else { return Some(file) };
        // It is about the video that is about to open.
        while matches!(self.stage.get_untracked(), Stage::Opening(_)) {
            timer(Duration::from_millis(20)).await;
        }
        // Another video has other frames.
        if self.turn.get_untracked() != turn {
            return None;
        }
        let Opened { name, place, .. } = file;
        match parsed {
            Parsed::Timecodes(rate) => {
                editor.status.set(Status::Timecodes(name.clone(), format!("{:.3}", rate.fps())));
                // The same frame stays, wherever it is in time now.
                let frame = untracked(|| self.frame_at(editor.time.get()));
                batch(|| {
                    self.timecodes.set(Some(Table { name, place, what: Arc::new(rate) }));
                    self.are_timecodes_linked.set(true);
                    if self.is_open_now() {
                        editor.seek_frame(frame);
                    }
                });
            }
            Parsed::Keyframes(keys) => {
                editor.status.set(Status::Keyframes(name.clone(), keys.len()));
                self.keyframe_file.set(Some(Table { name, place, what: Arc::new(keys) }));
                self.are_keyframes_linked.set(true);
            }
        }
        None
    }

    /// Back to what the video says itself.
    pub fn close_table(self, editor: Editor, kind: TableKind) {
        match kind {
            Timecodes => {
                let frame = untracked(|| self.frame_at(editor.time.get()));
                batch(|| {
                    self.timecodes.set(None);
                    self.are_timecodes_linked.set(true);
                    if self.is_open_now() {
                        editor.seek_frame(frame);
                    }
                });
            }
            Keyframes => {
                self.keyframe_file.set(None);
                self.are_keyframes_linked.set(true);
            }
        }
    }

    pub(super) fn forget_tables(&self) {
        self.timecodes.set(None);
        self.keyframe_file.set(None);
        self.are_timecodes_linked.set(true);
        self.are_keyframes_linked.set(true);
    }
}
