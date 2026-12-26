//! Karaoke mode: the syllables of the active line over the sound, and in a
//! row where they are split, joined and given a tag.

use std::{cell::Cell, ops::Range, rc::Rc};

use kanisub_core::{Karaoke, Span, karaoke::Kind};
use nsh_core::{
    RevealOptions, TouchEvent, TouchPhase,
    canvas::{CanvasTextAlign, CanvasTextBaseline},
    keymap::When,
    prelude::*,
};

use super::{Audio, AudioCommand};
use crate::{
    editor::{Editor, Place},
    icons::Icon,
    menu,
    platform::fonts,
    theme::*,
    widgets::{divider, icon_button},
};

/// The height of the row, which the layout makes room for.
pub const ROW: f32 = 28.0;

impl Audio {
    /// Whether the syllables of the active line are timed now.
    pub fn sings(&self) -> bool {
        self.is_singing.get() && self.is_open()
    }

    pub(super) fn sings_now(&self) -> bool {
        untracked(|| self.sings())
    }

    /// The active line as it is shown.
    pub(super) fn line(&self) -> Option<Span> {
        if self.sings() {
            return self.karaoke.with(|karaoke| (!karaoke.is_empty()).then(|| karaoke.line()));
        }
        self.timing.with(|timing| timing.active()).map(|(_, span)| span)
    }

    /// What is timed: the current syllable, or the active line.
    pub(crate) fn part(&self) -> Option<Span> {
        if self.sings() {
            return self.karaoke.with(|karaoke| (!karaoke.is_empty()).then(|| karaoke.span(karaoke.current())));
        }
        self.line()
    }

    /// Turns the mode on or off. What was not put in the script is gone, as
    /// it is when another line becomes active.
    pub(super) fn toggle_karaoke(self, editor: Editor) {
        batch(|| {
            editor.seal();
            self.dragging.set(None);
            self.timing.update(kanisub_core::Timing::release);
            self.karaoke.set(Karaoke::default());
            self.is_singing.update(|on| *on = !*on);
            self.follow_syllables(editor);
        });
    }

    /// Reads the syllables of the active line, if it is another one now or
    /// was changed.
    pub(super) fn follow_syllables(self, editor: Editor) {
        if !self.sings_now() {
            return;
        }
        let mut karaoke = self.karaoke.get_untracked();
        let row = editor.selection.with_untracked(kanisub_core::Selection::active);
        editor.with_document_now(|document| karaoke.follow(document, row));
        if self.karaoke.with_untracked(|old| *old != karaoke) {
            self.karaoke.set(karaoke);
        }
    }

    /// Lets `change` move borders, and puts them in the script if the user
    /// has it so.
    pub(super) fn retime(self, editor: Editor, change: impl FnOnce(&mut Karaoke)) {
        batch(|| {
            self.karaoke.update(change);
            if self.options.commit.get_untracked() && self.karaoke.with_untracked(Karaoke::waits) {
                self.put_syllables(editor, false);
            }
        });
        self.keep_until();
    }

    /// Puts what waits in the script: as a step to undo of its own, or
    /// together with those that went by themselves just before.
    pub(crate) fn put_syllables(self, editor: Editor, is_own: bool) {
        let mut change = None;
        self.karaoke.update(|karaoke| change = karaoke.commit());
        if is_own {
            editor.seal();
        }
        if let Some((row, span, text)) = change {
            editor.sing(row, span, text);
        }
        if is_own {
            editor.seal();
        }
    }

    /// The commit command: what is timed and split, and on to the next line if
    /// there is one. Aegisub does not make one here either.
    pub(super) fn commit_syllables(self, editor: Editor, to_next: bool) {
        batch(|| {
            if self.karaoke.with_untracked(|karaoke| karaoke.waits() || karaoke.is_split()) {
                self.put_syllables(editor, true);
            }
            if to_next && self.next_line(editor) {
                self.play_part(editor);
            }
        });
    }

    fn next_line(self, editor: Editor) -> bool {
        let row = editor.selection.with_untracked(kanisub_core::Selection::active);
        let is_more = row + 1 < editor.document().len();
        if is_more {
            editor.go_to(row + 1);
            self.follow_syllables(editor);
        }
        is_more
    }

