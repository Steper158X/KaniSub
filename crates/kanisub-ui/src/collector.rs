//! The fonts a script needs, as Aegisub's Fonts Collector: which are there,
//! what they lack and where they are used, and a copy of them to take along.

use std::{
    path::PathBuf,
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering::Relaxed},
    },
    time::Duration,
};

use kanisub_core::{
    Document, Selection,
    attachment::{Font, Kind, LARGEST, encoded},
    faces::{Faces, Match},
    fonts::{self, Face, Usage},
};
use nsh_core::{element::SignalEquals, prelude::*};

use crate::{
    attachments::size_text,
    carried::told,
    dialogs::{self, label},
    editor::{Editor, Modal, Place as Panel},
    grid::without_tags,
    platform::{
        export::{self, Contents, GoOn, Item, Written},
        files::{self, HAVE_PLACES, Place},
        fonts::finder,
        work,
    },
    rows::{Rows, chosen_of, rows},
    settings::{Kept, kept},
    theme::*,
    widgets::{Say, choice, field, small_button, text_field, tick},
};

/// Players may not take more than this out of one video.
const MUCH: u64 = 32 << 20;
/// So many characters are told one by one.
const TOLD: usize = 50;

/// What to do with the fonts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Action {
    Check,
    Folder,
    /// Where the script is.
    Beside,
    Zip,
    Attach,
}

impl Action {
    /// The first four are Aegisub's, in its order.
    const ALL: [Action; 5] = [Action::Check, Action::Folder, Action::Beside, Action::Zip, Action::Attach];

    fn key(self) -> &'static str {
        match self {
            Action::Check => "check",
            Action::Folder => "folder",
            Action::Beside => "beside",
            Action::Zip => "zip",
            Action::Attach => "attach",
        }
    }

    fn of(key: &str) -> Self {
        Self::ALL.into_iter().find(|action| action.key() == key).unwrap_or(Action::Check)
    }

    fn name(self) -> String {
        match self {
            Action::Check => t!("collect.check"),
            Action::Folder => t!("collect.to_folder"),
            Action::Beside => t!("collect.to_script"),
            Action::Zip => t!("collect.to_zip"),
            Action::Attach => t!("collect.attach"),
        }
    }
}

/// Where a font comes from.
#[derive(Debug, Clone, PartialEq)]
enum From {
    /// On this computer, in a file that is known or not.
    Installed(Option<PathBuf>),
    Script(Font),
    /// Of a video, by its name.
    Video(String, Font),
    Missing,
    /// A browser does not say what is installed.
    Unknown,
    /// A style, not a font, that the script does not have.
    NoStyle,
}

/// A font as the script asks for it, and what was found.
#[derive(Debug, Clone, PartialEq)]
struct Report {
    /// Of a style that is not there only the name and the lines.
    usage: Usage,
    from: From,
    fake_bold: bool,
    fake_italic: bool,
    missing: Vec<char>,
    /// The rows of the lines with some of those.
    lacking: Vec<usize>,
}

impl Report {
    fn is_bad(&self) -> bool {
        matches!(self.from, From::Missing | From::NoStyle) || !self.missing.is_empty()
    }

    /// The font as people say it.
    fn name(&self) -> String {
        let Face { family, weight, italic } = &self.usage.face;
        let mut name = family.clone();
        match weight {
            400 => {}
            700 => name = format!("{name}, {}", t!("collect.bold")),
            weight => name = format!("{name}, {}", t!("collect.weight", weight = weight)),
        }
        if *italic {
            name = format!("{name}, {}", t!("collect.italic"));
        }
        name
    }

    fn state(&self) -> String {
        match self.from {
            From::NoStyle => t!("collect.no_style"),
            From::Missing => t!("collect.missing"),
            From::Unknown => t!("collect.unknown"),
            _ if !self.missing.is_empty() => t!("collect.lacks", count = self.missing.len()),
            _ => t!("collect.found"),
        }
    }

    fn whose(&self) -> String {
        match &self.from {
            From::Installed(_) => t!("collect.installed"),
            From::Script(_) => t!("attachments.script"),
            From::Video(name, _) => name.clone(),
            From::Missing | From::Unknown | From::NoStyle => "–".to_owned(),
        }
    }

