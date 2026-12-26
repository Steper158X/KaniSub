//! The page of the settings with every command and its keys.

use std::{cell::Cell, collections::HashMap, rc::Rc, time::Duration};

use nsh_core::{AccessibilityValue, TouchEvent, TouchPhase, prelude::*};

use crate::{
    command::Command,
    dialogs::label,
    editor::Editor,
    hotkeys::{Hotkey, Refused, Stroke, Where, recorder, refused},
    icons::{Icon, icon},
    platform::{files, work},
    theme::*,
    widgets::{choice, icon_button, small_button},
};

const ROW: Points = px(22.0);

#[derive(Debug, Clone, PartialEq)]
enum Item {
    Head(Where),
    One(Hotkey),
}

/// What a text of the interface is in every language, itself first.
fn in_every_language(said: &str) -> String {
    thread_local! {
        /// The texts of each, by all of their versions.
        static KNOWN: HashMap<String, String> = {
            let read = |json| serde_json::from_str::<HashMap<String, String>>(json).unwrap_or_default();
            let each: Vec<_> = crate::LOCALES.iter().map(|(_, json)| read(json)).collect();
            let keys = each.iter().flat_map(HashMap::keys).collect::<std::collections::BTreeSet<_>>();
            let mut known = HashMap::<String, String>::new();
            for key in keys {
                let versions: Vec<_> = each.iter().filter_map(|texts| texts.get(key).cloned()).collect();
                let all = versions.join("\n");
                for version in versions {
                    let of = known.entry(version).or_default();
                    of.push('\n');
                    of.push_str(&all);
                }
            }
            known
        };
    }
    KNOWN.with(|known| format!("{said}{}", known.get(said).map_or("", String::as_str)))
}

/// Whether all of `words` are in the name of the command or in its key.
fn is_about(one: &Hotkey, words: &[String]) -> bool {
    let key = one.stroke.as_ref().map(Stroke::label).unwrap_or_default();
    let group = one.command.group().map(|group| in_every_language(&group)).unwrap_or_default();
    let said = format!("{group}\n{}\n{key}", in_every_language(&one.command.label())).to_lowercase();
    words.iter().all(|word| said.contains(word))
}

/// Whether a command is found by `words`.
pub fn knows(editor: Editor, words: &[String]) -> bool {
    editor.keys.table().all.iter().any(|one| is_about(one, words))
}

/// What there is to say of a key before it is given: whether it is a warning.
type Note = (bool, String);

