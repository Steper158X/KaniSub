//! The edit box: everything about the active line.

use std::{cell::RefCell, ops::Range};

use kanisub_core::{
    Line, Span,
    tags::{self, words},
    time,
};
use nsh_base::editor::{
    EditorApi, EditorCommand, EditorDecoration, EditorEdit, EditorPosition, EditorRange, EditorScrollBeyond,
    EditorSelection, EditorStyles, EditorWords, set_editor_words,
};
use nsh_core::{
    TouchEvent, TouchPhase,
    element::{Style, StyleRefinement},
    prelude::*,
};

use crate::{
    editor::{Editor, Place},
    icons::Icon,
    platform::fonts,
    settings::Settings,
    theme::*,
    widgets::{choice, divider, field, hint, icon_button, text_field, tick},
};

fn active<T: PartialEq + 'static>(editor: Editor, part: impl Fn(Span, &Line) -> T + 'static) -> Memo<Option<T>> {
    computed(move || {
        let row = editor.active();
        editor.with_document(|d| Some(part(d.span(row)?, d.line(row)?)))
    })
}

fn time_field(
    editor: Editor,
    label: fn() -> String,
    get: fn(Span) -> i32,
    with: fn(Span, i32) -> Span,
) -> impl IntoElement {
    let shown = active(editor, move |span, _| time::format(get(span)));
    field().w(px(74.0)).child(text_field(
        move || shown.get().unwrap_or_default(),
        label,
        move |text| {
            if let Some((ms, (span, _))) = time::parse(text).zip(untracked(|| editor.active_line())) {
                editor.set_span(with(span, ms));
            }
        },
    ))
}

fn number_field(
    editor: Editor,
    label: fn() -> String,
    width: f32,
    get: fn(&Line) -> i32,
    set: fn(&mut Line, i32),
) -> impl IntoElement {
    let shown = active(editor, move |_, line| get(line).to_string());
    field().w(px(width)).child(text_field(
        move || shown.get().unwrap_or_default(),
        label,
        move |text| {
            if let Ok(value) = text.trim().parse::<i32>() {
                editor.change_lines(|line| set(line, value));
            }
        },
    ))
}

fn name_field(
    editor: Editor,
    label: fn() -> String,
    get: fn(&Line) -> String,
    set: fn(&mut Line, &str),
) -> impl IntoElement {
    let shown = active(editor, move |_, line| get(line));
    field().flex_1().min_w(px(80.0)).child(
        text_field(
            move || shown.get().unwrap_or_default(),
            label,
            move |text| {
                // The fields of a line are separated by commas in the file.
                let text = text.replace(',', ";");
                editor.change_lines(|line| set(line, &text));
            },
        )
        .placeholder(label)
        .placeholder_color(move || now(FAINT)),
    )
}

/// Turns a style on for the selected text, or from the caret on.
fn wrap(editor: Editor, tag: &str) {
    let Some(text) = editor.text_api() else { return };
    let selected = text.selected_text();
    text.insert(if selected.is_empty() {
        format!("{{\\{tag}1}}")
    } else {
        format!("{{\\{tag}1}}{selected}{{\\{tag}0}}")
    });
    text.focus();
}

/// Where the override tags of `text` are, in the units the field counts in.
fn tags(text: &str) -> Vec<(u32, u32)> {
    let (mut found, mut open, mut at) = (Vec::new(), None, 0);
    for c in text.chars() {
        match c {
            '{' if open.is_none() => open = Some(at),
            '}' => found.extend(open.take().map(|from| (from, at + 1))),
            _ => {}
        }
        at += c.len_utf16() as u32;
    }
    found
}

