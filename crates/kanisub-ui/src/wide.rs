//! Lines that are wider than the picture: the warning about them, and the
//! commands that break them at the edges of words.

use std::{
    cell::Cell,
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering::Relaxed},
    },
    time::Duration,
};

use kanisub_core::{Edit, Format, Line, width};
use kanisub_media::subtitles::Fitted;
use nsh_base::button;
use nsh_core::{element::SignalEquals, prelude::*};

use crate::{
    command::Command,
    dialogs::{cancel, frame, label},
    editor::{Editor, Status},
    icons::{Icon, icon},
    platform::{
        widths::{Fit, HERE, News, Sheet, Widths},
        work,
    },
    settings::{Kept, kept},
    theme::*,
    widgets::{hint, tick},
};

/// About as long as a frame takes.
const FRAME: Duration = Duration::from_millis(16);
/// The rows most readers take in at once.
const ROWS: usize = 2;

#[derive(Clone, Copy, PartialEq)]
pub struct Wide {
    /// The user wants to be told.
    pub warns: Kept<bool>,
    /// The size of the picture lines have to be in, and whether the file has
    /// no styles. None while nobody can tell.
    picture: Signal<Option<((usize, usize), bool)>>,
    widths: Signal<Option<Arc<Widths>>>,
    /// Grows with the answers.
    news: Signal<u32>,
    /// libass is not there.
    is_missing: Signal<bool>,
}

/// What came of breaking lines.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Tally {
    /// So many are in one or two rows now, and so many in more.
    pub done: usize,
    pub long: usize,
    /// So many have a word that is too wide alone.
    pub impossible: usize,
}

impl Tally {
    pub fn text(&self) -> String {
        match *self {
            Tally { done: 0, long: 0, impossible: 0 } => t!("wide.none"),
            Tally { done: 0, long: 0, impossible } => t!("wide.impossible", count = impossible),
            Tally { done, long: 0, impossible: 0 } => t!("wide.done", count = done),
            Tally { done, long, impossible: 0 } => t!("wide.done_long", count = done + long, long = long),
            Tally { done, long, impossible } => t!("wide.done_part", count = done + long, left = impossible),
        }
    }
}

type Texts = Vec<(usize, Arc<str>, Arc<str>)>;

/// Lines that can be broken, by their rows: their text now, and then.
#[derive(Debug, Clone, Default, PartialEq)]
struct Found {
    /// Into two rows, and into more.
    short: Texts,
    long: Texts,
    impossible: usize,
}

impl Wide {
    pub fn load() -> Self {
        Wide {
            warns: kept("warn_wide", true),
            picture: signal(None),
            widths: signal_with(None, SignalEquals::Never),
            news: signal(0),
            is_missing: signal(false),
        }
    }

    /// Whether lines can be told from those that fit.
    pub fn can_tell(self) -> bool {
        self.widths.with(Option::is_some) && self.picture.get().is_some() && !self.is_missing.get()
    }

