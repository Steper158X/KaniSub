//! The files in the script and in its video: a list to add to, take out of and
//! save from.

use std::{rc::Rc, sync::Arc, time::Duration};

use kanisub_core::{
    Document, Selection,
    attachment::{self, Embedded, Kind},
    matroska,
};
use nsh_core::{PointerEvents, element::SignalEquals, prelude::*};

use crate::{
    carried::told,
    dialogs::{self, label},
    editor::{Editor, Modal},
    platform::{
        export::{Contents, Item},
        files::{self, Place, Unread},
        work,
    },
    rows::{Rows, chosen_of, rows},
    theme::*,
    widgets::{Say, small_button},
};

const FONTS: [&str; 4] = ["ttf", "otf", "ttc", "otc"];
const GRAPHICS: [&str; 7] = ["bmp", "gif", "jpg", "jpeg", "png", "ico", "wmf"];

#[derive(Debug, Clone, PartialEq)]
enum Row {
    /// With its number among those of the script.
    Script(usize, Embedded),
    Video(Place, matroska::Attachment),
}

impl Row {
    fn name(&self) -> String {
        match self {
            Row::Script(_, file) => file.file_name(),
            Row::Video(_, file) => file.name.clone(),
        }
    }

    fn kind(&self) -> String {
        match self {
            Row::Script(_, Embedded { kind: Kind::Font, .. }) => t!("attachments.font"),
            Row::Script(_, Embedded { kind: Kind::Graphic, .. }) => t!("attachments.graphic"),
            Row::Video(_, file) if file.is_font() => t!("attachments.font"),
            Row::Video(_, file) if file.kind.starts_with("image/") => t!("attachments.graphic"),
            Row::Video(..) => t!("attachments.other"),
        }
    }

    fn size(&self) -> u64 {
        match self {
            Row::Script(_, file) => file.size as u64,
            Row::Video(_, file) => file.size,
        }
    }

    fn is_damaged(&self) -> bool {
        matches!(self, Row::Script(_, file) if file.is_damaged)
    }

    fn whose(&self) -> String {
        match self {
            Row::Script(..) => t!("attachments.script"),
            Row::Video(place, _) => place.name(),
        }
    }
}

/// A number of bytes for people to read.
pub fn size_text(bytes: u64) -> String {
    match bytes {
        0..1024 => t!("size.bytes", count = bytes),
        1024..1_048_576 => format!("{:.1} KB", bytes as f64 / 1024.0),
        _ => format!("{:.1} MB", bytes as f64 / 1_048_576.0),
    }
}

/// The dialog, which goes away for a question and comes back.
#[derive(Clone, Copy, PartialEq)]
pub struct Attaching {
    rows: Signal<Rc<Vec<Row>>>,
    chosen: Signal<Selection>,
    /// What came of the last thing done, and whether it is bad.
    note: Signal<(bool, String)>,
    place: ElementRef,
}

impl Attaching {
    pub fn new() -> Self {
        Attaching {
            rows: signal_with(Rc::default(), SignalEquals::Never),
            chosen: signal(Selection::at(0)),
            note: signal((false, String::new())),
            place: element_ref(),
        }
    }

    /// Gives the list the keyboard. The button that was pressed takes it again
    /// after what it did.
    fn take_keyboard(self) {
        self.place.focus();
        spawn(async move {
            timer(Duration::from_millis(1)).await;
            self.place.focus();
        });
    }

    fn picked(&self) -> Vec<Row> {
        self.rows.with_untracked(|rows| {
            chosen_of(self.chosen, rows.len()).into_iter().map(|row| rows[row].clone()).collect()
        })
    }

    fn is_any(&self, wanted: impl Fn(&Row) -> bool) -> bool {
        let rows = self.rows.get();
        self.chosen.with(|chosen| rows.iter().enumerate().any(|(at, row)| chosen.contains(at) && wanted(row)))
    }
}

impl Editor {
    pub fn show_attachments(self) {
        self.attaching.note.set((false, String::new()));
        self.attaching.chosen.set(Selection::at(0));
        self.modal.set(Some(Modal::Attachments));
    }

