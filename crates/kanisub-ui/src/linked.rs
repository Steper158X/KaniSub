//! The files a script belongs with: opened together with it, and written
//! into it when it is saved.

use std::{
    collections::BTreeMap,
    hash::{BuildHasher, RandomState},
};

use kanisub_core::{Document, links::Links};
use kanisub_media::{Made, video::Blank};
use nsh_core::prelude::*;

use crate::{
    editor::{Editor, Modal, Status},
    platform::{
        files::{self, Found, Place},
        kept, work,
    },
    settings::LinkedFiles,
    video::{TableKind, blank},
};

/// A file, or what is made up in its place.
#[derive(Debug, Clone, PartialEq)]
pub enum Source<T> {
    File(Place),
    Made(T),
}

/// What a script names and could be opened.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Linked {
    pub video: Option<Source<Blank>>,
    pub audio: Option<Source<Made>>,
    pub timecodes: Option<Place>,
    pub keyframes: Option<Place>,
    frame: i32,
    /// Some of it is on another machine, which hears of it when it opens.
    pub is_far: bool,
}

/// What Aegisub calls a sound without a file.
const MADE: &str = "dummy-audio:";

fn write_made(made: Made) -> String {
    let kind = if made == Made::Noise { "noise" } else { "silence" };
    format!("{MADE}{kind}?sr=44100&bd=16&ch=1&ln=396900000")
}

fn read_made(text: &str) -> Option<Made> {
    let kind = text.strip_prefix(MADE)?;
    Some(if kind.starts_with("noise") { Made::Noise } else { Made::Blank })
}

fn is_file(text: &str) -> bool {
    !text.starts_with('?') && !text.starts_with(MADE)
}

/// How the script `new` names what `old` calls `name`: the same, unless that
/// would lead elsewhere.
fn rewritten(name: &str, old: &Place, new: &Place) -> String {
    match old.named(name) {
        Some(meant) if new.named(name).as_ref() != Some(&meant) => meant.written_in(new),
        _ => name.to_owned(),
    }
}

/// Files that a script only has the names of, because the way there says who
/// uses this computer. KaniSub has it with its own data:
/// docs/decisions/linked-media.md.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Hidden {
    /// What the script knows them by.
    id: Option<String>,
    /// Where they are, by what the script has them for and their name.
    files: BTreeMap<String, String>,
}

