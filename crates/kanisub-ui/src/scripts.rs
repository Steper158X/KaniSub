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
    links::Links,
    original::{self, Stored},
    plain::{self, Import},
    recovery::Kind,
};
use nsh_core::prelude::*;

use crate::{
    ask::question,
    editor::{Editor, Modal, Status, Why},
    layout::Layout,
    linked::Hidden,
    platform::{
        clipboard,
        files::{self, Opened, Picked, Place},
        home, settings, work,
    },
    recovery::{Copy, Keeper},
    tabs::Coming,
    tracks::{self, Purpose},
    video::{Stage, TABLES},
};

/// The extensions of the scripts KaniSub reads.
const EXTENSIONS: [&str; 4] = ["ass", "ssa", "srt", "txt"];

/// Whether a file of this name is one with subtitles.
pub(crate) fn is_script(name: &str) -> bool {
    let extension = name.rsplit_once('.').map(|(_, extension)| extension.to_lowercase());
    extension.is_some_and(|extension| EXTENSIONS.contains(&&*extension))
}

/// Those, and the videos that can have scripts in them.
fn with_videos() -> Vec<&'static str> {
    [&EXTENSIONS[..], &tracks::EXTENSIONS].concat()
}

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
    /// Tells what KaniSub last read from the file or wrote into it from what
    /// another program does.
    known: Option<u64>,
    /// It is being translated: what it was before is kept with it.
    pub is_translation: bool,
    /// That is in a file beside it.
    pub has_original: bool,
    /// Where files are that it only has the names of.
    pub(crate) hidden: Hidden,
}

impl File {
    /// A script out of a video, that is in no file of its own yet. Saving it
    /// begins in the folder of the video.
    pub fn taken(name: String, video: &Place) -> Self {
        File { name, origin: video.key().unwrap_or_default(), ..File::default() }
    }

    /// Where the original is, or will be when it is saved.
    pub fn original_place(&self) -> Option<Place> {
        Some(self.place.as_ref()?.beside(original::EXTENSION))
    }
}

/// What came of the original kept with a script.
enum Original {
    /// There is none: the script is its own.
    None,
    /// So many lines are not as they were when it was kept.
    Found(usize),
    Damaged,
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
        original: Original,
    },
    /// These have to be asked first.
    Which(Detection),
    HowText,
    NotText,
    Unreadable,
}

/// Gives a script just read its original: the one `stored` with it, else what
/// it is now.
fn with_original(document: &mut Document, name: &str, stored: Option<&[u8]>) -> Original {
    let found = stored.map(|stored| Stored::read(&String::from_utf8_lossy(stored)));
    let original = match found {
        None => Original::None,
        Some(None) => Original::Damaged,
        Some(Some(stored)) => {
            let is_damaged = stored.is_damaged;
            let lost = stored.attach(document);
            if is_damaged { Original::Damaged } else { Original::Found(lost) }
        }
    };
    if document.source().is_none() {
        document.keep_original(name);
    }
    original
}