    /// The rest, a line for each thing.
    fn details(&self) -> Vec<(bool, String)> {
        let mut all = Vec::new();
        match &self.from {
            From::Installed(Some(path)) => all.push((false, path.display().to_string())),
            From::Installed(None) => all.push((true, t!("collect.no_file"))),
            From::Script(font) | From::Video(_, font) => all.push((false, font.name.clone())),
            From::Missing => all.push((true, t!("collect.missing_what"))),
            From::Unknown => all.push((false, t!("collect.unknown_what"))),
            From::NoStyle => all.push((true, t!("collect.no_style_what"))),
        }
        if !self.missing.is_empty() {
            let mut shown = self.missing.iter().take(TOLD).map(|character| told_character(*character));
            let more = if self.missing.len() > TOLD { " …" } else { "" };
            let characters = shown.by_ref().collect::<Vec<_>>().join(" ") + more;
            all.push((true, t!("collect.lacks_what", characters = characters)));
        }
        if self.fake_bold {
            all.push((false, t!("collect.fake_bold")));
        }
        if self.fake_italic {
            all.push((false, t!("collect.fake_italic")));
        }
        if self.usage.has_drawing && self.usage.characters.is_empty() {
            all.push((false, t!("collect.only_drawings")));
        }
        if !self.usage.styles.is_empty() {
            all.push((false, t!("collect.styles", names = self.usage.styles.join(", "))));
        }
        all
    }

    /// Its bytes, if there are any to take along, and the name for them.
    fn file(&self) -> Option<(String, Contents)> {
        match &self.from {
            From::Installed(Some(path)) => {
                Some((path.file_name()?.to_string_lossy().into_owned(), Contents::File(path.clone())))
            }
            From::Script(font) | From::Video(_, font) => Some((font.name.clone(), Contents::Bytes(font.data.clone()))),
            _ => None,
        }
    }
}

/// A character alone, where it can be told from others. A mark that sits on a
/// letter gets a circle to sit on.
fn told_character(character: char) -> String {
    match u32::from(character) {
        0xA0 => "U+00A0 (\\h)".to_owned(),
        code if character.is_whitespace() => format!("U+{code:04X}"),
        // The Thai and Lao marks, and those for every script.
        0x300..=0x36F | 0xE31 | 0xE34..=0xE3A | 0xE47..=0xE4E | 0xEB1 | 0xEB4..=0xEBC | 0xEC8..=0xECE => {
            format!("\u{25CC}{character}")
        }
        _ => character.to_string(),
    }
}

/// What goes with a script into the search.
struct Around {
    document: Document,
    /// The fonts of videos, each with the name of its video.
    carried: Vec<(String, Font)>,
}