/// What the script has a file for, beside its name.
fn slots(links: &mut Links) -> [(&'static str, &mut Option<String>); 4] {
    [
        ("video", &mut links.video),
        ("audio", &mut links.audio),
        ("timecodes", &mut links.timecodes),
        ("keyframes", &mut links.keyframes),
    ]
}

impl Hidden {
    fn folder() -> Option<kept::Folder> {
        /// Small, and nobody finds the video again without.
        const SCRIPTS: usize = 5000;
        kept::folder("linked", SCRIPTS)
    }

    /// What is kept for a script that was read from `place`: by what it says,
    /// or where another program left that out, by where it is.
    pub(crate) async fn of(document: &Document, place: Option<&Place>) -> Self {
        let mut links = Links::of(document);
        let id = links.kept_as.take();
        let is_name = |name: &Option<String>| name.as_ref().is_some_and(|name| !name.contains(['/', '\\']));
        let has_names = slots(&mut links).iter().any(|(_, name)| is_name(name));
        let (Some(folder), true) = (Self::folder(), has_names) else { return Hidden { id, files: BTreeMap::new() } };
        let (by_id, by_place) = (id.clone(), place.and_then(Place::key));
        let read = move || [by_id, by_place].into_iter().flatten().find_map(|key| folder.read(&key));
        let kept = work::run(read).await.flatten();
        let files = kept.and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default();
        Hidden { id, files }
    }

    fn at(slot: &str, name: &str) -> String {
        format!("{slot}/{name}")
    }

    /// Where a file is that the script calls `name`.
    fn whole(&self, slot: &str, name: &str) -> Option<Place> {
        self.files.get(&Self::at(slot, name)).and_then(|path| Place::of(path))
    }

    /// Writes down where they are, for the script that is to be at `place`.
    pub(crate) async fn keep(&self, place: &Place) {
        let (Some(folder), Some(id)) = (Self::folder().filter(|_| !self.files.is_empty()), &self.id) else { return };
        let Ok(text) = serde_json::to_string(&self.files) else { return };
        let keys: Vec<_> = [Some(id.clone()), place.key()].into_iter().flatten().collect();
        let number = nsh_core::time::unix_ms().max(0.0) as u64;
        work::run(move || keys.iter().for_each(|key| folder.write(key, number, Some(&text)))).await;
    }
}

/// A name for the files of one script. It tells nothing of who made it up.
fn new_id() -> String {
    format!("{:016x}", RandomState::new().hash_one(0_u8))
}

impl Linked {
    fn is_empty(&self) -> bool {
        self.video.is_none() && self.audio.is_none() && self.timecodes.is_none() && self.keyframes.is_none()
    }

    /// Looks for what `links` names. Also what is not there.
    async fn find(links: Links, script: Place) -> (Self, Vec<String>) {
        let names = [&links.video, &links.audio, &links.timecodes, &links.keyframes];
        let files: Vec<Option<String>> = names.map(|name| name.clone().filter(|text| is_file(text))).into();
        let mut found = files::find(files.iter().flatten().cloned().collect(), script).await.into_iter();
        let (mut missing, mut is_far) = (Vec::new(), false);
        let mut each = files.iter().map(|file| match file.as_ref().and_then(|_| found.next())? {
            Found::There(place) => Some(place),
            Found::Far(place) => {
                is_far = true;
                Some(place)
            }
            Found::Missing(name) => {
                if !missing.contains(&name) {
                    missing.push(name);
                }
                None
            }
        });
        let mut next = || each.next().flatten();
        let (video, audio, timecodes, keyframes) = (next(), next(), next(), next());
        let made = links.video.as_deref().and_then(blank::read).map(Source::Made);
        let made_sound = links.audio.as_deref().and_then(read_made).map(Source::Made);
        // The video's own sound opens with it.
        let audio = audio.filter(|audio| video.as_ref().is_none_or(|video| !video.is_same(audio)));
        let linked = Linked {
            video: video.map(Source::File).or(made),
            audio: audio.map(Source::File).or(made_sound),
            timecodes,
            keyframes,
            frame: links.frame.unwrap_or(0),
            is_far,
        };
        (linked, missing)
    }
}

impl Editor {
    /// Opens the files that the script just opened belongs with, after asking
    /// if the user has it so. `has_asked` when opening it brought a question
    /// already: one is enough.
    pub(crate) async fn follow_links(self, has_asked: bool) {
        // A question about them, and what they show, are for whoever looks.
        if !self.in_view().await {
            return;
        }
        let opened = self.opened.get_untracked();
        let wanted = self.settings.linked_files.get_untracked();
        let Some(script) = self.script_place().filter(|_| wanted != LinkedFiles::Never) else { return };
        let mut links = self.with_document_now(Links::of);
        if links == (Links { frame: links.frame, kept_as: links.kept_as.clone(), ..Links::default() }) {
            return;
        }
        let hidden = self.file.with_untracked(|file| file.hidden.clone());
        let mut names = BTreeMap::new();
        for (slot, name) in slots(&mut links) {
            let whole = name.as_ref().and_then(|name| hidden.whole(slot, name)?.key());
            if let (Some(name), Some(whole)) = (name, whole) {
                names.insert(whole.clone(), std::mem::replace(name, whole));
            }
        }
        let (mut linked, mut missing) = Linked::find(links, script).await;
        for one in &mut missing {
            if let Some(name) = names.get(one) {
                one.clone_from(name);
            }
        }
        // What is open already stays as it is.
        let video = self.video.loaded.with_untracked(|loaded| loaded.as_ref()?.place.clone());
        if let (Some(Source::File(new)), Some(old)) = (&linked.video, &video)
            && new.is_same(old)
        {
            linked.video = None;
            self.video.is_linked.set(true);
        }
        let audio = self.audio.loaded.with_untracked(|loaded| loaded.as_ref()?.place.clone());
        if let (Some(Source::File(new)), Some(old)) = (&linked.audio, &audio)
            && new.is_same(old)
        {
            linked.audio = None;
            self.audio.is_linked.set(true);
        }
        let is_here = move || self.opened.get_untracked() == opened;
        if !is_here() {
            return;
        }
        let asks = linked.is_far || wanted == LinkedFiles::Ask;
        // One question is enough, and another machine hears nothing without one.
        if !linked.is_empty() && !(has_asked && linked.is_far) {
            if asks && !has_asked {
                let (given, names) = (linked.clone(), missing.clone());
                let answer = self.ask(|answer| Modal::Linked { linked: given, missing: names, answer }).await;
                if answer.is_none() || !is_here() {
                    return;
                }
            }
            // Who says yes wants to see it. What comes unasked leaves the
            // window as this file was left.
            self.keeps_layout.set(!(asks && !has_asked) && self.has_view());
            self.open_linked(linked).await;
            self.keeps_layout.set(false);
        }
        if !missing.is_empty() && is_here() {
            self.status.set(Status::LinksMissing(missing.join(", ")));
        }
    }

    async fn open_linked(self, linked: Linked) {
        let Linked { video, audio, timecodes, keyframes, frame, .. } = linked;
        let opened = self.opened.get_untracked();
        match video {
            Some(Source::File(place)) => {
                self.video.load(self, place, frame, audio.is_none()).await;
            }
            Some(Source::Made(blank)) => {
                self.video.open_blank(self, blank);
                self.video.arrive(self, frame);
            }
            None => {}
        }
        if self.opened.get_untracked() != opened {
            return;
        }
        match audio {
            Some(Source::File(place)) => self.audio.open(self, place, None),
            Some(Source::Made(made)) => self.audio.open_made(self, made),
            None => {}
        }
        for (place, kind) in [(timecodes, TableKind::Timecodes), (keyframes, TableKind::Keyframes)] {
            let Some(place) = place else { continue };
            let name = place.name();
            match files::read(place).await {
                Ok(file) => {
                    if self.video.use_table(self, file, Some(kind)).await.is_some() {
                        self.status.set(Status::NoTable(kind, name));
                    }
                }
                Err(error) => self.status.set(Status::Failed(error.into())),
            }
        }
    }

    /// Where the open script is, or was before it was restored.
    fn script_place(&self) -> Option<Place> {
        self.file.with_untracked(|file| file.place.clone().or_else(|| Place::of(&file.origin)))
    }

    /// What the script will say it belongs with, once it is at `place`, and
    /// what it will not say.
    pub(crate) fn links_at(&self, place: &Place) -> (Links, Hidden) {
        let mut links = self.with_document_now(Links::of);
        let old = self.script_place();
        let mut hidden = self.file.with_untracked(|file| file.hidden.clone());
        // Those the script had, from where it is now.
        for (slot, name) in slots(&mut links) {
            let Some(name) = name.as_mut().filter(|name| is_file(name)) else { continue };
            if let Some(whole) = hidden.whole(slot, name) {
                *name = whole.written_in(place);
            } else if let Some(old) = &old {
                *name = rewritten(name, old, place);
            }
        }
        let had = links.clone();
        let (video, audio) = (self.video, self.audio);
        if video.is_linked.get_untracked() {
            links.video = video.loaded.with_untracked(|loaded| {
                let loaded = loaded.as_ref()?;
                loaded.place.as_ref().map(|file| file.written_in(place)).or_else(|| loaded.blank.map(blank::write))
            });
            let frame = untracked(|| video.frame_at(self.time.get()));
            links.frame = links.video.as_ref().map(|_| frame);
        }
        if audio.is_linked.get_untracked() {
            links.audio = audio.loaded.with_untracked(|loaded| {
                let loaded = loaded.as_ref()?;
                loaded.place.as_ref().map(|file| file.written_in(place)).or_else(|| loaded.made.map(write_made))
            });
        }
        if video.are_timecodes_linked.get_untracked() {
            let file = video.timecodes.with_untracked(|file| file.as_ref()?.place.clone());
            links.timecodes = file.map(|file| file.written_in(place));
        }
        if video.are_keyframes_linked.get_untracked() {
            let file = video.keyframe_file.with_untracked(|file| file.as_ref()?.place.clone());
            links.keyframes = file.map(|file| file.written_in(place));
        }
        self.hide(&mut links, had, &mut hidden, place);
        (links, hidden)
    }

    /// Leaves only the names of files where the way there would say who uses
    /// this computer. What somebody else wrote about theirs stays.
    fn hide(&self, links: &mut Links, mut had: Links, hidden: &mut Hidden, place: &Place) {
        let is_moved = !self.file.with_untracked(|file| file.place.as_ref().is_some_and(|now| now.is_same(place)));
        let mut is_any = false;
        let mut is_unknown = false;
        for ((slot, name), (_, had)) in slots(links).into_iter().zip(slots(&mut had)) {
            let Some(text) = name.as_ref().filter(|name| is_file(name)) else { continue };
            let Some(whole) = place.named(text) else { continue };
            let was_hidden = hidden.files.values().any(|path| Place::of(path).is_some_and(|path| path.is_same(&whole)));
            let only_own = had.as_ref() == Some(text) && !was_hidden;
            is_unknown |= !text.contains(['/', '\\']);
            if let Some(path) = whole.key().filter(|_| whole.names_a_user(text, only_own)) {
                let short = whole.name();
                hidden.files.insert(Hidden::at(slot, &short), path);
                *name = Some(short);
                is_any = true;
            }
        }
        if is_any && (is_moved || hidden.id.is_none()) {
            hidden.id = Some(new_id());
        }
        // One made on another computer, which knows what these are.
        links.kept_as = hidden.id.clone().filter(|_| is_any || is_unknown);
    }

    /// What is open belongs to the open script.
    pub(crate) fn join_media(&self) {
        if self.video.is_open_now() {
            self.video.is_linked.set(true);
            self.video.are_timecodes_linked.set(true);
            self.video.are_keyframes_linked.set(true);
        }
        if self.audio.loaded.with_untracked(Option::is_some) {
            self.audio.is_linked.set(true);
        }
    }

    /// The script came out of the file at `place`: where that is open, it
    /// belongs to the script.
    pub(crate) fn join_source(&self, place: &Place) {
        let is_it = |open: Option<&Place>| open.is_some_and(|open| open.is_same(place));
        if self.video.loaded.with_untracked(|video| is_it(video.as_ref().and_then(|video| video.place.as_ref()))) {
            self.video.is_linked.set(true);
        }
        if self.audio.loaded.with_untracked(|audio| is_it(audio.as_ref().and_then(|audio| audio.place.as_ref()))) {
            self.audio.is_linked.set(true);
        }
    }

    /// What is open was opened for another script than the one that comes.
    pub(crate) fn part_from_media(&self) {
        let video = self.video;
        for link in [video.is_linked, video.are_timecodes_linked, video.are_keyframes_linked, self.audio.is_linked] {
            link.set(false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    #[test]
    fn a_script_saved_elsewhere_still_names_the_same_files() {
        let place = |path| Place::of(path).unwrap();
        let old = place(r"D:\show\ep1.ass");
        let to = |name, new| rewritten(name, &old, &place(new));
        assert_eq!(to("../raw/a.mkv", r"D:\show\ep1 new.ass"), "../raw/a.mkv");
        assert_eq!(to("a.mkv", r"D:\show\done\ep1.ass"), "../a.mkv");
        assert_eq!(to("a.mkv", r"E:\ep1.ass"), r"D:\show\a.mkv");
        assert_eq!(to(r"C:\a.mkv", r"E:\ep1.ass"), r"C:\a.mkv");
    }

    #[test]
    fn made_up_sounds_are_written_in_words() {
        assert_eq!(write_made(Made::Blank), "dummy-audio:silence?sr=44100&bd=16&ch=1&ln=396900000");
        for made in [Made::Blank, Made::Noise] {
            assert_eq!(read_made(&write_made(made)), Some(made));
        }
        assert_eq!(read_made("a.wav"), None);
        assert!(is_file("a.wav") && !is_file(&write_made(Made::Noise)) && !is_file("?dummy:25:1:16:16:0:0:0:"));
    }
}
