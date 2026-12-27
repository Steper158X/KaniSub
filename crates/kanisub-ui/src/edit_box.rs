//! The edit box: everything about the active line.

use std::{cell::RefCell, ops::Range};

use kanisub_core::{
    Edit,
    edit::{Field, TimePart},
    tags::{self, Highlight, words},
};
use nsh_base::editor::{
    EditorApi, EditorCommand, EditorContextMenuEvent, EditorDecoration, EditorEdit, EditorPosition, EditorRange,
    EditorScrollBeyond, EditorSelection, EditorStyles, EditorWords, set_editor_words,
};
use nsh_core::{
    TouchEvent, TouchPhase,
    element::{Style, StyleRefinement},
    prelude::*,
};

use crate::{
    command::Command,
    editor::{Editor, Place, to_bytes, to_units},
    fields::{active, name_field, number_field, time_field},
    icons::Icon,
    menu::with_text_menu,
    platform::fonts,
    settings::Settings,
    theme::*,
    wide,
    widgets::{choice, divider, hint, icon_button, one_of, small_button, tick},
};

/// How a piece of a line looks: its colour, and whether it is bold.
fn look(highlight: Highlight) -> Option<(AdaptiveColor, bool)> {
    use Highlight as H;
    Some(match highlight {
        H::Normal | H::Misspelled => return None,
        H::Comment => (TEXT, true),
        H::Block => (TAG_BRACE, false),
        H::Punctuation => (TAG_MARK, false),
        H::Tag => (TAG, true),
        H::Parameter => (TAG_VALUE, false),
        H::Error => (ERROR, false),
        H::LineBreak => (LINE_BREAK, true),
        H::KaraokeTemplate | H::KaraokeVariable => (KARAOKE, true),
        H::DrawingCommand => (TEXT, true),
        H::DrawingX | H::DrawingEndX => (DRAWING_X, false),
        H::DrawingY | H::DrawingEndY => (DRAWING_Y, false),
    })
}

/// The colours of the tags in `text`, at places in UTF-16 as the field counts.
fn decorations(text: &str, karaoke: bool) -> Vec<EditorDecoration> {
    // Most lines have nothing to colour.
    if !karaoke && !text.contains(['{', '}', '\\']) {
        return Vec::new();
    }
    let mut at = 0;
    let mut found = Vec::new();
    for run in tags::highlighted(text, karaoke) {
        let from = at;
        at += to_units(&text[run.start..run.end]);
        let Some((color, bold)) = look(run.highlight) else { continue };
        let mut style = StyleRefinement::default().text_color(color);
        if run.highlight == Highlight::Error {
            style = style.bg(ERROR_BACK);
        }
        if matches!(run.highlight, Highlight::DrawingEndX | Highlight::DrawingEndY) {
            style = style.underline();
        }
        let mut piece = EditorDecoration::default();
        piece.range = EditorRange::new(EditorPosition::new(0, from), EditorPosition::new(0, at));
        piece.style = Some(style.into());
        piece.font_weight = bold.then_some(FontWeight::BOLD);
        found.push(piece);
    }
    found
}

/// The same, as far as the user wants colours.
pub fn coloured(settings: Settings, text: &str, karaoke: bool) -> Vec<EditorDecoration> {
    if settings.colour_tags.get() { decorations(text, karaoke) } else { Vec::new() }
}

/// Tells nsh's editor about Thai words: where rows end and what a double
/// click takes. Its own rules only know spaces.
pub fn teach_words() {
    thread_local! {
        /// The last text and where its rows may end: asked for row by row.
        static ENDS: RefCell<(String, Vec<usize>)> = RefCell::default();
    }
    fn row_end(text: &str, row: Range<usize>, found: Option<usize>) -> Option<usize> {
        ENDS.with_borrow_mut(|(known, ends)| {
            if known != text {
                text.clone_into(known);
                *ends = words::row_ends(text);
            }
            words::row_end(text, ends, row, found)
        })
    }
    set_editor_words(EditorWords { row_end, word_at: words::word_at });
}

/// The start of the letter or the mark before the end of `before`. In Thai
/// Backspace takes one vowel, mark or letter, as in other Windows programs, so
/// that a wrong mark is typed again without its letter. The field alone would
/// take the letter with its marks.
fn before_one(before: &str) -> usize {
    match before.char_indices().next_back() {
        Some((at, '\u{E01}'..='\u{E5B}')) => at,
        _ => words::character_start(before, before.len().saturating_sub(1)),
    }
}

/// Where a key takes the caret, or what it deletes up to, from a place in the
/// text.
type Step = fn(&str, usize) -> usize;