/// Finds all fonts. `go_on` hears how much is done, from 0 to 1. `None` when
/// that says no.
fn look(around: &Around, go_on: impl Fn(f64) -> bool) -> Option<Vec<Report>> {
    let document = &around.document;
    let used = fonts::used(document, |share| go_on(share * 0.6))?;
    // libass looks into the script first, then into what it was given, then on
    // the computer.
    let embedded = document.embedded().into_iter().filter(|file| file.kind == Kind::Font);
    let own: Vec<Font> =
        embedded.map(|file| Font { name: file.file_name(), data: Arc::new(document.embedded_bytes(&file)) }).collect();
    let brought: Vec<Font> = around.carried.iter().map(|(_, font)| font.clone()).collect();
    let (of_script, of_videos) = (Faces::new(&own), Faces::new(&brought));
    let finder = finder();
    let count = used.faces.len().max(1);
    let mut reports = Vec::new();
    for (at, usage) in used.faces.into_iter().enumerate() {
        #[allow(clippy::cast_precision_loss, reason = "a share needs no more")]
        if !go_on(0.6 + 0.4 * at as f64 / count as f64) {
            return None;
        }
        let (face, characters) = (&usage.face, &usage.characters[..]);
        let found = of_script.find(face, characters).map(|found| (From::Script(own[found.file].clone()), found));
        let found = found.or_else(|| {
            let found = of_videos.find(face, characters)?;
            let (video, font) = around.carried[found.file].clone();
            Some((From::Video(video, font), found))
        });
        let found = found.or_else(|| {
            let found = (finder?.look_up)(face, characters)?;
            let (fake_bold, fake_italic, missing) = (found.fake_bold, found.fake_italic, found.missing);
            Some((From::Installed(found.path), Match { file: 0, fake_bold, fake_italic, missing }))
        });
        let (from, found) = found.unwrap_or_else(|| {
            let from = if finder.is_some() { From::Missing } else { From::Unknown };
            (from, Match { file: 0, fake_bold: false, fake_italic: false, missing: Vec::new() })
        });
        let Match { fake_bold, fake_italic, missing, .. } = found;
        let lacks = |row: &usize| {
            let text = document.line(*row).map_or("", |line| &line.text);
            // `\h` is one of them that a text does not show.
            missing.iter().any(|character| text.contains(*character) || *character == '\u{a0}' && text.contains("\\h"))
        };
        let lacking = if missing.is_empty() { Vec::new() } else { usage.lines.iter().copied().filter(lacks).collect() };
        reports.push(Report { usage, from, fake_bold, fake_italic, missing, lacking });
    }
    let no_style = used.no_style.into_iter().map(|(name, lines)| Report {
        usage: Usage {
            face: Face { family: name, weight: 400, italic: false },
            characters: Vec::new(),
            lines,
            styles: Vec::new(),
            has_drawing: false,
        },
        from: From::NoStyle,
        fake_bold: false,
        fake_italic: false,
        missing: Vec::new(),
        lacking: Vec::new(),
    });
    reports.extend(no_style);
    for report in &reports {
        let Report { usage: Usage { face, lines, .. }, from, missing, .. } = report;
        let from = match from {
            From::Installed(path) => format!("{path:?}"),
            From::Script(font) | From::Video(_, font) => format!("carried {:?}", font.name),
            From::Missing | From::Unknown | From::NoStyle => format!("{from:?}"),
        };
        let missing: String = missing.iter().collect();
        log::info!("font {face:?} from {from} in {} lines lacks {missing:?}", lines.len());
    }
    // What needs a look comes first.
    reports.sort_by_key(|report| !report.is_bad());
    Some(reports)
}

/// The files of all fonts, each once.
fn files_of(reports: &[Report]) -> Vec<(String, Contents)> {
    let mut all: Vec<(String, Contents)> = Vec::new();
    for (name, from) in reports.iter().filter_map(Report::file) {
        if !all.iter().any(|(_, other)| *other == from) {
            all.push((name, from));
        }
    }
    all
}

/// The fonts of `items` as rows for the script, without those it has.
fn encode(items: &[Item], own: &[Arc<Vec<u8>>], go_on: &GoOn) -> (Vec<String>, Written) {
    let (mut rows, mut written) = (Vec::new(), Written::default());
    for (done, item) in items.iter().enumerate() {
        if !go_on(done) {
            break;
        }
        match item.read(LARGEST) {
            Ok(bytes) if own.iter().any(|other| ***other == bytes) => written.kept += 1,
            Ok(bytes) => {
                rows.push(encoded(Kind::Font, item.name(), &bytes));
                written.written += 1;
                written.size += bytes.len() as u64;
            }
            Err(error) if error.kind() == std::io::ErrorKind::FileTooLarge => {
                let why = t!("attachments.too_large", most = size_text(LARGEST));
                written.failed.push((item.name().to_owned(), why));
            }
            Err(error) => written.failed.push((item.name().to_owned(), error.to_string())),
        }
    }
    (rows, written)
}

/// The dialog, which goes away for a question and comes back.
#[derive(Clone, Copy, PartialEq)]
pub struct Collecting {
    action: Kept<String>,
    folder: Kept<String>,
    zip: Kept<String>,
    /// An archive the user was just asked about.
    asked: Signal<String>,
    reports: Signal<Rc<Vec<Report>>>,
    chosen: Signal<Selection>,
    line: Signal<Selection>,
    /// Only the lines with characters the font lacks.
    only_lacking: Signal<bool>,
    /// Until it is told to stop.
    running: Signal<Option<Arc<AtomicBool>>>,
    percent: Signal<u32>,
    /// What came of it, each and whether it is bad.
    notes: Signal<Vec<(bool, String)>>,
    list: ElementRef,
    lines: ElementRef,
}

