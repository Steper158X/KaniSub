//! Which tab a file goes into. An untouched empty script gives way to it, as
//! it always did; anything else stays, and the file gets a tab of its own.

use super::{Expected, Window};
use crate::{
    editor::{Editor, Status},
    platform::{
        files::{self, Picked, Place},
        sound, video, work,
    },
    scripts,
    settings::OpenIn,
    tracks::{self, Purpose},
    video::TABLES,
};

/// A file on its way, and what is opened with it.
pub struct Coming {
    what: Picked,
    video: Option<Place>,
    sound: Option<Place>,
}

impl Coming {
    pub fn new(what: Picked) -> Self {
        Coming { what, video: None, sound: None }
    }

    fn has_media(&self) -> bool {
        self.video.is_some() || self.sound.is_some()
    }
}

/// The files that were given together, by what is done with them.
#[derive(Default)]
struct Sorted {
    scripts: Vec<Coming>,
    /// Files with subtitles in them only.
    tracks: Vec<Place>,
    /// Media without a script.
    video: Option<Place>,
    sound: Option<Place>,
    /// What there was no use for.
    left_out: Vec<String>,
}

fn stem(name: &str) -> String {
    name.rsplit_once('.').map_or(name, |(stem, _)| stem).to_lowercase()
}

/// How well the names of a script and a video go together: `ep 01.th.ass` is
/// of `ep 01.mkv` and not of `ep 0.mkv`.
fn likeness(script: &str, media: &str) -> Option<usize> {
    let (script, media) = (stem(script), stem(media));
    let goes_on = |long: &str, short: &str| {
        long.strip_prefix(short).is_some_and(|rest| rest.chars().next().is_none_or(|next| !next.is_alphanumeric()))
    };
    let is_like = !media.is_empty() && (goes_on(&script, &media) || goes_on(&media, &script));
    is_like.then(|| script.len().min(media.len()))
}

/// The place among `media` that `script` belongs with best.
fn partner(script: &str, media: &[Place]) -> Option<usize> {
    let like = |(at, place): (usize, &Place)| Some((likeness(script, &place.name())?, std::cmp::Reverse(at)));
    media.iter().enumerate().filter_map(like).max().map(|(_, at)| at.0)
}

fn sort(files: Vec<Picked>) -> Sorted {
    let mut sorted = Sorted::default();
    let (mut videos, mut sounds, mut others) = (Vec::new(), Vec::new(), Vec::new());
    for file in files {
        let place = file.place().cloned();
        let is = |extensions: &[&str]| place.as_ref().is_some_and(|place| place.has_one_of(extensions));
        if is(&["mks"]) {
            sorted.tracks.extend(place);
        } else if is(&video::EXTENSIONS) {
            videos.extend(place);
        } else if is(&sound::EXTENSIONS) {
            sounds.extend(place);
        } else if scripts::is_script(&file.name()) {
            sorted.scripts.push(Coming::new(file));
        } else {
            others.push(file);
        }
    }
    // Times of frames, or something that has another name than it should.
    if sorted.scripts.is_empty() && videos.is_empty() && sounds.is_empty() && sorted.tracks.is_empty() {
        sorted.scripts.extend(others.drain(..).take(1).map(Coming::new));
    }
    if let [only] = &mut sorted.scripts[..] {
        // One of each belong together, whatever they are called.
        let name = only.what.name();
        let of = |media: &mut Vec<Place>| {
            let at = partner(&name, media).unwrap_or(0);
            (at < media.len()).then(|| media.remove(at))
        };
        only.video = of(&mut videos);
        only.sound = if only.video.is_none() { of(&mut sounds) } else { None };
    } else {
        for script in &mut sorted.scripts {
            // Two scripts may be of one video.
            let name = script.what.name();
            script.video = partner(&name, &videos).map(|at| videos[at].clone());
            if script.video.is_none() {
                script.sound = partner(&name, &sounds).map(|at| sounds[at].clone());
            }
        }
        let is_free = |place: &Place| {
            !sorted
                .scripts
                .iter()
                .any(|script| [&script.video, &script.sound].into_iter().flatten().any(|used| used.is_same(place)))
        };
        videos.retain(is_free);
        sounds.retain(is_free);
    }
    if sorted.scripts.is_empty() {
        sorted.video = (!videos.is_empty()).then(|| videos.remove(0));
        sorted.sound = (sorted.video.is_none() && !sounds.is_empty()).then(|| sounds.remove(0));
    }
    sorted.left_out = videos.iter().chain(&sounds).map(Place::name).chain(others.iter().map(Picked::name)).collect();
    sorted
}

