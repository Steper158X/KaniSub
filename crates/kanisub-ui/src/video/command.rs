//! What the user can ask of videos.

use kanisub_core::scenes;
use kanisub_media::Missing;
use nsh_core::prelude::*;

use super::{
    Size, Stage,
    TableKind::{self, Keyframes, Timecodes},
    VisualCommand,
};
use crate::{
    editor::{Editor, Modal, Place, Status},
    icons::Icon,
    platform::{files, video, work},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VideoCommand {
    Open,
    Blank,
    Close,
    Details,
    /// The fonts attached to it, into a folder.
    SaveFonts,
    /// Its sound, in the audio display.
    OpenSound,
    Stop,
    ZoomIn,
    ZoomOut,
    /// In percent of the picture's own size.
    ZoomTo(u16),
    /// As large as the panel lets it be.
    Fit,
    AutoScroll,
    /// Where scenes begin.
    NextKey,
    PreviousKey,
    /// A file of times, or of keyframes, instead of the video's own.
    OpenTable(TableKind),
    CloseTable(TableKind),
    /// Most of the window is the picture's, or all of it.
    Enlarge,
    Fill,
    Visual(VisualCommand),
}

use VideoCommand::*;

impl VideoCommand {
    pub fn label(self) -> String {
        match self {
            Open => t!("video.open"),
            Blank => t!("video.blank"),
            Close => t!("video.close"),
            Details => t!("video.details"),
            SaveFonts => t!("video.save_fonts"),
            OpenSound => t!("video.open_sound"),
            Stop => t!("video.stop"),
            ZoomIn => t!("video.zoom_in"),
            ZoomOut => t!("video.zoom_out"),
            ZoomTo(percent) => t!("video.zoom_to", percent = percent),
            Fit => t!("video.fit"),
            AutoScroll => t!("video.auto_scroll"),
            NextKey => t!("video.next_key"),
            PreviousKey => t!("video.previous_key"),
            OpenTable(Timecodes) => t!("timecodes.open"),
            OpenTable(Keyframes) => t!("keyframes.open"),
            CloseTable(Timecodes) => t!("timecodes.close"),
            CloseTable(Keyframes) => t!("keyframes.close"),
            Enlarge => t!("video.enlarge"),
            Fill => t!("video.fill"),
            Visual(what) => what.label(),
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            Open | OpenSound => Icon::Film,
            Blank => Icon::Monitor,
            Close => Icon::AudioClose,
            Details => Icon::VideoFile,
            SaveFonts => Icon::FolderDown,
            Stop | ZoomTo(_) => Icon::Stop,
            ZoomIn => Icon::ZoomIn,
            ZoomOut => Icon::ZoomOut,
            Fit => Icon::Focus,
            AutoScroll => Icon::Follow,
            NextKey => Icon::GoToEnd,
            PreviousKey => Icon::GoToStart,
            OpenTable(Timecodes) => Icon::Timecodes,
            CloseTable(Timecodes) => Icon::TimecodesClose,
            OpenTable(Keyframes) | CloseTable(Keyframes) => Icon::Keyframes,
            Enlarge => Icon::Expand,
            Fill => Icon::Fullscreen,
            Visual(what) => what.icon(),
        }
    }

    pub fn shortcuts(self) -> &'static [(&'static str, crate::hotkeys::Where)] {
        use crate::hotkeys::Where::{Everywhere, Grid, Slider};
        match self {
            ZoomIn => &[("mod+numadd", Everywhere)],
            ZoomOut => &[("mod+numsubtract", Everywhere)],
            NextKey => &[("shift+right", Grid), ("shift+right", Slider)],
            PreviousKey => &[("shift+left", Grid), ("shift+left", Slider)],
            Visual(what) => what.shortcuts(),
            _ => &[],
        }
    }

    pub fn is_on(self, editor: Editor) -> Option<bool> {
        Some(match self {
            AutoScroll => editor.follows_line().get(),
            Enlarge => editor.video.size.get() == Size::Large,
            Fill => editor.video.size.get() == Size::Whole,
            Visual(what) => return what.is_on(editor),
            _ => return None,
        })
    }

    pub fn enabled(self, editor: Editor) -> bool {
        match self {
            Open | Blank => video::HERE,
            AutoScroll | OpenTable(_) => true,
            SaveFonts => editor.has_carried_fonts(),
            CloseTable(Timecodes) => editor.video.timecodes.with(Option::is_some),
            CloseTable(Keyframes) => editor.video.keyframe_file.with(Option::is_some),
            Stop => editor.playing.get(),
            Visual(what) => what.enabled(editor),
            OpenSound => editor.video.loaded.with(|l| l.as_ref().is_some_and(|l| l.place.is_some())),
            _ => editor.video.is_open(),
        }
    }

    pub fn run(self, editor: Editor) {
        if !untracked(|| self.enabled(editor)) {
            return;
        }
        let video = editor.video;
        let to = |size| {
            editor.make_room(true);
            video.size.update(|now| *now = if *now == size { Size::Beside } else { size });
            if video.size.get_untracked() != Size::Beside {
                editor.focus(Place::Video);
            }
        };
        match self {
            Open => work::start(async move {
                let kinds = vec![(t!("video.files"), video::EXTENSIONS.to_vec()), (t!("file.any"), vec!["*"])];
                match files::pick(kinds).await {
                    Ok(Some(place)) => video.open(editor, place),
                    Ok(None) => {}
                    Err(error) => editor.status.set(Status::Failed(error.into())),
                }
            }),
            Blank => editor.modal.set(Some(Modal::BlankVideo)),
            Close => video.close(editor),
            Details => editor.modal.set(Some(Modal::Details)),
            SaveFonts => editor.save_carried_fonts(),
            OpenSound => {
                if let Some(place) = video.loaded.with_untracked(|l| l.as_ref()?.place.clone()) {
                    editor.audio.open(editor, place, None);
                }
            }
            Stop => editor.stop_playing(),
            ZoomIn => video.zoom_by(1, None),
            ZoomOut => video.zoom_by(-1, None),
            ZoomTo(percent) => video.zoom_to(Some(percent.into()), None),
            Fit => video.zoom_to(None, None),
            AutoScroll => editor.follows_line().update(|on| *on = !*on),
            NextKey | PreviousKey => {
                let (keys, now) = untracked(|| (video.keyframes(), video.frame_at(editor.time.get())));
                let last = untracked(|| video.last_frame());
                let to =
                    if self == NextKey { scenes::next_key(&keys, now, last) } else { scenes::previous_key(&keys, now) };
                editor.seek_frame(to);
            }
            OpenTable(kind) => video.choose_table(editor, kind),
            CloseTable(kind) => video.close_table(editor, kind),
            Enlarge => to(Size::Large),
            Fill => to(Size::Whole),
            Visual(what) => what.run(editor),
        }
    }
}