fn read(
    name: &str,
    bytes: &[u8],
    charset: Option<Charset>,
    ask: bool,
    import: Option<&Import>,
    stored: Option<&[u8]>,
) -> Read {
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
        Ok(mut loaded) => {
            let original = with_original(&mut loaded.document, name, stored);
            Read::Script { loaded, damaged: decoded.damaged, charset, original }
        }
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
    pub(crate) fn state(&self) -> (u32, u64) {
        (self.opened.get_untracked(), self.revision())
    }

    /// Puts a dialog up and waits for its answer; `None` when it was closed.
    pub(crate) async fn ask<A: 'static>(self, modal: impl FnOnce(crate::ask::Answer<A>) -> Modal) -> Option<A> {
        let (answer, question) = question();
        self.modal.set(Some(modal(answer)));
        question.await
    }

    /// Whether the script on screen may go: it has no unsaved changes, or the
    /// user saved them or let go of them.
    pub(crate) async fn may_lose(self) -> bool {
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
            // One that was just made is empty already.
            if let Some(there) = self.window.room(self, true).await
                && there == self
            {
                self.start_empty();
            }
        });
    }

    pub fn open(self) {
        work::start(async move {
            let has_tabs = self.uses_tabs();
            let mut kinds = vec![(t!("file.all"), with_videos())];
            kinds.extend(
                [Format::Ass, Format::Srt, Format::Ssa, Format::Text].map(|f| (kind_name(f), vec![f.extension()])),
            );
            kinds.push((t!("tracks.files"), tracks::EXTENSIONS.to_vec()));
            match files::choose(kinds, has_tabs).await {
                Ok(chosen) => self.window.open_chosen(self, chosen).await,
                Err(error) => self.status.set(Status::Failed(error.into())),
            }
        });
    }

    pub fn open_recent(self, key: String) {
        work::start(async move {
            let Some(place) = Place::of(&key) else { return };
            self.window.open_files(self, vec![Coming::new(Picked::There(place))]).await;
        });
    }

    pub fn open_dropped(self, event: &FileDropEvent) {
        if self.modal.with_untracked(Option::is_none) {
            work::start(self.window.open_together(self, files::dropped(event)));
        }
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
            let (before, file) = (self.state(), self.file.with_untracked(Clone::clone));
            let opened = match (file.place, file.bytes) {
                (Some(place), _) => files::read(place).await,
                (None, Some(bytes)) => Ok(Opened { name: file.name, bytes: bytes.to_vec(), place: None }),
                (None, None) => return,
            };
            self.take(opened, true, None, before).await;
        });
    }

    /// Shows what the user opened. With `has_media` a video or a sound was
    /// opened with it. The rest is as in [`take`](Self::take).
    pub(crate) async fn load(
        self,
        opened: Result<Opened, String>,
        has_media: bool,
        before: (u32, u64),
    ) -> Option<bool> {
        let has_asked = self.take(opened, false, None, before).await;
        if has_media {
            self.belongs_together();
        }
        has_asked
    }

    /// What was opened with the script belongs to it, and has its panel.
    pub(crate) fn belongs_together(self) {
        self.join_media();
        // The script may have been left without a panel for it.
        self.make_room(self.video.stage.with_untracked(|stage| *stage != Stage::Empty));
    }

    /// Uses a file that says when frames are, or where scenes begin. Any
    /// other is given back: both look like texts.
    pub(crate) async fn but_a_table(self, opened: Result<Opened, String>) -> Option<Result<Opened, String>> {
        match opened {
            Ok(file) if TABLES.iter().any(|kind| file.name.to_lowercase().ends_with(&format!(".{kind}"))) => {
                self.video.use_table(self, file, None).await.map(Ok)
            }
            opened => Some(opened),
        }
    }

    /// Opens a recovery copy as unsaved work.
    ///
    /// The first of several comes into view. The tab it is in now, for the
    /// next to come after it. `from` reads it: the keeper of a tab that is
    /// just being made has no folder yet.
    async fn restore(self, from: Keeper, copy: Copy, is_first: bool) -> Option<Self> {
        let editor = self.window.room(self, is_first).await?;
        let (coming, before) = (editor.expect(copy.name.clone()), editor.state());
        let bytes = from.read(copy.file.clone()).await;
        let original = from.read_original(&copy.file).await;
        let opened = bytes.map(|bytes| Opened { name: copy.name.clone(), bytes, place: None });
        let is_open = editor.take(opened, false, Some((copy, original)), before).await.is_some();
        drop(coming);
        self.window.settle(editor, is_open).await;
        if is_open {
            work::start(editor.follow_links(true));
        }
        is_open.then_some(editor)
    }

    /// The files of those that could be.
    async fn restore_all(self, copies: Vec<Copy>) -> Vec<String> {
        let (mut last, mut restored) = (self, Vec::new());
        for (n, copy) in copies.into_iter().enumerate() {
            let file = copy.file.clone();
            if let Some(editor) = last.restore(self.keeper, copy, n == 0).await {
                last = editor;
                restored.push(file);
            }
        }
        restored
    }

    /// Reads away from the interface, asks what the file does not tell, and
    /// shows it. `before` is the state of what it replaces, from when the file
    /// began to be read: a drive may be slow. A recovery `copy` comes with the
    /// original kept with it. Whether anything was asked;
    /// `None` when it is not open now, and the status says why.
    async fn take(
        self,
        opened: Result<Opened, String>,
        ask_charset: bool,
        copy: Option<(Copy, Option<Vec<u8>>)>,
        before: (u32, u64),
    ) -> Option<bool> {
        let Opened { name, bytes, place } = match opened {
            Ok(opened) => opened,
            Err(error) => {
                self.status.set(Status::Failed(error.into()));
                return None;
            }
        };
        self.status.set(Status::Loading(name.clone()));
        let (copy, stored) = match (copy, &place) {
            (Some((copy, original)), _) => (Some(copy), Ok(original)),
            (None, Some(place)) => (None, files::read_if_there(place.beside(original::EXTENSION)).await),
            (None, None) => (None, Ok(None)),
        };
        // One that is there but cannot be read holds up nothing.
        let stored = stored.unwrap_or_else(|error| {
            log::warn!("the original kept with {name}: {error}");
            Some(Vec::new())
        });
        let bytes = Arc::new(bytes);
        let (loaded, damaged, charset, original, has_asked) =
            self.understand(&name, bytes.clone(), ask_charset, stored).await?;
        let read = bytes.clone();
        let known = work::run(move || files::sum(&read)).await;
        let from = place.clone().or_else(|| Place::of(&copy.as_ref()?.origin));
        let hidden = Hidden::of(&loaded.document, from.as_ref()).await;
        // The user may have gone on while it was read.
        if self.state() != before && !self.may_lose().await || !self.is_there() {
            return None;
        }
        let Loaded { document, warnings } = loaded;
        let damaged = damaged + warnings.len();
        let is_copy = copy.is_some();
        let bytes = place.is_none().then_some(bytes);
        let has_original = !matches!(original, Original::None);
        let file = File {
            name: name.clone(),
            place,
            bytes,
            known,
            is_translation: has_original,
            has_original: has_original && !is_copy,
            hidden,
            ..File::default()
        };
        self.show(document, file, copy);
        let lines = self.document().len();
        self.status.set(if damaged > 0 {
            Status::Damaged(name, damaged)
        } else if matches!(original, Original::Damaged) {
            Status::OriginalDamaged(name)
        } else if let Original::Found(changed @ 1..) = original {
            Status::OriginalMatched(name, changed)
        } else if is_copy {
            Status::Restored(name, lines)
        } else if charset == Charset::UTF_8 {
            Status::Opened(name, lines)
        } else {
            Status::OpenedIn(name, lines, charset.name())
        });
        self.remember();
        Some(has_asked)
    }

    /// Makes a script of what is in a file, and asks what the file does not
    /// tell; whether it did comes last. `None` when it is none, or the user would not say; the status
    /// tells which.
    async fn understand(
        self,
        name: &str,
        bytes: Arc<Vec<u8>>,
        ask_charset: bool,
        stored: Option<Vec<u8>>,
    ) -> Option<(Loaded, usize, Charset, Original, bool)> {
        let (mut charset, mut import, mut has_asked) = (None, None, false);
        let stored = Arc::new(stored);
        let status = loop {
            let (of, from, how, stored) = (name.to_owned(), bytes.clone(), import.clone(), stored.clone());
            let read = work::run(move || {
                let stored = stored.as_ref().as_deref();
                read(&of, &from, charset, ask_charset, how.as_ref(), stored)
            });
            match read.await {
                Some(Read::Script { loaded, damaged, charset, original }) => {
                    return Some((loaded, damaged, charset, original, has_asked));
                }
                Some(Read::Which(found)) => {
                    has_asked = true;
                    let file = (name.to_owned(), bytes.clone());
                    charset = self.ask(|answer| Modal::Charset { file, found, answer }).await;
                    if charset.is_none() {
                        break Status::Ready;
                    }
                }
                Some(Read::HowText) => {
                    has_asked = true;
                    import = self.ask(Modal::Import).await;
                    if import.is_none() {
                        break Status::Ready;
                    }
                }
                Some(Read::NotText) => break Status::NotText(name.to_owned()),
                Some(Read::Unreadable) => break Status::Unreadable(name.to_owned()),
                None => break Status::Failed(Why::Reading),
            }
        };
        self.status.set(status);
        None
    }

    pub fn start_empty(self) {
        self.show(ass::template(), File::default(), None);
        self.status.set(Status::New);
    }

    /// Puts a script on screen, whatever was there. One from a recovery copy
    /// is unsaved work.
    pub(crate) fn show(self, mut script: Document, mut file: File, copy: Option<Copy>) {
        if let Some(copy) = &copy {
            file.origin.clone_from(&copy.origin);
        }
        // What was opened on its own belongs to the script that comes; what
        // was opened for another one does not.
        let is_first = self.file.with_untracked(|old| old.name.is_empty() && old.origin.is_empty())
            && !self.history.with_untracked(History::can_undo);
        if !is_first {
            self.part_from_media();
        }
        self.carried.follow_script(self, None);
        self.remember_view();
        work::start(self.programs.keep(self));
        work::start(self.check.keep(self));
        let row = self.recall_view(&file);
        file.is_translation |= self.panels.layout.get_untracked() == Layout::Translation;
        batch(|| {
            self.styles.set(script.styles().into_iter().map(|style| style.name.into()).collect());
            if script.is_empty() {
                script.insert(0, [edit::first_line()]);
            }
            let row = row.min(script.len() - 1);
            let mut history = History::new(script);
            let revision = history.revision();
            self.history.update(|now| std::mem::swap(now, &mut history));
            // A long script takes a while to free. Later: what shows it still
            // holds parts of it for a moment.
            work::start(async move {
                timer(Duration::from_millis(500)).await;
                work::run(move || drop(history)).await;
            });
            self.saved.set(copy.is_none().then_some(revision));
            self.dirty.set(copy.is_some());
            self.selection.set(Selection::at(row));
            self.opened.update(|n| *n += 1);
            self.keeper.opened(&file, revision, copy);
            self.file.set(file);
        });
        self.programs.opened(self);
        self.check.opened(self);
        self.glossary.opened(self);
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
            recent.truncate(self.settings.recent_files.get_untracked() as usize);
        });
        self.keep_recent();
    }

    /// It cannot be opened any more.
    pub(crate) fn not_recent(self, place: &Place) {
        let Some(key) = place.key().filter(|key| self.recent.with_untracked(|recent| recent.contains(key))) else {
            return;
        };
        self.recent.update(|recent| recent.retain(|other| *other != key));
        self.keep_recent();
    }

    /// Shows where the file is, in the program for files.
    pub fn show_in_folder(self) {
        let Some(place) = self.file.with_untracked(|file| file.place.clone()) else { return };
        work::start(async move {
            if let Err(error) = files::show(place).await {
                self.window.editor_now().status.set(Status::Failed(error.into()));
            }
        });
    }

    pub fn copy_path(self) {
        if let Some(path) = self.file.with_untracked(|file| file.place.as_ref()?.key()) {
            clipboard::write(path);
        }
    }

    pub fn forget_recent(self) {
        self.recent.set(Vec::new());
        self.keep_recent();
        Editor::forget_views();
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
            self.status.set(Status::Failed(error.into()));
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
                done.give(self.keeper.keep_original(&name, place).await);
            });
            kept = Some(until_done);
        }
        let mut format = Format::of(&name).unwrap_or(Format::Ass);
        let (state, text, original, known, hidden) = loop {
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
            // Two tabs that write the same file would undo each other's work.
            let other = place.as_ref().and_then(|place| self.window.find(place)).filter(|other| *other != self);
            if other.is_some() {
                self.status.set(Status::OpenInTab(name));
                return Ok(false);
            }
            let (state, mut script, agreed) = (self.state(), self.document(), accepted.clone());
            // Only these have a place for them, and the old one only what it had.
            let has_place = format == Format::Ass || format == Format::Ssa && Links::of(&script) != Links::default();
            let (links, hidden) = place.as_ref().filter(|_| has_place).map(|place| self.links_at(place)).unzip();
            let is_translation = self.file.with_untracked(|file| file.is_translation);
            let text = work::run(move || {
                let losses: Vec<Loss> =
                    format.losses(&script).into_iter().filter(|loss| !agreed.contains(&loss.kind)).collect();
                if !losses.is_empty() {
                    return Err(losses);
                }
                let original = if is_translation { original::write(&script, format) } else { None };
                if let Some(links) = links {
                    links.write(&mut script);
                }
                let text = format.write(&script);
                let known = files::sum(text.as_bytes());
                Ok((text, original, known))
            });
            match text.await.ok_or("the script could not be written")? {
                Ok((text, original, known)) => break (state, text, original, known, hidden.unwrap_or_default()),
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
        // Another program, or another window, may have written it since.
        let theirs = match place.clone().filter(|_| is_same) {
            Some(place) => files::sum_of(place).await.filter(|theirs| Some(*theirs) != file.known),
            None => None,
        };
        let mut is_kept = false;
        if let Some(until_done) = kept.filter(|_| is_same) {
            is_kept = until_done.await == Some(true);
        } else if let Some(place) = place.clone().filter(|_| !(is_same && file.backed_up) || theirs.is_some()) {
            is_kept = self.keeper.keep_original(&name, place).await;
        }
        if theirs.is_some() && !is_kept {
            if self.state().0 == state.0 {
                self.file.update(|file| file.known = theirs);
            }
            self.status.set(Status::ChangedOutside(name));
            return Ok(false);
        }
        if let Some(place) = &place {
            hidden.keep(place).await;
        }
        files::write(&name, place.clone(), text).await?;
        // The subtitles are safe by now, whatever becomes of the other file.
        let mut has_original = is_same && file.has_original;
        let mut failed = None;
        if let Some((there, original)) = place.as_ref().map(|place| place.beside(original::EXTENSION)).zip(original) {
            match self.write_original(there, original, !file.backed_up || !is_same).await {
                Ok(()) => has_original = true,
                Err(error) => failed = Some(error),
            }
        }
        // Another script may be open by now, or this one edited on.
        if self.state().0 == state.0 {
            let is_translation = self.file.with_untracked(|file| file.is_translation);
            self.file.set(File {
                name: name.clone(),
                place,
                accepted,
                backed_up: true,
                known: Some(known),
                is_translation,
                has_original,
                hidden,
                ..File::default()
            });
            self.saved.set(Some(state.1));
            self.dirty.set(self.revision() != state.1);
            self.keeper.saved(&self.file.with_untracked(Clone::clone), state.1);
            self.programs.keep(self).await;
            self.check.keep(self).await;
            self.glossary.saved(self);
            self.remember();
        }
        self.status.set(match failed {
            Some(error) => Status::OriginalNotKept(error),
            None if theirs.is_some() => Status::SavedOver(name),
            None => Status::Saved(name),
        });
        Ok(true)
    }

    /// Puts the original beside the subtitles, after a copy of what is there
    /// if `keep`.
    async fn write_original(self, place: Place, text: String, keep: bool) -> Result<(), String> {
        let name = place.name();
        if keep {
            self.keeper.keep_original(&name, place.clone()).await;
        }
        files::write(&name, Some(place), text).await
    }

    // --- The original of a translation ---

    /// The script is being translated from now on: its original is kept with
    /// it. The file on the disk may have changes already that the user would
    /// not save again.
    pub fn begin_translation(self) {
        let file = self.file.with_untracked(Clone::clone);
        if file.is_translation {
            return;
        }
        self.file.update(|file| file.is_translation = true);
        let is_other = !self.dirty.get_untracked() && self.history.with_untracked(History::can_undo);
        let Some(place) = file.original_place().filter(|_| is_other) else { return };
        let (opened, script) = (self.opened.get_untracked(), self.document());
        let format = Format::of(&file.name).unwrap_or(Format::Ass);
        work::start(async move {
            let Some(Some(text)) = work::run(move || original::write(&script, format)).await else { return };
            match self.write_original(place, text, true).await {
                Ok(()) if self.opened.get_untracked() == opened => {
                    self.file.update(|file| file.has_original = true);
                }
                Ok(()) => {}
                Err(error) => self.status.set(Status::OriginalNotKept(error)),
            }
        });
    }

    /// Asks for a file to take the original from; its lines find those of the
    /// script by their times.
    pub fn choose_original(self) {
        work::start(async move {
            let kinds = vec![(t!("file.all"), with_videos())];
            match files::open_or_find(kinds, &tracks::EXTENSIONS).await {
                Ok(Some(Picked::Large(place))) => self.take_from(place, Purpose::Original).await,
                Ok(Some(Picked::Read(file))) => {
                    let bytes = Arc::new(file.bytes);
                    if let Some((loaded, ..)) = self.understand(&file.name, bytes, false, None).await {
                        self.use_original(file.name, loaded.document).await;
                    }
                }
                Ok(Some(Picked::There(_)) | None) => {}
                Err(error) => self.status.set(Status::Failed(error.into())),
            }
        });
    }

    /// Takes `original` for the original of the open script. Undo brings the
    /// one before back.
    pub async fn use_original(self, name: String, original: Document) {
        let original = Arc::new(original);
        loop {
            let (before, mut script) = (self.state(), self.document());
            let (of, from) = (name.clone(), original.clone());
            let matched = work::run(move || {
                let found = script.take_original(&of, Document::clone(&from));
                (script, found)
            });
            let Some((script, found)) = matched.await else {
                return self.status.set(Status::Failed(Why::Original));
            };
            // Once more when the user went on meanwhile.
            if self.state() == before {
                let lines = script.len();
                self.replace(script);
                return self.status.set(Status::OriginalTaken(found, lines));
            }
        }
    }

    /// The text as it is now becomes the original.
    pub fn use_present_text(self) {
        let mut script = self.document();
        script.keep_original(&self.file.with_untracked(|file| file.name.clone()));
        self.replace(script);
    }

    /// The translation is finished: the file with the original goes, and a
    /// copy of it stays with the recovery copies.
    pub fn finish_translation(self) {
        work::start(async move {
            if self.ask(Modal::Finish).await.is_none() {
                return;
            }
            while self.saving.get_untracked() {
                timer(Duration::from_millis(10)).await;
            }
            let file = self.file.with_untracked(Clone::clone);
            if let Some(place) = file.original_place().filter(|_| file.has_original) {
                self.keeper.keep_original(&place.name(), place.clone()).await;
                if let Err(error) = files::delete(place).await {
                    return self.status.set(Status::Failed(error.into()));
                }
            }
            self.file.update(|file| (file.is_translation, file.has_original) = (false, false));
            self.choose_layout(Layout::Full);
            self.status.set(Status::Finished);
        });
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

    // --- Recovery ---

    /// Offers what a KaniSub that did not end properly was working on.
    pub async fn offer_crashed(self) {
        let copies = self.keeper.crashed().await;
        if !copies.is_empty() {
            let chosen = self.ask(|answer| Modal::Copies { crashed: true, copies, answer }).await;
            // Its crash is forgotten last: until then it is offered again, and
            // so is one that could not be opened.
            let restored = match chosen {
                Some(copies) => Some(self.restore_all(copies).await),
                None => None,
            };
            self.keeper.forget_crashed(restored).await;
        }
        self.keeper.prune().await;
    }

    pub fn open_copy(self) {
        work::start(async move {
            let copies = self.keeper.copies().await;
            if copies.is_empty() {
                return self.status.set(Status::NoCopies);
            }
            if let Some(chosen) = self.ask(|answer| Modal::Copies { crashed: false, copies, answer }).await {
                self.restore_all(chosen).await;
            }
        });
    }
}

/// The recent files as they were kept.
pub fn recent() -> Vec<String> {
    let kept: Vec<String> =
        settings::read("recent").and_then(|kept| serde_json::from_str(&kept).ok()).unwrap_or_default();
    let recent = home::follow(kept.clone());
    if recent != kept {
        settings::write("recent", serde_json::json!(recent).to_string());
    }
    recent
}

impl Copy {
    pub fn is_original(&self) -> bool {
        self.kind == Kind::Original
    }
}