impl Collecting {
    pub fn load() -> Self {
        Collecting {
            action: kept("collect_action", Action::Check.key().to_owned()),
            folder: kept("collect_folder", String::new()),
            zip: kept("collect_zip", String::new()),
            asked: signal(String::new()),
            reports: signal_with(Rc::default(), SignalEquals::Never),
            chosen: signal(Selection::at(0)),
            line: signal(Selection::at(0)),
            only_lacking: signal(true),
            running: signal_with(None, SignalEquals::Never),
            percent: signal(0),
            notes: signal(Vec::new()),
            list: element_ref(),
            lines: element_ref(),
        }
    }

    fn action(&self) -> Action {
        self.action.with(|key| Action::of(key))
    }

    fn is_running(&self) -> bool {
        self.running.with(Option::is_some)
    }

    /// Whether the search with this `stop` is the last that was begun.
    fn is_now(&self, stop: &Arc<AtomicBool>) -> bool {
        self.running.with_untracked(|running| running.as_ref().is_some_and(|now| Arc::ptr_eq(now, stop)))
    }

    fn stop(&self) {
        self.running.with_untracked(|running| running.iter().for_each(|stop| stop.store(true, Relaxed)));
    }

    /// The lines of the font that is chosen.
    fn lines(&self) -> Rc<Vec<usize>> {
        let at = self.chosen.with(Selection::active);
        let only_lacking = self.only_lacking.get();
        self.reports.with(|reports| {
            Rc::new(reports.get(at).map_or_else(Vec::new, |report| {
                let is_part = only_lacking && !report.lacking.is_empty();
                if is_part { report.lacking.clone() } else { report.usage.lines.clone() }
            }))
        })
    }
}

/// Whether this can be done at all.
fn can(editor: Editor, action: Action) -> bool {
    match action {
        Action::Check | Action::Zip | Action::Attach => true,
        Action::Folder => HAVE_PLACES,
        Action::Beside => HAVE_PLACES && editor.file.with(|file| file.place.is_some()),
    }
}

impl Editor {
    /// Opens the dialog and looks at the fonts right away.
    pub fn show_collector(self) {
        let collecting = self.collecting;
        collecting.stop();
        collecting.reports.set(Rc::default());
        if !untracked(|| can(self, collecting.action())) {
            collecting.action.set(Action::Check.key().to_owned());
        }
        self.modal.set(Some(Modal::Fonts));
        self.collect(Action::Check);
    }

    /// Asks where the fonts are to go. Whether there is a place now.
    async fn pick_place(self) -> bool {
        let collecting = self.collecting;
        let near = self.file.with_untracked(|file| file.place.clone());
        let is_zip = untracked(|| collecting.action()) == Action::Zip;
        let to = if is_zip { collecting.zip } else { collecting.folder };
        // A folder that was chosen before is where to start.
        let near = Place::of(&to.get_untracked()).filter(|place| place.folder().is_some()).or(near);
        let picked = if is_zip {
            let name = near.as_ref().map(Place::name).filter(|name| name.ends_with(".zip"));
            let name = name.unwrap_or_else(|| "fonts.zip".to_owned());
            let kinds = vec![(t!("collect.archives"), vec!["zip"])];
            files::ask_where(name, near.as_ref(), kinds).await.map(|picked| picked.and_then(|(_, place)| place))
        } else {
            files::pick_folder(near.as_ref()).await
        };
        match picked {
            Ok(Some(place)) => {
                let path = place.key().unwrap_or_default();
                if is_zip {
                    collecting.asked.set(path.clone());
                }
                let is_there = !path.is_empty();
                to.set(path);
                is_there
            }
            Ok(None) => false,
            Err(error) => {
                collecting.notes.set(vec![(true, t!("status.failed", error = error))]);
                false
            }
        }
    }

    /// What a path means that was typed. One without a drive starts where the
    /// script is.
    fn destination(self, path: &str) -> Option<Place> {
        self.file.with_untracked(|file| Place::typed(path, file.place.as_ref()))
    }

