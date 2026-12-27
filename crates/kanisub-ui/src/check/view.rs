//! The list of what is still wrong, with what is looked for above it.

use std::{cell::Cell, rc::Rc};

use kanisub_core::check::{Gap, Kind, What};
use nsh_core::{
    AccessibilityRole, AccessibilityValue, TouchEvent, TouchPhase,
    keymap::{Keystroke, When},
    prelude::*,
};

use super::{At, Checking, Checks, One, Report, full, name};
use crate::{
    command::Command,
    editor::{Editor, Place},
    fields::number,
    grid::without_tags,
    icons::{Icon, icon},
    settings::{Kept, limits},
    theme::*,
    tool::{Dock, Panel},
    widgets::{field, hint, icon_button, live_field, tick},
};

const ROW: Points = px(22.0);
const WIDTH: f32 = 384.0;

/// Milliseconds as seconds.
fn seconds(ms: i32) -> String {
    format!("{:.2}", f64::from(ms) / 1000.0)
}

/// How much of it, or what exactly. Nothing where the kind says it all.
pub fn describe(what: &What) -> String {
    match what {
        What::Backwards(0) => t!("check.no_time"),
        What::Backwards(_) => t!("check.backwards"),
        What::NoStyle(name) => t!("check.no_style", name = name),
        What::OpenBrace => t!("check.open_brace"),
        What::Overlap { by, with } => t!("check.overlap_by", time = seconds(*by), row = with + 1),
        What::Empty => t!("check.empty"),
        What::Same => t!("check.same"),
        What::Proposal(_) => t!("check.proposal"),
        What::Glossary(words) => {
            words.iter().map(|(word, translation)| format!("{word} → {translation}")).collect::<Vec<_>>().join(", ")
        }
        What::Wide => String::new(),
        What::Rows(count) => t!("check.rows_of", count = count),
        What::Fast(cps) => t!("check.cps_of", count = cps),
        What::Short(ms) => t!("check.seconds", time = seconds(*ms)),
    }
}

/// Why a kind was not looked for, or not everywhere.
fn reason(editor: Editor, kind: Kind, gap: Gap) -> String {
    match gap {
        Gap::Off => t!("check.off"),
        Gap::NoOriginal if kind == Kind::Untranslated => t!("check.only_empty"),
        Gap::NoOriginal => t!("check.no_original"),
        Gap::NoGlossary => t!("check.no_glossary"),
        Gap::NoMeasure if editor.wide.is_missing() => t!("check.no_libass"),
        Gap::NoMeasure => t!("check.no_picture"),
        Gap::Measuring(count) => t!("check.measuring", count = count),
    }
}

#[derive(Debug, Clone, PartialEq)]
enum Item {
    /// With how many are below it.
    Head(Kind, usize),
    One(One),
}

/// Those of each kind under its name.
fn items(report: &Report, shows_fine: bool) -> Vec<Item> {
    let mut of: [Vec<&One>; Kind::ALL.len()] = Default::default();
    for one in report.all.iter().filter(|one| shows_fine || !one.is_fine) {
        of[one.found.what.kind() as usize].push(one);
    }
    let mut items = Vec::new();
    for (kind, all) in Kind::ALL.into_iter().zip(of) {
        if !all.is_empty() {
            items.push(Item::Head(kind, report.counts[kind as usize]));
            items.extend(all.into_iter().cloned().map(Item::One));
        }
    }
    items
}

fn small(content: impl IntoReactive<SharedString>) -> Text {
    text(content).text_size(SMALL).text_color(TEXT)
}

