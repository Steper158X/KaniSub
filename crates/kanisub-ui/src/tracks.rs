//! Subtitles out of Matroska files: which tracks there are, which one is
//! wanted, and what it is for.

use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering::Relaxed},
};
use std::time::Duration;

use kanisub_core::{
    Format,
    matroska::{self, Error, Track},
};
use nsh_core::prelude::*;

use crate::{
    editor::{Editor, Modal, Status},
    layout::Layout,
    platform::{
        files::{self, Place},
        work,
    },
    scripts::File,
};

/// Files that can have tracks of subtitles.
pub const EXTENSIONS: [&str; 2] = ["mkv", "mks"];

/// What a track is taken for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    Script,
    Original,
}

/// Languages by their codes in files, each with its own name for itself.
const LANGUAGES: [(&[&str], &str); 30] = [
    (&["tha", "th"], "ไทย"),
    (&["eng", "en"], "English"),
    (&["jpn", "ja"], "日本語"),
    (&["chi", "zho", "zh"], "中文"),
    (&["kor", "ko"], "한국어"),
    (&["fre", "fra", "fr"], "Français"),
    (&["ger", "deu", "de"], "Deutsch"),
    (&["spa", "es"], "Español"),
    (&["por", "pt"], "Português"),
    (&["ita", "it"], "Italiano"),
    (&["rus", "ru"], "Русский"),
    (&["ara", "ar"], "العربية"),
    (&["ind", "id"], "Bahasa Indonesia"),
    (&["may", "msa", "ms"], "Bahasa Melayu"),
    (&["vie", "vi"], "Tiếng Việt"),
    (&["hin", "hi"], "हिन्दी"),
    (&["pol", "pl"], "Polski"),
    (&["dut", "nld", "nl"], "Nederlands"),
    (&["swe", "sv"], "Svenska"),
    (&["nor", "nob", "no", "nb"], "Norsk"),
    (&["dan", "da"], "Dansk"),
    (&["fin", "fi"], "Suomi"),
    (&["tur", "tr"], "Türkçe"),
    (&["ukr", "uk"], "Українська"),
    (&["cze", "ces", "cs"], "Čeština"),
    (&["hun", "hu"], "Magyar"),
    (&["gre", "ell", "el"], "Ελληνικά"),
    (&["heb", "he"], "עברית"),
    (&["lao", "lo"], "ລາວ"),
    (&["fil", "tgl", "tl"], "Filipino"),
];

/// The language of a track for people to read.
pub fn language(code: &str) -> String {
    if matches!(code, "" | "und" | "mis" | "mul" | "zxx") {
        return t!("tracks.no_language");
    }
    let main = code.split('-').next().unwrap_or(code);
    let known = LANGUAGES.iter().find(|(codes, _)| codes.contains(&main));
    known.map_or_else(|| code.to_owned(), |(_, name)| format!("{name} ({code})"))
}

/// The kind of a track: a format, or what it is when that is none of ours.
pub fn kind(track: &Track) -> String {
    match track.format {
        Some(format) => format.extension().to_uppercase(),
        None if ["S_HDMV/PGS", "S_VOBSUB", "S_DVBSUB"].contains(&track.codec.as_str()) => t!("tracks.pictures"),
        None => track.codec.trim_start_matches("S_").to_owned(),
    }
}

/// The name of the script a track becomes.
fn script_name(video: &str, track: &Track) -> String {
    let stem = video.rsplit_once('.').map_or(video, |(stem, _)| stem);
    let language = match track.language.as_str() {
        "" | "und" => String::new(),
        code if code.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') => format!(".{code}"),
        _ => String::new(),
    };
    format!("{stem}{language}.{}", track.format.unwrap_or(Format::Ass).extension())
}

fn why(name: &str, error: &Error) -> Status {
    match error {
        Error::Other => Status::NotMatroska(name.to_owned()),
        Error::Packed => Status::TrackPacked(name.to_owned()),
        Error::Stopped => Status::Ready,
        Error::Io(error) => Status::Failed(error.to_string().into()),
    }
}

impl Editor {
    /// Asks for a video, or takes the open one, and opens one of its tracks.
    pub fn open_from_video(self) {
        if !files::HAVE_PLACES {
            return self.status.set(Status::TracksNotHere);
        }
        work::start(async move {
            let open = self.video.loaded.with_untracked(|video| video.as_ref()?.place.clone());
            if let Some(place) = open.filter(|place| place.has_one_of(&EXTENSIONS)) {
                return self.take_from(place, Purpose::Script).await;
            }
            match files::pick(vec![(t!("tracks.files"), EXTENSIONS.to_vec())]).await {
                Ok(Some(place)) => self.take_from(place, Purpose::Script).await,
                Ok(None) => {}
                Err(error) => self.status.set(Status::Failed(error.into())),
            }
        });
    }