/// What is missing of FFmpeg or libass.
pub fn missing(missing: Missing) -> String {
    match missing {
        Missing::Files(folder) => t!("ffmpeg.no_files", folder = folder.display()),
        Missing::Broken(file, error) => t!("ffmpeg.broken", file = file.display(), error = error),
        Missing::Version { library, wanted, found } => {
            t!("ffmpeg.version", library = library, wanted = wanted, found = found)
        }
        Missing::License(license) => t!("ffmpeg.license", license = license),
    }
}

impl Stage {
    /// What to tell about it.
    pub fn text(&self) -> String {
        match self.clone() {
            Stage::Empty | Stage::Open => String::new(),
            Stage::Opening(name) => t!("status.loading", name = name),
            Stage::NeedsFfmpeg(name, why) => t!("video.needs_ffmpeg", name = name, missing = missing(why)),
            Stage::NoPicture(name) => t!("video.no_picture", name = name),
            Stage::NoDecoder(name, codec) => t!("video.no_decoder", name = name, codec = codec),
            Stage::Undecodable(name) => t!("video.undecodable", name = name),
            Stage::Failed(name, why) => t!("video.failed", name = name, error = why.text()),
            Stage::NoSubtitles(why) => t!("video.no_subtitles", missing = missing(why)),
            Stage::NoFonts(names) => t!("video.no_fonts", fonts = names),
        }
    }
}