    /// Finds the fonts and does with them what is wanted.
    fn collect(self, action: Action) {
        let collecting = self.collecting;
        // One that is still stopping has nothing more to say.
        collecting.stop();
        let stop = Arc::new(AtomicBool::new(false));
        collecting.running.set(Some(stop.clone()));
        collecting.percent.set(0);
        collecting.notes.set(Vec::new());
        let (to, mut mail) = work::mail::<u32>();
        work::start(async move {
            while let Some(percent) = mail.next().await {
                collecting.percent.set(percent);
            }
        });
        // Looking takes the first half when there is more to do.
        let looks_until = if action == Action::Check { 100.0 } else { 50.0 };
        work::start(async move {
            let (stopped, sender) = (stop.clone(), to.clone());
            // The video may have been opened just now.
            while untracked(|| self.carried.fonts()).is_none() && !stop.load(Relaxed) {
                timer(Duration::from_millis(20)).await;
            }
            let carriers = untracked(|| self.carried.carriers());
            let carried = carriers.iter().flat_map(|carrier| {
                carrier.fonts.iter().map(|font| (carrier.place.name(), font.clone())).collect::<Vec<_>>()
            });
            let around = Around { document: self.document(), carried: carried.collect() };
            let find = move || {
                let last = std::cell::Cell::new(0);
                look(&around, |share| {
                    let percent = (share * looks_until) as u32;
                    if last.replace(percent) != percent {
                        sender.send(percent);
                    }
                    !stopped.load(Relaxed)
                })
            };
            let reports = work::run(find).await;
            if !collecting.is_now(&stop) {
                return;
            }
            let mut notes = Vec::new();
            match reports {
                Some(Some(reports)) => {
                    notes.push(summary(&reports));
                    let files = files_of(&reports);
                    batch(|| {
                        collecting.reports.set(Rc::new(reports));
                        collecting.chosen.set(Selection::at(0));
                        collecting.line.set(Selection::at(0));
                    });
                    if action != Action::Check {
                        let count = files.len().max(1) as u32;
                        let (stopped, sender) = (stop.clone(), to.clone());
                        let go_on: GoOn = Box::new(move |done| {
                            sender.send(50 + 50 * done as u32 / count);
                            !stopped.load(Relaxed)
                        });
                        notes.extend(self.bring(action, Item::list(files), go_on, &stop).await);
                    }
                    if stop.load(Relaxed) {
                        notes.push((true, t!("collect.stopped")));
                    }
                }
                Some(None) => notes.push((true, t!("collect.stopped"))),
                None => notes.push((true, t!("status.failed", error = String::new()))),
            }
            if !collecting.is_now(&stop) {
                return;
            }
            log::info!("collected fonts: {notes:?}");
            collecting.running.set(None);
            collecting.notes.set(notes);
            if self.modal.with_untracked(|modal| matches!(modal, Some(Modal::Fonts))) {
                collecting.list.focus();
            }
        });
    }

    /// Copies the fonts to where they are wanted, and says what came of it.
    async fn bring(self, action: Action, items: Vec<Item>, go_on: GoOn, stop: &AtomicBool) -> Vec<(bool, String)> {
        let collecting = self.collecting;
        let failed = |error: String| vec![(true, t!("status.failed", error = error))];
        if items.is_empty() {
            return vec![(true, t!("collect.nothing"))];
        }
        let (to, written) = match action {
            Action::Check => return Vec::new(),
            Action::Attach => {
                let document = self.document();
                let encode = move || {
                    let own = document.embedded().into_iter().filter(|file| file.kind == Kind::Font);
                    let own: Vec<_> = own.map(|file| Arc::new(document.embedded_bytes(&file))).collect();
                    encode(&items, &own, &go_on)
                };
                let Some((rows, written)) = work::run(encode).await else { return failed(String::new()) };
                // All of them or none.
                if stop.load(Relaxed) {
                    return Vec::new();
                }
                if !rows.is_empty() {
                    self.describe(|document| rows.iter().for_each(|rows| document.embed(Kind::Font, rows)));
                }
                (t!("collect.the_script"), written)
            }
            Action::Zip => {
                let place = self.destination(&collecting.zip.get_untracked());
                if let Some(place) = &place
                    && collecting.asked.get_untracked() != collecting.zip.get_untracked()
                    && export::is_there(place.clone()).await
                {
                    let folder = place.folder().map_or_else(String::new, |folder| folder.name());
                    let names = vec![place.name()];
                    let answer = self.ask(move |answer| Modal::Replace { folder, names, answer }).await;
                    self.modal.set(Some(Modal::Fonts));
                    if answer != Some(true) {
                        return Vec::new();
                    }
                }
                collecting.asked.set(String::new());
                let name = place.as_ref().map_or_else(|| "fonts.zip".to_owned(), Place::name);
                match export::write_zip(place, items, go_on).await {
                    Ok(written) => (name, written),
                    Err(_) if stop.load(Relaxed) => return Vec::new(),
                    Err(error) => return failed(error),
                }
            }
            Action::Folder | Action::Beside => {
                let folder = if action == Action::Beside {
                    self.file.with_untracked(|file| file.place.as_ref()?.folder())
                } else {
                    self.destination(&collecting.folder.get_untracked())
                };
                let Some(folder) = folder else { return Vec::new() };
                if let Err(error) = export::make_folder(folder.clone()).await {
                    return failed(error);
                }
                let written = self.write_into(folder.clone(), items, Some(Modal::Fonts), go_on).await;
                let Some(written) = written else { return Vec::new() };
                (folder.name(), written)
            }
        };
        let is_bad = !written.failed.is_empty();
        let mut notes = vec![(is_bad, told(&to, &written))];
        if written.size > MUCH {
            notes.push((true, t!("collect.much", size = size_text(written.size))));
        }
        notes
    }

