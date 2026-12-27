//! Several open files in the one window. Each tab has an [`Editor`] of its
//! own, in view or not; what there is once is the [`Window`]'s. Why it is
//! divided so is in docs/decisions/tabs.md.

mod close;
#[cfg(not(target_arch = "wasm32"))]
mod given;
mod open;
mod row;

use std::time::Duration;

use nsh_core::{
    element::{SignalEquals, create_root},
    prelude::*,
};

#[cfg(not(target_arch = "wasm32"))]
pub use self::given::follow as take_files;
pub use self::{close::Leave, open::Coming, row::row};
use crate::{
    editor::{Caret, Copied, Editor, Status},
    hotkeys::Keys,
    platform::{self, work},
    programs::Connection,
    scripts,
    settings::{Settings, begin},
    tool::Tools,
    updates::Updates,
};

/// What all tabs share. An [`Editor`] gives way to it.
#[derive(Clone, Copy, PartialEq)]
pub struct Window {
    pub settings: Settings,
    /// The files opened last, by where they are.
    pub recent: Signal<Vec<String>>,
    /// The tool that is open is about the tab in view.
    pub tools: Tools,
    pub keys: Keys,
    /// The way in for AI programs.
    pub connection: Connection,
    /// How many menus are open.
    pub menus: Signal<u32>,
    /// Grows whenever the keyboard is to go to the menu bar.
    pub menus_asked: Signal<u32>,
    /// A button of the open dialog has the keyboard.
    pub on_button: Signal<bool>,
    /// A list of choices has the keyboard, and whether it is open: only then
    /// Enter is its own.
    pub on_choice: Signal<Option<bool>>,
    /// How many things in it have a use for Enter now.
    pub keeps_enter: Signal<usize>,
    /// The lines copied last, for their originals.
    pub(crate) copied: Signal<Copied>,
    /// Whether there is a newer KaniSub.
    pub updates: Updates,
    /// In the order of the row. There is always one.
    tabs: Signal<Vec<Tab>>,
    /// The one in view.
    current: Signal<u32>,
    /// How many there ever were.
    count: Signal<u32>,
    /// The tab the user came from last, to go back to when one is closed.
    before: Signal<u32>,
    /// Recovery copies are kept: not before what is in the folder was looked
    /// for.
    is_kept: Signal<bool>,
    /// Lives as long as the window.
    owner: Owner,
}

#[derive(Clone, Copy, PartialEq)]
struct Tab {
    editor: Editor,
    /// What follows the file and works for it. It ends with the tab. The
    /// editor itself does not: work that is still on its way may ask it.
    follows: Owner,
}

/// What only the view knows of a file: it goes when another tab comes into
/// view.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Aside {
    /// What was selected in the text, in bytes.
    caret: Option<(usize, usize)>,
    /// How far the lines are scrolled, and of which script.
    pub top: (u32, Points),
}

impl Window {
    /// With one tab, of an empty script.
    pub fn open() -> Self {
        // Written at every start.
        let is_first_start = platform::settings::read("settings_version").is_none();
        begin();
        let settings = Settings::load();
        let window = Window {
            settings,
            recent: signal(scripts::recent()),
            tools: Tools::new(),
            keys: Keys::new(settings),
            connection: Connection::load(),
            menus: signal(0),
            menus_asked: signal(0),
            on_button: signal(false),
            on_choice: signal(None),
            keeps_enter: signal(0),
            copied: signal_with(Copied::default(), SignalEquals::Never),
            updates: Updates::new(),
            tabs: signal(Vec::new()),
            current: signal(0),
            count: signal(0),
            before: signal(0),
            is_kept: signal(false),
            owner: Owner::current(),
        };
        let first = window.make();
        window.tabs.set(vec![first]);
        window.current.set(first.editor.tab);
        window.updates.follow(is_first_start);
        window.connection.follow(window);
        window
    }

    fn make(self) -> Tab {
        self.count.update(|count| *count += 1);
        let number = self.count.get_untracked();
        let (_, editor) = self.owner.run(|| create_root(|| Editor::new(self, number)));
        let (follows, ()) = self.owner.run(|| create_root(|| editor.follow()));
        Tab { editor, follows }
    }

    /// The tab in view.
    pub fn editor(self) -> Editor {
        let current = self.current.get();
        self.tabs
            .with_untracked(|tabs| tabs.iter().find(|tab| tab.editor.tab == current).expect("one is in view").editor)
    }

    pub fn editor_now(self) -> Editor {
        untracked(|| self.editor())
    }

    /// Says something where the user is.
    pub fn tell(self, status: Status) {
        self.editor_now().status.set(status);
    }

    /// All tabs, in their order.
    pub fn editors(self) -> Vec<Editor> {
        self.tabs.with(|tabs| tabs.iter().map(|tab| tab.editor).collect())
    }

    pub fn editors_now(self) -> Vec<Editor> {
        untracked(|| self.editors())
    }

    /// There is more than one.
    pub fn has_tabs(self) -> bool {
        self.tabs.with(|tabs| tabs.len() > 1)
    }

