//! The tools that place, turn, scale and clip lines on the picture.
//!
//! What a press or a drag makes of the lines is worked out in
//! [`kanisub_core::visual`]. Here is where the pointer and the keyboard come
//! in, and where the script is changed. While a button is held the script
//! stays as it is and only the picture shows what would become of it; letting
//! go makes that one step.

mod bar;
mod command;
mod draw;
mod help;

use std::{sync::Arc, time::Duration};

use kanisub_core::{
    Colour, Document, Edit, Selection,
    timecodes::Framerate,
    visual::{Change, Frame, Held, Kind, Mode, Point as Place, Scene, Step, Tool, at},
};
use nsh_core::{
    TouchEvent, TouchPhase,
    element::SignalEquals,
    keymap::{Modifiers, When},
    prelude::*,
    time::Instant,
};

pub(super) use self::{
    bar::{bar, notes},
    draw::overlay,
};
pub use self::{command::VisualCommand, help::help};
use super::Size;
use crate::{
    editor::{self, Editor},
    settings::{Kept, kept},
};

/// Two presses are one double press when no more is between them, in
/// milliseconds and in points.
const AGAIN: (f64, f32) = (500.0, 4.0);
/// Steps of the arrow keys further apart than this are not undone together,
/// in milliseconds.
const APART: Duration = Duration::from_secs(1);

/// What a drag started from, to put it back.
#[derive(Clone, PartialEq)]
struct Before {
    selection: Selection,
    revision: u64,
    opened: u32,
    frame: Frame,
}

/// The colours of handles and lines.
#[derive(Clone, Copy, PartialEq)]
pub struct Colours {
    /// Of a handle, and of the one under the pointer.
    pub handle: Kept<Colour>,
    pub over: Kept<Colour>,
    /// Of lines, and of what matters less.
    pub line: Kept<Colour>,
    pub guide: Kept<Colour>,
    /// How dark it is where a clip hides the subtitles, in percent.
    pub shade: Kept<u32>,
}

#[derive(Clone, Copy, PartialEq)]
pub struct Visual {
    pub(crate) tool: Signal<Tool>,
    /// The tool, and what the vector clip does.
    kind: Memo<(Kind, Mode)>,
    /// The lines as they would be if the button went up now.
    pub trying: Signal<Vec<(usize, Arc<str>)>>,
    held: Signal<Option<Before>>,
    /// The last press: when, and where on the panel.
    pressed: Signal<Option<(f64, Place)>>,
    /// Where the pointer was last, in the script.
    pointed: Signal<Option<Place>>,
    /// Shift was held then.
    has_shift: Signal<bool>,
    /// When a key moved something last.
    stepped: Signal<Option<Instant>>,
    /// Grows when the handles have to be where the lines say, though these
    /// did not change.
    turn: Signal<u32>,
    /// The picture, where the keyboard can work on it.
    pub view: ElementRef,
    /// The buttons beside the picture. Without them the picture is only
    /// looked at.
    pub is_shown: Kept<bool>,
    /// Handles go when the pointer leaves the picture.
    pub hides: Kept<bool>,
    pub colours: Colours,
}

fn held(modifiers: Modifiers) -> Held {
    Held { shift: modifiers.shift, ctrl: modifiers.ctrl || modifiers.cmd, alt: modifiers.alt }
}

impl Visual {
    pub fn new() -> Self {
        let tool = signal_with(Tool::new(Kind::Standard), SignalEquals::Never);
        Visual {
            tool,
            kind: computed(move || tool.with(|tool| (tool.kind, tool.mode))),
            trying: signal(Vec::new()),
            held: signal(None),
            pressed: signal(None),
            pointed: signal(None),
            has_shift: signal(false),
            stepped: signal(None),
            turn: signal(0),
            view: element_ref(),
            is_shown: kept("visual_bar", true),
            hides: kept("visual_hides", false),
            // Those of Aegisub, which many know.
            colours: Colours {
                handle: kept("visual_handle", Colour(0x28A9FF)),
                over: kept("visual_over", Colour(0xB9FDFF)),
                line: kept("visual_line", Colour(0x0000BB)),
                guide: kept("visual_guide", Colour(0x13206A)),
                shade: kept("visual_shade", 50),
            },
        }
    }