    /// The picture and who measures lines for it, if that can be told.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn measures(self) -> Option<((usize, usize), Arc<Widths>)> {
        let is_on = self.warns.get() && self.can_tell();
        self.picture.get().filter(|_| is_on).map(|(size, _)| size).zip(self.widths.get())
    }

    /// Who knows how wide lines are, if that can be told, whether the user wants
    /// it or not. Tells again when there are new answers.
    pub fn judge(self) -> Option<Arc<Widths>> {
        self.news.with(|_| ());
        self.widths.get().filter(|_| self.can_tell())
    }

    pub fn is_missing(self) -> bool {
        self.is_missing.get()
    }

    /// Whether a line is wider than the picture; `was` until that is known.
    fn is_wide(self, line: &Line, was: bool) -> bool {
        if line.comment || !self.warns.get() || !self.can_tell() {
            return false;
        }
        self.news.with(|_| ());
        self.widths.with(|widths| {
            let Some(widths) = widths else { return false };
            widths.answer(line).unwrap_or_else(|| {
                widths.see(line);
                was
            })
        })
    }

    /// The same for whatever line there is, which stays marked while it is
    /// written in.
    pub fn watch(self, line: impl Fn() -> Option<(usize, Line)> + 'static) -> Memo<bool> {
        let last = Cell::new((usize::MAX, false));
        computed(move || {
            let Some((row, line)) = line() else { return false };
            let (of, was) = last.get();
            let is_wide = self.is_wide(&line, of == row && was);
            last.set((row, is_wide));
            is_wide
        })
    }

    fn sheet(self, editor: Editor) -> Option<Sheet> {
        let (size, is_plain) = self.picture.get()?;
        Some(Sheet { script: editor.with_document(Clone::clone), fonts: editor.carried.fonts()?, size, is_plain })
    }

    /// Follows the script, its fonts and the picture.
    pub fn follow(self, editor: Editor) {
        if !HERE {
            return;
        }
        let picture = computed(move || {
            let is_plain = matches!(Format::of(&editor.file_name()), Some(Format::Srt | Format::Text));
            let size = editor.video.size().or_else(|| editor.with_document(width::picture))?;
            Some((size, is_plain))
        });
        effect(move || self.picture.set(picture.get()));
        let is_sent = Rc::new(Cell::new(true));
        effect(move || {
            editor.with_document(|_| ());
            self.picture.with(|_| ());
            self.widths.with(|_| ());
            // While fonts are being read the old answers stay.
            if !self.warns.get() || editor.carried.fonts().is_none() || !is_sent.replace(false) {
                return;
            }
            // What was typed is drawn first.
            let is_sent = is_sent.clone();
            work::start(async move {
                timer(FRAME).await;
                is_sent.set(true);
                self.widths.with_untracked(|widths| {
                    if let Some((widths, sheet)) = widths.as_ref().zip(untracked(|| self.sheet(editor))) {
                        widths.set(sheet);
                    }
                });
            });
        });
        let is_opening = computed(move || editor.status.with(|status| matches!(status, Status::Loading(_))));
        effect(move || {
            let rests = is_opening.get();
            self.widths.with(|widths| {
                if let Some(widths) = widths {
                    widths.rest(rests);
                }
            });
        });
        // In view or not, once the thread is there.
        effect(move || {
            let away = !editor.is_in_view();
            self.widths.with(|widths| {
                if let Some(widths) = widths {
                    widths.leave(away);
                }
            });
        });
        spawn(async move {
            // The window comes first.
            timer(Duration::from_millis(300)).await;
            let (tell, mut told) = work::mail();
            self.widths.set(Some(Arc::new(Widths::start(move |news| tell.send(news)))));
            while let Some(news) = told.next().await {
                match news {
                    News::Found | News::Over => self.news.update(|n| *n = n.wrapping_add(1)),
                    News::Missing(missing) => {
                        log::warn!("nobody can tell how wide lines are: {missing}");
                        self.is_missing.set(true);
                    }
                }
            }
        });
    }

    /// Whether every line was looked at, for the measurements.
    pub fn is_over(self) -> bool {
        self.news.get_untracked() > 0
            && self.widths.with_untracked(|widths| widths.as_ref().is_some_and(|widths| widths.left() == 0))
    }

    /// Forgets what is known, for the measurements.
    pub fn check_anew(self, size: (usize, usize)) {
        self.picture.set(Some((size, false)));
    }

    /// Breaks these lines, or all that are too wide, away from the interface.
    async fn fit(self, editor: Editor, only: bool, stop: Arc<AtomicBool>) -> Option<Found> {
        let speller = editor.spelling.ready().await?;
        let sheet = untracked(|| self.sheet(editor))?;
        let script = sheet.script.clone();
        let rows = only.then(|| editor.chosen().ranges().to_vec());
        let (tell, mut told) = work::mail();
        let done = Box::new(move |fits| tell.send(fits));
        self.widths.get_untracked()?.fit(Fit { sheet, rows, speller, stop, done });
        let mut found = Found::default();
        for (row, fitted) in told.next().await? {
            match (fitted, script.line(row)) {
                (Fitted::Broken(text, rows), Some(line)) => {
                    let of = if rows > ROWS { &mut found.long } else { &mut found.short };
                    of.push((row, line.text.clone(), text.into()));
                }
                (Fitted::Impossible, _) => found.impossible += 1,
                _ => {}
            }
        }
        Some(found)
    }
}

/// Puts the texts into the lines that still have the old ones, as one step.
fn put(editor: Editor, texts: &[&Texts]) {
    batch(|| {
        editor.seal();
        editor.edit(Edit::Lines, |document| {
            for (row, old, new) in texts.iter().flat_map(|texts| texts.iter()) {
                if document.line(*row).is_some_and(|line| line.text == *old) {
                    document.update(*row, |line| line.text = new.clone());
                }
            }
        });
    });
}

