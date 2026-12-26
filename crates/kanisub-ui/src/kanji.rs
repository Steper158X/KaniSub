//! The Kanji Timer: the times of the syllables of a romaji line go to the line
//! with its kanji. What is linked with what is shown in boxes, one line over
//! the other, and nothing is written before the dialog closes.

use std::collections::BTreeSet;

use kanisub_core::{Edit, kanji::Session};
use nsh_core::{RevealOptions, TouchEvent, keymap::When, prelude::*};

use crate::{
    dialogs::{label, shell_closing},
    editor::{Editor, Status},
    platform::fonts,
    settings::kept,
    theme::*,
    widgets::{choice, small_button, tick},
};

/// What the dialog has to say about the last thing it was asked.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Fault {
    NoStyles,
    SameStyle,
    /// Some of the source is not in a group.
    Left,
}

#[derive(Clone, Copy)]
struct Timer {
    editor: Editor,
    session: Signal<Session>,
    source: Signal<String>,
    destination: Signal<String>,
    fault: Signal<Option<Fault>>,
    is_started: Signal<bool>,
    lines: ElementRef,
    /// The keys are for the lines: they have the keyboard, and no list of
    /// styles was pressed since, which leaves the keyboard where it was.
    has_keys: Signal<bool>,
}

impl Timer {
    /// Does something to the lines; the keyboard goes back to them.
    fn act(self, change: impl FnOnce(&mut Session, &kanisub_core::Document)) {
        batch(|| {
            self.fault.set(None);
            let document = self.editor.document();
            self.session.update(|session| change(session, &document));
            self.has_keys.set(true);
        });
        self.lines.focus();
    }

    fn start(self) {
        let (source, destination) = (self.source.get_untracked(), self.destination.get_untracked());
        if source.is_empty() || destination.is_empty() {
            return self.fault.set(Some(Fault::NoStyles));
        }
        if source == destination {
            return self.fault.set(Some(Fault::SameStyle));
        }
        self.is_started.set(true);
        self.act(|session, document| session.start(document, &source, &destination));
    }

    fn accept(self) {
        let mut is_whole = false;
        self.act(|session, document| is_whole = session.accept(document));
        if !is_whole && untracked(|| self.has_lines()) {
            self.fault.set(Some(Fault::Left));
        }
    }

    /// Enter links, and accepts the line when nothing is left to link. What is
    /// left of the destination alone goes with the last syllable.
    fn enter(self) {
        let is_over = self.session.with_untracked(|session| {
            let matcher = &session.matcher;
            matcher.is_linked().0 && matcher.current().text.is_empty()
        });
        if is_over {
            return self.accept();
        }
        self.act(|session, _| _ = session.link());
    }

    fn has_lines(self) -> bool {
        self.session.with(|session| session.rows().is_some())
    }

    /// How many lines get other texts.
    fn count(self) -> usize {
        self.session.with(|session| session.accepted().iter().map(|(row, _)| *row).collect::<BTreeSet<_>>().len())
    }

    /// Writes all lines that were accepted, as one step to undo.
    fn close(self) {
        let editor = self.editor;
        let lines = self.session.with_untracked(Session::accepted);
        if !lines.is_empty() {
            let count = untracked(|| self.count());
            editor.seal();
            editor.edit(Edit::Lines, |document| {
                for (row, text) in lines {
                    document.update(row, |line| line.text = text);
                }
            });
            editor.seal();
            editor.status.set(Status::Replaced(count));
        }
        editor.modal.set(None);
    }

    fn follow_keys(self) {
        effect(move || {
            if !self.has_keys.get() || !self.is_started.get() {
                return;
            }
            let on = |key: &str, repeat: bool, act: Box<dyn Fn()>| {
                let options =
                    KeyOptions { when: When::Always, repeat, over_focused: true.into(), ..KeyOptions::default() };
                on_key_with(key, options, move |_| act());
            };
            // Up and down for the syllables above, left and right for the text.
            for (key, is_more) in [("up", true), ("down", false)] {
                on(key, true, Box::new(move || self.act(|s, _| _ = s.matcher.resize_source(is_more))));
            }
            for (key, is_more) in [("right", true), ("left", false)] {
                on(key, true, Box::new(move || self.act(|s, _| _ = s.matcher.resize_text(is_more))));
            }
            on("enter", false, Box::new(move || self.enter()));
            on("backspace", false, Box::new(move || self.act(|s, _| _ = s.matcher.unlink())));
        });
    }