    /// Whether the picture can be worked on.
    pub fn is_on(&self, editor: Editor) -> bool {
        self.is_shown.get() && editor.video.is_open()
    }

    fn is_on_now(&self, editor: Editor) -> bool {
        untracked(|| self.is_on(editor))
    }

    pub fn is_held(&self) -> bool {
        self.held.with(Option::is_some)
    }

    pub(super) fn is_held_now(&self) -> bool {
        self.held.with_untracked(Option::is_some)
    }

    /// Asks what the tools say about the lines as they are.
    fn with_scene<R>(self, editor: Editor, ask: impl FnOnce(&Scene) -> R) -> R {
        let video = editor.video;
        let (rate, frame): (Arc<Framerate>, Frame) = (video.rate(), video.frame(editor));
        let number = video.frame_at(editor.time.get());
        editor.selection.with(|selection| {
            editor.with_document(|document: &Document| ask(&Scene { document, selection, rate: &rate, number, frame }))
        })
    }

    /// Does something with the tool, and to the script what comes of it.
    fn work(self, editor: Editor, kind: Edit, act: impl FnOnce(&mut Tool, &Scene) -> Change) {
        let mut change = Change::default();
        batch(|| {
            self.tool.update(|tool| {
                untracked(|| self.with_scene(editor, |scene| change = act(tool, scene)));
            });
            self.apply(editor, kind, change);
        });
    }

    fn apply(self, editor: Editor, kind: Edit, change: Change) {
        if let Some(selection) = change.selection {
            self.select(editor, selection);
        }
        if !change.is_done {
            return self.trying.set(change.texts);
        }
        self.trying.set(Vec::new());
        self.turn.update(|turn| *turn += 1);
        // What stays as it was is no step to undo.
        let mut texts = change.texts;
        editor.with_document_now(|document| {
            texts.retain(|(row, text)| document.line(*row).is_some_and(|line| line.text != *text));
        });
        if !texts.is_empty() {
            editor.edit(kind, |document| {
                for (row, text) in texts {
                    document.update(row, |line| line.text = text);
                }
            });
        }
    }

    /// The picture stays: what was pressed is on it.
    fn select(self, editor: Editor, selection: Selection) {
        if editor.selection.with_untracked(Selection::active) != selection.active() {
            editor.video.stays.set(true);
        }
        editor.select(|now| *now = selection);
    }

    // --- The tools ---

    pub fn take(self, editor: Editor, kind: Kind) {
        self.cancel(editor);
        batch(|| {
            self.is_shown.set(true);
            if self.kind.get_untracked().0 != kind {
                self.work(editor, Edit::Lines, |tool, scene| {
                    let pointer = tool.pointer;
                    *tool = Tool::new(kind);
                    tool.pointer = pointer;
                    tool.refresh(scene);
                    if kind == Kind::VectorClip {
                        tool.first_mode();
                    }
                    Change::default()
                });
            }
        });
    }

    pub fn set_mode(self, editor: Editor, mode: Mode) {
        self.take(editor, Kind::VectorClip);
        self.tool.update(|tool| tool.set_mode(mode));
    }

    fn toggle_move(self, editor: Editor) {
        self.cancel(editor);
        editor.seal();
        self.work(editor, Edit::Lines, |tool, scene| tool.toggle_move(scene));
    }

    /// Whether the active line is on the picture.
    fn has_line(&self) -> bool {
        self.tool.with(|tool| tool.active.is_some())
    }

    // --- The pointer ---

    pub(super) fn touch(self, editor: Editor, touch: &TouchEvent, density: f32) {
        let Some(point) = touch.points.iter().find(|point| point.changed) else { return };
        if !self.is_on_now(editor) {
            return;
        }
        let place = at(f32::from(point.location.x), f32::from(point.location.y)) * density;
        self.act(editor, touch.phase, place, held(touch.modifiers), touch.timestamp);
    }

