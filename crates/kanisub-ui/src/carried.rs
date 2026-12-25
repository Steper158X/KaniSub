//! The fonts attached to videos. Translators get a video whose subtitles ask
//! for fonts nobody has installed: those that came with it are used for its
//! picture, and only there.

use std::{
    io::{self, Read, Seek},
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering::Relaxed},
    },
};

use kanisub_core::{
    attachment::{Font, is_font},
    matroska::{self, Attachment},
};
use nsh_core::{element::SignalEquals, prelude::*};

use crate::{
    editor::{Editor, Modal, Status},
    platform::{
        export::{self, Contents, Item, Written},
        files::{self, HAVE_PLACES, Place},
        work,
    },
    tracks,
};

/// The fonts of one video take no more memory than this.
const MOST: u64 = 256 << 20;

/// What a video brought.
#[derive(Debug, Clone, PartialEq)]
pub struct Carrier {
    pub place: Place,
    pub files: Arc<Vec<Attachment>>,
    /// Those of them that are used.
    pub fonts: Arc<Vec<Font>>,
    /// So many are damaged or too large.
    pub left_out: usize,
}

#[derive(Clone)]
enum Reading {
    /// There is nothing to read, or nothing yet.
    No,
    /// Until it is told to stop.
    Now(Arc<AtomicBool>),
    Done(Rc<Carrier>),
}

impl Reading {
    fn stop(&self) {
        if let Reading::Now(stop) = self {
            stop.store(true, Relaxed);
        }
    }