/// What may be set about a kind: whether it is less than that or more, the
/// value, and what it counts.
fn limit(editor: Editor, kind: Kind) -> Option<AnyElement> {
    fn of<T>(value: Kept<T>, key: &'static str, kind: Kind) -> Input
    where
        T: Copy + PartialEq + std::fmt::Display + std::str::FromStr + TryFrom<i32> + 'static,
    {
        let (least, most) = limits(key).unwrap_or((0, i64::from(i32::MAX)));
        let take = move |text: &str| {
            let new = number(text).map(|new| i64::from(new).clamp(least, most) as i32);
            if let Some(Ok(new)) = new.map(T::try_from) {
                value.set(new);
            }
        };
        live_field(move || value.get().to_string(), move || t!("check.limit", kind = name(kind)), take, || {}, || {})
    }
    let Checking { overlap, rows, short, .. } = editor.check;
    let (input, unit): (Input, fn() -> String) = match kind {
        Kind::Overlap => (of(overlap, "check_overlap", kind), || t!("check.ms")),
        Kind::Rows => (of(rows, "check_rows", kind), || t!("check.unit_rows")),
        Kind::Fast => (of(editor.settings.cps_warning, "cps_warning", kind), || t!("grid.cps")),
        Kind::Short => (of(short, "check_short", kind), || t!("check.ms")),
        _ => return None,
    };
    let side = move || if kind == Kind::Short { t!("check.under") } else { t!("check.over") };
    let all = view()
        .flex_row()
        .items_center()
        .gap(px(5.0))
        .child(small(side).text_color(FAINT))
        .child(field().w(px(46.0)).child(input))
        .child(small(unit).text_color(FAINT).w(px(30.0)));
    Some(all.into_element())
}

/// A kind: whether it is looked for, its limit, and how many there are. A press
/// on the number goes to them.
fn kind_row(editor: Editor, kind: Kind, jump: impl Fn(Kind) + 'static) -> impl IntoElement {
    let check = editor.check;
    let is_wanted = move || check.is_wanted(editor, kind);
    let count =
        computed(move || check.report.with(|report| report.as_ref().map(|report| report.counts[kind as usize])));
    let gap = computed(move || check.report.with(|report| report.as_ref()?.gap(kind)).filter(|gap| *gap != Gap::Off));
    let shown = move || match count.get() {
        Some(count) if is_wanted() => count.to_string(),
        _ => "–".to_owned(),
    };
    let is_any = move || is_wanted() && count.get().is_some_and(|count| count > 0);
    let number = view()
        .w(px(44.0))
        .h_full()
        .flex_none()
        .justify_center()
        .px(px(4.0))
        .rounded(px(3.0))
        .hover(move |s| if untracked(is_any) { s.bg(HOVER) } else { s })
        .on_press(move |_: &()| jump(kind))
        .role(AccessibilityRole::Button)
        .label(move || t!("check.count_of", kind = name(kind), count = shown()))
        .child(
            small(shown)
                .text_right()
                .text_color(move || if is_any() { TEXT } else { FAINT })
                .style_when(is_any, |s| s.font_weight(FontWeight::BOLD)),
        );
    let line = view()
        .h(px(24.0))
        .flex_none()
        .flex_row()
        .items_center()
        .gap(px(4.0))
        .child(view().flex_1().min_w(px(0.0)).child(tick(
            move || name(kind),
            is_wanted,
            move |on| check.want(editor, kind, on),
        )))
        .children(limit(editor, kind))
        .child(number);
    view().flex_none().child(line).child(when(
        move || gap.with(Option::is_some),
        move || {
            let said = move || gap.get().map(|gap| reason(editor, kind, gap)).unwrap_or_default();
            small(said).text_color(FAINT).pl(px(19.0)).pb(px(3.0))
        },
    ))
}

/// What stands there while the list is empty.
fn nothing(editor: Editor) -> impl IntoElement {
    dynamic(move || {
        let page = view().p(px(12.0)).gap(px(6.0));
        let Some(report) = editor.check.report.get() else {
            return page.child(small(|| t!("check.busy")).text_color(FAINT));
        };
        let is_none_wanted = Kind::ALL.into_iter().all(|kind| report.gap(kind) == Some(Gap::Off));
        let said = move || if is_none_wanted { t!("check.all_off") } else { t!("check.nothing") };
        let mut page = page.child(text(said).text_size(px(13.0)).text_color(TEXT).font_weight(FontWeight::BOLD));
        if report.gaps.is_empty() || is_none_wanted {
            return page;
        }
        page = page.child(small(|| t!("check.not_looked")).text_color(FAINT).mt(px(6.0)));
        for (kind, gap) in report.gaps.iter().copied() {
            page = page.child(small(move || format!("{}: {}", name(kind), reason(editor, kind, gap))));
        }
        page
    })
}

pub fn panel(editor: Editor) -> AnyElement {
    let check = editor.check;
    check.follow(editor);
    let items = computed(move || {
        let shows_fine = check.shows_fine.get();
        Rc::new(check.report.with(|report| report.as_ref().map(|report| items(report, shows_fine)).unwrap_or_default()))
    });
    let place =
        move |at: &At| items.with(|items| items.iter().position(|item| matches!(item, Item::One(one) if one.is(at))));
    let current = computed(move || check.at.get().and_then(|at| place(&at)));
    // Where it was before it went, to go on from there.
    let last = Rc::new(Cell::new(0_usize));

    let (list_ref, view_ref) = (element_ref(), element_ref());
    let seen = Rc::new(Cell::new((px(0.0), px(0.0))));
    let (laid_out, scrolled, page) = (seen.clone(), seen.clone(), seen.clone());
    // Into view, but not again for every report while the user looks elsewhere.
    let (followed, now_at) = (Cell::new(None), last.clone());
    effect(move || {
        let (at, row) = (check.at.get(), current.get());
        let Some(row) = row else { return };
        now_at.set(row);
        if followed.replace(at) == at {
            return;
        }
        let (offset, size) = seen.get();
        // With the name of the kind above the first.
        let top = ROW * row as f32;
        if top - ROW < offset {
            list_ref.scroll_to_offset((top - ROW).max(px(0.0)), false);
        } else if size > px(0.0) && top + ROW > offset + size {
            list_ref.scroll_to_offset(top + ROW - size, false);
        }
    });

    let find = move |to: usize, down: bool| {
        items.with_untracked(|items| {
            let one = |at: usize| if let Some(Item::One(one)) = items.get(at) { Some(one.clone()) } else { None };
            let to = to.min(items.len().saturating_sub(1));
            let (after, before) = (|| (to..items.len()).find_map(one), || (0..=to).rev().find_map(one));
            if down { after().or_else(before) } else { before().or_else(after) }
        })
    };
    let choose = move |one: Option<One>| {
        if let Some(one) = one {
            check.at.set(Some(one.at()));
        }
    };
    let chosen = move || {
        let at = untracked(|| current.get())?;
        items.with_untracked(|items| if let Item::One(one) = &items[at] { Some(one.clone()) } else { None })
    };
    // Marked, it goes from the list: the one after it takes its place.
    let settle = move |one: &One| {
        if !check.shows_fine.get_untracked()
            && check.at.get_untracked().is_some_and(|at| one.is(&at))
            && let Some(row) = untracked(|| current.get())
        {
            let other = find(row + 1, true).filter(|other| !other.is(&one.at()));
            choose(other.or_else(|| find(row.saturating_sub(1), false)));
        }
        editor.mark_fine(one, !one.is_fine);
    };
    let go = move |one: &One| {
        let row = editor.selection.with_untracked(kanisub_core::Selection::active);
        let is_there = editor.with_document_now(|document| document.name(row)) == Some(one.name);
        // Once more: to change it.
        if is_there && check.at.get_untracked().is_some_and(|at| one.is(&at)) {
            return editor.focus(Place::Text);
        }
        editor.go_to_finding(one);
    };

    let count = computed(move || items.with(|items| items.len()));
    let rows = list(count, move |at| {
        let item = computed(move || items.with(|items| items.get(at.index()).cloned()));
        dynamic(move || match item.get() {
            None => view(),
            Some(Item::Head(kind, count)) => view()
                .h(ROW)
                .flex_row()
                .items_center()
                .gap(px(6.0))
                .px(px(8.0))
                .bg(WINDOW)
                .child(small(move || name(kind)).font_weight(FontWeight::BOLD))
                .child(small(count.to_string()).text_color(FAINT)),
            Some(Item::One(one)) => finding(editor, one, view_ref, settle),
        })
    })
    .element_ref(&list_ref)
    .estimated_item_size(ROW)
    .on_layout(move |bounds: &Bounds<Points>| laid_out.set((laid_out.get().0, bounds.size.height)))
    .on_scroll(move |event: &ScrollEvent| scrolled.set((event.offset.y, event.size.height)))
    .flex_1();

    // Elsewhere this key is about lines, everywhere in the window: here it has
    // to come before that.
    let has_keys = signal(false);
    effect(move || {
        if !has_keys.get() || editor.modal.with(Option::is_some) {
            return;
        }
        on_key_with(
            "delete",
            KeyOptions { when: When::Always, over_focused: true.into(), ..KeyOptions::default() },
            move |_| {
                if let Some(one) = chosen() {
                    settle(&one);
                }
            },
        );
    });
    let moves = ["up", "down", "pageup", "pagedown", "home", "end", "enter"];
    let moves = moves.iter().filter_map(|key| Keystroke::parse(key, os()).ok());
    let spoken = move || {
        let one = current.get().and_then(|at| {
            items.with(|items| if let Some(Item::One(one)) = items.get(at) { Some(one.clone()) } else { None })
        });
        match one {
            Some(one) => format!("{}, {}", one.found.row + 1, full(&one.found.what)),
            None if count.get() == 0 => t!("check.nothing"),
            None => String::new(),
        }
    };
    let table = view()
        .element_ref(&view_ref)
        .focusable(true)
        .label(|| t!("check.list"))
        .on_focus(move || {
            has_keys.set(true);
            editor.tools.back.set(Some(view_ref));
        })
        .on_blur(move || has_keys.set(false))
        .accessibility_value(move || AccessibilityValue {
            text: Some(spoken().into()),
            ..AccessibilityValue::default()
        })
        .capture_keys(KeyCapture::keys(moves))
        .on_key_down(move |event: &KeyEvent| {
            let (now, last) = (untracked(|| current.get()), last.get());
            let rows = (page.get().1 / ROW).floor().max(2.0) as usize - 1;
            match event.key.as_str() {
                "Home" => choose(find(0, true)),
                "End" => choose(find(usize::MAX, false)),
                // What was there is gone: the one in its place.
                "ArrowDown" => choose(find(now.map_or(last, |now| now + 1), true)),
                "ArrowUp" => choose(find(now.unwrap_or(last).saturating_sub(1), false)),
                "PageDown" => choose(find(now.unwrap_or(last) + rows, true)),
                "PageUp" => choose(find(now.unwrap_or(last).saturating_sub(rows), false)),
                "Enter" => {
                    if let Some(one) = chosen().or_else(|| find(last, true)) {
                        go(&one);
                    }
                }
                _ => {}
            }
        })
        .flex_1()
        .min_h(px(120.0))
        .border_1()
        .border_color(FIELD_LINE)
        .focus(|s| s.border_color(ACCENT))
        .bg(PAPER)
        .child(when(move || count.get() == 0, move || nothing(editor)))
        .child(rows);

    let jump = move |kind: Kind| {
        let head = items
            .with_untracked(|items| items.iter().position(|item| matches!(item, Item::Head(of, _) if *of == kind)));
        if let Some(head) = head {
            list_ref.scroll_to_offset(ROW * head as f32, false);
            choose(find(head, true));
            view_ref.focus();
        }
    };
    let mut kinds = view().pr(px(2.0));
    for kind in Kind::ALL {
        kinds = kinds.child(kind_row(editor, kind, jump));
    }
    let (total, lines, fine) = (
        computed(move || check.report.with(|report| report.as_ref().map_or(0, |report| report.count()))),
        computed(move || check.report.with(|report| report.as_ref().map_or(0, |report| report.lines))),
        computed(move || check.report.with(|report| report.as_ref().map_or(0, |report| report.fine))),
    );
    let contents = view()
        .flex_1()
        .min_h(px(0.0))
        .gap(px(6.0))
        .child(scroll().flex_shrink(1.0).flex_grow(0.0).child(kinds))
        .child(small(move || t!("check.found", count = total.get(), lines = lines.get())).flex_none())
        .child(table)
        .child(when(
            move || fine.get() > 0,
            move || {
                view().flex_none().child(tick(
                    move || t!("check.show_fine", count = fine.get()),
                    move || check.shows_fine.get(),
                    move |on| check.shows_fine.set(on),
                ))
            },
        ));
    let step = |what: Checks| {
        let command = Command::Check(what);
        icon_button(
            move || command.icon(),
            move || command.hint(editor),
            move || total.get() > 0,
            move || command.run(editor),
        )
    };
    Panel {
        title: Box::new(|| t!("command.check")),
        dock: Dock::Right,
        width: WIDTH,
        more: Some(view().flex_row().child(step(Checks::Previous)).child(step(Checks::Next)).into_element()),
        contents: contents.into_element(),
        fills: true,
        first: Some(view_ref),
        enter: None,
        actions: Vec::new(),
    }
    .show(editor)
}

/// A finding: its line, what is wrong, and the text. A press goes there.
fn finding(editor: Editor, one: One, table: ElementRef, settle: impl Fn(&One) + 'static) -> View {
    let check = editor.check;
    let is_chosen = {
        let at = one.at();
        move || check.at.get() == Some(at)
    };
    let shown = check.report.with_untracked(|report| {
        let text = report.as_ref().and_then(|report| report.document.line(one.found.row).map(|line| line.text.clone()));
        // No more than there is room for.
        without_tags(text.as_deref().unwrap_or_default(), "").chars().take(120).collect::<String>()
    });
    let what = one.found.what.clone();
    let is_plain = describe(&what).is_empty();
    let is_fine = one.is_fine;
    let button = view()
        .size(px(20.0))
        .flex_none()
        .items_center()
        .justify_center()
        .rounded(px(3.0))
        .text_color(FAINT)
        .hover(|s| s.bg(HOVER).text_color(TEXT))
        .role(AccessibilityRole::Button)
        .label(move || if is_fine { t!("check.take_back") } else { t!("check.fine") })
        .tooltip(hint(move || if is_fine { t!("check.take_back") } else { t!("check.fine") }))
        .child(icon(if is_fine { Icon::Undo } else { Icon::Check }));
    let (row, marked) = (one.found.row + 1, one.clone());
    let button = button.on_press(move |_: &()| settle(&marked));
    let mut line = view()
        .flex_1()
        .min_w(px(0.0))
        .h_full()
        .flex_row()
        .items_center()
        .gap(px(8.0))
        .on_touch(move |touch: &TouchEvent| {
            if touch.phase == TouchPhase::Start {
                table.focus();
                editor.go_to_finding(&one);
            }
        })
        .child(small(row.to_string()).text_color(FAINT).text_right().w(px(42.0)).flex_none());
    if !is_plain {
        let figure = small(move || describe(&what)).truncate().whitespace_nowrap().max_w(px(210.0)).flex_none();
        line = line.child(if is_fine { figure.text_color(FAINT) } else { figure });
    }
    line = line.child(small(shown).text_color(FAINT).truncate().whitespace_nowrap().flex_1().min_w(px(0.0)));
    view()
        .h(ROW)
        .flex_row()
        .items_center()
        .pr(px(4.0))
        .bg(move || if is_chosen() { ROW_SELECTED } else { PAPER })
        .style_when(move || is_fine, |s| s.italic())
        .child(line)
        .child(button)
}