    /// What the button of the mouse does at a place of the panel.
    pub(crate) fn act(self, editor: Editor, phase: TouchPhase, place: Place, held: Held, now: f64) {
        let density = untracked(|| editor.video.frame(editor)).density;
        match phase {
            TouchPhase::Start => {
                let again = self.pressed.get_untracked().is_some_and(|(time, before)| {
                    now - time <= AGAIN.0 && (place - before).length() <= AGAIN.1 * density
                });
                // A third press is the first of the next two.
                self.pressed.set((!again).then_some((now, place)));
                editor.seal();
                let frame = untracked(|| editor.video.frame(editor));
                self.held.set(Some(Before {
                    selection: editor.chosen(),
                    revision: editor.revision(),
                    opened: editor.opened.get_untracked(),
                    frame,
                }));
                self.work(editor, Edit::Lines, |tool, scene| tool.press(scene, place, held, again));
                if !self.tool.with_untracked(Tool::is_held) {
                    self.held.set(None);
                }
            }
            TouchPhase::Move => {
                if self.is_held_now() {
                    self.work(editor, Edit::Lines, |tool, scene| tool.moved(scene, place, held));
                }
            }
            TouchPhase::End => {
                if self.is_held_now() {
                    self.held.set(None);
                    self.turn.update(|turn| *turn += 1);
                    self.work(editor, Edit::Lines, |tool, scene| tool.release(scene, place, held));
                    editor.seal();
                }
            }
            TouchPhase::Cancel => self.cancel(editor),
        }
        self.point(editor, place, held);
    }

    /// The pointer is there, with no button held.
    pub(super) fn hover(self, editor: Editor, place: Place, modifiers: Modifiers) {
        if self.is_held_now() || !self.is_on_now(editor) {
            return;
        }
        let held = held(modifiers);
        self.work(editor, Edit::Lines, |tool, scene| tool.moved(scene, place, held));
        self.point(editor, place, held);
    }

    fn point(self, editor: Editor, place: Place, held: Held) {
        let frame = untracked(|| editor.video.frame(editor));
        self.pointed.set(Some(frame.to_script(place)));
        self.has_shift.set(held.shift);
    }

    pub(super) fn leaves(self) {
        if !self.is_held_now() {
            self.tool.update(Tool::leaves);
        }
    }

    /// Lets go of what is dragged; everything is as it was before.
    pub(super) fn cancel(self, editor: Editor) {
        let Some(before) = self.held.get_untracked() else { return };
        batch(|| {
            self.held.set(None);
            self.trying.set(Vec::new());
            let is_same = before.opened == editor.opened.get_untracked();
            if is_same && before.revision == editor.revision() && editor.chosen() != before.selection {
                self.select(editor, before.selection);
            }
            self.tool.update(|tool| untracked(|| self.with_scene(editor, |scene| tool.cancel(scene))));
        });
    }

    /// The Standard tool draws a cross instead.
    pub(super) fn cursor(self, editor: Editor) -> Cursor {
        if !self.is_on(editor) {
            return Cursor::Auto;
        }
        self.tool.with(|tool| match tool.kind {
            Kind::Standard => Cursor::None,
            _ if tool.over.is_some() => Cursor::Move,
            Kind::Clip | Kind::VectorClip => Cursor::Crosshair,
            _ => Cursor::Auto,
        })
    }

    /// The tool, and what it is at, for who does not see the picture.
    pub(super) fn says(self, editor: Editor) -> String {
        if !self.is_on(editor) {
            return String::new();
        }
        let frame = editor.video.frame(editor);
        let script = |place| frame.to_script(place);
        self.tool.with(|tool| {
            let found = &tool.found;
            let chosen = tool.handles.iter().find(|handle| handle.is_chosen).map(|handle| script(handle.at).written());
            let value = match tool.kind {
                Kind::Standard => tool.pointer.map(|pointer| frame.said(script(pointer))).unwrap_or_default(),
                _ if tool.active.is_none() && chosen.is_none() => t!("visual.no_line"),
                Kind::Drag => chosen.unwrap_or_default(),
                Kind::RotateZ => format!("{:.1}°", found.turn[2]),
                Kind::RotateXy => format!("{:.1}°, {:.1}°", found.turn[0], found.turn[1]),
                Kind::Scale => format!("{:.0} %, {:.0} %", found.scale.x, found.scale.y),
                Kind::Clip | Kind::VectorClip => chosen.unwrap_or_default(),
            };
            format!("{}, {value}", VisualCommand::Take(tool.kind).label())
        })
    }