    /// On to the next syllable, or back to the one before, also over the ends
    /// of the line, and plays it.
    pub(super) fn step_syllable(self, editor: Editor, is_back: bool) {
        batch(|| {
            let mut is_within = false;
            self.karaoke.update(|karaoke| is_within = if is_back { karaoke.go_back() } else { karaoke.go_on() });
            if is_within {
                return;
            }
            if !is_back {
                self.next_line(editor);
            } else if let Some(row) = editor.selection.with_untracked(kanisub_core::Selection::active).checked_sub(1) {
                editor.go_to(row);
                self.follow_syllables(editor);
                self.karaoke.update(|karaoke| karaoke.choose(usize::MAX));
            }
        });
        self.play_part(editor);
    }

    pub(super) fn play_part(self, editor: Editor) {
        if let Some(span) = untracked(|| self.part()) {
            self.play(editor, span.start..span.end, true);
        }
    }

    /// The border under the pointer goes back to where it was.
    fn cancel_drag(self) {
        batch(|| {
            self.karaoke.update(Karaoke::cancel_drag);
            self.dragging.set(None);
        });
        self.keep_until();
    }

    /// Escape lets go of a border.
    pub(super) fn follow_escape(self) {
        let is_held = computed(move || self.sings() && self.dragging.get().is_some());
        effect(move || {
            if is_held.get() {
                let options = KeyOptions { when: When::Always, over_focused: true.into(), ..KeyOptions::default() };
                on_key_with("escape", options, move |_| self.cancel_drag());
            }
        });
    }

    /// Gives all syllables this tag, in the script too, as Aegisub does.
    pub(crate) fn tag_syllables(self, editor: Editor, kind: Kind) {
        batch(|| {
            self.karaoke.update(|karaoke| karaoke.set_kind(kind));
            self.put_syllables(editor, true);
        });
    }

    /// Splits or joins where `aim` is.
    fn cut(self, aim: Aim) {
        self.karaoke.update(|karaoke| match aim {
            Aim::Join(syllable) => karaoke.join(syllable),
            Aim::Split(syllable, at) => karaoke.split(syllable, at),
        });
    }
}

// --- Over the sound ---

/// The borders between syllables and what is sung between them.
pub(super) fn syllables_over(audio: Audio) -> impl IntoElement {
    canvas(move || {
        let (sight, painter) = (audio.sight.get(), Painter::new());
        if !audio.sings() {
            return painter;
        }
        let point = |ms: i32| px((sight.x(ms) as f64 / sight.density) as f32);
        let (from, until) = sight.times();
        // Long enough for any display.
        let bottom = px(4000.0);
        let mut painter = painter
            .font(&format!("bold {}px {FONT}", 13))
            .text_baseline(CanvasTextBaseline::Alphabetic)
            .text_align(CanvasTextAlign::Center);
        audio.karaoke.with(|karaoke| {
            for (at, syllable) in karaoke.syllables().iter().enumerate() {
                let span = karaoke.span(at);
                if span.end < from || span.start > until {
                    continue;
                }
                let (left, right) = (point(span.start), point(span.end));
                if at > 0 {
                    let line = Bounds { origin: Point::new(left - px(1.0), px(0.0)), size: size(px(2.0), bottom) };
                    painter = std::mem::take(&mut painter)
                        .stroke_color(now(SYLLABLE))
                        .line_width(line.size.width)
                        .line_dash(&[px(3.0), px(3.0)])
                        .begin_path()
                        .move_to(left, px(0.0))
                        .line_to(left, bottom)
                        .stroke();
                }
                if right > left && !syllable.text.trim().is_empty() {
                    let room = Bounds { origin: Point::new(left, px(0.0)), size: size(right - left, px(30.0)) };
                    painter = std::mem::take(&mut painter)
                        .save()
                        .begin_path()
                        .rect(room)
                        .clip()
                        .fill_color(now(PLAYHEAD))
                        .fill_text(syllable.text.trim(), left + (right - left) / 2.0, px(17.0))
                        .restore();
                }
            }
        });
        painter
    })
    .absolute()
    .inset_0()
    .pointer_events(PointerEvents::None)
}

// --- The row ---

