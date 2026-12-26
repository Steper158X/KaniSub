//! The translation view: the original of a line beside its translation, one
//! part between tags at a time.
//!
//! What is typed goes into the script at once. Tags are never in the field, so
//! none can be lost. While a part is as it was in the original its field is
//! empty; emptied again, the part has its original text back.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::Duration,
};

use kanisub_core::{
    Line, Selection,
    original::{self, Source, Tally},
};
use nsh_base::{
    Editor as TextEditor,
    editor::{EditorApi, EditorContextMenuEvent, EditorDecoration, EditorPosition, EditorRange, EditorSelection},
};
use nsh_core::{
    TouchEvent, TouchPhase,
    element::{SignalEquals, StyleRefinement},
    prelude::*,
};

use crate::{
    audio::AudioCommand,
    command::Command,
    command::with_keys,
    edit_box::{bar, bind_text_keys, coloured, row_length, script_text},
    editor::{Editor, Place, Status, to_bytes, to_units},
    glossary::{self, Term},
    icons::Icon,
    layout::Layout,
    menu::{with_original_menu, with_text_menu},
    platform::{fonts, work},
    programs::{Review, proposal_box},
    settings::{Kept, Settings},
    theme::*,
    wide,
    widgets::{divider, icon_button, small_button, tick},
};

/// Where in the script the translating goes on.
#[derive(Clone, Copy, PartialEq)]
pub struct Translation {
    pub field: ComponentRef<TextEditor>,
    /// The field of the original, which is only read.
    pub original: ComponentRef<TextEditor>,
    /// The right button on its text.
    pub pressed: Signal<Option<EditorContextMenuEvent>>,
    /// A row and which part of its text. Of another row it is the first.
    at: Signal<(usize, usize)>,
    /// The user emptied the field, and nothing changed since that revision.
    emptied: Signal<Option<u64>>,
    /// The lines that are done, and all there are to translate.
    done: Signal<(usize, usize)>,
}

impl Translation {
    pub fn new() -> Self {
        Translation {
            field: component_ref::<TextEditor>(),
            original: component_ref::<TextEditor>(),
            pressed: signal_with(None, SignalEquals::Never),
            at: signal((0, 0)),
            emptied: signal(None),
            done: signal((0, 0)),
        }
    }
}

/// What the field shows for part `part` of a line.
fn shown(line: &Line, source: Option<&Source>, part: usize) -> String {
    let Some(place) = original::parts(&line.text).get(part).cloned() else { return String::new() };
    let waits = source.is_some_and(|source| original::waiting(line, source).get(part) == Some(&true));
    if waits { String::new() } else { line.text[place].to_owned() }
}

/// What part `part` had before it was translated: the text of the original, or
/// `before` where the line no longer has the original's parts.
fn untranslated(line: &Line, source: Option<&Source>, part: usize, before: &str) -> String {
    let of_original = source.and_then(|source| {
        let place = original::original_part(line, source, part)?;
        Some(source.text(&line.origin)[place].to_owned())
    });
    let of_before = || original::parts(before).get(part).map(|place| before[place.clone()].to_owned());
    of_original.or_else(of_before).unwrap_or_default()
}

impl Editor {
    pub fn is_translating(&self) -> bool {
        self.settings.panels.layout.get_untracked() == Layout::Translation
    }

    /// The part being translated, and how many the line has.
    fn part(&self) -> (usize, usize) {
        let (row, (of, part)) = (self.active(), self.translation.at.get());
        let count = self.with_document(|d| d.line(row).map_or(0, |line| original::parts(&line.text).len()));
        (if of == row { part.min(count.saturating_sub(1)) } else { 0 }, count)
    }

    fn part_text(&self) -> String {
        let (part, _) = self.part();
        let is_emptied = self.translation.emptied.get().is_some_and(|revision| revision == self.revision());
        let row = self.active();
        self.with_document(|d| match d.line(row) {
            Some(line) if !is_emptied => shown(line, d.source().map(AsRef::as_ref), part),
            _ => String::new(),
        })
    }