    // --- The keyboard ---

    /// The arrow keys and the like work on the picture from here on.
    fn take_keyboard(self, editor: Editor) {
        self.is_shown.set(true);
        editor.focus(editor::Place::Picture);
    }

    fn step(self, editor: Editor, step: Step) {
        let now = nsh_core::time::now();
        if self.stepped.get_untracked().is_none_or(|before| now - before > APART) {
            editor.seal();
        }
        self.stepped.set(Some(now));
        self.work(editor, Edit::Dragging(untracked(|| editor.active())), |tool, scene| tool.step(scene, step));
        if let Some(pointer) = self.tool.with_untracked(|tool| tool.pointer) {
            self.point(editor, pointer, Held::default());
        }
    }

    /// Keeps the handles where the lines are, and does what keys ask for
    /// while the picture has the keyboard.
    pub fn follow(self, editor: Editor) {
        let is_on = computed(move || self.is_on(editor));
        effect(move || {
            if !is_on.get() {
                if self.is_held_now() {
                    self.cancel(editor);
                }
                return;
            }
            self.kind.get();
            self.turn.get();
            let is_stale = self.held.with_untracked(|before| {
                before.as_ref().is_some_and(|before| {
                    before.revision != editor.revision()
                        || before.opened != editor.opened.get_untracked()
                        || before.frame != untracked(|| editor.video.frame(editor))
                })
            });
            if is_stale {
                self.cancel(editor);
            }
            let mut now = self.tool.with_untracked(Clone::clone);
            self.with_scene(editor, |scene| now.refresh(scene));
            // Playing goes on without drawing the same handles again.
            if self.tool.with_untracked(|old| *old != now) {
                self.tool.set(now);
            }
        });
        let has_keys = computed(move || {
            is_on.get()
                && editor.keyboard.get() == Some(editor::Place::Picture)
                && editor.modal.with(Option::is_none)
                && editor.menus.get() == 0
        });
        effect(move || {
            if !has_keys.get() {
                return;
            }
            let on = |key: &str, repeat: bool, step: Step| {
                let options =
                    KeyOptions { when: When::Always, repeat, over_focused: true.into(), ..KeyOptions::default() };
                on_key_with(key, options, move |_| self.step(editor, step));
            };
            for (key, x, y) in [("left", -1.0, 0.0), ("right", 1.0, 0.0), ("up", 0.0, -1.0), ("down", 0.0, 1.0)] {
                on(key, true, Step::By(x, y));
                on(&format!("shift+{key}"), true, Step::By(x * 10.0, y * 10.0));
            }
            on("pagedown", true, Step::Next);
            on("pageup", true, Step::Previous);
            on("enter", false, Step::Do);
            on("delete", false, Step::Remove);
            cleanup(move || editor.seal());
        });
        // The way out of what is going on, the nearest first.
        effect(move || {
            let is_whole = editor.video.size.get() == Size::Whole;
            if is_whole || self.is_held() || has_keys.get() {
                let options = KeyOptions { when: When::Always, over_focused: true.into(), ..KeyOptions::default() };
                on_key_with("escape", options, move |_| {
                    let is_dialogs = editor.modal.with_untracked(Option::is_some);
                    match self.is_held_now() {
                        true => self.cancel(editor),
                        false if is_dialogs => {}
                        false if is_whole => editor.video.size.set(Size::Beside),
                        false => editor.focus(editor::Place::Video),
                    }
                });
            }
        });
    }
}