    /// Does what is chosen; asks for a place first when there is none.
    fn start_collecting(self) {
        let collecting = self.collecting;
        if untracked(|| collecting.is_running()) {
            return;
        }
        let action = untracked(|| collecting.action());
        let to = match action {
            Action::Folder => Some(collecting.folder),
            Action::Zip if HAVE_PLACES => Some(collecting.zip),
            _ => None,
        };
        work::start(async move {
            let is_known = to.is_none_or(|to| !to.with_untracked(|path| self.destination(path).is_none()));
            if is_known || self.pick_place().await {
                self.collect(action);
            }
        });
    }

    /// Leaves the dialog for lines of the script.
    fn leave_for(self, rows: &[usize]) {
        let Some(first) = rows.first() else { return };
        self.modal.set(None);
        self.select(|selection| *selection = Selection::of(rows.iter().map(|row| *row..row + 1), *first));
        spawn(async move { self.focus(Panel::Grid) });
    }
}

/// How it stands with the fonts, in one line.
fn summary(reports: &[Report]) -> (bool, String) {
    let count = |is: &dyn Fn(&Report) -> bool| reports.iter().filter(|report| is(report)).count();
    let all = count(&|report| report.from != From::NoStyle);
    let missing = count(&|report| report.from == From::Missing);
    let lacking = count(&|report| !report.missing.is_empty());
    let unknown = count(&|report| report.from == From::Unknown);
    if missing + lacking > 0 {
        return (true, t!("collect.some", all = all, missing = missing, lacking = lacking));
    }
    if unknown > 0 {
        return (false, t!("collect.some_unknown", all = all, unknown = unknown));
    }
    (false, t!("collect.all", all = all))
}

/// The fonts, and what there is to say of the one chosen.
fn fonts_list(collecting: Collecting) -> impl IntoElement {
    let reports = collecting.reports;
    let count = computed(move || reports.with(|reports| reports.len()));
    let part = |content: Text, width: f32| content.w(px(width)).flex_none().truncate();
    let of = move |at: usize| reports.with(|reports| reports.get(at).cloned());
    let shown = move |at: usize| {
        let line = view().flex_row().items_center().gap(px(8.0));
        let Some(report) = of(at) else { return line };
        let is_bad = report.is_bad();
        let (name, state, whose) = (report.clone(), report.clone(), report);
        line.child(label(move || name.name()).flex_1().min_w(px(0.0)).truncate())
            .child(part(label(move || state.state()).text_color(if is_bad { ERROR } else { TEXT }), 190.0))
            .child(part(label(move || whose.whose()).text_color(FAINT), 170.0))
    };
    let spoken = move |at: usize| {
        let Some(report) = of(at) else { return String::new() };
        format!("{}, {}, {}", report.name(), report.state(), report.whose())
    };
    let list = rows(
        Rows {
            name: || t!("collect.fonts"),
            count,
            chosen: collecting.chosen,
            shown: Rc::new(shown),
            spoken: Rc::new(spoken),
            open: None,
            delete: None,
        },
        collecting.list,
    );
    // One at a time: the lines below are those of one font.
    effect(move || {
        if collecting.chosen.with(Selection::len) > 1 {
            collecting.chosen.update(|chosen| *chosen = Selection::at(chosen.active()));
        }
    });
    let head = |name: Say, width: f32| part(label(name).font_weight(FontWeight::BOLD), width);
    let empty = move || if collecting.is_running() { String::new() } else { t!("collect.none") };
    view()
        .gap(px(4.0))
        .child(
            view()
                .flex_row()
                .gap(px(8.0))
                .px(px(9.0))
                .child(label(|| t!("collect.font")).font_weight(FontWeight::BOLD).flex_1())
                .child(head(|| t!("collect.state"), 190.0))
                .child(head(|| t!("attachments.where"), 170.0)),
        )
        .child(view().h(px(156.0)).child(list.flex_1()).child(when(
            move || count.get() == 0,
            move || {
                view()
                    .absolute()
                    .inset_0()
                    .items_center()
                    .justify_center()
                    .pointer_events(PointerEvents::None)
                    .child(label(empty).text_color(FAINT))
            },
        )))
}

