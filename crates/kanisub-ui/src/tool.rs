//! The tools that stay open beside the lines while the user goes on working.
//! Each is a panel in the window, so it works the same in a browser tab.

use std::time::Duration;

use nsh_core::{element::timer, keymap::When, prelude::*};

use crate::{
    editor::Editor,
    icons::Icon,
    platform::fonts,
    settings::Settings,
    theme::*,
    widgets::{self, icon_button},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Find,
    Select,
    Shift,
    Post,
    Spelling,
    Styles,
    Check,
}

impl Tool {
    #[cfg(test)]
    pub const ALL: [Tool; 7] =
        [Tool::Find, Tool::Select, Tool::Shift, Tool::Post, Tool::Spelling, Tool::Styles, Tool::Check];
}

/// Where a tool sits.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Dock {
    Right,
    Bottom,
}

/// The tool that is open, and what has the keyboard in it.
#[derive(Clone, Copy, PartialEq)]
pub struct Tools {
    pub open: Signal<Option<Tool>>,
    /// Grows whenever one is asked for: it takes the keyboard then.
    pub asked: Signal<u32>,
    /// The last time that it did. Made anew for another tab it does not take it
    /// from the lines again.
    taken: Signal<u32>,
    pub has_keyboard: Signal<bool>,
    /// What gets the keyboard back in it after a dialog that it opened.
    pub back: Signal<Option<ElementRef>>,
}

impl Tools {
    pub fn new() -> Self {
        Tools {
            open: signal(None),
            asked: signal(0),
            taken: signal(0),
            has_keyboard: signal(false),
            back: signal(None),
        }
    }
}

impl Editor {
    pub fn open_tool(&self, tool: Tool) {
        batch(|| {
            self.tools.open.set(Some(tool));
            self.tools.back.set(None);
            self.tools.asked.update(|n| *n += 1);
        });
    }

    /// Shows it and leaves the keyboard where it is.
    pub fn open_quietly(&self, tool: Tool) {
        batch(|| {
            self.tools.open.set(Some(tool));
            self.tools.back.set(None);
        });
    }

    /// Closes the tool; the keyboard goes back to where the work was.
    pub fn close_tool(&self) {
        let had_keyboard = self.tools.has_keyboard.get_untracked();
        batch(|| {
            self.tools.open.set(None);
            self.tools.has_keyboard.set(false);
        });
        if had_keyboard {
            self.back_to_work(self.tools.asked.get_untracked());
        }
    }
}

/// A button at the end of a tool.
pub struct Action {
    pub label: Box<dyn Fn() -> String>,
    pub enabled: Box<dyn Fn() -> bool>,
    pub run: Box<dyn Fn()>,
}

impl Action {
    pub fn new(label: impl Fn() -> String + 'static, run: impl Fn() + 'static) -> Self {
        Action { label: Box::new(label), enabled: Box::new(|| true), run: Box::new(run) }
    }

    pub fn when(self, enabled: impl Fn() -> bool + 'static) -> Self {
        Action { enabled: Box::new(enabled), ..self }
    }
}

/// The frame of a tool: its name, what is in it, which scrolls when the window
/// is too low, and its buttons. Enter does the first of these, except on a
/// button; Escape closes the tool.
pub struct Panel {
    pub title: Box<dyn Fn() -> String>,
    pub dock: Dock,
    pub width: f32,
    /// Beside the button that closes it.
    pub more: Option<AnyElement>,
    pub contents: AnyElement,
    /// The contents scroll by themselves and take all the height there is.
    pub fills: bool,
    /// What the keyboard goes to, unless it is the first thing in the panel.
    pub first: Option<ElementRef>,
    /// What Enter does anywhere but on the buttons below.
    pub enter: Option<Box<dyn Fn()>>,
    pub actions: Vec<Action>,
}