impl Window {
    pub fn uses_tabs(self) -> bool {
        self.settings.open_in.get_untracked() == OpenIn::Tabs
    }

    /// The tab where this file is open already.
    pub fn find(self, place: &Place) -> Option<Editor> {
        let has = |editor: &Editor| {
            let is_open =
                editor.file.with_untracked(|file| file.place.as_ref().is_some_and(|open| open.is_same(place)));
            // Or on its way.
            is_open || editor.expected.with_untracked(|coming| coming.as_ref().is_some_and(|one| one.is_same(place)))
        };
        self.editors_now().into_iter().find(has)
    }

    /// The tab for something new, coming from `from`: that one if nobody did
    /// anything with it, else another, which is brought into view if
    /// `is_first`. `None` when the user would not let go of what is there.
    pub(crate) async fn room(self, from: Editor, is_first: bool) -> Option<Editor> {
        if !self.uses_tabs() {
            return from.may_lose().await.then_some(from);
        }
        if from.is_there() && from.is_untouched() {
            return Some(from);
        }
        let new = self.add(from);
        if is_first {
            // Behind a dialog it waits in the row.
            self.show(new);
        }
        Some(new)
    }

    /// What the user chose in the dialog for opening.
    pub(crate) async fn open_chosen(self, from: Editor, chosen: Vec<Picked>) {
        let is_tracks = |file: &Picked| file.place().is_some_and(|place| place.has_one_of(&tracks::EXTENSIONS));
        let (tracks, scripts): (Vec<_>, Vec<_>) = chosen.into_iter().partition(is_tracks);
        if !scripts.is_empty() {
            self.open_files(from, scripts.into_iter().map(Coming::new).collect()).await;
        }
        for place in tracks.iter().filter_map(Picked::place) {
            self.editor_now().take_from(place.clone(), Purpose::Script).await;
        }
    }

    /// Files that come together, dropped or on the command line: subtitles
    /// find their videos by name.
    pub(crate) async fn open_together(self, from: Editor, files: Vec<Picked>) {
        let Sorted { scripts, tracks, video, sound, left_out } = sort(files);
        if let Some(place) = video {
            from.video.open(from, place);
        }
        if let Some(place) = sound {
            from.audio.open(from, place, None);
        }
        if !scripts.is_empty() {
            self.open_files(from, scripts).await;
        }
        for place in tracks {
            self.editor_now().take_from(place, Purpose::Script).await;
        }
        if !left_out.is_empty() {
            log::info!("not opened: {left_out:?}");
            self.tell(Status::LeftOut(left_out.join(", ")));
        }
    }

    /// Opens files, each in a tab of its own. The first comes into view, the
    /// others wait in the background. Until the first is open.
    pub(crate) async fn open_files(self, from: Editor, files: Vec<Coming>) {
        let mut last = from;
        let mut rooms = Vec::new();
        for file in files {
            let Some((editor, file, guard)) = self.expect_file(from, last, file, rooms.is_empty()).await else {
                if self.uses_tabs() {
                    continue;
                }
                return;
            };
            last = editor;
            rooms.push((editor, file, guard));
            if !self.uses_tabs() {
                break;
            }
        }
        let mut rooms = rooms.into_iter();
        if let Some((editor, file, guard)) = rooms.next() {
            self.open_in(editor, file, guard).await;
        }
        for (editor, file, guard) in rooms {
            work::start(self.open_in(editor, file, guard));
        }
    }

    /// The tab for a file, kept for it. `None` when it needs none: it is open
    /// already, or tells of the frames of the open video.
    async fn expect_file(
        self,
        from: Editor,
        last: Editor,
        mut file: Coming,
        is_first: bool,
    ) -> Option<(Editor, Coming, Expected)> {
        let place = file.what.place().cloned();
        if let Some(there) = place.as_ref().and_then(|place| self.find(place)).filter(|_| self.uses_tabs()) {
            if is_first && self.show(there) {
                there.status.set(Status::OpenAlready(there.tab_name()));
            }
            if file.has_media() {
                work::start(there.open_media(file.video, file.sound));
            }
            return None;
        }
        // Times of frames are no script, and take the place of none.
        let name = file.what.name().to_lowercase();
        if TABLES.iter().any(|kind| name.ends_with(&format!(".{kind}"))) {
            let read = match file.what {
                Picked::There(place) => files::read(place).await,
                Picked::Read(read) => Ok(read),
                Picked::Large(_) => return None,
            };
            match from.but_a_table(read).await? {
                Ok(read) => file.what = Picked::Read(read),
                Err(error) => {
                    place.iter().for_each(|place| from.not_recent(place));
                    from.status.set(Status::Failed(error.into()));
                    return None;
                }
            }
        }
        let editor = self.room(last, is_first).await?;
        let guard = editor.expect(file.what.name());
        editor.expected.set(place);
        Some((editor, file, guard))
    }