/// The lines of the font that is chosen.
fn lines_list(editor: Editor) -> impl IntoElement {
    let collecting = editor.collecting;
    let lines = computed(move || collecting.lines());
    let count = computed(move || lines.with(|lines| lines.len()));
    effect(move || {
        lines.with(|_| ());
        collecting.line.set(Selection::at(0));
    });
    let of = move |at: usize| {
        let row = lines.with(|lines| lines.get(at).copied())?;
        let text = editor.with_document_now(|document| document.line(row).map(|line| line.text.clone()))?;
        Some((row, without_tags(&text, " ")))
    };
    let shown = move |at: usize| {
        let line = view().flex_row().items_center().gap(px(8.0));
        let Some((row, text)) = of(at) else { return line };
        line.child(label((row + 1).to_string()).text_color(FAINT).w(px(44.0)).flex_none().text_right())
            .child(label(text).flex_1().min_w(px(0.0)).truncate())
    };
    let spoken = move |at: usize| of(at).map_or_else(String::new, |(row, text)| format!("{}, {text}", row + 1));
    let row_at = move |at: usize| lines.with_untracked(|lines| lines.get(at).copied());
    let go = move |at: usize| editor.leave_for(&row_at(at).into_iter().collect::<Vec<_>>());
    let list = rows(
        Rows {
            name: || t!("collect.lines"),
            count,
            chosen: collecting.line,
            shown: Rc::new(shown),
            spoken: Rc::new(spoken),
            open: Some(Rc::new(go)),
            delete: None,
        },
        collecting.lines,
    );
    collecting.lines.on_focus_in(move || editor.keeps_enter.set(true));
    collecting.lines.on_focus_out(move || editor.keeps_enter.set(false));
    let has_lacking = computed(move || {
        let at = collecting.chosen.with(Selection::active);
        collecting.reports.with(|reports| reports.get(at).is_some_and(|report| !report.lacking.is_empty()))
    });
    let go_to_chosen = move || {
        let rows: Vec<_> = chosen_of(collecting.line, count.get_untracked()).into_iter().filter_map(row_at).collect();
        editor.leave_for(&rows);
    };
    let select_all = move || editor.leave_for(&lines.get_untracked());
    view()
        .w(px(400.0))
        .flex_none()
        .gap(px(6.0))
        .child(
            view()
                .flex_row()
                .h(px(16.0))
                .items_center()
                .justify_between()
                .child(label(move || t!("collect.lines_count", count = count.get())).font_weight(FontWeight::BOLD))
                .child(when(
                    move || has_lacking.get(),
                    move || {
                        tick(
                            || t!("collect.only_lacking"),
                            move || collecting.only_lacking.get(),
                            move |on| collecting.only_lacking.set(on),
                        )
                    },
                )),
        )
        .child(view().h(px(112.0)).child(list.flex_1()))
        .child(
            view()
                .flex_row()
                .gap(px(6.0))
                .child(dialogs::button(
                    editor,
                    small_button(|| t!("collect.go"), move || count.get() > 0, go_to_chosen),
                ))
                .child(dialogs::button(
                    editor,
                    small_button(|| t!("collect.select_all"), move || count.get() > 0, select_all),
                )),
        )
}