    /// Shows the tracks of subtitles in a file, and takes the one chosen out
    /// of it: a script gets the tab that is there for it.
    pub async fn take_from(self, place: Place, purpose: Purpose) {
        let name = place.name();
        self.status.set(Status::Loading(name.clone()));
        let tracks = match files::with_file(place.clone(), matroska::tracks).await {
            Ok(Ok(tracks)) => tracks,
            Ok(Err(error)) => return self.status.set(why(&name, &error)),
            Err(error) => return self.status.set(Status::Failed(error.into())),
        };
        if tracks.is_empty() {
            return self.status.set(Status::NoTracks(name));
        }
        self.status.set(Status::Ready);
        let tracks = Arc::new(tracks);
        let (of, shown) = (name.clone(), tracks.clone());
        let chosen = self.ask(move |answer| Modal::Tracks { name: of, tracks: shown, purpose, answer }).await;
        let Some((track, purpose)) = chosen.and_then(|(at, purpose)| Some((tracks.get(at)?.clone(), purpose))) else {
            return;
        };
        if purpose == Purpose::Original {
            self.take_as(&name, &place, &track, purpose).await;
            return;
        }
        let Some(editor) = self.window.room(self, true).await else { return };
        let coming = editor.expect(name.clone());
        let is_open = editor.take_as(&name, &place, &track, purpose).await;
        drop(coming);
        self.window.settle(editor, is_open).await;
    }

    async fn take_as(self, name: &str, place: &Place, track: &Track, purpose: Purpose) -> bool {
        let before = self.state();
        let Some(taken) = self.take_track(name, place.clone(), track.clone()).await else { return false };
        let (document, warnings) = (taken.loaded.document, taken.loaded.warnings.len());
        let (lines, script) = (document.len(), script_name(name, track));
        match purpose {
            Purpose::Original => {
                if !self.is_translating() {
                    self.choose_layout(Layout::Translation);
                }
                self.use_original(script.clone(), document).await;
                if !taken.is_cut {
                    return true;
                }
            }
            Purpose::Script => {
                // The user may have gone on while it was read.
                if self.state() != before && !self.may_lose().await || !self.is_there() {
                    return false;
                }
                self.show(document, File::taken(script.clone(), place), None);
                self.join_source(place);
            }
        }
        self.status.set(if taken.is_cut {
            Status::TakenInPart(name.to_owned(), lines)
        } else if warnings > 0 {
            Status::Damaged(script, warnings)
        } else {
            Status::Opened(script, lines)
        });
        if purpose == Purpose::Script {
            self.carried.follow_script(self, Some(place));
        }
        true
    }

    /// Reads a track away from the interface. When that takes a while a
    /// dialog tells how far it is, and closing it stops the reading.
    async fn take_track(self, name: &str, place: Place, track: Track) -> Option<matroska::Taken> {
        let stop = Arc::new(AtomicBool::new(false));
        let is_done = Arc::new(AtomicBool::new(false));
        let share = signal(0_u32);
        let (to, mut mail) = work::mail::<u32>();
        work::start(async move {
            while let Some(percent) = mail.next().await {
                share.set(percent);
            }
        });
        let (stopped, done, of) = (stop.clone(), is_done.clone(), name.to_owned());
        work::start(async move {
            timer(Duration::from_millis(300)).await;
            if !done.load(Relaxed) {
                self.ask(move |answer| Modal::Taking { name: of, share, answer }).await;
                stopped.store(true, Relaxed);
            }
        });
        let last = std::cell::Cell::new(0);
        let read = files::with_file(place, move |file| {
            track.take(file, |done| {
                let percent = (done * 100.0) as u32;
                if last.replace(percent) != percent {
                    to.send(percent);
                }
                !stop.load(Relaxed)
            })
        });
        let taken = read.await;
        is_done.store(true, Relaxed);
        if self.modal.with_untracked(|modal| matches!(modal, Some(Modal::Taking { .. }))) {
            self.modal.set(None);
        }
        match taken {
            Ok(Ok(taken)) => return Some(taken),
            Ok(Err(error)) => self.status.set(why(name, &error)),
            Err(error) => self.status.set(Status::Failed(error.into())),
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::language;

    #[test]
    fn languages_by_every_code_files_use() {
        assert_eq!(["tha", "th", "pt-BR", "xyz"].map(language), ["ไทย (tha)", "ไทย (th)", "Português (pt-BR)", "xyz"]);
    }
}