    /// Reads a file and shows it in its tab.
    async fn open_in(self, editor: Editor, file: Coming, guard: Expected) {
        // The video starts to open while the script is read. In the background
        // it waits until somebody looks.
        let has_media = file.has_media();
        let is_seen = editor.is_in_view_now();
        let before = editor.state();
        let Coming { what, video, sound } = file;
        let (mut video, mut sound) = (video, sound);
        if is_seen {
            video.take().into_iter().for_each(|place| editor.video.open(editor, place));
            sound.take().into_iter().for_each(|place| editor.audio.open(editor, place, None));
        }
        let place = what.place().cloned();
        let opened = match what {
            Picked::Read(file) => Ok(file),
            Picked::There(place) | Picked::Large(place) => {
                editor.status.set(Status::Loading(place.name()));
                files::read(place).await
            }
        };
        if opened.is_err() {
            place.iter().for_each(|place| editor.not_recent(place));
        }
        let is_there = editor.is_there();
        let has_asked = if is_there { editor.load(opened, has_media && is_seen, before).await } else { None };
        drop(guard);
        self.settle(editor, has_asked.is_some()).await;
        if let Some(has_asked) = has_asked {
            if !has_media {
                work::start(editor.follow_links(has_asked));
            } else if !is_seen {
                work::start(editor.open_media(video, sound));
            }
        }
    }

    /// A tab that was made for a file goes again when nothing came of it. What
    /// it had to say is said in the one in view.
    pub(crate) async fn settle(self, editor: Editor, is_open: bool) {
        if is_open || !editor.is_there() || !editor.is_untouched() || self.editors_now().len() == 1 {
            return;
        }
        let status = editor.status.get_untracked();
        self.remove(editor).await;
        if !matches!(status, Status::Ready | Status::Loading(_)) {
            self.tell(status);
        }
    }
}

impl Editor {
    /// Opens what came with the script, once the user looks at it.
    async fn open_media(self, video: Option<Place>, sound: Option<Place>) {
        if !self.in_view().await {
            return;
        }
        video.into_iter().for_each(|place| self.video.open(self, place));
        sound.into_iter().for_each(|place| self.audio.open(self, place, None));
        self.belongs_together();
    }

    /// Something is on its way into this tab, for as long as the answer is
    /// held.
    pub(crate) fn expect(self, name: String) -> Expected {
        self.coming.set(Some(name));
        Expected(self)
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;

    fn there(names: &[&str]) -> Vec<Picked> {
        names.iter().map(|name| Picked::There(Place::of(&format!("C:/a/{name}")).unwrap())).collect()
    }

    fn pairs(names: &[&str]) -> (Vec<(String, Option<String>)>, Vec<String>) {
        let sorted = sort(there(names));
        let pair = |one: &Coming| (one.what.name(), one.video.as_ref().or(one.sound.as_ref()).map(Place::name));
        (sorted.scripts.iter().map(pair).collect(), sorted.left_out)
    }

    fn pair(script: &str, media: Option<&str>) -> (String, Option<String>) {
        (script.to_owned(), media.map(str::to_owned))
    }

    #[test]
    fn scripts_find_their_videos_by_name() {
        let (found, left) = pairs(&["ep 1.mkv", "ep 10.ass", "ep 10.mkv", "ep 1.th.ass", "ep 2.srt", "ep 3.mkv"]);
        let wanted =
            [pair("ep 10.ass", Some("ep 10.mkv")), pair("ep 1.th.ass", Some("ep 1.mkv")), pair("ep 2.srt", None)];
        assert_eq!(found, wanted);
        assert_eq!(left, ["ep 3.mkv"]);
    }

    #[test]
    fn one_of_each_belong_together_whatever_they_are_called() {
        assert_eq!(pairs(&["raw.mkv", "words.ass"]).0, [pair("words.ass", Some("raw.mkv"))]);
        assert_eq!(pairs(&["song.wav", "words.ass"]).0, [pair("words.ass", Some("song.wav"))]);
        // The one with the name is the better one.
        assert_eq!(pairs(&["raw.mkv", "words.mkv", "words.ass"]).0, [pair("words.ass", Some("words.mkv"))]);
    }

    #[test]
    fn a_video_alone_is_for_the_tab_in_view() {
        let sorted = sort(there(&["raw.mkv"]));
        assert!(sorted.scripts.is_empty() && sorted.left_out.is_empty());
        assert_eq!(sorted.video.map(|place| place.name()).as_deref(), Some("raw.mkv"));
    }
}