    /// Shows the part as the script has it, with the caret after it.
    pub(crate) fn show_all_of_part(&self) {
        let text = untracked(|| self.part_text());
        if let Some(field) = self.text_api() {
            field.set_value(text.clone());
            caret_to_end(&field, &text);
        }
    }

    /// Takes what was typed for the part.
    fn type_part(&self, typed: &str) {
        if untracked(|| self.part_text()) == typed {
            // The field tells of the texts it is given too.
            return;
        }
        let text = original::typed(typed);
        let Some((_, line)) = untracked(|| self.active_line()) else { return };
        let (row, (part, count)) = (self.selection.with_untracked(Selection::active), untracked(|| self.part()));
        if count == 0 {
            return;
        }
        let is_empty = original::is_blank(&text);
        let new = if is_empty {
            let source = self.with_document_now(|d| d.source().cloned());
            self.original.with_untracked(|before| untranslated(&line, source.as_deref(), part, before))
        } else {
            text.clone()
        };
        batch(|| {
            self.type_line(row, |line| {
                line.text = original::with_part(&line.text, part, &new).into();
                original::accept(line, part, !is_empty);
            });
            self.translation.emptied.set(is_empty.then(|| self.revision()));
        });
        // Braces would make tags.
        if text != typed
            && let Some(field) = self.text_api()
        {
            field.set_value(text.clone());
            caret_to_end(&field, &text);
        }
    }

    /// Where the caret is in the whole text of the line, in bytes.
    pub fn caret_in_translation(&self) -> usize {
        let Some((_, line)) = untracked(|| self.active_line()) else { return 0 };
        let (part, _) = untracked(|| self.part());
        let Some(place) = original::parts(&line.text).get(part).cloned() else { return line.text.len() };
        let text = &line.text[place.clone()];
        if untracked(|| self.part_text()) != text {
            return place.end;
        }
        let units = self.text_api().and_then(|field| Some(field.position_to_offset(field.selections().last()?.head)));
        place.start + units.map_or(text.len(), |units| to_bytes(text, units))
    }

    /// To the next part to translate, or the one before.
    fn step_part(&self, back: bool) {
        self.seal();
        let row = self.selection.with_untracked(Selection::active);
        let (part, count) = untracked(|| self.part());
        if back && part > 0 {
            return self.translation.at.set((row, part - 1));
        }
        if !back && part + 1 < count {
            return self.translation.at.set((row, part + 1));
        }
        let to = self.with_document_now(|d| {
            let source = d.source().map(AsRef::as_ref);
            let is_visited = |row: &usize| d.line(*row).is_some_and(|line| original::is_visited(line, source));
            let to = if back { (0..row).rev().find(is_visited) } else { (row + 1..d.len()).find(is_visited) };
            to.map(|to| (to, d.line(to).map_or(0, |line| original::parts(&line.text).len())))
        });
        let Some((to, count)) = to else { return };
        batch(|| {
            self.translation.at.set((to, if back { count.saturating_sub(1) } else { 0 }));
            self.go_to(to);
        });
    }

    fn next_waiting(&self) {
        let row = self.selection.with_untracked(Selection::active);
        let to = self.with_document_now(|d| {
            let source = d.source()?;
            // The rest of this line comes before the others.
            let rest = d.line(row).filter(|line| !line.comment).and_then(|line| {
                let (part, _) = untracked(|| self.part());
                original::waiting(line, source).into_iter().enumerate().find(|(n, waits)| *n > part && *waits)
            });
            if let Some((part, _)) = rest {
                return Some((row, part));
            }
            let to = original::next_waiting(d, row)?;
            let part = original::waiting(d.line(to)?, source).into_iter().position(|waits| waits)?;
            Some((to, part))
        });
        match to {
            Some(to) => batch(|| {
                self.seal();
                self.translation.at.set(to);
                self.go_to(to.0);
            }),
            None => self.status.set(Status::AllTranslated),
        }
    }

