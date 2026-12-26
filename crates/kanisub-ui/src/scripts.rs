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
    original::{self, Stored},
    plain::{self, Import},
    recovery::Kind,
};
use nsh_core::prelude::*;

use crate::{
    ask::question,
    editor::{Editor, Modal, Status, Why},
    layout::Layout,
    platform::{
        files::{self, Opened, Picked, Place},
        home, settings, sound, video, work,
    },
    recovery::Copy,
    tracks::{self, Purpose},
    video::{Stage, TABLES},
};

/// The extensions of the scripts KaniSub reads.
const EXTENSIONS: [&str; 4] = ["ass", "ssa", "srt", "txt"];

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
    /// It is being translated: what it was before is kept with it.
    pub is_translation: bool,
    /// That is in a file beside it.
    pub has_original: bool,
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
            let mut kinds = vec![(t!("file.all"), with_videos())];
            kinds.extend(
                [Format::Ass, Format::Srt, Format::Ssa, Format::Text].map(|f| (kind_name(f), vec![f.extension()])),
            );
            kinds.push((t!("tracks.files"), tracks::EXTENSIONS.to_vec()));
            match files::open_or_find(kinds, &tracks::EXTENSIONS).await {
                Ok(Some(Picked::Read(file))) => self.load(Ok(file)).await,
                Ok(Some(Picked::Large(place))) => self.take_from(place, Purpose::Script, true).await,
                Ok(None) => {}
                Err(error) => self.status.set(Status::Failed(error.into())),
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
        // One with subtitles only; other videos open as such.
        if let Some(place) = files::dropped_place(event, &["mks"]) {
            return work::start(self.take_from(place, Purpose::Script, false));
        }
        // A sound or a video beside a script opens too.
        let video = files::dropped_place(event, &video::EXTENSIONS);
        let sound = files::dropped_place(event, &sound::EXTENSIONS).filter(|_| video.is_none());
        let has_script = files::dropped_place(event, &EXTENSIONS).is_some();
        let has_media = video.is_some() || sound.is_some();
        if let Some(place) = video {
            self.video.open(self, place);
        }
        if let Some(place) = sound {
            self.audio.open(self, place, None);
        }
        if has_media && !has_script {
            return;
        }
        let Some(file) = files::dropped(event, &EXTENSIONS) else { return };
        let may_be_table = files::dropped_place(event, &TABLES).is_some();
        work::start(async move {
            if may_be_table {
                // Times of frames are no script, and take the place of none.
                let Some(file) = self.but_a_table(file.await).await else { return };
                if self.may_lose().await {
                    self.load_script(file, has_media).await;
                }
            } else if self.may_lose().await {
                self.load_beside(file.await, has_media).await;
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
            self.take(opened, true, None, true).await;
        });
    }

    /// Shows what the user opened.
    pub async fn load(self, opened: Result<Opened, String>) {
        self.load_beside(opened, false).await;
    }

    /// The same, with a video or a sound the user opens with it if
    /// `has_media`: then those the script names stay closed.
    pub async fn load_beside(self, opened: Result<Opened, String>, has_media: bool) {
        if let Some(opened) = self.but_a_table(opened).await {
            self.load_script(opened, has_media).await;
        }
    }

    async fn load_script(self, opened: Result<Opened, String>, has_media: bool) {
        self.take(opened, false, None, has_media).await;
        if has_media {
            self.join_media();
            // The script may have been left without a panel for it.
            self.make_room(self.video.stage.with_untracked(|stage| *stage != Stage::Empty));
        }
    }

    /// Uses a file that says when frames are, or where scenes begin. Any
    /// other is given back: both look like texts.
    async fn but_a_table(self, opened: Result<Opened, String>) -> Option<Result<Opened, String>> {
        match opened {
            Ok(file) if TABLES.iter().any(|kind| file.name.to_lowercase().ends_with(&format!(".{kind}"))) => {
                self.video.use_table(self, file, None).await.map(Ok)
            }
            opened => Some(opened),
        }
    }

    /// Opens a recovery copy as unsaved work.
    pub async fn restore(self, copy: Copy) {
        if self.may_lose().await {
            let bytes = self.keeper.read(copy.file.clone()).await;
            let opened = bytes.map(|bytes| Opened { name: copy.name.clone(), bytes, place: None });
            self.take(opened, false, Some(copy), false).await;
        }
    }

    /// Reads away from the interface, asks what the file does not tell, and
    /// shows it.
    async fn take(self, opened: Result<Opened, String>, ask_charset: bool, copy: Option<Copy>, has_media: bool) {
        let before = self.state();
        let Opened { name, bytes, place } = match opened {
            Ok(opened) => opened,
            Err(error) => return self.status.set(Status::Failed(error.into())),
        };
        self.status.set(Status::Loading(name.clone()));
        let stored = match (&copy, &place) {
            (Some(copy), _) => Ok(self.keeper.read_original(&copy.file).await),
            (None, Some(place)) => files::read_if_there(place.beside(original::EXTENSION)).await,
            (None, None) => Ok(None),
        };
        // One that is there but cannot be read holds up nothing.
        let stored = stored.unwrap_or_else(|error| {
            log::warn!("the original kept with {name}: {error}");
            Some(Vec::new())
        });
        let bytes = Arc::new(bytes);
        let Some((loaded, damaged, charset, original, has_asked)) =
            self.understand(&name, bytes.clone(), ask_charset, stored).await
        else {
            return;
        };
        // The user may have gone on while it was read.
        if self.state() != before && !self.may_lose().await {
            return;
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
            is_translation: has_original,
            has_original: has_original && !is_copy,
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
        if !has_media {
            self.follow_links(has_asked || is_copy).await;
        }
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
        work::start(self.glossary.keep());
        let row = self.recall_view(&file);
        file.is_translation |= self.settings.panels.layout.get_untracked() == Layout::Translation;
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
                self.keeper.keep_original(&name, place).await;
                done.give(());
            });
            kept = Some(until_done);
        }
        let mut format = Format::of(&name).unwrap_or(Format::Ass);
        let (state, text, original) = loop {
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
            let (state, mut script, agreed) = (self.state(), self.document(), accepted.clone());
            // Only this format has a place for them.
            let links = place.as_ref().filter(|_| format == Format::Ass).map(|place| self.links_at(place));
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
                Ok((format.write(&script), original))
            });
            match text.await.ok_or("the script could not be written")? {
                Ok((text, original)) => break (state, text, original),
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
                is_translation,
                has_original,
                ..File::default()
            });
            self.saved.set(Some(state.1));
            self.dirty.set(self.revision() != state.1);
            self.keeper.saved(&self.file.with_untracked(Clone::clone), state.1);
            self.programs.keep(self).await;
            self.glossary.saved(self);
            self.remember();
        }
        self.status.set(match failed {
            Some(error) => Status::OriginalNotKept(error),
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
                Ok(Some(Picked::Large(place))) => self.take_from(place, Purpose::Original, false).await,
                Ok(Some(Picked::Read(file))) => {
                    let bytes = Arc::new(file.bytes);
                    if let Some((loaded, ..)) = self.understand(&file.name, bytes, false, None).await {
                        self.use_original(file.name, loaded.document).await;
                    }
                }
                Ok(None) => {}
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

    // --- Leaving ---

    pub fn quit(self) {
        self.remember_view();
        // A browser lets a page go only when it is told at once.
        let is_kept = !untracked(|| self.keeper.is_on()) && !self.glossary.is_due();
        if !self.dirty.get_untracked() && !self.saving.get_untracked() && is_kept {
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
            self.programs.keep(self).await;
            self.glossary.keep().await;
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