    fn attach(self, kind: Kind) {
        let attaching = self.attaching;
        work::start(async move {
            let kinds = match kind {
                Kind::Font => vec![(t!("attachments.fonts"), FONTS.to_vec())],
                Kind::Graphic => vec![(t!("attachments.graphics"), GRAPHICS.to_vec())],
            };
            let picked = match files::pick_many(kinds, attachment::LARGEST).await {
                Ok(picked) if picked.is_empty() => return,
                Ok(picked) => picked,
                Err(error) => return attaching.note.set((true, t!("status.failed", error = error))),
            };
            let encode = move || {
                let each = picked.into_iter().map(|(name, bytes)| {
                    let why = match bytes {
                        Ok(bytes) if bytes.is_empty() => Unread::Empty,
                        Ok(bytes) if kind == Kind::Font && !attachment::is_font(&bytes) => Unread::Other,
                        Ok(bytes) => return Ok(attachment::encoded(kind, &name, &bytes)),
                        Err(why) => why,
                    };
                    Err((name, why))
                });
                each.collect::<Vec<_>>()
            };
            let (files, failed): (Vec<_>, Vec<_>) =
                work::run(encode).await.unwrap_or_default().into_iter().partition(Result::is_ok);
            let files: Vec<String> = files.into_iter().flatten().collect();
            let failed: Vec<_> = failed.into_iter().filter_map(Result::err).collect();
            if !files.is_empty() {
                self.describe(|document| files.iter().for_each(|rows| document.embed(kind, rows)));
            }
            attaching.note.set(match failed.first() {
                Some((name, why)) => {
                    let why = match why {
                        Unread::TooLarge => t!("attachments.too_large", most = size_text(attachment::LARGEST)),
                        Unread::Empty => t!("attachments.empty_file"),
                        Unread::Other => t!("attachments.no_font"),
                        Unread::Why(why) => why.clone(),
                    };
                    (true, t!("attachments.not_attached", count = failed.len(), name = name, error = why))
                }
                None => (false, t!("attachments.attached", count = files.len())),
            });
            attaching.take_keyboard();
        });
    }

    fn detach(self) {
        let picked = self.attaching.picked();
        let numbers: Vec<usize> =
            picked.iter().filter_map(|row| if let Row::Script(at, _) = row { Some(*at) } else { None }).collect();
        if numbers.is_empty() {
            return;
        }
        let first = self.attaching.chosen.with_untracked(|chosen| chosen.ranges().first().map_or(0, |rows| rows.start));
        self.describe(|document| document.remove_embedded(&numbers));
        self.attaching.chosen.set(Selection::at(first));
        self.attaching.note.set((false, t!("attachments.deleted", count = numbers.len())));
        self.attaching.take_keyboard();
    }

    fn extract(self) {
        let attaching = self.attaching;
        let picked = attaching.picked();
        if picked.is_empty() {
            return;
        }
        let document = self.document();
        let near = self.file.with_untracked(|file| file.place.clone()).or_else(|| {
            picked.iter().find_map(|row| if let Row::Video(place, _) = row { Some(place.clone()) } else { None })
        });
        let damaged = picked.iter().filter(|row| row.is_damaged()).count();
        work::start(async move {
            let read = move || {
                let each = picked.into_iter().map(|row| {
                    let name = row.name();
                    let contents = match row {
                        Row::Script(_, file) => Contents::Bytes(Arc::new(document.embedded_bytes(&file))),
                        Row::Video(place, file) => Contents::Inside(place, file),
                    };
                    (name, contents)
                });
                Item::list(each.collect())
            };
            let items = work::run(read).await.unwrap_or_default();
            let written = self.put_into_folder(near, items, Some(Modal::Attachments)).await;
            attaching.note.set(match written {
                None => return attaching.take_keyboard(),
                Some(Err(error)) => (true, t!("status.failed", error = error)),
                Some(Ok((folder, written))) => {
                    let mut said = told(&folder, &written);
                    if damaged > 0 {
                        said = format!("{said} {}", t!("attachments.damaged", count = damaged));
                    }
                    (damaged > 0 || !written.failed.is_empty(), said)
                }
            });
            attaching.take_keyboard();
        });
    }
}

/// A script without its lines; the same as long as that is.
#[derive(Clone)]
struct Around(Document);

impl PartialEq for Around {
    fn eq(&self, other: &Self) -> bool {
        self.0.same_script(&other.0)
    }
}