    /// Whether the original has text for the part.
    pub fn has_original_part(&self) -> bool {
        let row = self.active();
        self.with_document(|d| {
            d.source().zip(d.line(row)).is_some_and(|(source, line)| !source.text(&line.origin).is_empty())
        })
    }

    /// Whether there is no original worth the name yet: a new script, that
    /// lines were pasted or typed into.
    pub fn lacks_original(&self) -> bool {
        self.with_document(|d| d.source().is_none_or(|source| source.len() < 2 && d.len() > 1))
    }

    /// Puts the original's text into the field, where the caret is.
    fn insert_original_part(&self) {
        let Some((_, line)) = untracked(|| self.active_line()) else { return };
        let Some(source) = self.with_document_now(|d| d.source().cloned()) else { return };
        let (part, _) = untracked(|| self.part());
        let whole = source.text(&line.origin);
        let text = match original::original_part(&line, &source, part) {
            Some(place) => whole[place].to_owned(),
            // All of it, without its tags.
            None => original::parts(&whole).into_iter().map(|place| &whole[place]).collect(),
        };
        self.insert_text(&text);
    }

    /// Whether the video goes to each line: a choice of its own while
    /// translating.
    pub fn follows_line(&self) -> Kept<bool> {
        if self.is_translating() { self.settings.see_line } else { self.video.scroll }
    }

    /// The picture and the sound of the active line, as far as they are to
    /// come by themselves.
    fn present_line(&self) {
        let Some((span, _)) = untracked(|| self.active_line()) else { return };
        if self.settings.see_line.get_untracked() {
            self.seek(span.start);
        }
        if self.settings.hear_line.get_untracked() {
            Command::Audio(AudioCommand::PlayLine).run(*self);
        }
    }
}

fn caret_to_end(field: &nsh_base::editor::EditorApi, text: &str) {
    field.set_selections(vec![EditorSelection::caret(field.offset_to_position(to_units(text)))]);
}

/// What can be done while translating.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Translate {
    /// On to the next part or line; what was typed is in the script already.
    Commit,
    /// Stays, and shows the picture of the line.
    Preview,
    Next,
    Previous,
    /// Puts the original into the field.
    Insert,
    /// The next line that still says what the original says.
    NextWaiting,
    /// The original comes from another file, or is the text as it is now.
    FromFile,
    FromText,
    Finish,
}

impl Translate {
    pub fn label(self) -> String {
        match self {
            Translate::Commit => t!("translate.commit"),
            Translate::Preview => t!("translate.preview"),
            Translate::Next => t!("translate.next"),
            Translate::Previous => t!("translate.previous"),
            Translate::Insert => t!("translate.insert"),
            Translate::NextWaiting => t!("translate.next_waiting"),
            Translate::FromFile => t!("translate.from_file"),
            Translate::FromText => t!("translate.from_text"),
            Translate::Finish => t!("translate.finish"),
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            Translate::Commit => Icon::Check,
            Translate::Preview => Icon::Eye,
            Translate::Next => Icon::ArrowDown,
            Translate::Previous => Icon::ArrowUp,
            Translate::Insert => Icon::Quote,
            Translate::NextWaiting => Icon::ToDo,
            Translate::FromFile => Icon::FileInput,
            Translate::FromText => Icon::Duplicate,
            Translate::Finish => Icon::Flag,
        }
    }

    pub fn enabled(self, editor: Editor) -> bool {
        let is_shown = || editor.settings.panels.layout.get() == Layout::Translation;
        match self {
            Translate::FromFile => true,
            Translate::FromText => editor.lacks_original(),
            Translate::Finish => editor.file.with(|file| file.is_translation),
            Translate::Insert => is_shown() && editor.has_original_part(),
            _ => is_shown(),
        }
    }