    /// Where it is, or what was wrong.
    fn said(self) -> String {
        match self.fault.get() {
            Some(Fault::NoStyles) => return t!("kanji.no_styles"),
            Some(Fault::SameStyle) => return t!("kanji.same_style"),
            Some(Fault::Left) => return t!("kanji.left"),
            None => {}
        }
        match self.session.with(Session::rows) {
            Some((source, destination)) => t!("kanji.at", source = source + 1, destination = destination + 1),
            None if self.is_started.get() => t!("kanji.over"),
            None => t!("kanji.first"),
        }
    }
}

/// A piece of a line in its box.
fn piece(shown: &str, is_chosen: bool) -> View {
    let shown = shown.replace(' ', "\u{a0}");
    view()
        .h(px(24.0))
        .min_w(px(6.0))
        .flex_none()
        .px(px(if shown.is_empty() { 0.0 } else { 4.0 }))
        .justify_center()
        .border_1()
        .border_color(FIELD_LINE)
        .bg(if is_chosen { ACCENT } else { PAPER })
        .child(text(shown).text_size(px(14.0)).text_color(if is_chosen { ON_ACCENT } else { TEXT }))
}

/// The two lines, one over the other: groups that are linked, then what is
/// chosen for the next one, then the rest.
fn lines(timer: Timer) -> impl IntoElement {
    // Each stays where it is when nothing is left in it.
    let row = || view().flex_row().gap(px(1.0)).h(px(24.0));
    let shown = dynamic(move || {
        let chosen = element_ref();
        let all = timer.session.with(|session| {
            let matcher = &session.matcher;
            let (syllables, whole) = (matcher.syllables(), matcher.text());
            let mut all = view().flex_row().gap(px(4.0)).p(px(6.0)).font_family(fonts::interface());
            for group in matcher.groups() {
                let mut above = row();
                for syllable in &syllables[group.source.clone()] {
                    above = above.child(piece(&syllable.text, false));
                }
                let below = piece(&whole[group.text.clone()], false);
                all = all.child(view().flex_none().gap(px(4.0)).items_start().child(above).child(below));
            }
            let now = matcher.current();
            let (mut above, mut below) = (row().element_ref(&chosen), row());
            for (at, syllable) in syllables.iter().enumerate().skip(now.source.start) {
                above = above.child(piece(&syllable.text, at < now.source.end));
            }
            for (text, is_chosen) in [(&whole[now.text.clone()], true), (&whole[now.text.end..], false)] {
                if !text.is_empty() {
                    below = below.child(piece(text, is_chosen));
                }
            }
            let gap = if matcher.groups().is_empty() { 0.0 } else { 8.0 };
            all.child(view().flex_none().ml(px(gap)).gap(px(4.0)).items_start().child(above).child(below))
        });
        effect(move || chosen.reveal(RevealOptions::default().animated(false)));
        all
    });
    // For who does not see it: what would be linked.
    let says = move || {
        timer.session.with(|session| {
            let matcher = &session.matcher;
            let now = matcher.current();
            let source: String = matcher.syllables()[now.source].iter().map(|syllable| &*syllable.text).collect();
            t!("kanji.lines", source = source, destination = matcher.text()[now.text].to_owned())
        })
    };
    let names = view()
        .flex_none()
        .justify_center()
        .gap(px(4.0))
        .child(view().h(px(24.0)).justify_center().child(label(|| t!("kanji.source"))))
        .child(view().h(px(24.0)).justify_center().child(label(|| t!("kanji.destination"))));
    let boxes = view()
        .element_ref(&timer.lines)
        .focusable(true)
        .on_focus(move || timer.has_keys.set(true))
        .on_blur(move || timer.has_keys.set(false))
        .on_touch(move |_: &TouchEvent| timer.has_keys.set(true))
        .label(says)
        .flex_1()
        .min_w(px(0.0))
        .h(px(78.0))
        .bg(PAPER)
        .border_1()
        .border_color(move || if timer.has_keys.get() { ACCENT } else { FIELD_LINE })
        .rounded(px(2.0))
        .overflow_hidden()
        .child(scroll().horizontal().size_full().child(shown));
    view().flex_row().items_center().gap(px(8.0)).child(names).child(boxes)
}