pub fn hotkey_list(editor: Editor, words: Vec<String>) -> View {
    let keys = editor.keys;
    // Only what has this key, if one was pressed to look for it.
    let wanted = signal(None::<Stroke>);
    let items = computed(move || {
        let table = keys.table();
        let mut items = Vec::new();
        for (place, _) in Where::ALL {
            let here = table.all.iter().filter(|one| one.place == place && is_about(one, &words));
            let here = here.filter(|one| wanted.with(|wanted| wanted.is_none() || *wanted == one.stroke));
            let mut here = here.cloned().map(Item::One).peekable();
            if here.peek().is_some() {
                items.push(Item::Head(place));
                items.extend(here);
            }
        }
        items
    });
    let chosen = signal(None::<Hotkey>);
    // What it would become.
    let fresh = signal(None::<Stroke>);
    let place = signal(Where::Everywhere);
    let done = signal(String::new());
    let choose = move |one: Option<Hotkey>| {
        batch(|| {
            fresh.set(None);
            place.set(one.as_ref().map_or(Where::Everywhere, |one| one.place));
            chosen.set(one);
        });
    };
    let at = computed(move || {
        let chosen = chosen.get()?;
        items.with(|items| items.iter().position(|item| matches!(item, Item::One(one) if *one == chosen)))
    });
    let go = move |to: usize, down: bool| {
        items.with_untracked(|items| {
            let is_one = |at: &usize| matches!(items[*at], Item::One(_));
            let to = to.min(items.len().saturating_sub(1));
            let found = if down {
                (to..items.len()).find(is_one).or_else(|| (0..to).rev().find(is_one))
            } else {
                (0..=to).rev().find(|at| *at < items.len() && is_one(at)).or_else(|| (to..items.len()).find(is_one))
            };
            if let Some(Item::One(one)) = found.map(|at| &items[at]) {
                done.set(String::new());
                choose(Some(one.clone()));
            }
        });
    };

    let (list_ref, view_ref, record_ref) = (element_ref(), element_ref(), element_ref());
    let seen = Rc::new(Cell::new((px(0.0), px(0.0))));
    let (laid_out, scrolled, page) = (seen.clone(), seen.clone(), seen.clone());
    effect(move || {
        let Some(row) = at.get() else { return };
        let (offset, size) = seen.get();
        // With the name of the place above the first.
        let top = ROW * row as f32;
        if top - ROW < offset {
            list_ref.scroll_to_offset((top - ROW).max(px(0.0)), false);
        } else if size > px(0.0) && top + ROW > offset + size {
            list_ref.scroll_to_offset(top + ROW - size, false);
        }
    });
    let count = computed(move || items.with(Vec::len));
    let rows = list(count, move |at| {
        let item = computed(move || items.with(|items| items.get(at.index()).cloned()));
        dynamic(move || match item.get() {
            None => view(),
            Some(Item::Head(place)) => view()
                .h(ROW)
                .justify_center()
                .px(px(8.0))
                .bg(WINDOW)
                .child(label(move || place.label()).font_weight(FontWeight::BOLD)),
            Some(Item::One(one)) => {
                let is_chosen = {
                    let one = one.clone();
                    move || chosen.with(|chosen| chosen.as_ref() == Some(&one))
                };
                let (command, stroke) = (one.command, one.stroke.clone());
                view()
                    .h(ROW)
                    .flex_row()
                    .items_center()
                    .gap(px(8.0))
                    .px(px(8.0))
                    .text_color(TEXT)
                    .bg(move || if is_chosen() { ROW_SELECTED } else { PAPER })
                    .on_touch(move |touch: &TouchEvent| {
                        if touch.phase == TouchPhase::Start {
                            view_ref.focus();
                            done.set(String::new());
                            choose(Some(one.clone()));
                        }
                    })
                    .child(icon(command.icon()))
                    .child(text(move || command.full_name()).text_size(SMALL).truncate().flex_1())
                    .child(
                        text(move || stroke.as_ref().map(Stroke::label).unwrap_or_default())
                            .text_size(SMALL)
                            .flex_none(),
                    )
            }
        })
    })
    .element_ref(&list_ref)
    .estimated_item_size(ROW)
    .on_layout(move |bounds: &Bounds<Points>| laid_out.set((laid_out.get().0, bounds.size.height)))
    .on_scroll(move |event: &ScrollEvent| scrolled.set((event.offset.y, event.size.height)))
    .flex_1();

    // To the list. A button that has nothing more to do loses the keyboard
    // after it was pressed.
    let back = move || {
        view_ref.focus();
        spawn(async move {
            timer(Duration::from_millis(1)).await;
            view_ref.focus();
        });
    };
    // Its first row, one without a key too.
    let own = move |command: Command| {
        items.with_untracked(|items| {
            let of = |item: &Item| match item {
                Item::One(one) if one.command == command => Some(one.clone()),
                _ => None,
            };
            items.iter().find_map(of)
        })
    };
    let remove = move || {
        let Some(Hotkey { command, place, stroke: Some(stroke) }) = chosen.get_untracked() else { return };
        let row = untracked(|| at.get()).unwrap_or(0);
        keys.take(command, place, &stroke);
        // It stays with the command, so that this can be taken back.
        match own(command) {
            Some(one) => choose(Some(one)),
            None => go(row, true),
        }
        back();
    };

    let moves = ["up", "down", "pageup", "pagedown", "home", "end", "enter", "delete"];
    let moves = moves.iter().filter_map(|key| nsh_core::keymap::Keystroke::parse(key, os()).ok());
    let spoken = move || {
        let chosen = chosen.get().or_else(|| {
            items.with(|items| {
                items.iter().find_map(|item| if let Item::One(one) = item { Some(one.clone()) } else { None })
            })
        });
        chosen.map_or_else(String::new, |one| {
            let key = one.stroke.map_or_else(|| t!("keys.none"), |stroke| stroke.label());
            format!("{}, {key}, {}", one.command.full_name(), one.place.label())
        })
    };
    let table = view()
        .element_ref(&view_ref)
        .focusable(true)
        .label(|| t!("preferences.keys"))
        .accessibility_value(move || AccessibilityValue {
            text: Some(spoken().into()),
            ..AccessibilityValue::default()
        })
        .on_focus(move || {
            if at.get_untracked().is_none() {
                go(0, true);
            }
        })
        .capture_keys(KeyCapture::keys(moves))
        .on_key_down(move |event: &KeyEvent| {
            let now = at.get_untracked();
            let rows = (page.get().1 / ROW).floor().max(2.0) as usize - 1;
            match (event.key.as_str(), now) {
                ("Home", _) | ("ArrowDown" | "PageDown", None) => go(0, true),
                ("End", _) => go(usize::MAX, false),
                ("ArrowDown", Some(at)) => go(at + 1, true),
                ("ArrowUp", Some(at)) => go(at.saturating_sub(1), false),
                ("PageDown", Some(at)) => go(at + rows, true),
                ("PageUp", Some(at)) => go(at.saturating_sub(rows), false),
                ("Enter", Some(_)) => record_ref.focus(),
                ("Delete", Some(_)) => remove(),
                _ => {}
            }
        })
        .flex_1()
        .min_h(px(60.0))
        .mx(px(14.0))
        .border_1()
        .border_color(FIELD_LINE)
        .focus(|s| s.border_color(ACCENT))
        .bg(PAPER)
        .child(rows);

    // What the buttons would do.
    let next = computed(move || fresh.get().or_else(|| chosen.get()?.stroke));
    let is_new = computed(move || {
        let was = chosen.with(|one| one.as_ref().and_then(|one| Some((one.place, one.stroke.clone()?))));
        next.get().is_some_and(|next| was != Some((place.get(), next)))
    });
    let can_give = computed(move || {
        let (Some(one), Some(stroke)) = (chosen.get(), next.get()) else { return false };
        let is_own = keys.table().holder(&stroke, place.get()) == Some(one.command);
        is_new.get() && !is_own && refused(&stroke, place.get()).is_none()
    });
    let give = move |instead: bool| {
        let (Some(one), Some(stroke)) = untracked(|| (chosen.get(), next.get())) else { return };
        let to = place.get_untracked();
        let old = one.stroke.map(|old| (one.place, old)).filter(|_| instead);
        keys.give(one.command, to, &stroke, old.as_ref());
        choose(Some(Hotkey { command: one.command, place: to, stroke: Some(stroke) }));
        back();
    };
    let notes = move || -> Vec<Note> {
        let Some(one) = chosen.get() else { return vec![(false, t!("keys.choose"))] };
        let (table, to) = (keys.table(), place.get());
        let mut notes = Vec::new();
        if let Some(stroke) = next.get() {
            let key = stroke.label();
            let holder = table.holder(&stroke, to);
            match (refused(&stroke, to), holder) {
                (Some(Refused::Types), _) => notes.push((true, t!("keys.types", key = key))),
                (Some(Refused::TooPlain), _) => notes.push((true, t!("keys.too_plain"))),
                (None, Some(other)) if other != one.command => {
                    notes.push((true, t!("keys.taken", key = key, command = other.full_name())));
                }
                (None, Some(_)) if is_new.get() => notes.push((false, t!("keys.same", key = key))),
                _ => {}
            }
            if let Some((at, other)) = table.hidden_by(&stroke, to, one.command) {
                notes.push((false, t!("keys.hidden", place = at.label(), command = other.full_name())));
            } else if to == Where::Everywhere && stroke.is_panels() {
                notes.push((false, t!("keys.own")));
            }
        }
        if !is_new.get() {
            for (stroke, other) in keys.losers(one.command).into_iter().take(1) {
                notes.push((false, t!("keys.back_from", key = stroke.label(), command = other.full_name())));
            }
        }
        if notes.is_empty() {
            let done = done.get();
            notes.push((false, if done.is_empty() { t!("keys.hint") } else { done }));
        }
        notes
    };
    let places = move || {
        let has_system = !cfg!(target_arch = "wasm32") && nsh_core::element::is_desktop();
        let each = Where::ALL.into_iter().filter(|(place, _)| has_system || *place != Where::System);
        each.map(|(place, name)| (name.to_owned(), place.label())).collect()
    };
    let has_chosen = computed(move || chosen.with(Option::is_some));
    let bar = || view().flex_row().flex_wrap().items_center().gap(px(6.0));
    let edit = view()
        .flex_none()
        .px(px(14.0))
        .py(px(8.0))
        .gap(px(6.0))
        .child(
            bar()
                .child(
                    recorder(
                        editor,
                        record_ref,
                        move || next.get(),
                        || t!("keys.press"),
                        || t!("keys.press"),
                        move |stroke| {
                            done.set(String::new());
                            fresh.set(Some(stroke));
                        },
                        move || {
                            fresh.set(None);
                            view_ref.focus();
                        },
                    )
                    .w(px(150.0)),
                )
                .child(choice(
                    places,
                    move || place.get().to_string(),
                    || t!("keys.place"),
                    px(170.0),
                    move |to| {
                        if let Ok(to) = to.parse() {
                            place.set(to);
                        }
                    },
                ))
                .child(small_button(
                    || t!("keys.change"),
                    move || can_give.get() && chosen.with(|one| one.as_ref().is_some_and(|one| one.stroke.is_some())),
                    move || give(true),
                ))
                .child(small_button(|| t!("keys.add"), move || can_give.get(), move || give(false)))
                .child(small_button(
                    || t!("keys.remove"),
                    move || chosen.with(|one| one.as_ref().is_some_and(|one| one.stroke.is_some())),
                    remove,
                ))
                .child(icon_button(
                    || Icon::Undo,
                    || t!("preferences.reset"),
                    move || chosen.with(|one| one.as_ref().is_some_and(|one| !keys.is_first(one.command))),
                    move || {
                        let Some(one) = chosen.get_untracked() else { return };
                        keys.reset(one.command);
                        choose(own(one.command));
                        back();
                    },
                )),
        )
        .child(view().min_h(px(32.0)).gap(px(2.0)).child(dynamic(move || {
            let mut lines = view().gap(px(2.0));
            for (warns, note) in notes() {
                let words = label(note).flex_1().min_w(px(0.0));
                lines = lines.child(if warns {
                    let sign = view().text_color(ERROR).child(icon(Icon::Warning));
                    view().flex_row().gap(px(6.0)).child(sign).child(words.text_color(ERROR))
                } else {
                    view().flex_row().child(words.text_color(if has_chosen.get() { TEXT } else { FAINT }))
                });
            }
            lines
        })));

    let copy = move || {
        work::start(async move {
            let theirs = match files::aegisubs_hotkeys().await {
                Ok(Some(bytes)) => keys.copy(&String::from_utf8_lossy(&bytes[..])),
                Ok(None) => return,
                Err(_) => None,
            };
            choose(None);
            done.set(theirs.map_or_else(|| t!("keys.not_aegisubs"), |count| t!("keys.copied", count = count)));
        });
    };
    let mut head = bar()
        .flex_none()
        .px(px(14.0))
        .py(px(8.0))
        .child(label(|| t!("keys.find")))
        .child(
            recorder(
                editor,
                element_ref(),
                move || wanted.get(),
                || t!("keys.find"),
                || t!("keys.press"),
                move |stroke| wanted.set(Some(stroke)),
                move || view_ref.focus(),
            )
            .w(px(150.0)),
        )
        .child(icon_button(
            || Icon::Close,
            || t!("keys.show_all"),
            move || wanted.with(Option::is_some),
            move || {
                wanted.set(None);
            },
        ))
        .child(view().flex_1());
    if !cfg!(target_arch = "wasm32") {
        head = head.child(small_button(|| t!("keys.copy"), || true, copy));
    }
    // Enter is for what has the keyboard in here, not for the dialog.
    let all = element_ref();
    all.on_focus_in(move || editor.keeps_enter.set(true));
    all.on_focus_out(move || editor.keeps_enter.set(false));
    view().element_ref(&all).flex_1().min_h(px(0.0)).child(head).child(table).child(edit)
}
