//! Opening, saving and leaving scripts: what happens in which order, and
//! what is asked on the way. Nothing here replaces a script that has unsaved
//! changes without asking.

use std::{sync::Arc, time::Duration};

use kanisub_core::{
    Document, Format, History, Selection,
    ass::{self, Loaded},
    charset::{self, Charset, Detection},
    edit,
    format::{Loss, LossKind},
    plain::{self, Import},
    recovery::Kind,
};
use nsh_core::prelude::*;

use crate::{
    ask::question,
    editor::{Editor, Modal, Status},
    platform::{
        files::{self, Opened, Place},
        settings, sound, video, work,
    },
    recovery::Copy,
};

/// The extensions of the scripts KaniSub reads.
const EXTENSIONS: [&str; 4] = ["ass", "ssa", "srt", "txt"];
/// As many as Aegisub remembers.
const MOST_RECENT: usize = 16;

/// The file the open script is in.
#[derive(Clone, Default)]
pub struct File {
    pub name: String,
    pub place: Option<Place>,
    /// Where a restored script was, which has no place yet.
    pub origin: String,
    /// What was opened, where it cannot be read again.
    bytes: Option<Arc<Vec<u8>>>,
    /// What the user agreed to lose in this file's format.
    accepted: Vec<LossKind>,
    /// There is a copy of the file as it was before KaniSub wrote to it.
    backed_up: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Discard {
    Save,
    Lose,
}

/// What to do about a format that cannot hold everything.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Lossy {
    KeepAss,
    Write,
}

/// What one look at a file came to.
enum Read {
    Script {
        loaded: Loaded,
        damaged: usize,
        charset: Charset,
    },
    /// These have to be asked first.
    Which(Detection),
    HowText,
    NotText,
    Unreadable,
}

fn read(name: &str, bytes: &[u8], charset: Option<Charset>, ask: bool, import: Option<&Import>) -> Read {
    let charset = match charset {
        Some(charset) => charset,
        None => match charset::detect(bytes) {
            Some(found) if found.sure && !ask => found.charset,
            Some(found) => return Read::Which(found),
            None => return Read::NotText,
        },
    };
    let decoded = charset::decode(bytes, charset);
    let text = &decoded.text;
    let start = text.trim_start_matches('\u{feff}').trim_start();
    let is_script = start.get(..13).is_some_and(|start| start.eq_ignore_ascii_case("[Script Info]"));
    // By its contents when the name does not say.
    let format = Format::of(name)
        .unwrap_or_else(|| if !is_script && Format::Srt.read(text).is_ok() { Format::Srt } else { Format::Text });
    let loaded = match (format, import) {
        (Format::Text, None) if !is_script && format.read(text).is_ok() => return Read::HowText,
        (Format::Text, Some(import)) if !is_script => Ok(plain::read(text, import)),
        _ => format.read(text),
    };
    match loaded {
        Ok(loaded) => Read::Script { loaded, damaged: decoded.damaged, charset },
        Err(_) => Read::Unreadable,
    }
}

/// `name` with the extension of `format`.
fn renamed(name: &str, format: Format) -> String {
    let stem = match name.rsplit_once('.') {
        Some((stem, _)) if !stem.is_empty() => stem,
        _ => name,
    };
    format!("{stem}.{}", format.extension())
}

fn kind_name(format: Format) -> String {
    match format {
        Format::Ass => t!("file.ass"),
        Format::Ssa => t!("file.ssa"),
        Format::Srt => t!("file.srt"),
        Format::Text => t!("file.txt"),
    }
}

impl Editor {
    /// What tells whether the script on screen is still the same.
    fn state(&self) -> (u32, u64) {
        (self.opened.get_untracked(), self.revision())
    }