/// What a click in the row would do.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Aim {
    /// This syllable goes to the one before it.
    Join(usize),
    /// This syllable is split before this byte.
    Split(usize, usize),
}

impl Aim {
    fn syllable(self) -> usize {
        let (Aim::Join(at) | Aim::Split(at, _)) = self;
        at
    }
}

/// A syllable as the row shows it: its text, and the parts a split leaves
/// whole.
type Shown = (String, Vec<Range<usize>>);

/// All places a click can be at, from the left.
fn aims(shown: &[Shown]) -> Vec<Aim> {
    let mut all = Vec::new();
    for (at, (text, cells)) in shown.iter().enumerate() {
        if at > 0 {
            all.push(Aim::Join(at));
        }
        all.extend(cells.iter().map(|cell| Aim::Split(at, cell.start)));
        all.push(Aim::Split(at, text.len()));
    }
    all
}

/// The line that shows where a click would split, or what it would join.
fn aim_line(is_here: impl Fn() -> bool + 'static, colour: AdaptiveColor) -> View {
    view()
        .absolute()
        .top_0()
        .bottom_0()
        .left(px(-1.0))
        .w(px(2.0))
        .bg(colour)
        .opacity(move || if is_here() { 1.0_f32 } else { 0.0 })
        .pointer_events(PointerEvents::None)
}

/// A piece of the row with a place to split at, or two: which half counts.
fn piece(row: Row, before: Aim, after: Aim) -> View {
    let width = Rc::new(Cell::new(0.0_f32));
    let measured = width.clone();
    let aim_at = move |x: Points| if f32::from(x) * 2.0 < width.get() { before } else { after };
    let press = aim_at.clone();
    view()
        .h_full()
        .justify_center()
        .on_layout(move |bounds: &Bounds<Points>| measured.set(f32::from(bounds.size.width)))
        .on_mouse_move(move |mouse: &MouseEvent| row.aim.set(Some(aim_at(mouse.position.x))))
        .on_touch(move |touch: &TouchEvent| {
            if touch.phase == TouchPhase::Start
                && let Some(point) = touch.points.iter().find(|point| point.changed)
            {
                row.press(press(point.location.x));
            }
        })
}

#[derive(Clone, Copy)]
struct Row {
    editor: Editor,
    aim: Signal<Option<Aim>>,
    /// The keyboard is here.
    has_keys: Signal<bool>,
}

impl Row {
    /// A click: the keys of the sound work on, as in Aegisub.
    fn press(self, aim: Aim) {
        batch(|| {
            self.editor.audio.cut(aim);
            self.aim.set(None);
        });
        self.editor.focus(Place::Audio);
    }

    /// The same with a key; the place is kept for the next one.
    fn press_key(self, shown: Memo<Vec<Shown>>, joins: bool) {
        let Some(aim) = self.aim.get_untracked() else { return };
        // Joining, the syllable the place is in goes to the one before it.
        let aim = if joins { Aim::Join(aim.syllable()) } else { aim };
        if aim == Aim::Join(0) {
            return;
        }
        let place = shown.with_untracked(|shown| {
            let before = |at: usize| shown[..at].iter().map(|(text, _)| text.len()).sum::<usize>();
            match aim {
                Aim::Join(at) => before(at),
                Aim::Split(at, byte) => before(at) + byte,
            }
        });
        batch(|| {
            self.editor.audio.cut(aim);
            shown.with(|shown| {
                let mut before = 0;
                for (at, (text, _)) in shown.iter().enumerate() {
                    if place <= before + text.len() {
                        self.aim.set(Some(Aim::Split(at, place - before)));
                        return;
                    }
                    before += text.len();
                }
            });
        });
    }

    fn go(self, shown: Memo<Vec<Shown>>, to: impl Fn(Option<usize>, usize) -> usize) {
        let all = shown.with_untracked(|shown| aims(shown));
        let now = self.aim.get_untracked().and_then(|aim| all.iter().position(|one| *one == aim));
        if !all.is_empty() {
            self.aim.set(Some(all[to(now, all.len()).min(all.len() - 1)]));
        }
    }