    pub fn run(self, editor: Editor) {
        match self {
            Translate::Commit | Translate::Next => editor.step_part(false),
            Translate::Previous => editor.step_part(true),
            Translate::Preview => {
                editor.seal();
                if let Some((span, _)) = untracked(|| editor.active_line()) {
                    editor.seek(span.start);
                }
            }
            Translate::Insert => editor.insert_original_part(),
            Translate::NextWaiting => editor.next_waiting(),
            Translate::FromFile => editor.choose_original(),
            Translate::FromText => editor.use_present_text(),
            Translate::Finish => editor.finish_translation(),
        }
    }
}

// --- The view ---

/// Counts how far the translation is. The number follows a moment after an
/// edit, so that no key waits for it.
fn count_progress(editor: Editor) {
    const LATER: Duration = Duration::from_millis(80);
    let tally = Rc::new(RefCell::new(Tally::default()));
    let count = move |tally: &RefCell<Tally>| {
        editor.translation.done.set(editor.with_document_now(|d| tally.borrow_mut().of(d)));
    };
    count(&tally);
    let is_due = Rc::new(Cell::new(false));
    effect(move || {
        editor.history.with(|_| ());
        if is_due.replace(true) {
            return;
        }
        let (tally, is_due) = (tally.clone(), is_due.clone());
        // The next edit would end a task of this effect.
        work::start(async move {
            timer(LATER).await;
            is_due.set(false);
            count(&tally);
        });
    });
}

/// Where the original is kept, in words.
fn kept(editor: Editor) -> String {
    let (place, is_there, is_kept) =
        editor.file.with(|file| (file.original_place(), file.has_original, file.is_translation));
    if cfg!(target_arch = "wasm32") {
        return t!("translate.kept_on_page");
    }
    match place {
        _ if !is_kept => t!("translate.not_kept"),
        Some(place) if is_there => t!("translate.kept_in", name = place.name()),
        Some(place) => t!("translate.will_be_kept_in", name = place.name()),
        None => t!("translate.will_be_kept"),
    }
}

fn caption(content: impl IntoReactive<SharedString>) -> Text {
    text(content).text_size(SMALL).text_color(FAINT)
}

fn original_box(editor: Editor) -> impl IntoElement {
    let own = computed(move || {
        let row = editor.active();
        editor
            .with_document(|d| {
                let (source, line) = (d.source()?, d.line(row)?);
                (!line.origin.is_none()).then(|| (source.text(&line.origin), line.clone(), source.clone()))
            })
            .map(|(text, line, source)| {
                let (part, _) = editor.part();
                let now = original::original_part(&line, &source, part);
                (text, now.map(|now| (now.start, now.end)))
            })
    });
    let shown = move || own.with(|own| own.as_ref().map_or_else(String::new, |(text, _)| text.to_string()));
    let marked = move || {
        own.with(|own| {
            let Some((text, now)) = own else { return Vec::new() };
            let mut found = coloured(editor.settings, text, false);
            found.extend(glossary::marks(editor, text));
            if let Some((start, end)) = now.filter(|(start, end)| start < end) {
                let place = |at: usize| EditorPosition::new(0, to_units(&text[..at]));
                let mut piece = EditorDecoration::default();
                piece.range = EditorRange::new(place(start), place(end));
                piece.style = Some(StyleRefinement::default().bg(TEXT_SELECTED).underline().into());
                found.push(piece);
            }
            found
        })
    };
    let is_there = computed(move || own.with(Option::is_some));
    // What was selected in the line before is not meant any more.
    let whole = computed(shown);
    effect(move || {
        whole.with(|_| ());
        if let Some(field) = editor.translation.original.api::<EditorApi>() {
            field.set_selections(vec![EditorSelection::caret(EditorPosition::new(0, 0))]);
        }
    });
    let place = view()
        .flex_1()
        .min_h(px(40.0))
        .mx(px(3.0))
        .border_1()
        .border_color(FIELD_LINE)
        .bg(WINDOW)
        .child(when(
            move || is_there.get(),
            move || {
                script_text(editor.settings)
                    .component_ref(&editor.translation.original)
                    .on_context_menu(move |event: &EditorContextMenuEvent| editor.translation.pressed.set(Some(*event)))
                    .value(move || Some(SharedString::from(shown())))
                    .decorations(marked)
                    .read_only(true)
                    .accessibility_label(|| Some(SharedString::from(t!("translate.original_field"))))
                    .flex_1()
            },
        ))
        .child(when(
            move || !is_there.get(),
            move || {
                let why = move || {
                    if editor.lacks_original() { t!("translate.no_original") } else { t!("translate.added_line") }
                };
                caption(why).px(px(8.0)).py(px(6.0))
            },
        ));
    with_original_menu(editor, place).into_element()
}