    fn done(&self) -> Option<&Rc<Carrier>> {
        if let Reading::Done(carrier) = self { Some(carrier) } else { None }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub struct Carried {
    /// Of the open video, and of the one the script was taken out of: it may
    /// be another one, or closed.
    video: Signal<Reading>,
    script: Signal<Reading>,
}

/// Lists what is attached and reads the fonts of it. `None` when it was
/// stopped or is no such file.
fn read(mut file: impl Read + Seek, place: Place, stop: &AtomicBool) -> Option<Carrier> {
    let found = matroska::attachments(&mut file, || !stop.load(Relaxed));
    let found = found.inspect_err(|error| log::info!("no attachments: {error:?}")).ok()?;
    let mut left = MOST;
    let (mut fonts, mut left_out) = (Vec::new(), 0);
    for attached in found.files.iter().filter(|file| file.is_font()) {
        if stop.load(Relaxed) {
            return None;
        }
        let data =
            if attached.size > left { Err(io::ErrorKind::FileTooLarge.into()) } else { attached.read(&mut file) };
        match data {
            Ok(data) if is_font(&data) => {
                left -= attached.size;
                fonts.push(Font { name: attached.name.clone(), data: Arc::new(data) });
            }
            other => {
                log::warn!("an attached font is not used: {:?}", other.err());
                left_out += 1;
            }
        }
    }
    Some(Carrier { place, files: Arc::new(found.files), fonts: Arc::new(fonts), left_out })
}

impl Carried {
    pub fn new() -> Self {
        Carried {
            video: signal_with(Reading::No, SignalEquals::Never),
            script: signal_with(Reading::No, SignalEquals::Never),
        }
    }

    /// The videos that brought something.
    pub fn carriers(&self) -> Vec<Rc<Carrier>> {
        let mut all: Vec<_> =
            [self.video, self.script].iter().filter_map(|of| of.with(|r| r.done().cloned())).collect();
        all.dedup_by(|a, b| a.place == b.place);
        all
    }

    /// The fonts to draw with. `None` while they are being read.
    pub fn fonts(&self) -> Option<Arc<Vec<Font>>> {
        if [self.video, self.script].iter().any(|of| of.with(|reading| matches!(reading, Reading::Now(_)))) {
            return None;
        }
        let carriers = self.carriers();
        if let [one] = &carriers[..] {
            return Some(one.fonts.clone());
        }
        let mut fonts: Vec<Font> = Vec::new();
        for font in carriers.iter().flat_map(|carrier| carrier.fonts.iter()) {
            if !fonts.contains(font) {
                fonts.push(font.clone());
            }
        }
        Some(Arc::new(fonts))
    }

    /// How many fonts are used. For the interface.
    pub fn count(&self) -> usize {
        self.fonts().map_or(0, |fonts| fonts.len())
    }

    /// Another video is open, or none.
    pub fn follow_video(self, editor: Editor, place: Option<&Place>) {
        self.follow(self.video, editor, place);
    }

    /// The open script came out of this video, or out of none.
    pub fn follow_script(self, editor: Editor, place: Option<&Place>) {
        self.follow(self.script, editor, place);
    }

    fn follow(self, of: Signal<Reading>, editor: Editor, place: Option<&Place>) {
        of.with_untracked(Reading::stop);
        let Some(place) = place.filter(|place| place.has_one_of(&tracks::EXTENSIONS)).cloned() else {
            return of.set(Reading::No);
        };
        // The other one has read it already.
        let known = [self.video, self.script].iter().find_map(|of| of.with_untracked(|r| r.done().cloned()));
        if let Some(known) = known.filter(|known| known.place == place) {
            of.set(Reading::Done(known.clone()));
            return self.tell(editor, &known);
        }
        let stop = Arc::new(AtomicBool::new(false));
        of.set(Reading::Now(stop.clone()));
        work::start(async move {
            let (stopped, from) = (stop.clone(), place.clone());
            let carrier = files::with_file(place, move |file| read(file, from, &stopped)).await;
            if stop.load(Relaxed) {
                return;
            }
            let carrier = carrier.ok().flatten().map(Rc::new);
            of.set(carrier.clone().map_or(Reading::No, Reading::Done));
            if let Some(carrier) = carrier {
                self.tell(editor, &carrier);
            }
        });
    }

    /// Says how many fonts are used, unless there is something worse to say.
    fn tell(self, editor: Editor, carrier: &Carrier) {
        let (used, left_out) = (carrier.fonts.len(), carrier.left_out);
        let is_free = editor.status.with_untracked(|status| {
            matches!(status, Status::Ready | Status::New | Status::Opened(..) | Status::Carried { .. })
        });
        if used + left_out > 0 && (is_free || left_out > 0) {
            editor.status.set(Status::Carried { name: carrier.place.name(), used, left_out });
        }
    }
}

impl Editor {
    /// Whether a video brought fonts that could be saved.
    pub fn has_carried_fonts(self) -> bool {
        self.carried.carriers().iter().any(|carrier| carrier.files.iter().any(Attachment::is_font))
    }

    /// Puts the fonts of the videos into a folder the user picks.
    pub fn save_carried_fonts(self) {
        let carriers = untracked(|| self.carried.carriers());
        let fonts = carriers.iter().flat_map(|carrier| {
            let fonts = carrier.files.iter().filter(|file| file.is_font());
            fonts.map(|file| (file.name.clone(), Contents::Inside(carrier.place.clone(), file.clone())))
        });
        let items = Item::list(fonts.collect());
        let near = carriers.first().map(|carrier| carrier.place.clone());
        work::start(async move {
            match self.put_into_folder(near, items, None).await {
                Some(Ok((folder, written))) => self.status.set(Status::Exported(folder, written)),
                Some(Err(error)) => self.status.set(Status::Failed(error.into())),
                None => {}
            }
        });
    }

    /// Writes files into a folder the user picks, or one where they say. What
    /// is there is replaced only when they say so. `back` is the dialog this
    /// comes from. Gives the folder's name; `None` when nothing was picked.
    pub async fn put_into_folder(
        self,
        near: Option<Place>,
        mut items: Vec<Item>,
        back: Option<Modal>,
    ) -> Option<Result<(String, Written), String>> {
        if !HAVE_PLACES {
            return Some(Ok((t!("export.downloads"), export::download(items).await)));
        }
        if let [item] = &items[..] {
            let asked =
                files::ask_where(item.name().to_owned(), near.as_ref(), vec![(t!("file.any"), vec!["*"])]).await;
            let place = match asked {
                Ok(place) => place?.1?,
                Err(error) => return Some(Err(error)),
            };
            let folder = place.folder().map_or_else(String::new, |folder| folder.name());
            return Some(Ok((folder, export::write_at(place, items.remove(0)).await)));
        }
        let folder = match files::pick_folder(near.as_ref()).await {
            Ok(folder) => folder?,
            Err(error) => return Some(Err(error)),
        };
        let written = self.write_into(folder.clone(), items, back, export::always()).await?;
        Some(Ok((folder.name(), written)))
    }

    /// The same with a folder that is known. `None` when the user would
    /// rather not.
    pub async fn write_into(
        self,
        folder: Place,
        items: Vec<Item>,
        back: Option<Modal>,
        go_on: export::GoOn,
    ) -> Option<Written> {
        let items = Arc::new(items);
        let names = export::in_the_way(folder.clone(), items.clone()).await;
        let mut replaces = false;
        if !names.is_empty() {
            let of = folder.name();
            let answer = self.ask(move |answer| Modal::Replace { folder: of, names, answer }).await;
            if back.is_some() {
                self.modal.set(back);
            }
            replaces = answer?;
        }
        Some(export::write(folder, items, replaces, go_on).await)
    }
}

/// What came of writing files into a folder.
pub fn told(folder: &str, written: &Written) -> String {
    let Written { written, kept, failed, .. } = written;
    if let Some((name, why)) = failed.first() {
        return t!("export.failed", count = failed.len(), name = name, error = why, written = written);
    }
    if *kept > 0 {
        return t!("export.kept", folder = folder, written = written, kept = kept);
    }
    t!("export.done", folder = folder, written = written)
}
