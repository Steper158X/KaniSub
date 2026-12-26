//! What the translation view and the grid show of the glossary. Without one
//! there is nothing of this.

use nsh_base::{
    ContextMenuEvents, button, context_menu,
    editor::{EditorDecoration, EditorPosition, EditorRange},
    menu_item,
};
use nsh_core::{element::StyleRefinement, prelude::*};

use super::here::Found;
use crate::{
    editor::{Editor, Modal, Place, to_units},
    icons::Icon,
    menu::{follow_menu, plain_row},
    theme::*,
    widgets::{divider, hint, popup, small_button},
};

/// More words than these do not stand beside each other.
const MOST: usize = 12;

/// The words of the glossary in the original, as they are marked there.
pub fn marks(editor: Editor, text: &str) -> Vec<EditorDecoration> {
    let place = |at: usize| EditorPosition::new(0, to_units(&text[..at]));
    editor.glossary.here.with(|here| {
        // For a moment it may still be about the line before.
        if *here.original != *text {
            return Vec::new();
        }
        let all = here.words.iter().flat_map(|word| word.places.iter().map(|at| (at.clone(), word.is_missed)));
        all.map(|(at, is_missed)| {
            let mut piece = EditorDecoration::default();
            piece.range = EditorRange::new(place(at.start), place(at.end));
            let style = StyleRefinement::default().underline().text_decoration_dotted();
            piece.style = Some(style.text_decoration_color(if is_missed { ERROR } else { ACCENT }).into());
            piece
        })
        .collect()
    })
}

fn says(word: &Found) -> String {
    let what = match &*word.translation {
        "" => t!("glossary.no_translation", word = word.name),
        text if word.is_missed => t!("glossary.missed", word = word.name, translation = text),
        text => t!("glossary.insert_one", word = word.name, translation = text),
    };
    if word.note.is_empty() { what } else { format!("{what}\n{}", word.note) }
}

/// What can be done with a word of the line.
fn items(editor: Editor, word: Found) -> View {
    let item = |shown: Icon, label: Reactive<SharedString>, enabled: bool, choose: Box<dyn Fn()>| {
        menu_item().disabled(!enabled).on_select(choose).focus(|s| s.bg(HOVER)).child(plain_row(
            Some(shown),
            label,
            enabled,
        ))
    };
    let (entry, name, translation) = (word.entry, word.name.clone(), word.translation.clone());
    let leave = move |only_here: bool| {
        let name = name.clone();
        Box::new(move || {
            let original = editor.glossary.here.with_untracked(|here| here.original.clone());
            editor.leave(entry, name.clone(), only_here.then_some(original));
        })
    };
    let text = translation.clone();
    let insert = (move || t!("glossary.insert_word", word = text)).into_reactive();
    let put = Box::new(move || editor.insert_text(&translation));
    let mut all = view().child(item(Icon::CommitNext, insert, !word.translation.is_empty(), put));
    if word.is_missed {
        all = all
            .child(item(Icon::EyeOff, (|| t!("glossary.leave_here")).into_reactive(), true, leave(true)))
            .child(item(Icon::EyeOff, (|| t!("glossary.leave_always")).into_reactive(), true, leave(false)));
    }
    let edit = Box::new(move || editor.modal.set(Some(Modal::Glossary(Some(entry)))));
    all.child(item(Icon::Edit, (|| t!("glossary.edit_entry")).into_reactive(), true, edit))
}

fn chip(editor: Editor, word: Found) -> impl IntoElement {
    let follow = follow_menu(editor);
    let (named, tip, shown) = (word.clone(), word.clone(), word.clone());
    let colour = if word.is_missed { ERROR } else { FIELD_LINE };
    let translation = word.translation.clone();
    let put = move || {
        if translation.is_empty() {
            return editor.modal.set(Some(Modal::Glossary(Some(word.entry))));
        }
        editor.insert_text(&translation);
        editor.focus(Place::Text);
    };
    let label = move || match &*shown.translation {
        "" => shown.name.clone(),
        text => format!("{} → {text}", shown.name),
    };
    let body = button()
        .accessibility_label(move || Some(SharedString::from(says(&named))))
        .tooltip(hint(move || says(&tip)))
        .on_press(put)
        .h(px(17.0))
        .max_w(px(320.0))
        .flex_row()
        .items_center()
        .gap(px(3.0))
        .px(px(5.0))
        .rounded(px(3.0))
        .border_1()
        .border_color(colour)
        .hover(|s| s.bg(HOVER))
        .active(|s| s.bg(PRESSED))
        .focus_visible(|s| s.border_color(ACCENT))
        .text_color(if word.is_missed {
            ERROR
        } else if word.is_there {
            FAINT
        } else {
            TEXT
        });
    let mark = match (word.is_missed, word.is_there) {
        (true, _) => Some(Icon::Warning),
        (_, true) => Some(Icon::Check),
        _ => None,
    };
    let body = match mark {
        Some(mark) => body.child(small(mark)),
        None => body,
    };
    context_menu()
        .popup_style(|s| popup(s).min_w(px(230.0)))
        .on_open_change(move |event: &ContextMenuEvents| {
            if let ContextMenuEvents::OpenChange(open, _) = event {
                follow(*open);
            }
        })
        .trigger(body.child(text(label).text_size(SMALL).truncate().whitespace_nowrap()))
        .child(items(editor, word))
}

fn small(shown: Icon) -> impl IntoElement {
    svg(nsh_core::element::ImageSrc::svg_markup(shown.markup())).size(px(11.0)).flex_none()
}

/// The words of the line and how they are translated, beside the caption over
/// the original. A press puts one into the translation.
pub fn chips(editor: Editor) -> impl IntoElement {
    let words = computed(move || editor.glossary.here.with(|here| here.words.clone()));
    dynamic(move || {
        let mut row = view().flex_1().min_w(px(0.0)).flex_row().flex_wrap().items_center().gap(px(4.0));
        for word in words.get().into_iter().take(MOST) {
            row = row.child(chip(editor, word));
        }
        row
    })
}

/// How whoever speaks the line does so, beside the caption over the
/// translation.
pub fn speech(editor: Editor) -> impl IntoElement {
    let speech = computed(move || editor.glossary.here.with(|here| here.speech.clone()));
    dynamic(move || {
        let speech = speech.get()?;
        let (short, whole, said) = (speech.short, speech.whole.clone(), speech.whole);
        Some(
            view()
                .test_id("speech")
                .flex_shrink(1.0)
                .min_w(px(0.0))
                .tooltip(hint(move || whole.clone()))
                .label(move || SharedString::from(said.clone()))
                .child(text(move || short.clone()).text_size(SMALL).text_color(TEXT).truncate().whitespace_nowrap()),
        )
    })
}

/// For the menu of the original: what can be done with the word at `at`, in
/// bytes.
pub fn original_items(editor: Editor, at: usize) -> Option<View> {
    let word = editor.glossary.here.with_untracked(|here| {
        here.words.iter().find(|word| word.places.iter().any(|place| place.start <= at && at <= place.end)).cloned()
    })?;
    Some(items(editor, word))
}

/// How many entries a program proposed, and the way to them.
pub fn waiting(editor: Editor) -> impl IntoElement {
    let count = computed(move || editor.glossary.offered.with(|offered| offered.len()));
    when(
        move || count.get() > 0,
        move || {
            let open = move || editor.modal.set(Some(Modal::Glossary(None)));
            view().flex_row().items_center().gap(px(8.0)).child(divider()).child(small_button(
                move || t!("glossary.waiting", count = count.get()),
                || true,
                open,
            ))
        },
    )
}