    fn follow_keys(self, shown: Memo<Vec<Shown>>) {
        effect(move || {
            if !self.has_keys.get() || self.editor.menus.get() > 0 {
                return;
            }
            let on = |key: &str, repeat: bool, act: Box<dyn Fn()>| {
                let options =
                    KeyOptions { when: When::Always, repeat, over_focused: true.into(), ..KeyOptions::default() };
                on_key_with(key, options, move |_| act());
            };
            let next = |now: Option<usize>, _| now.map_or(0, |now| now + 1);
            on("right", true, Box::new(move || self.go(shown, next)));
            on("left", true, Box::new(move || self.go(shown, |now, _| now.unwrap_or(1).saturating_sub(1))));
            on("home", false, Box::new(move || self.go(shown, |_, _| 0)));
            on("end", false, Box::new(move || self.go(shown, |_, count| count - 1)));
            for key in ["enter", "space"] {
                on(key, false, Box::new(move || self.press_key(shown, false)));
            }
            for key in ["delete", "backspace"] {
                on(key, false, Box::new(move || self.press_key(shown, true)));
            }
            on("escape", false, Box::new(move || self.editor.focus(Place::Audio)));
        });
    }

    fn syllable(self, at: usize, (sung, cells): Shown) -> impl IntoElement {
        let Row { editor, aim, .. } = self;
        let audio = editor.audio;
        let is_aim = move |one: Aim| move || aim.get() == Some(one);
        let is_current = move || audio.karaoke.with(|karaoke| karaoke.current() == at);
        let place = element_ref();
        effect(move || {
            let is_aimed = self.has_keys.get() && aim.get().is_some_and(|aim| aim.syllable() == at);
            if is_aimed || is_current() {
                place.reveal(RevealOptions::default().animated(false));
            }
        });
        let mut syllable = view()
            .element_ref(&place)
            .h_full()
            .flex_none()
            .flex_row()
            .bg(move || if is_current() { ROW_SELECTED } else { PAPER });
        if at > 0 {
            let join = Aim::Join(at);
            let is_here = is_aim(join);
            let line = view().w(px(1.0)).h_full().mx(auto()).bg(move || if is_here() { ERROR } else { ACCENT });
            let wide = view().absolute().top_0().bottom_0().left(px(3.0)).w(px(3.0)).bg(ERROR);
            let wide = wide.opacity(move || if aim.get() == Some(join) { 1.0_f32 } else { 0.0 });
            syllable = syllable
                .child(piece(self, join, join).w(px(9.0)).child(line).child(wide.pointer_events(PointerEvents::None)));
        }
        let edge = |before, after| piece(self, before, after).w(px(7.0));
        let first = Aim::Split(at, 0);
        syllable = syllable.child(edge(first, first));
        for cell in cells {
            let (before, after) = (Aim::Split(at, cell.start), Aim::Split(at, cell.end));
            let shown = sung[cell].replace(' ', "\u{a0}");
            syllable = syllable.child(
                piece(self, before, after)
                    .min_w(px(9.0))
                    .px(px(1.0))
                    .items_center()
                    .child(text(shown).text_size(px(13.0)).text_color(TEXT))
                    .child(aim_line(is_aim(before), ACCENT)),
            );
        }
        let last = Aim::Split(at, sung.len());
        syllable.child(edge(last, last).child(aim_line(is_aim(last), ACCENT)))
    }
}