/// The list is made away from the interface: fonts are megabytes of text.
fn follow(editor: Editor) {
    let script = computed(move || Around(editor.with_document(Document::without_lines)));
    effect(move || {
        let Around(script) = script.get();
        let carriers = editor.carried.carriers();
        spawn(async move {
            let embedded = work::run(move || script.embedded()).await.unwrap_or_default();
            let own = embedded.into_iter().enumerate().map(|(at, file)| Row::Script(at, file));
            let others = carriers.iter().flat_map(|carrier| {
                carrier.files.iter().map(|file| Row::Video(carrier.place.clone(), file.clone())).collect::<Vec<_>>()
            });
            editor.attaching.rows.set(Rc::new(own.chain(others).collect()));
        });
    });
}

pub fn attachments(editor: Editor) -> impl IntoElement {
    follow(editor);
    let attaching = editor.attaching;
    let all = attaching.rows;
    let count = computed(move || all.with(|rows| rows.len()));
    let part = |content: Text, width: f32| content.w(px(width)).flex_none().truncate();
    let shown = move |at: usize| {
        let line = view().flex_row().items_center().gap(px(8.0));
        let Some(row) = all.with(|rows| rows.get(at).cloned()) else { return line };
        let (kind, is_damaged) = (row.clone(), row.is_damaged());
        let whose = row.clone();
        line.child(label(row.name()).flex_1().min_w(px(0.0)).truncate())
            .child(part(
                label(move || if is_damaged { t!("attachments.is_damaged") } else { kind.kind() })
                    .text_color(if is_damaged { ERROR } else { TEXT }),
                90.0,
            ))
            .child(part(label(move || size_text(row.size())), 80.0).text_right())
            .child(part(label(move || whose.whose()).text_color(FAINT), 130.0))
    };
    let spoken = move |at: usize| {
        let Some(row) = all.with(|rows| rows.get(at).cloned()) else { return String::new() };
        format!("{}, {}, {}, {}", row.name(), row.kind(), size_text(row.size()), row.whose())
    };
    let list = rows(
        Rows {
            name: || t!("attachments.title"),
            count,
            chosen: attaching.chosen,
            shown: Rc::new(shown),
            spoken: Rc::new(spoken),
            open: None,
            delete: Some(Rc::new(move || editor.detach())),
        },
        attaching.place,
    );
    spawn(async move { attaching.place.focus() });
    let head = |name: Say, width: f32| part(label(name).font_weight(FontWeight::BOLD), width);
    let note = move || attaching.note.with(|note| note.1.clone());
    let contents = view()
        .gap(px(8.0))
        .child(
            view()
                .flex_row()
                .gap(px(8.0))
                .px(px(9.0))
                .child(label(|| t!("attachments.name")).font_weight(FontWeight::BOLD).flex_1())
                .child(head(|| t!("attachments.kind"), 90.0))
                .child(head(|| t!("attachments.size"), 80.0).text_right())
                .child(head(|| t!("attachments.where"), 130.0)),
        )
        .child(view().h(px(220.0)).child(list.flex_1()).child(when(
            move || count.get() == 0,
            || {
                view()
                    .absolute()
                    .inset_0()
                    .items_center()
                    .justify_center()
                    .pointer_events(PointerEvents::None)
                    .child(label(|| t!("attachments.none")).text_color(FAINT))
            },
        )))
        .child(
            view()
                .flex_row()
                .flex_wrap()
                .gap(px(6.0))
                .child(dialogs::button(
                    editor,
                    small_button(|| t!("attachments.attach_font"), || true, move || editor.attach(Kind::Font)),
                ))
                .child(dialogs::button(
                    editor,
                    small_button(|| t!("attachments.attach_graphic"), || true, move || editor.attach(Kind::Graphic)),
                ))
                .child(dialogs::button(
                    editor,
                    small_button(
                        || t!("attachments.extract"),
                        move || attaching.is_any(|_| true),
                        move || editor.extract(),
                    ),
                ))
                .child(dialogs::button(
                    editor,
                    small_button(
                        || t!("attachments.delete"),
                        move || attaching.is_any(|row| matches!(row, Row::Script(..))),
                        move || editor.detach(),
                    ),
                )),
        )
        .child(label(|| t!("fonts.licence")).text_color(FAINT))
        .child(
            view()
                .min_h(px(16.0))
                .child(label(note).text_color(move || if attaching.note.with(|note| note.0) { ERROR } else { TEXT })),
        );
    let close = move || editor.modal.set(None);
    dialogs::frame(editor, || t!("attachments.title"), 620.0, contents, (|| t!("dialog.close"), close), Vec::new())
}