    /// Puts a dialog up and waits for its answer; `None` when it was closed.
    async fn ask<A: 'static>(self, modal: impl FnOnce(crate::ask::Answer<A>) -> Modal) -> Option<A> {
        let (answer, question) = question();
        self.modal.set(Some(modal(answer)));
        question.await
    }

    /// Whether the script on screen may go: it has no unsaved changes, or the
    /// user saved them or let go of them.
    async fn may_lose(self) -> bool {
        if !self.dirty.get_untracked() {
            return true;
        }
        match self.ask(Modal::Discard).await {
            Some(Discard::Save) => self.write(false).await && !self.dirty.get_untracked(),
            Some(Discard::Lose) => true,
            None => false,
        }
    }

    // --- Opening ---

    pub fn start_new(self) {
        work::start(async move {
            if self.may_lose().await {
                self.start_empty();
            }
        });
    }

    pub fn open(self) {
        work::start(async move {
            if !self.may_lose().await {
                return;
            }
            let mut kinds = vec![(t!("file.all"), EXTENSIONS.to_vec())];
            kinds.extend(
                [Format::Ass, Format::Srt, Format::Ssa, Format::Text].map(|f| (kind_name(f), vec![f.extension()])),
            );
            match files::open(kinds).await {
                Ok(Some(file)) => self.load(Ok(file)).await,
                Ok(None) => {}
                Err(error) => self.status.set(Status::Failed(error)),
            }
        });
    }

    pub fn open_recent(self, key: String) {
        work::start(async move {
            let Some(place) = Place::of(&key) else { return };
            if !self.may_lose().await {
                return;
            }
            let opened = files::read(place).await;
            if opened.is_err() {
                self.recent.update(|recent| recent.retain(|other| *other != key));
                self.keep_recent();
            }
            self.load(opened).await;
        });
    }

    pub fn open_dropped(self, event: &FileDropEvent) {
        if self.modal.with_untracked(Option::is_some) {
            return;
        }
        // A sound or a video beside a script opens too.
        let video = files::dropped_place(event, &video::EXTENSIONS);
        let sound = files::dropped_place(event, &sound::EXTENSIONS).filter(|_| video.is_none());
        let has_script = files::dropped_place(event, &EXTENSIONS).is_some();
        let is_media = video.is_some() || sound.is_some();
        if let Some(place) = video {
            self.video.open(self, place);
        }
        if let Some(place) = sound {
            self.audio.open(self, place, None);
        }
        if is_media && !has_script {
            return;
        }
        let Some(file) = files::dropped(event, &EXTENSIONS) else { return };
        work::start(async move {
            if self.may_lose().await {
                self.load(file.await).await;
            }
        });
    }

    /// Whether the open file can be read again in another charset.
    pub fn can_reopen(&self) -> bool {
        self.file.with(|file| file.place.is_some() || file.bytes.is_some())
    }

    pub fn reopen(self) {
        work::start(async move {
            if !self.may_lose().await {
                return;
            }
            let file = self.file.with_untracked(Clone::clone);
            let opened = match (file.place, file.bytes) {
                (Some(place), _) => files::read(place).await,
                (None, Some(bytes)) => Ok(Opened { name: file.name, bytes: bytes.to_vec(), place: None }),
                (None, None) => return,
            };
            self.take(opened, true, None).await;
        });
    }

    /// Shows what the user opened.
    pub async fn load(self, opened: Result<Opened, String>) {
        self.take(opened, false, None).await;
    }

    /// Opens a recovery copy as unsaved work.
    pub async fn restore(self, copy: Copy) {
        if self.may_lose().await {
            let bytes = self.keeper.read(copy.file.clone()).await;
            let opened = bytes.map(|bytes| Opened { name: copy.name.clone(), bytes, place: None });
            self.take(opened, false, Some(copy)).await;
        }
    }

    /// Reads away from the interface, asks what the file does not tell, and
    /// shows it.
    async fn take(self, opened: Result<Opened, String>, ask_charset: bool, copy: Option<Copy>) {
        let before = self.state();
        let Opened { name, bytes, place } = match opened {
            Ok(opened) => opened,
            Err(error) => return self.status.set(Status::Failed(error)),
        };
        self.status.set(Status::Loading(name.clone()));
        let bytes = Arc::new(bytes);
        let (mut charset, mut import) = (None, None);
        let (loaded, damaged, charset) = loop {
            let (of, from, how) = (name.clone(), bytes.clone(), import.clone());
            match work::run(move || read(&of, &from, charset, ask_charset, how.as_ref())).await {
                Some(Read::Script { loaded, damaged, charset }) => break (loaded, damaged, charset),
                Some(Read::Which(found)) => {
                    let file = (name.clone(), bytes.clone());
                    charset = self.ask(|answer| Modal::Charset { file, found, answer }).await;
                    if charset.is_none() {
                        return self.status.set(Status::Ready);
                    }
                }
                Some(Read::HowText) => {
                    import = self.ask(Modal::Import).await;
                    if import.is_none() {
                        return self.status.set(Status::Ready);
                    }
                }
                Some(Read::NotText) => return self.status.set(Status::NotText(name)),
                Some(Read::Unreadable) => return self.status.set(Status::Unreadable(name)),
                None => return self.status.set(Status::Failed("the file could not be read".to_owned())),
            }
        };
        // The user may have gone on while it was read.
        if self.state() != before && !self.may_lose().await {
            return;
        }
        let Loaded { document, warnings } = loaded;
        let damaged = damaged + warnings.len();
        let is_copy = copy.is_some();
        let bytes = place.is_none().then_some(bytes);
        self.show(document, File { name: name.clone(), place, bytes, ..File::default() }, copy);
        let lines = self.document().len();
        self.status.set(if damaged > 0 {
            Status::Damaged(name, damaged)
        } else if is_copy {
            Status::Restored(name, lines)
        } else if charset == Charset::UTF_8 {
            Status::Opened(name, lines)
        } else {
            Status::OpenedIn(name, lines, charset.name())
        });
        self.remember();
    }

    pub fn start_empty(self) {
        self.show(ass::template(), File::default(), None);
        self.status.set(Status::New);
    }

    /// Puts a script on screen, whatever was there. One from a recovery copy
    /// is unsaved work.
    fn show(self, mut script: Document, mut file: File, copy: Option<Copy>) {
        if let Some(copy) = &copy {
            file.origin.clone_from(&copy.origin);
        }
        batch(|| {
            self.styles.set(script.styles().into_iter().map(|style| style.name.into()).collect());
            if script.is_empty() {
                script.insert(0, [edit::first_line()]);
            }
            let history = History::new(script);
            let revision = history.revision();
            self.history.set(history);
            self.saved.set(copy.is_none().then_some(revision));
            self.dirty.set(copy.is_some());
            self.selection.set(Selection::at(0));
            self.opened.update(|n| *n += 1);
            self.keeper.opened(&file, revision, copy);
            self.file.set(file);
        });
    }

    /// Puts the open file at the top of the recent ones.
    fn remember(self) {
        let Some(key) = self.file.with_untracked(|file| file.place.as_ref()?.key()) else { return };
        if self.recent.with_untracked(|recent| recent.first() == Some(&key)) {
            return;
        }
        self.recent.update(|recent| {
            recent.retain(|other| *other != key);
            recent.insert(0, key);
            recent.truncate(MOST_RECENT);
        });
        self.keep_recent();
    }

    pub fn forget_recent(self) {
        self.recent.set(Vec::new());
        self.keep_recent();
    }

    fn keep_recent(self) {
        settings::write("recent", self.recent.with_untracked(|recent| serde_json::json!(recent).to_string()));
    }

    // --- Saving ---

    pub fn save(self, ask: bool) {
        work::start(async move {
            self.write(ask).await;
        });
    }

    /// Saves, asking where when there is no place yet or `ask`. Whether the
    /// script is now in a file as it was when this began.
    pub(crate) async fn write(self, ask: bool) -> bool {
        // One at a time: they would write the same file.
        while self.saving.get_untracked() {
            timer(Duration::from_millis(10)).await;
        }
        self.saving.set(true);
        let done = self.write_now(ask).await;
        self.saving.set(false);
        done.unwrap_or_else(|error| {
            self.status.set(Status::Failed(error));
            false
        })
    }

    async fn write_now(self, ask: bool) -> Result<bool, String> {
        let file = self.file.with_untracked(Clone::clone);
        let mut name =
            if file.name.is_empty() { renamed(&t!("file.untitled"), Format::Ass) } else { file.name.clone() };
        let mut place = file.place.clone();
        let mut accepted = file.accepted.clone();
        let mut chosen = !ask && place.is_some();
        // The file as it was is copied while the text is made.
        let mut kept = None;
        if let Some(place) = place.clone().filter(|_| chosen && !file.backed_up) {
            let (done, until_done) = question();
            let name = name.clone();
            work::start(async move {
                self.keeper.keep_original(&name, place).await;
                done.give(());
            });
            kept = Some(until_done);
        }
        let mut format = Format::of(&name).unwrap_or(Format::Ass);
        let (state, text) = loop {
            if !chosen {
                let near = place.clone().or_else(|| Place::of(&file.origin));
                match files::ask_where(name.clone(), near.as_ref(), self.kinds(format)).await? {
                    Some(there) => (name, place) = there,
                    None => return Ok(false),
                }
                chosen = true;
                let now = Format::of(&name).unwrap_or(Format::Ass);
                if now != format {
                    (format, accepted) = (now, Vec::new());
                }
            }
            let (state, script, agreed) = (self.state(), self.document(), accepted.clone());
            let text = work::run(move || {
                let losses: Vec<Loss> =
                    format.losses(&script).into_iter().filter(|loss| !agreed.contains(&loss.kind)).collect();
                if losses.is_empty() { Ok(format.write(&script)) } else { Err(losses) }
            });
            match text.await.ok_or("the script could not be written")? {
                Ok(text) => break (state, text),
                Err(losses) => {
                    accepted.extend(losses.iter().map(|loss| loss.kind));
                    match self.ask(|answer| Modal::Losses { name: name.clone(), losses, answer }).await {
                        Some(Lossy::Write) => {}
                        Some(Lossy::KeepAss) => {
                            (name, format, chosen) = (renamed(&name, Format::Ass), Format::Ass, false);
                        }
                        None => return Ok(false),
                    }
                }
            }
        };
        let is_same = file.place.is_some() && file.place == place;
        if let Some(until_done) = kept.filter(|_| is_same) {
            until_done.await;
        } else if let Some(place) = place.clone().filter(|_| !(is_same && file.backed_up)) {
            self.keeper.keep_original(&name, place).await;
        }
        files::write(&name, place.clone(), text).await?;
        // Another script may be open by now, or this one edited on.
        if self.state().0 == state.0 {
            self.file.set(File { name: name.clone(), place, accepted, backed_up: true, ..File::default() });
            self.saved.set(Some(state.1));
            self.dirty.set(self.revision() != state.1);
            self.keeper.saved(&self.file.with_untracked(Clone::clone), state.1);
            self.remember();
        }
        self.status.set(Status::Saved(name));
        Ok(true)
    }

    /// The formats to save in, `first` before the others.
    fn kinds(self, first: Format) -> Vec<files::Kind> {
        let mut formats = vec![Format::Ass, Format::Srt, Format::Text];
        // Only for files that were SSA.
        if first == Format::Ssa || self.history.with_untracked(|h| h.document().is_ssa()) {
            formats.push(Format::Ssa);
        }
        formats.sort_by_key(|&format| format != first);
        formats.into_iter().map(|format| (kind_name(format), vec![format.extension()])).collect()
    }

    // --- Leaving ---

    pub fn quit(self) {
        // A browser lets a page go only when it is told at once.
        if !self.dirty.get_untracked() && !self.saving.get_untracked() && !untracked(|| self.keeper.is_on()) {
            return nsh_core::element::desktop::quit();
        }
        work::start(async move {
            if !self.may_lose().await {
                return nsh_core::element::desktop::cancel_quit_request();
            }
            // Not in the middle of writing a file.
            while self.saving.get_untracked() {
                timer(Duration::from_millis(10)).await;
            }
            self.dirty.set(false);
            self.keeper.end().await;
            nsh_core::element::desktop::quit();
        });
    }

    // --- Recovery ---

    /// Offers what a KaniSub that did not end properly was working on.
    pub async fn offer_crashed(self) {
        let copies = self.keeper.crashed().await;
        if !copies.is_empty() {
            let chosen = self.ask(|answer| Modal::Copies { crashed: true, copies, answer }).await;
            // Its crash is forgotten last: until then it is offered again.
            let file = chosen.as_ref().map(|copy| copy.file.clone());
            if let Some(copy) = chosen {
                self.restore(copy).await;
            }
            self.keeper.forget_crashed(file).await;
        }
        self.keeper.prune().await;
    }

    pub fn open_copy(self) {
        work::start(async move {
            let copies = self.keeper.copies().await;
            if copies.is_empty() {
                return self.status.set(Status::NoCopies);
            }
            if let Some(copy) = self.ask(|answer| Modal::Copies { crashed: false, copies, answer }).await {
                self.restore(copy).await;
            }
        });
    }
}

/// The recent files as they were kept.
pub fn recent() -> Vec<String> {
    settings::read("recent").and_then(|kept| serde_json::from_str(&kept).ok()).unwrap_or_default()
}

impl Copy {
    pub fn is_original(&self) -> bool {
        self.kind == Kind::Original
    }
}