fn translation_box(editor: Editor) -> impl IntoElement {
    let shown = computed(move || editor.part_text());
    let focused = signal(false);
    effect(move || {
        if focused.get() {
            bind_text_keys(editor);
        }
    });
    // At another part the caret is after what is there already.
    let place = computed(move || (editor.active(), editor.part().0, editor.opened.get()));
    effect(move || {
        place.get();
        let text = untracked(|| shown.get());
        if let Some(field) = editor.text_api() {
            if field.value() != text {
                field.set_value(text.clone());
            }
            caret_to_end(&field, &text);
        }
    });
    let has_part = computed(move || editor.part().1 > 0);
    let place = view()
        .flex_1()
        .min_h(px(40.0))
        .mx(px(3.0))
        .bg(PAPER)
        .border_1()
        .border_color(move || if focused.get() { ACCENT } else { FIELD_LINE })
        .on_touch(move |touch: &TouchEvent| {
            if touch.phase == TouchPhase::Start && !focused.get_untracked() {
                editor.focus(Place::Text);
            }
        })
        .child(
            script_text(editor.settings)
                .component_ref(&editor.translation.field)
                .value(move || Some(SharedString::from(shown.get())))
                .on_change(move |text: &SharedString| {
                    batch(|| {
                        let before = shown.get_untracked();
                        editor.spelling.typed(untracked(|| editor.active()), &before, text);
                        editor.type_part(text);
                    });
                })
                .decorations(move || {
                    let text = shown.get();
                    let mut all = coloured(editor.settings, &text, false);
                    all.extend(editor.spelling.marked(editor.active(), &text));
                    all
                })
                .on_context_menu(move |event: &EditorContextMenuEvent| editor.press_text(event))
                .read_only(move || !has_part.get())
                .on_focus(move || {
                    focused.set(true);
                    editor.has_keyboard(Place::Translation, true);
                })
                .on_blur(move || {
                    focused.set(false);
                    editor.spelling.stopped();
                    editor.has_keyboard(Place::Translation, false);
                })
                .accessibility_label(|| Some(SharedString::from(t!("translate.translation_field"))))
                .flex_1(),
        );
    with_text_menu(editor, place).into_element()
}

/// How many proposals wait, with the way to the next and to take them all.
fn waiting(editor: Editor) -> impl IntoElement {
    let count = editor.programs.waiting;
    let press = move |review: Review| {
        move || {
            Command::Review(review).run(editor);
            editor.focus(Place::Text);
        }
    };
    let next = move || with_keys(Review::Next.label(), Command::Review(Review::Next).keys_in_translation(editor));
    when(
        move || count.get() > 0,
        move || {
            view()
                .flex_row()
                .items_center()
                .gap(px(8.0))
                .child(divider())
                .child(text(move || t!("proposal.waiting", count = count.get())).text_size(SMALL).text_color(ACCENT))
                .child(icon_button(|| Icon::ArrowDown, next, || true, press(Review::Next)))
                .child(small_button(|| t!("proposal.take_all"), || true, press(Review::TakeAll)))
        },
    )
}