/// Moves the caret by `step`, or the end of the selection with it.
fn travel(text: &EditorApi, step: Step, select: bool) {
    let value = text.value();
    let moved = text.selections().into_iter().map(|one| {
        let to = step(&value, to_bytes(&value, text.position_to_offset(one.head)));
        let head = text.offset_to_position(to_units(&value[..to]));
        if select { EditorSelection::new(one.anchor, head) } else { EditorSelection::caret(head) }
    });
    text.set_selections(moved.collect());
}

/// Deletes what is selected, else from the caret back to where `step` goes.
fn delete_back(text: &EditorApi, step: Step) {
    let caret = match text.selections()[..] {
        [one] if one.anchor == one.head => text.position_to_offset(one.head),
        _ => return text.run(EditorCommand::DeleteBackward),
    };
    let value = text.value();
    let from = to_units(&value[..step(&value, to_bytes(&value, caret))]);
    if from < caret {
        let range = EditorRange::new(text.offset_to_position(from), text.offset_to_position(caret));
        text.edit(vec![EditorEdit::new(range, "")]);
    }
}

/// Binds a key of a field while it has the keyboard. These mean something else
/// to the field itself, so they are not the app's at other times.
fn bind_key(editor: Editor, keys: &'static str, run: fn(Editor)) {
    let options = KeyOptions {
        when: nsh_core::keymap::When::Always,
        over_focused: true.into(),
        repeat: ["backspace", "left", "right"].iter().any(|key| keys.ends_with(key)),
        ..KeyOptions::default()
    };
    on_key_with(keys, options, move |_| run(editor));
}

/// The keys that every field for a text of the script has. For an effect that
/// runs while the field has the keyboard.
pub fn bind_text_keys(editor: Editor) {
    let bind = |keys, run| bind_key(editor, keys, run);
    macro_rules! with_text {
        ($run:expr) => {
            |editor: Editor| {
                if let Some(text) = editor.text_api() {
                    $run(&text);
                }
            }
        };
    }
    bind("backspace", with_text!(|text| delete_back(text, |value, at| before_one(&value[..at]))));
    bind("mod+backspace", with_text!(|text| delete_back(text, words::previous)));
    bind("mod+left", with_text!(|text| travel(text, words::previous, false)));
    bind("mod+right", with_text!(|text| travel(text, words::next, false)));
    bind("mod+shift+left", with_text!(|text| travel(text, words::previous, true)));
    bind("mod+shift+right", with_text!(|text| travel(text, words::next, true)));
    bind("tab", |editor| editor.focus(Place::Grid));
    bind("escape", |editor| editor.focus(Place::Grid));
}

/// Below its text a field itself does not take the press. A browser takes the
/// keyboard away again right after the press, so the release brings it too.
pub fn takes_keyboard(editor: Editor, focused: Signal<bool>) -> impl Fn(&TouchEvent) + 'static {
    move |touch| {
        if matches!(touch.phase, TouchPhase::Start | TouchPhase::End) && !focused.get_untracked() {
            editor.focus(Place::Text);
        }
    }
}

fn text_box(editor: Editor) -> impl IntoElement {
    let settings = editor.settings;
    let shown = active(editor, |_, line| line.text.to_string());
    let focused = signal(false);

    effect(move || {
        if focused.get() {
            bind_text_keys(editor);
        }
    });

    let karaoke = active(editor, |_, line| line.comment && line.effect.starts_with("template"));
    let place = view()
        .flex_1()
        .min_h(px(40.0))
        .m(px(3.0))
        .bg(PAPER)
        .border_1()
        .border_color(move || if focused.get() { ACCENT } else { FIELD_LINE })
        .on_touch(takes_keyboard(editor, focused))
        .child(
            script_text(settings)
                .component_ref(&editor.text_box)
                .value(move || Some(SharedString::from(shown.get().unwrap_or_default())))
                .on_change(move |text: &SharedString| {
                    // A line of the script is one line of the file.
                    let text = text.replace("\r\n", "\\N").replace(['\n', '\r'], "\\N");
                    batch(|| {
                        let before = shown.get_untracked().unwrap_or_default();
                        editor.spelling.typed(untracked(|| editor.active()), &before, &text);
                        editor.type_text(&text);
                    });
                })
                .decorations(move || {
                    let (text, karaoke) = (shown.get().unwrap_or_default(), karaoke.get() == Some(true));
                    let mut all = coloured(settings, &text, karaoke);
                    if !karaoke {
                        all.extend(editor.spelling.marked(editor.active(), &text));
                    }
                    all
                })
                .on_context_menu(move |event: &EditorContextMenuEvent| editor.press_text(event))
                .on_focus(move || {
                    focused.set(true);
                    editor.has_keyboard(Place::Text, true);
                })
                .on_blur(move || {
                    focused.set(false);
                    editor.spelling.stopped();
                    editor.has_keyboard(Place::Text, false);
                })
                .accessibility_label(|| Some(SharedString::from(t!("edit.text"))))
                .flex_1(),
        );
    with_text_menu(editor, place).into_element()
}