impl Editor {
    /// Breaks the selected lines that are wider than the picture. More than
    /// two rows are better than words nobody sees; it says that there are.
    pub fn fit_lines(self) {
        work::start(async move {
            let Some(found) = self.wide.fit(self, true, Arc::default()).await else { return };
            put(self, &[&found.short, &found.long]);
            self.status.set(Status::Fitted(Tally {
                done: found.short.len(),
                long: found.long.len(),
                impossible: found.impossible,
            }));
        });
    }

    /// Goes to the next line that is too wide, past the end from the start.
    pub fn next_wide(self) {
        let (count, active) = (self.document().len(), self.chosen().active());
        let next = self.wide.widths.with_untracked(|widths| {
            let widths = widths.as_ref()?;
            self.with_document_now(|document| {
                let is_wide = |row: &usize| document.line(*row).is_some_and(|line| widths.answer(line) == Some(true));
                (active + 1..count).chain(0..(active + 1).min(count)).find(is_wide)
            })
        });
        match next {
            Some(row) => self.go_to(row),
            None if self.wide.is_over() => self.status.set(Status::Fitted(Tally::default())),
            None => self.status.set(Status::Measuring),
        }
    }
}

/// The sign at a line that is wider than the picture.
pub fn badge() -> impl IntoElement {
    view()
        .flex_row()
        .flex_none()
        .items_center()
        .gap(px(3.0))
        .px(px(5.0))
        .text_color(ERROR)
        .child(icon(Icon::Warning))
        .child(text(|| t!("wide.badge")).font_weight(FontWeight::BOLD).whitespace_nowrap())
}

/// The same beside the text that is being written. It breaks the line.
pub fn note(editor: Editor, height: Points) -> impl IntoElement {
    let is_wide = editor.wide.watch(move || Some((editor.active(), editor.active_line()?.1)));
    when(
        move || is_wide.get(),
        move || {
            button()
                .accessibility_label(|| Some(SharedString::from(t!("wide.fix"))))
                .tooltip(hint(move || crate::command::with_keys(t!("wide.fix"), Command::FitLines.keys(editor))))
                .on_press(move || Command::FitLines.run(editor))
                .h(height)
                .flex_none()
                .items_center()
                .justify_center()
                .rounded(px(3.0))
                .border_1()
                .border_color(ERROR)
                .hover(|s| s.bg(HOVER))
                .active(|s| s.bg(PRESSED))
                .focus_visible(|s| s.border_color(ACCENT))
                .text_size(SMALL)
                .child(badge())
        },
    )
}

/// The dialog about every line that is too wide: how many would change.
pub fn fit_all(editor: Editor) -> impl IntoElement {
    let found = signal(None::<Rc<Found>>);
    let with_long = signal(false);
    let stop = Arc::new(AtomicBool::new(false));
    let stopped = stop.clone();
    cleanup(move || stopped.store(true, Relaxed));
    spawn(async move {
        let all = editor.wide.fit(editor, false, stop).await.unwrap_or_default();
        found.set(Some(Rc::new(all)));
    });
    let count = move |of: fn(&Found) -> usize| found.with(|found| found.as_ref().map_or(0, |found| of(found)));
    let (short, long) = (move || count(|f| f.short.len()), move || count(|f| f.long.len()));
    let impossible = move || count(|f| f.impossible);
    let changes = computed(move || short() + if with_long.get() { long() } else { 0 });
    let what = move || match (found.with(Option::is_some), short(), long() + impossible()) {
        (false, ..) => t!("wide.looking"),
        (_, 0, 0) => t!("wide.none"),
        _ => t!("wide.all", count = changes.get()),
    };
    let contents = view()
        .gap(px(12.0))
        .child(label(what))
        .child(when(
            move || long() > 0,
            move || {
                view().gap(px(6.0)).child(label(move || t!("wide.long", count = long()))).child(tick(
                    || t!("wide.with_long"),
                    move || with_long.get(),
                    move |on| with_long.set(on),
                ))
            },
        ))
        .child(when(move || impossible() > 0, move || label(move || t!("wide.impossible", count = impossible()))));
    let ok = move || {
        let Some(found) = found.get_untracked() else { return };
        let long = if with_long.get_untracked() { found.long.clone() } else { Texts::new() };
        editor.modal.set(None);
        if found.short.len() + long.len() > 0 {
            put(editor, &[&found.short, &long]);
            let left = found.long.len() - long.len() + found.impossible;
            editor.status.set(Status::Fitted(Tally { done: found.short.len(), long: long.len(), impossible: left }));
        }
    };
    let ok_label = || t!("wide.break");
    let others = vec![cancel(editor)];
    frame(editor, || t!("command.fit_all"), 460.0, contents, (ok_label, ok), others)
}