pub fn translation(editor: Editor, settings: Settings) -> impl IntoElement {
    count_progress(editor);
    let done = editor.translation.done;
    // Not for the line that is active already when the view opens.
    let line = computed(move || (editor.active(), editor.opened.get()));
    let last = Cell::new(untracked(|| line.get()));
    effect(move || {
        let now = line.get();
        let last = last.replace(now);
        if last.0 != now.0 && last.1 == now.1 {
            untracked(|| editor.present_line());
        }
    });

    let button = move |command: Command| {
        let label = move || with_keys(command.label(), command.keys_in_translation(editor));
        icon_button(
            move || command.icon(),
            label,
            move || command.enabled(editor),
            move || {
                command.run(editor);
                if !matches!(command, Command::Translate(Translate::FromFile | Translate::Finish) | Command::Term(_)) {
                    editor.focus(Place::Text);
                }
            },
        )
    };
    let of = |what: Translate| button(Command::Translate(what));
    let count = move || {
        let (done, all) = done.get();
        // Not 100 before all are.
        t!("translate.progress", done = done, all = all, percent = (done * 100).checked_div(all).unwrap_or(0))
    };
    let share = move || {
        let (done, all) = done.get();
        relative(if all == 0 { 0.0 } else { done as f32 / all as f32 })
    };
    let part = move || {
        let (part, count) = editor.part();
        if count > 1 { t!("translate.part", part = part + 1, parts = count) } else { String::new() }
    };
    let caption_row = || view().h(px(18.0)).flex_none().flex_row().items_center().px(px(6.0)).gap(px(8.0));

    view()
        .flex_1()
        .min_h(px(190.0))
        .bg(WINDOW)
        .font_family(fonts::interface())
        .child(
            bar()
                .mt(px(2.0))
                .px(px(6.0))
                .gap(px(8.0))
                .child(
                    view()
                        .w(px(110.0))
                        .h(px(8.0))
                        .rounded(px(2.0))
                        .border_1()
                        .border_color(FIELD_LINE)
                        .bg(PAPER)
                        .child(view().h_full().w(share).bg(ACCENT)),
                )
                .child(text(count).text_size(SMALL).text_color(TEXT))
                .child(of(Translate::NextWaiting))
                .child(waiting(editor))
                .child(glossary::waiting(editor))
                .child(divider())
                .child(tick(
                    || t!("translate.see"),
                    move || settings.see_line.get(),
                    move |on| settings.see_line.set(on),
                ))
                .child(tick(
                    || t!("translate.hear"),
                    move || settings.hear_line.get(),
                    move |on| settings.hear_line.set(on),
                )),
        )
        .child(
            caption_row()
                .h(auto())
                .min_h(px(18.0))
                .child(caption(|| t!("translate.original")))
                .child(glossary::chips(editor))
                .child(caption(part)),
        )
        .child(original_box(editor))
        .child(proposal_box(editor))
        .child(
            caption_row()
                .child(caption(|| t!("translate.translation")))
                .child(view().flex_1().min_w(px(0.0)).flex_row().child(glossary::speech(editor)))
                .child(wide::note(editor, px(17.0)))
                .child(row_length(editor, settings)),
        )
        .child(translation_box(editor))
        .child(
            bar()
                .child(of(Translate::Commit))
                .child(of(Translate::Preview))
                .child(of(Translate::Insert))
                .child(divider())
                .child(of(Translate::Previous))
                .child(of(Translate::Next))
                .child(divider())
                .child(button(Command::PlayLine))
                .child(button(Command::Audio(AudioCommand::PlaySelection)))
                .child(divider())
                .child(when(
                    move || editor.glossary.is_on.get(),
                    move || {
                        let both = view().flex_row().items_center().gap(px(3.0));
                        both.child(button(Command::Term(Term::Open)))
                            .child(button(Command::Term(Term::Add)))
                            .child(divider())
                    },
                ))
                .child(of(Translate::FromFile))
                .child(when(
                    move || editor.lacks_original(),
                    move || {
                        let command = Command::Translate(Translate::FromText);
                        small_button(move || command.label(), || true, move || command.run(editor))
                    },
                ))
                .child(of(Translate::Finish)),
        )
        .child(view().flex_none().px(px(6.0)).pb(px(3.0)).child(caption(move || kept(editor)).truncate()))
}