/// nsh's editor with nothing of a code editor about it.
pub fn script_text(settings: Settings) -> nsh_base::EditorElement {
    let part = |style: StyleRefinement| Style::from(style).into();
    let mut styles = EditorStyles::default();
    styles.caret = Some(part(StyleRefinement::default().bg(TEXT).w(px(1.5))));
    styles.selection = Some(part(StyleRefinement::default().bg(TEXT_SELECTED)));
    styles.line = Some(part(StyleRefinement::default().text_color(TEXT)));
    nsh_base::editor()
        .styles(styles)
        .font_family(move || SharedString::from(settings.edit_font.get()))
        .font_size(move || px(settings.edit_text.get() as f32))
        .line_height(move || px((settings.edit_text.get() as f32 * 1.57).round()))
        .soft_wrap(true)
        .line_numbers(false)
        .folding(false)
        .highlighting(false)
        .auto_close(false)
        .auto_indent(false)
        .active_line(false)
        .indent_guides(false)
        .scroll_beyond_last_line(EditorScrollBeyond::Rows(0))
}

/// The text as it was before it was edited, and what to do with it.
fn original(editor: Editor) -> impl IntoElement {
    let settings = editor.settings;
    let shown = move || editor.original.with(ToString::to_string);
    let run = move |command: Command| {
        small_button(move || command.label(), move || command.enabled(editor), move || command.run(editor))
    };
    view()
        .flex_1()
        .min_h(px(70.0))
        .child(
            view().flex_1().min_h(px(40.0)).mx(px(3.0)).mt(px(3.0)).border_1().border_color(FIELD_LINE).child(
                script_text(settings)
                    .value(move || Some(SharedString::from(shown())))
                    .decorations(move || coloured(settings, &shown(), false))
                    .read_only(true)
                    .accessibility_label(|| Some(SharedString::from(t!("edit.original"))))
                    .flex_1(),
            ),
        )
        .child(
            bar()
                .child(run(Command::Revert))
                .child(run(Command::Clear))
                .child(run(Command::ClearWords))
                .child(run(Command::InsertOriginal)),
        )
}

/// A row of fields. What does not fit goes into one below it.
pub fn bar() -> View {
    view().min_h(px(26.0)).flex_none().flex_row().flex_wrap().items_center().gap(px(3.0)).px(px(3.0))
}

fn group() -> View {
    view().h(px(26.0)).flex_none().flex_row().items_center().gap(px(3.0))
}

/// The characters in the longest row, marked when they are too many.
pub fn row_length(editor: Editor, settings: Settings) -> impl IntoElement {
    let longest = active(editor, move |_, line| tags::longest_row(&line.text, editor.settings.ignored()));
    let too_long = computed(move || longest.get().unwrap_or(0) > settings.row_limit.get() as usize);
    let limit = move || t!("edit.too_long", limit = settings.row_limit.get());
    view().w(px(28.0)).tooltip(hint(limit)).child(dynamic(move || {
        let count = text(move || longest.get().unwrap_or(0).to_string()).text_right().text_size(SMALL);
        if too_long.get() { count.text_color(ERROR).font_weight(FontWeight::BOLD) } else { count.text_color(TEXT) }
    }))
}