impl Panel {
    pub fn show(self, editor: Editor) -> AnyElement {
        let Tools { has_keyboard, asked, taken, .. } = editor.tools;
        let this = element_ref();
        this.on_focus_in(move || has_keyboard.set(true));
        this.on_focus_out(move || has_keyboard.set(false));
        let on_button = signal(false);
        let enter = self.enter.map(std::rc::Rc::new);
        effect(move || {
            // A dialog over it has these keys then.
            if !has_keyboard.get() || editor.modal.with(Option::is_some) {
                return;
            }
            let options = KeyOptions { when: When::Always, ..KeyOptions::default() };
            on_key_with("escape", options, move |_| editor.close_tool());
            let Some(enter) = enter.clone() else { return };
            let options = KeyOptions { when: When::Always, for_focus: !on_button.get(), ..KeyOptions::default() };
            on_key_with("enter", options, move |_| enter());
        });
        let close = icon_button(|| Icon::Close, || t!("dialog.close"), || true, move || editor.close_tool());
        let title = self.title;
        let title = move || widgets::title(title());
        let title = text(title).flex_1().truncate().text_size(px(12.0)).font_weight(FontWeight::BOLD);
        let mut head = view()
            .flex_none()
            .h(px(28.0))
            .flex_row()
            .items_center()
            .pl(px(8.0))
            .pr(px(3.0))
            .child(title.text_color(TEXT));
        // Without a place of its own the keyboard goes to the first thing
        // after this.
        let last = element_ref();
        let first = self.first;
        head = head.children(self.more).child(close).child(view().element_ref(&last));
        spawn(async move {
            // The menu it was asked for in gives the keyboard back first.
            timer(Duration::from_millis(30)).await;
            let asked = asked.get_untracked();
            if taken.get_untracked() == asked {
                return;
            }
            taken.set(asked);
            if !has_keyboard.get_untracked() && editor.modal.with_untracked(Option::is_none) {
                // On a busy machine it may be there already, only not known
                // yet: so to the same place again, and not to another.
                match first {
                    Some(first) => first.focus(),
                    None => last.focus_past(None, true),
                }
            }
        });
        let has_buttons = !self.actions.is_empty();
        let mut buttons = view().flex_none().flex_row().flex_wrap().gap(px(6.0)).p(px(8.0));
        for (at, Action { label, enabled, run }) in self.actions.into_iter().enumerate() {
            let place = element_ref();
            place.on_focus_in(move || on_button.set(true));
            place.on_focus_out(move || on_button.set(false));
            let button = widgets::text_button_when(label, at == 0, enabled, run);
            buttons = buttons.child(view().element_ref(&place).child(button));
        }
        let panel = view()
            .element_ref(&this)
            .bg(WINDOW)
            .border_color(LINE)
            .flex_none()
            .font_family(fonts::interface())
            .child(head);
        let contents = view().p(px(8.0)).pt(px(2.0)).gap(px(10.0)).child(self.contents);
        let buttons = has_buttons.then_some(buttons);
        match self.dock {
            Dock::Right if self.fills => panel
                .w(px(self.width))
                .border_l_1()
                .child(contents.flex_1().min_h(px(0.0)))
                .children(buttons)
                .into_element(),
            Dock::Right => panel
                .w(px(self.width))
                .border_l_1()
                .child(scroll().flex_shrink(1.0).flex_grow(0.0).child(contents))
                .children(buttons)
                .into_element(),
            Dock::Bottom => panel.border_t_1().child(contents).children(buttons).into_element(),
        }
    }
}

/// The open tool, when it sits on this side.
pub fn tools(editor: Editor, settings: Settings, dock: Dock) -> impl IntoElement {
    let Tools { open, asked, .. } = editor.tools;
    let shown = computed(move || {
        let tool = open.get()?;
        let at = if tool == Tool::Find && editor.finding.at_bottom.get() { Dock::Bottom } else { Dock::Right };
        (at == dock).then(|| (tool, asked.get()))
    });
    dynamic(move || {
        shown.get().map(|(tool, _)| match tool {
            Tool::Find => crate::find::panel(editor, dock),
            Tool::Select => crate::select::panel(editor),
            Tool::Shift => crate::shift::panel(editor, settings),
            Tool::Post => crate::post::panel(editor),
            Tool::Spelling => crate::spelling::panel(editor),
            Tool::Styles => crate::styles::panel(editor),
            Tool::Check => crate::check::panel(editor),
        })
    })
}

/// A name over what belongs to it.
pub fn group(name: fn() -> String, contents: impl IntoElement) -> View {
    view().gap(px(5.0)).child(text(name).text_size(SMALL).text_color(FAINT)).child(contents)
}

/// Choices one after another, on as many rows as they need.
pub fn choices() -> View {
    view().flex_row().flex_wrap().gap_x(px(12.0)).gap_y(px(5.0))
}

/// One of a few, by its place among them.
pub fn one(label: fn() -> String, of: Signal<usize>, at: usize) -> impl IntoElement {
    widgets::one_of(label, move || of.get() == at, move || of.set(at))
}

pub fn switch(label: fn() -> String, value: Signal<bool>) -> impl IntoElement {
    widgets::tick(label, move || value.get(), move |on| value.set(on))
}

/// The parts of a line one can look in, in the order of
/// [`Part::EACH`](kanisub_core::search::Part::EACH).
pub fn parts(of: Signal<usize>) -> View {
    let names: [fn() -> String; 4] =
        [|| t!("grid.text"), || t!("grid.style"), || t!("grid.actor"), || t!("grid.effect")];
    let mut all = choices();
    for (at, name) in names.into_iter().enumerate() {
        all = all.child(one(name, of, at));
    }
    group(|| t!("find.in_field"), all)
}