/// What to do and where to.
fn wishes(editor: Editor) -> impl IntoElement {
    let collecting = editor.collecting;
    let items = move || {
        let there = Action::ALL.into_iter().filter(|action| can(editor, *action));
        there.map(|action| (action.key().to_owned(), action.name())).collect()
    };
    let has_place = computed(move || HAVE_PLACES && matches!(collecting.action(), Action::Folder | Action::Zip));
    let path = move || match collecting.action() {
        Action::Folder => collecting.folder.get(),
        Action::Zip => collecting.zip.get(),
        _ => String::new(),
    };
    let take = move |text: &str| {
        let is_zip = untracked(|| collecting.action()) == Action::Zip;
        let mut text = text.trim().trim_matches('"').to_owned();
        if is_zip && !text.is_empty() && !text.to_lowercase().ends_with(".zip") {
            text.push_str(".zip");
        }
        (if is_zip { collecting.zip } else { collecting.folder }).set(text);
    };
    let browse = move || {
        work::start(async move {
            editor.pick_place().await;
        });
    };
    view()
        .flex_row()
        .items_center()
        .gap(px(8.0))
        .child(choice(
            items,
            move || collecting.action.get(),
            || t!("collect.action"),
            px(250.0),
            move |key| collecting.action.set(key.to_owned()),
        ))
        .child(when(
            move || has_place.get(),
            move || {
                view()
                    .flex_1()
                    .min_w(px(0.0))
                    .flex_row()
                    .items_center()
                    .gap(px(6.0))
                    .child(field().flex_1().min_w(px(0.0)).child(text_field(path, || t!("collect.where"), take)))
                    .child(dialogs::button(
                        editor,
                        small_button(|| t!("collect.browse"), move || !collecting.is_running(), browse),
                    ))
            },
        ))
}

pub fn collector(editor: Editor) -> impl IntoElement {
    let collecting = editor.collecting;
    // It goes for a question of its own, too, and must not stop then.
    cleanup(move || {
        if !editor.modal.with_untracked(|modal| matches!(modal, Some(Modal::Replace { .. } | Modal::Fonts))) {
            collecting.stop();
        }
    });
    spawn(async move { collecting.list.focus() });
    let bar = move || {
        view()
            .flex_row()
            .items_center()
            .gap(px(8.0))
            .child(
                view()
                    .flex_1()
                    .h(px(8.0))
                    .rounded(px(2.0))
                    .border_1()
                    .border_color(FIELD_LINE)
                    .bg(PAPER)
                    .child(view().h_full().w(move || relative(collecting.percent.get() as f32 / 100.0)).bg(ACCENT)),
            )
            .child(dialogs::button(editor, small_button(|| t!("dialog.cancel"), || true, move || collecting.stop())))
    };
    let notes = move || {
        let mut all = view().gap(px(2.0));
        for (is_bad, note) in collecting.notes.get() {
            all = all.child(label(note).text_color(if is_bad { ERROR } else { TEXT }));
        }
        all
    };
    let is_running = computed(move || collecting.is_running());
    let details = move || {
        let at = collecting.chosen.with(Selection::active);
        let all = collecting.reports.with(|reports| reports.get(at).map(Report::details)).unwrap_or_default();
        let mut shown = view().gap(px(4.0));
        for (is_bad, line) in all {
            shown = shown.child(label(line).text_color(if is_bad { ERROR } else { TEXT }));
        }
        shown
    };
    let contents = view()
        .gap(px(8.0))
        .child(wishes(editor))
        .child(label(|| t!("fonts.licence")).text_color(FAINT))
        .child(
            view()
                .min_h(px(22.0))
                .justify_center()
                .child(dynamic(move || if is_running.get() { bar().into_element() } else { notes().into_element() })),
        )
        .child(fonts_list(collecting))
        .child(
            view()
                .flex_row()
                .gap(px(12.0))
                .child(
                    view()
                        .flex_1()
                        .min_w(px(0.0))
                        .gap(px(6.0))
                        .child(label(|| t!("collect.about")).font_weight(FontWeight::BOLD).h(px(16.0)))
                        .child(scroll().max_h(px(140.0)).child(dynamic(details))),
                )
                .child(lines_list(editor)),
        );
    let start = move || editor.start_collecting();
    let close = move || editor.modal.set(None);
    dialogs::frame(
        editor,
        || t!("collect.title"),
        860.0,
        contents,
        (|| t!("collect.start"), start),
        vec![(|| t!("dialog.close"), Box::new(close))],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn characters_that_can_be_told_apart() {
        assert_eq!(
            ['a', 'ก', '\u{e49}', '\u{a0}', '\u{3000}'].map(told_character),
            ["a", "ก", "◌้", "U+00A0 (\\h)", "U+3000"]
        );
    }
}