/// The row under the buttons of the sound.
pub(super) fn row(editor: Editor) -> impl IntoElement {
    let audio = editor.audio;
    let karaoke = audio.karaoke;
    let row = Row { editor, aim: signal(None), has_keys: signal(false) };
    let shown = computed(move || {
        karaoke.with(|karaoke| {
            let of = |(at, one): (usize, &kanisub_core::karaoke::Syllable)| (one.text.clone(), karaoke.cells(at));
            karaoke.syllables().iter().enumerate().map(of).collect::<Vec<Shown>>()
        })
    });
    row.follow_keys(shown);
    // The keyboard goes back to the sound.
    let then = move |run: fn(Audio, Editor)| {
        move || {
            run(audio, editor);
            editor.focus(Place::Audio);
        }
    };
    let cancel = icon_button(
        || Icon::Close,
        || t!("karaoke.cancel"),
        move || karaoke.with(|karaoke| karaoke.waits() || karaoke.is_split()),
        then(|audio, _| audio.karaoke.update(Karaoke::revert)),
    );
    let accept = icon_button(
        || Icon::Check,
        || t!("karaoke.accept"),
        move || karaoke.with(Karaoke::differs),
        then(|audio, editor| audio.put_syllables(editor, true)),
    );
    let by_sound = icon_button(
        || Icon::Syllables,
        || t!("karaoke.by_sound"),
        move || karaoke.with(Karaoke::can_split_by_sound),
        then(|audio, _| {
            audio.karaoke.update(|karaoke| {
                karaoke.split_by_sound();
            });
        }),
    );
    // For who does not see it: the syllables, and what a key would do.
    let says = move || {
        let all = shown.with(|shown| shown.iter().map(|(text, _)| text.as_str()).collect::<Vec<_>>().join(" | "));
        match aim_said(shown, row.aim.get()) {
            Some(aim) => format!("{} {all}. {aim}", t!("karaoke.row")),
            None => format!("{} {all}", t!("karaoke.row")),
        }
    };
    let syllables = view()
        .element_ref(&audio.syllables_view)
        .focusable(true)
        .on_focus(move || {
            row.has_keys.set(true);
            if row.aim.get_untracked().is_none() {
                row.go(shown, |_, _| 0);
            }
        })
        .on_blur(move || {
            row.has_keys.set(false);
            row.aim.set(None);
        })
        .label(says)
        .flex_1()
        .min_w(px(0.0))
        .h_full()
        .bg(PAPER)
        .border_1()
        .border_color(move || if row.has_keys.get() { ACCENT } else { LINE })
        .overflow_hidden()
        .on_mouse_leave(move |_: &MouseEvent| {
            if !row.has_keys.get_untracked() {
                row.aim.set(None);
            }
        })
        .child(scroll().horizontal().size_full().child(dynamic(move || {
            let mut all = view().h_full().flex_row().font_family(fonts::interface());
            for (at, one) in shown.get().into_iter().enumerate() {
                all = all.child(row.syllable(at, one));
            }
            all
        })));
    view()
        .h(px(ROW))
        .flex_none()
        .flex_row()
        .items_center()
        .gap(px(2.0))
        .px(px(3.0))
        .py(px(1.0))
        .border_b_1()
        .border_color(LINE)
        .child(cancel)
        .child(accept)
        .child(divider())
        .child(menu::with_tag_menu(editor, syllables).flex_1().min_w(px(0.0)).h_full())
        .child(divider())
        .child(menu::tag_button(editor))
        .child(by_sound)
}

fn aim_said(shown: Memo<Vec<Shown>>, aim: Option<Aim>) -> Option<String> {
    shown.with(|shown| match aim? {
        Aim::Join(at) => {
            Some(t!("karaoke.would_join", left = shown.get(at.checked_sub(1)?)?.0, right = shown.get(at)?.0))
        }
        Aim::Split(at, byte) => {
            let (left, right) = shown.get(at)?.0.split_at_checked(byte)?;
            Some(t!("karaoke.would_split", left = left, right = right))
        }
    })
}

impl AudioCommand {
    /// Why it is off, for those of karaoke.
    pub fn reason(self, editor: Editor) -> Option<String> {
        let is_karaokes = matches!(self, AudioCommand::Karaoke | AudioCommand::Syllables);
        if !is_karaokes {
            return None;
        }
        if !crate::platform::sound::HERE {
            return Some(t!("karaoke.not_here"));
        }
        if !editor.audio.is_open() {
            return Some(t!("karaoke.no_sound"));
        }
        (self == AudioCommand::Syllables && !editor.audio.sings()).then(|| t!("karaoke.is_off"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_place_of_the_row_is_reached_with_keys() {
        let shown = [("ก้า".to_owned(), vec![0..9]), (String::new(), vec![]), ("ra".to_owned(), vec![0..1, 1..2])];
        let all = aims(&shown);
        let split = |at, byte| Aim::Split(at, byte);
        let expected =
            [split(0, 0), split(0, 9), Aim::Join(1), split(1, 0), Aim::Join(2), split(2, 0), split(2, 1), split(2, 2)];
        assert_eq!(all, expected);
    }
}