    /// A new tab with an empty script, after that of `from`.
    pub(crate) fn add(self, from: Editor) -> Editor {
        let tab = self.make();
        self.tabs.update(|tabs| {
            let at = tabs.iter().position(|tab| tab.editor.tab == from.tab).map_or(tabs.len(), |at| at + 1);
            tabs.insert(at, tab);
        });
        if self.is_kept.get_untracked() {
            work::start(tab.editor.keeper.start(tab.editor));
        }
        tab.editor
    }

    /// From now on every tab keeps recovery copies.
    pub(crate) async fn keep(self) {
        self.is_kept.set(true);
        for editor in self.editors_now() {
            editor.keeper.start(editor).await;
        }
    }

    /// Brings a tab into view, unless a dialog of the one there holds it.
    /// Whether it is there now.
    pub fn show(self, to: Editor) -> bool {
        let from = self.editor_now();
        if from == to {
            return true;
        }
        if from.modal.with_untracked(Option::is_some) || !to.is_there() {
            return false;
        }
        self.bring(from, to);
        true
    }

    fn bring(self, from: Editor, to: Editor) {
        if from.is_there() {
            from.go_away();
        }
        batch(|| {
            // Whatever had the keyboard goes with the view.
            self.tools.has_keyboard.set(false);
            self.tools.back.set(None);
            self.on_button.set(false);
            self.on_choice.set(None);
            self.keeps_enter.set(0);
            self.before.set(from.tab);
            self.current.set(to.tab);
        });
        to.come_back();
    }

    /// To the tab `by` places on; from the last one to the first.
    pub fn step(self, by: isize) {
        let all = self.editors_now();
        let now = self.current.get_untracked();
        let Some(at) = all.iter().position(|editor| editor.tab == now) else { return };
        let to = (at as isize + by).rem_euclid(all.len() as isize) as usize;
        self.show(all[to]);
    }

    /// Puts a tab at another place in the row.
    fn put(self, editor: Editor, to: usize) {
        self.tabs.update(|tabs| {
            if let Some(at) = tabs.iter().position(|tab| tab.editor.tab == editor.tab) {
                let tab = tabs.remove(at);
                tabs.insert(to.min(tabs.len()), tab);
            }
        });
    }
}

impl Editor {
    /// All that goes on as long as the tab is there, in view or not.
    fn follow(self) {
        self.run_clock();
        self.follow_line();
        self.wide.follow(self);
        self.follow_styles();
        self.programs.follow(self);
        self.follow_glossary();
    }

    /// The tab was not closed.
    pub fn is_there(self) -> bool {
        self.window.tabs.with_untracked(|tabs| tabs.iter().any(|tab| tab.editor.tab == self.tab))
    }

    pub fn is_in_view(self) -> bool {
        self.window.current.get() == self.tab
    }

    pub fn is_in_view_now(self) -> bool {
        self.window.current.get_untracked() == self.tab
    }

    /// Waits until the user looks at this tab. `false` when it was closed.
    pub async fn in_view(self) -> bool {
        while !self.is_in_view_now() {
            if !self.is_there() {
                return false;
            }
            timer(Duration::from_millis(50)).await;
        }
        self.is_there()
    }

    /// An empty script that nobody did anything with: what is opened may take
    /// its place.
    pub fn is_untouched(self) -> bool {
        untracked(|| {
            self.file.with(|file| file.name.is_empty() && file.origin.is_empty() && file.place.is_none())
                && !self.can_undo()
                && !self.dirty.get()
                && !self.saving.get()
                && self.coming.with(Option::is_none)
                && self.programs.proposals.with(kanisub_core::Proposals::is_none)
        })
    }

    /// Another tab comes into view.
    fn go_away(self) {
        self.stop_playing();
        self.remember_view();
        let selected = self.selected_text();
        self.aside.update(|aside| aside.caret = Some((selected.start, selected.end)));
        self.keyboard.set(None);
        self.rest();
    }

    /// The view was made anew: what it does not know itself is put back.
    fn come_back(self) {
        self.wake();
        work::start(async move {
            // Its fields are there after the next frame, which a display that
            // sleeps does not have.
            timer(Duration::from_millis(1)).await;
            if !self.is_in_view_now() {
                return;
            }
            if let Some((start, end)) = self.aside.with_untracked(|aside| aside.caret) {
                self.set_caret(Caret::At(start, end));
            }
            if self.modal.with_untracked(Option::is_none) {
                self.focus(self.last_place.get_untracked());
            }
        });
    }

    /// Lets go of what only a tab in view needs.
    fn rest(self) {
        self.video.rest(self);
        self.audio.rest();
    }

    /// Takes it up again.
    fn wake(self) {
        self.audio.wake();
        self.video.wake(self);
    }
}

/// Something is on its way into this tab, for as long as this is held.
pub(crate) struct Expected(Editor);

impl Drop for Expected {
    fn drop(&mut self) {
        self.0.expected.set(None);
        self.0.coming.set(None);
    }
}