fn styles(timer: Timer) -> impl IntoElement {
    let editor = timer.editor;
    let names = move || editor.styles.get().iter().map(|name| (name.to_string(), name.to_string())).collect();
    let one = |name: fn() -> String, value: Signal<String>| {
        let choose = move |name: &str| {
            timer.fault.set(None);
            value.set(name.to_owned());
        };
        view().flex_row().items_center().justify_between().gap(px(8.0)).child(label(name)).child(choice(
            names,
            move || value.get(),
            name,
            px(210.0),
            choose,
        ))
    };
    view()
        .on_touch(move |_: &TouchEvent| timer.has_keys.set(false))
        .gap(px(6.0))
        .child(one(|| t!("kanji.source_style"), timer.source))
        .child(one(|| t!("kanji.destination_style"), timer.destination))
}

fn keys() -> impl IntoElement {
    type Say = fn() -> String;
    let rows: [(Say, Say); 4] = [
        (|| "↑ ↓".to_owned(), || t!("kanji.keys_source")),
        (|| "→ ←".to_owned(), || t!("kanji.keys_destination")),
        (|| "Enter".to_owned(), || t!("kanji.keys_link")),
        (|| "Backspace".to_owned(), || t!("kanji.keys_unlink")),
    ];
    let mut all = view().gap(px(4.0)).child(label(|| t!("kanji.keys")).font_weight(FontWeight::BOLD));
    for (key, does) in rows {
        all = all.child(
            view()
                .flex_row()
                .gap(px(8.0))
                .child(label(key).w(px(74.0)).flex_none())
                .child(label(does).text_color(FAINT).flex_1()),
        );
    }
    all
}

fn buttons(timer: Timer) -> impl IntoElement {
    let has_lines = move || timer.has_lines();
    let linked = move || timer.session.with(|session| !session.matcher.groups().is_empty());
    let back = move || timer.session.with(Session::can_go_back);
    view()
        .flex_none()
        .w(px(190.0))
        .gap(px(6.0))
        .child(small_button(|| t!("kanji.start"), || true, move || timer.start()))
        .child(small_button(|| t!("kanji.link"), has_lines, move || timer.act(|s, _| _ = s.link())))
        .child(small_button(|| t!("kanji.unlink"), linked, move || timer.act(|s, _| _ = s.matcher.unlink())))
        .child(small_button(|| t!("kanji.skip_source"), has_lines, move || timer.act(Session::skip_source)))
        .child(small_button(|| t!("kanji.skip_destination"), has_lines, move || timer.act(Session::skip_text)))
        .child(small_button(|| t!("kanji.back"), back, move || timer.act(|s, document| _ = s.back(document))))
        .child(small_button(|| t!("kanji.accept"), has_lines, move || timer.accept()))
}

pub fn kanji_timer(editor: Editor) -> impl IntoElement {
    let guesses = kept("kanji_guesses", true);
    let mut session = Session::default();
    session.guesses = guesses.get_untracked();
    let timer = Timer {
        editor,
        session: signal(session),
        source: signal(String::new()),
        destination: signal(String::new()),
        fault: signal(None),
        is_started: signal(false),
        lines: element_ref(),
        has_keys: signal(false),
    };
    timer.follow_keys();
    let guess = move |on: bool| {
        guesses.set(on);
        timer.session.update(|session| session.guesses = on);
    };
    let said = text(move || timer.said()).text_size(SMALL).text_color(move || match timer.fault.get() {
        Some(_) => ERROR,
        None => FAINT,
    });
    let contents = view()
        .gap(px(10.0))
        .child(lines(timer))
        .child(said)
        .child(tick(|| t!("kanji.guess"), move || guesses.get(), guess))
        .child(
            view()
                .flex_row()
                .gap(px(18.0))
                .child(view().flex_1().gap(px(14.0)).child(styles(timer)).child(keys()))
                .child(buttons(timer)),
        );
    let contents = scroll().flex_shrink(1.0).flex_grow(0.0).child(view().p(px(14.0)).child(contents));
    let accepted = text(move || t!("kanji.accepted", lines = timer.count())).text_size(SMALL).text_color(FAINT);
    let dialog = shell_closing(
        editor,
        || t!("command.kanji_timer"),
        640.0,
        contents,
        view().flex_1().justify_center().child(accepted),
        (|| t!("kanji.close"), move || timer.close()),
        vec![crate::dialogs::cancel(editor)],
        move || timer.close(),
    );
    // Enter links; it is never the button of the dialog.
    editor.keeps_enter.set(true);
    dialog
}