pub fn edit_box(editor: Editor, settings: Settings) -> impl IntoElement {
    let comment = active(editor, |_, line| line.comment);
    let style = active(editor, |_, line| line.style.to_string());
    let format = |command: Command| {
        let shown = command.icon();
        icon_button(
            move || shown,
            move || command.label(),
            move || command.enabled(editor),
            move || command.run(editor),
        )
    };
    let time = move |label: fn() -> String, part| time_field(editor, settings, label, part);

    view()
        .flex_1()
        .min_h(px(120.0))
        .bg(WINDOW)
        .font_family(fonts::interface())
        .child(
            bar()
                .mt(px(2.0))
                .child(tick(
                    || t!("edit.comment"),
                    move || comment.get().unwrap_or(false),
                    move |on| editor.change_lines(Edit::Lines, |line| line.comment = on),
                ))
                .child(choice(
                    move || editor.styles.with(|s| s.iter().map(|s| (s.to_string(), s.to_string())).collect()),
                    move || style.get().unwrap_or_default(),
                    || t!("grid.style"),
                    px(170.0),
                    move |style| editor.change_lines(Edit::Lines, |line| line.style = style.into()),
                ))
                .child(icon_button(
                    || Icon::Edit,
                    || t!("styles.edit_line"),
                    move || editor.has_line_style(),
                    move || editor.edit_line_style(),
                ))
                .child(name_field(
                    editor,
                    settings,
                    || t!("grid.actor"),
                    || t!("edit.used_actors"),
                    Field::Actor,
                    |line| &line.actor,
                    |line, name| line.actor = name,
                ))
                .child(name_field(
                    editor,
                    settings,
                    || t!("grid.effect"),
                    || t!("edit.used_effects"),
                    Field::Effect,
                    |line| &line.effect,
                    |line, name| line.effect = name,
                ))
                .child(row_length(editor, settings))
                .child(wide::note(editor, px(21.0))),
        )
        .child(
            bar()
                .child(
                    group()
                        .child(number_field(
                            editor,
                            settings,
                            || t!("grid.layer"),
                            40.0,
                            Field::Layer,
                            |line| line.layer,
                            |line, value| line.layer = value.max(0),
                        ))
                        .child(time(|| t!("grid.start"), TimePart::Start))
                        .child(time(|| t!("grid.end"), TimePart::End))
                        .child(time(|| t!("edit.duration"), TimePart::Duration))
                        .child(number_field(
                            editor,
                            settings,
                            || t!("edit.margin_left"),
                            40.0,
                            Field::MarginLeft,
                            |line| line.margins[0],
                            |line, value| line.margins[0] = margin(value),
                        ))
                        .child(number_field(
                            editor,
                            settings,
                            || t!("edit.margin_right"),
                            40.0,
                            Field::MarginRight,
                            |line| line.margins[1],
                            |line, value| line.margins[1] = margin(value),
                        ))
                        .child(number_field(
                            editor,
                            settings,
                            || t!("edit.margin_vertical"),
                            40.0,
                            Field::MarginVertical,
                            |line| line.margins[2],
                            |line, value| line.margins[2] = margin(value),
                        )),
                )
                .child(
                    group()
                        .child(divider())
                        .child(format(Command::Bold))
                        .child(format(Command::Italic))
                        .child(format(Command::Underline))
                        .child(format(Command::Strikeout))
                        .child(divider())
                        .child(icon_button(
                            || Icon::Check,
                            || t!("edit.commit"),
                            || true,
                            move || editor.commit(settings.next_on_commit.get_untracked()),
                        ))
                        .child(divider())
                        .child(one_of(
                            || t!("edit.by_time"),
                            move || !editor.by_frame.get(),
                            move || editor.by_frame.set(false),
                        ))
                        .child(view().opacity(move || if editor.video.is_open() { 1.0_f32 } else { 0.45 }).child(
                            one_of(
                                || t!("edit.by_frame"),
                                move || editor.by_frame.get(),
                                move || editor.by_frame.set(untracked(|| editor.video.is_open())),
                            ),
                        ))
                        .child(view().w(px(6.0)))
                        .child(tick(
                            || t!("edit.show_original"),
                            move || settings.show_original.get(),
                            move |on| settings.show_original.set(on),
                        )),
                ),
        )
        .child(when(move || settings.show_original.get(), move || original(editor)))
        .child(text_box(editor))
}

/// The most a field for a margin holds.
fn margin(value: i32) -> i32 {
    value.clamp(-9_999, 99_999)
}

#[cfg(test)]
mod tests {
    use super::{before_one, decorations};

    #[test]
    fn backspace_takes_thai_apart() {
        let left = |text: &'static str| &text[..before_one(text)];
        assert_eq!(["ผู้", "น้ำ", "กา", "ก "].map(left), ["ผู", "น้", "ก", "ก"]);
        assert_eq!(["", "e\u{301}", "a😀"].map(left), ["", "", "a"]);
    }

    #[test]
    fn colours_tags_in_utf16_units() {
        let places = |text: &str| {
            let found = decorations(text, false);
            found.iter().map(|d| (d.range.start.column, d.range.end.column)).collect::<Vec<_>>()
        };
        assert_eq!(
            places(r"{\i1}ที่{\i0}"),
            [(0, 1), (1, 2), (2, 3), (3, 4), (4, 5), (8, 9), (9, 10), (10, 11), (11, 12), (12, 13)]
        );
        assert_eq!(places("😀{a}b"), [(2, 3), (3, 4), (4, 5)]);
        assert_eq!(places("ไม่มีแท็ก"), []);
    }
}