fn decorations(text: &str) -> Vec<EditorDecoration> {
    tags(text)
        .into_iter()
        .map(|(from, to)| {
            let mut tag = EditorDecoration::default();
            tag.range = EditorRange::new(EditorPosition::new(0, from), EditorPosition::new(0, to));
            tag.style = Some(StyleRefinement::default().text_color(TAG).into());
            tag
        })
        .collect()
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

/// Where `units` of UTF-16 into `text` is, in bytes.
fn to_bytes(text: &str, units: u32) -> usize {
    let mut left = units as usize;
    let before = text.chars().take_while(|c| {
        let fits = left >= c.len_utf16();
        left = left.saturating_sub(c.len_utf16());
        fits
    });
    before.map(char::len_utf8).sum()
}

fn to_units(text: &str) -> u32 {
    text.encode_utf16().count() as u32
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

fn text_box(editor: Editor, settings: Settings) -> impl IntoElement {
    let shown = active(editor, |_, line| line.text.to_string());
    let focused = signal(false);

    // These keys mean something else to the field, so they are the app's
    // only while the field has the keyboard.
    effect(move || {
        if !focused.get() {
            return;
        }
        let bind = |keys: &'static str, run: fn(Editor, Settings)| {
            let options = KeyOptions {
                when: nsh_core::keymap::When::Always,
                over_focused: true.into(),
                repeat: ["backspace", "left", "right"].iter().any(|key| keys.ends_with(key)),
                ..KeyOptions::default()
            };
            on_key_with(keys, options, move |_| run(editor, settings));
        };
        bind("enter", |editor, settings| editor.commit(settings.next_on_commit.get_untracked()));
        bind("mod+enter", |editor, _| editor.commit(false));
        bind("shift+enter", |editor, _| {
            if let Some(text) = editor.text_api() {
                text.insert("\\N".into());
            }
        });
        macro_rules! with_text {
            ($run:expr) => {
                |editor, _| {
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
        bind("tab", |editor, _| editor.focus(Place::Grid));
        bind("escape", |editor, _| editor.focus(Place::Grid));
    });

    // A line is typed into from its end.
    effect(move || {
        editor.active();
        editor.opened.get();
        if let Some(text) = editor.text_api() {
            spawn(async move {
                next_frame().await;
                text.run(EditorCommand::MoveDocumentEnd);
            });
        }
    });

    let part = |style: StyleRefinement| Style::from(style).into();
    let mut styles = EditorStyles::default();
    styles.caret = Some(part(StyleRefinement::default().bg(TEXT).w(px(1.5))));
    styles.selection = Some(part(StyleRefinement::default().bg(TEXT_SELECTED)));
    styles.line = Some(part(StyleRefinement::default().text_color(TEXT)));
    view()
        .flex_1()
        .min_h(px(40.0))
        .m(px(3.0))
        .bg(PAPER)
        .border_1()
        .border_color(move || if focused.get() { ACCENT } else { FIELD_LINE })
        // Below its text the field itself does not take the press.
        .on_touch(move |touch: &TouchEvent| {
            if touch.phase == TouchPhase::Start && !focused.get_untracked() {
                editor.focus(Place::Text);
            }
        })
        .child(
            nsh_base::editor()
                .component_ref(&editor.text_box)
                .value(move || Some(SharedString::from(shown.get().unwrap_or_default())))
                .on_change(move |text: &SharedString| {
                    // A line of the script is one line of the file.
                    editor.type_text(&text.replace("\r\n", "\\N").replace(['\n', '\r'], "\\N"));
                })
                .decorations(move || decorations(&shown.get().unwrap_or_default()))
                .on_focus(move || {
                    focused.set(true);
                    editor.last_place.set(Place::Text);
                })
                .on_blur(move || focused.set(false))
                .styles(styles)
                .accessibility_label(|| Some(SharedString::from(t!("edit.text"))))
                .font_family(fonts::interface())
                .font_size(px(14.0))
                .line_height(px(22.0))
                .soft_wrap(true)
                .line_numbers(false)
                .folding(false)
                .highlighting(false)
                .auto_close(false)
                .auto_indent(false)
                .active_line(false)
                .indent_guides(false)
                .scroll_beyond_last_line(EditorScrollBeyond::Rows(0))
                .flex_1(),
        )
}

pub fn edit_box(editor: Editor, settings: Settings) -> impl IntoElement {
    let bar = || view().h(px(26.0)).flex_none().flex_row().items_center().gap(px(3.0)).px(px(3.0));
    let comment = active(editor, |_, line| line.comment);
    let style = active(editor, |_, line| line.style.to_string());
    let longest = active(editor, |_, line| tags::longest_row(&line.text, tags::Ignore::ALL));
    let format = |icon: Icon, label: fn() -> String, tag: &'static str| {
        icon_button(move || icon, label, || true, move || wrap(editor, tag))
    };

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
                    move |on| editor.change_lines(|line| line.comment = on),
                ))
                .child(choice(
                    move || editor.styles.with(|s| s.iter().map(|s| (s.to_string(), s.to_string())).collect()),
                    move || style.get().unwrap_or_default(),
                    || t!("grid.style"),
                    px(170.0),
                    move |style| editor.change_lines(|line| line.style = style.into()),
                ))
                .child(name_field(editor, || t!("grid.actor"), |l| l.actor.to_string(), |l, t| l.actor = t.into()))
                .child(name_field(editor, || t!("grid.effect"), |l| l.effect.to_string(), |l, t| l.effect = t.into()))
                .child(
                    text(move || longest.get().unwrap_or(0).to_string())
                        .tooltip(hint(|| t!("edit.longest")))
                        .w(px(28.0))
                        .text_right()
                        .text_size(SMALL)
                        .text_color(TEXT),
                ),
        )
        .child(
            bar()
                .child(number_field(editor, || t!("grid.layer"), 40.0, |l| l.layer, |l, v| l.layer = v.max(0)))
                .child(time_field(
                    editor,
                    || t!("grid.start"),
                    |s| s.start,
                    |s, ms| Span { start: ms, end: s.end.max(ms) },
                ))
                .child(time_field(
                    editor,
                    || t!("grid.end"),
                    |s| s.end,
                    |s, ms| Span { start: s.start.min(ms), end: ms },
                ))
                .child(time_field(
                    editor,
                    || t!("edit.duration"),
                    Span::duration,
                    |s, ms| Span { end: s.start + ms, ..s },
                ))
                .child(number_field(editor, || t!("edit.margin_left"), 36.0, |l| l.margins[0], |l, v| l.margins[0] = v))
                .child(number_field(
                    editor,
                    || t!("edit.margin_right"),
                    36.0,
                    |l| l.margins[1],
                    |l, v| l.margins[1] = v,
                ))
                .child(number_field(
                    editor,
                    || t!("edit.margin_vertical"),
                    36.0,
                    |l| l.margins[2],
                    |l, v| l.margins[2] = v,
                ))
                .child(divider())
                .child(format(Icon::Bold, || t!("edit.bold"), "b"))
                .child(format(Icon::Italic, || t!("edit.italic"), "i"))
                .child(format(Icon::Underline, || t!("edit.underline"), "u"))
                .child(format(Icon::Strike, || t!("edit.strike"), "s"))
                .child(divider())
                .child(icon_button(
                    || Icon::Check,
                    || t!("edit.commit"),
                    || true,
                    move || editor.commit(settings.next_on_commit.get_untracked()),
                )),
        )
        .child(text_box(editor, settings))
}

#[cfg(test)]
mod tests {
    use super::{before_one, tags, to_bytes};

    #[test]
    fn backspace_takes_thai_apart() {
        let left = |text: &'static str| &text[..before_one(text)];
        assert_eq!(["ผู้", "น้ำ", "กา", "ก "].map(left), ["ผู", "น้", "ก", "ก"]);
        assert_eq!(["", "e\u{301}", "a😀"].map(left), ["", "", "a"]);
    }

    #[test]
    fn places_are_counted_in_both_ways() {
        let text = "ก😀b";
        assert_eq!([0, 1, 3, 4, 9].map(|units| to_bytes(text, units)), [0, 3, 7, 8, 8]);
    }

    #[test]
    fn finds_tags_in_utf16_units() {
        assert_eq!(tags(r"{\i1}ที่{\i0}"), [(0, 5), (8, 13)]);
        assert_eq!(tags("😀{a}"), [(2, 5)]);
        assert_eq!(tags("a} {b"), []);
    }
}
