//! The keys of the commands: those of Aegisub to begin with, which many know,
//! and what the user made of them. Menus, tooltips, the keyboard and the list of the settings all
//! read the same [`Table`].

use std::{
    collections::{BTreeMap, HashSet},
    fmt::{self, Display},
    rc::Rc,
    str::FromStr,
};

use nsh_core::{
    AccessibilityValue,
    keymap::{Key, Keystroke, Modifiers, When},
    platform::Os,
    prelude::*,
};

use crate::{
    command::Command,
    editor::{Editor, Place, Status},
    platform::{keys, updates},
    settings::{Kept, Settings, by_name},
    tabs::Window,
};

/// Where a key does what it is there for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Where {
    /// Whatever program has the keyboard, while the user wants that.
    System,
    /// Before any panel gets it. Bare keys of the number pad only while there
    /// is a sound to time to.
    Always,
    /// Unless the panel has another use for it.
    Everywhere,
    Grid,
    /// The grid passes on to these what it has no use for.
    Audio,
    Slider,
    /// While the text of a line is typed.
    Text,
    /// While a line is translated beside its original.
    Translation,
}

use Where::*;

impl Where {
    pub const ALL: [(Where, &str); 8] = [
        (Everywhere, "everywhere"),
        (Always, "always"),
        (Grid, "grid"),
        (Audio, "audio"),
        (Slider, "video"),
        (Text, "text"),
        (Translation, "translation"),
        (System, "system"),
    ];

    pub fn label(self) -> String {
        match self {
            System => t!("keys.system"),
            Always => t!("keys.always"),
            Everywhere => t!("keys.everywhere"),
            Grid => t!("keys.grid"),
            Audio => t!("keys.audio"),
            Slider => t!("keys.video"),
            Text => t!("keys.text"),
            Translation => t!("keys.translation"),
        }
    }

    /// What a panel looks through, the first that knows the key decides.
    fn of(place: Option<Place>) -> &'static [Where] {
        match place {
            None => &[Always, Everywhere],
            Some(Place::Grid) => &[Always, Grid, Audio, Everywhere],
            Some(Place::Audio) => &[Always, Audio, Everywhere],
            Some(Place::Video | Place::Picture) => &[Always, Slider, Everywhere],
            Some(Place::Text) => &[Always, Text, Everywhere],
            Some(Place::Translation) => &[Always, Translation, Text, Everywhere],
        }
    }
}

by_name!(Where);

/// Places to have the keyboard; `None` is a field or a button elsewhere.
const PLACES: [Option<Place>; 7] = [
    None,
    Some(Place::Grid),
    Some(Place::Text),
    Some(Place::Video),
    Some(Place::Picture),
    Some(Place::Audio),
    Some(Place::Translation),
];

/// A key with those held: `mod+shift+s`, `num5`. Always written the same way.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Stroke(Rc<str>);

impl Display for Stroke {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl FromStr for Stroke {
    type Err = ();

    fn from_str(text: &str) -> Result<Self, ()> {
        let (held, key) = text.rsplit_once('+').unwrap_or(("", text));
        let mut has = [false; 3];
        for name in held.split('+').filter(|name| !name.is_empty()) {
            has[["mod", "alt", "shift"].iter().position(|one| *one == name).ok_or(())?] = true;
        }
        let stroke = Self::new(has[0], has[1], has[2], key);
        let is_key = stroke.is_on_pad() || Keystroke::parse(&stroke.0, Os::Windows).is_ok();
        if is_key && !stroke.is_kept_back() { Ok(stroke) } else { Err(()) }
    }
}

/// The other keys of the number pad, with what is printed on them.
const PAD: [(&str, &str); 6] =
    [("add", "+"), ("subtract", "-"), ("multiply", "*"), ("divide", "/"), ("decimal", "."), ("enter", "Enter")];

impl Stroke {
    fn new(ctrl: bool, alt: bool, shift: bool, key: &str) -> Self {
        let held = [(ctrl, "mod+"), (alt, "alt+"), (shift, "shift+")];
        let held = held.into_iter().filter(|(is, _)| *is).map(|(_, name)| name);
        Self(held.chain([key]).collect::<String>().into())
    }

    #[cfg(test)]
    fn of(text: &str) -> Self {
        text.parse().unwrap_or_else(|()| panic!("no key: {text}"))
    }

    fn key(&self) -> &str {
        self.0.rsplit('+').next().unwrap_or_default()
    }

    fn holds(&self, name: &str) -> bool {
        self.0.split('+').rev().skip(1).any(|held| held == name)
    }

    fn is_on_pad(&self) -> bool {
        let digit = |name: &str| name.len() == 1 && name.as_bytes()[0].is_ascii_digit();
        self.key().strip_prefix("num").is_some_and(|name| digit(name) || PAD.iter().any(|(key, _)| *key == name))
    }

    /// Whether only the host can tell of it: nsh takes the number pad's for
    /// the digits, and has Ctrl+Q for itself.
    fn is_of_host(&self) -> bool {
        self.is_on_pad() || &*self.0 == "mod+q"
    }

    /// Whether it is the program's or Windows' own, and stays that.
    fn is_kept_back(&self) -> bool {
        let is_own = ["alt+f4", "f11"].contains(&&*self.0) || self.key() == "escape";
        // Only that of the tabs: the others go on to the next field.
        let is_own = is_own || (self.key() == "tab" && (!self.holds("mod") || self.holds("alt")));
        is_own || (!keys::are_here() && self.is_of_host())
    }

    /// Whether it writes something where text is typed.
    fn types(&self) -> bool {
        let is_sign = self.key().chars().count() == 1 || self.key() == "space";
        let is_pad = self.is_on_pad() && self.key() != "numenter";
        (is_sign || is_pad) && !self.holds("mod") && !self.holds("alt")
    }

    /// Whether a field for text has a use for it that comes first.
    fn is_texts(&self) -> bool {
        let (ctrl, alt, shift) = (self.holds("mod"), self.holds("alt"), self.holds("shift"));
        let key = self.key();
        let is_function = key.len() > 1 && key.starts_with('f') && key[1..].parse::<u8>().is_ok();
        match (ctrl, alt) {
            (false, false) => !is_function,
            (true, false) => {
                ["left", "right", "home", "end", "backspace"].contains(&key)
                    || (!shift && ["a", "c", "v", "x", "enter"].contains(&key))
            }
            _ => false,
        }
    }

    /// Whether the grid goes through its lines with it.
    fn is_grids(&self) -> bool {
        let goes = ["up", "down", "pageup", "pagedown", "home", "end"].contains(&self.key());
        (goes && !self.holds("alt")) || &*self.0 == "enter"
    }

    /// Whether it moves handles on the picture.
    fn is_hands(&self) -> bool {
        let is_held = self.holds("mod") || self.holds("alt");
        let arrows = ["left", "right", "up", "down"].contains(&self.key());
        !is_held && (arrows || ["pageup", "pagedown", "enter", "delete"].contains(&self.key()))
    }

    /// Whether a panel may keep it for itself.
    pub fn is_panels(&self) -> bool {
        self.is_texts() || self.is_grids()
    }

    /// As it is printed on the keyboard.
    pub fn label(&self) -> String {
        let name = |key: &str| {
            if let Some(pad) = key.strip_prefix("num") {
                let sign = PAD.iter().find(|(name, _)| *name == pad).map_or(pad, |(_, sign)| sign);
                return format!("Num {sign}");
            }
            match key {
                "mod" if nsh_core::element::apple_keys() => "Cmd".to_owned(),
                "mod" => "Ctrl".to_owned(),
                "pagedown" => "PageDown".to_owned(),
                "pageup" => "PageUp".to_owned(),
                key => key[..1].to_uppercase() + &key[1..],
            }
        };
        self.0.split('+').map(name).collect::<Vec<_>>().join("+")
    }

    /// The key pressed. A letter is the one the keyboard types, or when it
    /// types another script, the one it is printed on: with Thai on they are
    /// the same keys.
    pub fn pressed(event: &KeyEvent) -> Option<Self> {
        let mut signs = event.key.chars();
        let letter = match (signs.next(), signs.next()) {
            (Some(sign), None) if sign.is_ascii_alphabetic() => Some(sign.to_ascii_lowercase().to_string()),
            _ => None,
        };
        let code = &*event.code;
        let place = || {
            if let Some(name) = code.strip_prefix("Key").or_else(|| code.strip_prefix("Digit")) {
                return Some(name.to_lowercase());
            }
            let sign = match code {
                "Minus" => "-",
                "Equal" => "=",
                "BracketLeft" => "[",
                "BracketRight" => "]",
                "Backslash" => "\\",
                "Semicolon" => ";",
                "Quote" => "'",
                "Backquote" => "`",
                "Comma" => ",",
                "Period" => ".",
                "Slash" => "/",
                "Space" => "space",
                _ => return None,
            };
            Some(sign.to_owned())
        };
        let named = || {
            let name = event.key.strip_prefix("Arrow").unwrap_or(&event.key);
            Some(if name == " " { "space".to_owned() } else { name.to_lowercase() })
        };
        let key = letter.or_else(place).or_else(named)?;
        let held = event.modifiers;
        if held.cmd != (held.cmd && nsh_core::element::apple_keys()) {
            return None;
        }
        Self::new(held.ctrl || held.cmd, held.alt, held.shift, &key).0.parse().ok()
    }
}

/// What the user changed: all the keys of a command in a place, by the names
/// of both. Names this version does not know stay as they are.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Hotkeys(BTreeMap<String, Vec<String>>);

impl Display for Hotkeys {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&serde_json::to_string(&self.0).unwrap_or_default())
    }
}

impl FromStr for Hotkeys {
    type Err = ();

    fn from_str(text: &str) -> Result<Self, ()> {
        serde_json::from_str(text).map(Self).map_err(|_| ())
    }
}

fn name(command: Command, place: Where) -> String {
    let named = Command::ALL.iter().find(|(one, _)| *one == command);
    format!("{place} {}", named.map_or("", |(_, name)| name))
}

/// The keys a command has to begin with.
fn first(command: Command, place: Where) -> Vec<Stroke> {
    let here = command.shortcuts().iter().filter(|(_, at)| *at == place);
    // A test sees to it that each is one where there is a host.
    here.filter_map(|(keys, _)| keys.parse().ok()).collect()
}

/// A command in a place, with one of its keys there.
#[derive(Debug, Clone, PartialEq)]
pub struct Hotkey {
    pub command: Command,
    pub place: Where,
    /// Nothing where it has none, but could.
    pub stroke: Option<Stroke>,
}

/// All keys as they are now.
#[derive(Debug, PartialEq)]
pub struct Table {
    /// Every command at least once, by place.
    pub all: Vec<Hotkey>,
    /// What does the same wherever the keyboard is.
    fixed: Vec<(Stroke, Command)>,
    /// The others, for each of [`PLACES`].
    panels: [Vec<(Stroke, Command)>; 7],
}

/// Why a key cannot be one of a place.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Refused {
    /// It writes a letter there.
    Types,
    /// Other programs would lose it.
    TooPlain,
}

impl Table {
    fn new(keys: &Hotkeys) -> Self {
        let changed = |command, place| {
            let strokes = keys.0.get(&name(command, place))?;
            Some(strokes.iter().filter_map(|text| text.parse().ok()).collect::<Vec<Stroke>>())
        };
        let places = || Where::ALL.into_iter().map(|(place, _)| place);
        let has_updates = cfg!(test) || updates::are_possible();
        let is_here = |command: &Command| *command != Command::CheckForUpdates || has_updates;
        let commands = || Command::ALL.iter().map(|(command, _)| *command).filter(is_here);
        let each = || places().flat_map(|place| commands().map(move |command| (place, command)));
        // What the user chose comes before a key that is new in this version.
        let mut taken = HashSet::new();
        let mut chosen = Vec::new();
        for (place, command) in each() {
            if let Some(mut strokes) = changed(command, place) {
                strokes.retain(|stroke| taken.insert((place, stroke.clone())));
                chosen.push(((place, command), strokes));
            }
        }
        let mut all = Vec::new();
        for (place, command) in each() {
            let first = first(command, place);
            let is_first_here = !first.is_empty();
            let own = chosen.iter().find(|(of, _)| *of == (place, command)).map(|(_, strokes)| strokes.clone());
            let is_known = is_first_here || own.is_some();
            let strokes =
                own.unwrap_or_else(|| first.into_iter().filter(|s| !taken.contains(&(place, s.clone()))).collect());
            let is_nowhere = || {
                place == Everywhere
                    && command.shortcuts().is_empty()
                    && !chosen.iter().any(|((_, one), strokes)| *one == command && !strokes.is_empty())
            };
            if strokes.is_empty() && ((is_known && is_first_here) || is_nowhere()) {
                all.push(Hotkey { command, place, stroke: None });
            }
            all.extend(strokes.into_iter().map(|stroke| Hotkey { command, place, stroke: Some(stroke) }));
        }
        let mut panels = PLACES.map(|place| works(&all, place));
        let fixed: Vec<_> =
            panels[0].iter().filter(|one| panels.iter().all(|panel| panel.contains(one))).cloned().collect();
        panels.iter_mut().for_each(|panel| panel.retain(|one| !fixed.contains(one)));
        Self { all, fixed, panels }
    }

    /// What works while `place` has the keyboard.
    fn at(&self, place: Option<Place>) -> &[(Stroke, Command)] {
        &self.panels[PLACES.iter().position(|one| *one == place).unwrap_or(0)]
    }

    pub fn strokes(&self, command: Command, place: Where) -> Vec<Stroke> {
        let own = self.all.iter().filter(|one| one.command == command && one.place == place);
        own.filter_map(|one| one.stroke.clone()).collect()
    }

    /// The one menus print: one that works in as many places as there are,
    /// and that is on every keyboard, if there is such a one. Many have no
    /// number pad.
    pub fn main(&self, command: Command, order: &[Where]) -> Option<&Stroke> {
        let of = |place: &Where| {
            let place = *place;
            let here = self.all.iter().filter(move |one| one.command == command && one.place == place);
            here.filter_map(|one| one.stroke.as_ref())
        };
        let each = || order.iter().flat_map(of);
        each().find(|stroke| !stroke.is_on_pad()).or_else(|| each().next())
    }

    /// The command that has `stroke` in the same place.
    pub fn holder(&self, stroke: &Stroke, place: Where) -> Option<Command> {
        let is_it = |one: &&Hotkey| one.place == place && one.stroke.as_ref() == Some(stroke);
        self.all.iter().find(is_it).map(|one| one.command)
    }

    /// Where the key does something else than `command`, though it is this
    /// command's in `place`: a panel's own keys come first.
    pub fn hidden_by(&self, stroke: &Stroke, place: Where, command: Command) -> Option<(Where, Command)> {
        let first = |panel: &Option<Place>| {
            let looked = Where::of(*panel);
            let at = looked.iter().position(|one| *one == place)?;
            let holder =
                |at: &Where| self.holder(stroke, *at).filter(|other| *other != command).map(|other| (*at, other));
            looked[..at].iter().find_map(holder)
        };
        PLACES.iter().find_map(first)
    }
}

/// What each key does while `place` has the keyboard.
fn works(all: &[Hotkey], place: Option<Place>) -> Vec<(Stroke, Command)> {
    let mut known = HashSet::new();
    let mut found = Vec::new();
    for from in Where::of(place) {
        for Hotkey { command, stroke, .. } in all.iter().filter(|one| one.place == *from) {
            let Some(stroke) = stroke else { continue };
            let is_handed_on = match place {
                Some(Place::Grid) => matches!(from, Audio | Everywhere),
                Some(Place::Picture) => true,
                _ => *from == Everywhere,
            };
            let is_panels = match place {
                Some(Place::Grid) => stroke.is_grids(),
                Some(Place::Text | Place::Translation) => stroke.is_texts(),
                Some(Place::Picture) => stroke.is_hands(),
                // It may be typed into a field.
                None => stroke.is_on_pad() && stroke.is_texts(),
                _ => false,
            };
            // Whether there is a sound is asked when it is pressed.
            if !(is_handed_on && is_panels) && known.insert((stroke.clone(), is_timing(*from, stroke))) {
                found.push((stroke.clone(), *command));
            }
        }
    }
    found
}

/// Whether it is one of the keys for timing on the number pad.
fn is_timing(place: Where, stroke: &Stroke) -> bool {
    place == Always && stroke.is_on_pad() && stroke.is_texts()
}

/// Whether `stroke` can be a key of `place`.
pub fn refused(stroke: &Stroke, place: Where) -> Option<Refused> {
    match place {
        Text | Translation if stroke.types() => Some(Refused::Types),
        Always if stroke.types() && !stroke.is_on_pad() => Some(Refused::Types),
        System if (stroke.is_texts() || stroke.is_of_host()) => Some(Refused::TooPlain),
        _ => None,
    }
}

/// The keys the user has, and what can be done with them.
#[derive(Clone, Copy, PartialEq)]
pub struct Keys {
    kept: Kept<Hotkeys>,
    table: Memo<Rc<Table>>,
    /// A key only the host could tell of, while one is asked for.
    told: Signal<Option<Stroke>>,
}

impl Keys {
    pub fn new(settings: Settings) -> Self {
        let kept = settings.hotkeys;
        Self { kept, table: computed(move || Rc::new(kept.with(Table::new))), told: signal(None) }
    }

    pub fn table(&self) -> Rc<Table> {
        self.table.get()
    }

    pub fn is_first(&self, command: Command) -> bool {
        self.kept.with(|keys| Where::ALL.iter().all(|(place, _)| !keys.0.contains_key(&name(command, *place))))
    }

    /// Gives `command` these keys in `place`; others lose them there.
    fn put(keys: &mut Hotkeys, command: Command, place: Where, strokes: &[Stroke]) {
        let now = Table::new(keys);
        let mut write = |command, strokes: &[Stroke]| {
            let texts = strokes.iter().map(ToString::to_string).collect();
            if *strokes == first(command, place) {
                keys.0.remove(&name(command, place));
            } else {
                keys.0.insert(name(command, place), texts);
            }
        };
        for stroke in strokes {
            if let Some(other) = now.holder(stroke, place).filter(|other| *other != command) {
                let mut left = now.strokes(other, place);
                left.retain(|one| !strokes.contains(one));
                write(other, &left);
            }
        }
        write(command, strokes);
    }

    /// Makes `stroke` a key of `command` in `place`, instead of `old`.
    pub fn give(&self, command: Command, place: Where, stroke: &Stroke, old: Option<&(Where, Stroke)>) {
        self.kept.update(|keys| {
            let mut strokes = Table::new(keys).strokes(command, place);
            let at = strokes.iter().position(|one| old.is_some_and(|(from, old)| *from == place && one == old));
            strokes.retain(|one| one != stroke);
            match at.and_then(|at| strokes.get_mut(at)) {
                Some(one) if old.is_some_and(|(_, old)| old == one) => *one = stroke.clone(),
                _ => strokes.push(stroke.clone()),
            }
            Self::put(keys, command, place, &strokes);
        });
        if let Some((from, old)) = old.filter(|(from, _)| *from != place) {
            self.take(command, *from, old);
        }
    }

    pub fn take(&self, command: Command, place: Where, stroke: &Stroke) {
        self.kept.update(|keys| {
            let mut strokes = Table::new(keys).strokes(command, place);
            strokes.retain(|one| one != stroke);
            Self::put(keys, command, place, &strokes);
        });
    }

    /// The commands that lose a key when `command` gets its first ones back.
    pub fn losers(&self, command: Command) -> Vec<(Stroke, Command)> {
        let table = self.table.get();
        let firsts =
            Where::ALL.into_iter().flat_map(|(place, _)| first(command, place).into_iter().map(move |s| (place, s)));
        firsts
            .filter_map(|(place, stroke)| {
                let holder = table.holder(&stroke, place).filter(|other| *other != command)?;
                Some((stroke, holder))
            })
            .collect()
    }

    pub fn reset(&self, command: Command) {
        self.kept.update(|keys| {
            for (place, _) in Where::ALL {
                Self::put(keys, command, place, &first(command, place));
            }
        });
    }

    pub fn reset_all(&self) {
        self.kept.set(Hotkeys::default());
    }

    /// Takes over the keys of Aegisub's `hotkey.json`. How many of them do
    /// something here, or nothing if it is no such file.
    pub fn copy(&self, json: &str) -> Option<usize> {
        let mut keys = self.kept.get_untracked();
        let count = copy(&mut keys, json);
        if count.is_some() {
            self.kept.set(keys);
        }
        count
    }
}

/// The places as `hotkey.json` names them. That of the styling assistant is
/// not here yet.
const CONTEXTS: [(&str, Where); 7] = [
    ("Always", Always),
    ("Default", Everywhere),
    ("Audio", Audio),
    ("Subtitle Grid", Grid),
    ("Subtitle Edit Box", Text),
    ("Translation Assistant", Translation),
    ("Video", Slider),
];

/// Keys KaniSub adds to those of `hotkey.json`.
const OURS: [(Command, Where, &str); 3] = [
    (Command::Delete, Everywhere, "delete"),
    (Command::NextLine, Everywhere, "mod+down"),
    (Command::PreviousLine, Everywhere, "mod+up"),
];

fn copy(keys: &mut Hotkeys, json: &str) -> Option<usize> {
    let theirs: BTreeMap<String, serde_json::Value> = serde_json::from_str(json).ok()?;
    let known = |context: &str| CONTEXTS.iter().find(|(theirs, _)| *theirs == context).map(|(_, place)| *place);
    let mut found = Vec::<((Command, Where), Vec<Stroke>)>::new();
    let mut is_one = false;
    for (context, commands) in &theirs {
        let (Some(place), Some(commands)) = (known(context), commands.as_object()) else { continue };
        is_one = true;
        for (theirs, strokes) in commands {
            let Some((command, _)) = Command::ALL.iter().find(|(_, name)| *name == theirs) else { continue };
            let strokes =
                strokes.as_array().into_iter().flatten().filter_map(|stroke| theirs_as_ours(stroke.as_str()?));
            let strokes: Vec<_> = strokes
                .filter(|stroke| {
                    // What is a key everywhere need not be one of a panel too.
                    let is_anywhere = place != Everywhere && first(*command, Everywhere).contains(stroke);
                    refused(stroke, place).is_none() && !is_anywhere
                })
                .collect();
            match found.iter_mut().find(|(of, _)| *of == (*command, place)) {
                Some((_, all)) => all.extend(strokes),
                None => found.push(((*command, place), strokes)),
            }
        }
    }
    // The keys KaniSub added stay unless the file uses them.
    let used: HashSet<_> = found.iter().flat_map(|((_, place), s)| s.iter().map(|s| (*place, s.clone()))).collect();
    for ((command, place), strokes) in &mut found {
        let added =
            OURS.iter().filter(|(one, at, _)| one == command && at == place).map(|(.., key)| Stroke((*key).into()));
        strokes.extend(added.filter(|stroke| !used.contains(&(*place, stroke.clone()))));
        let mut known = HashSet::new();
        strokes.retain(|stroke| known.insert(stroke.clone()));
        // In the order they were in, which is the one menus print.
        let first = first(*command, *place);
        if known == first.iter().cloned().collect() {
            *strokes = first;
        }
    }
    if is_one {
        for ((command, place), strokes) in &found {
            Keys::put(keys, *command, *place, strokes);
        }
    }
    is_one.then_some(used.len())
}

/// `Ctrl-Shift-KP_2` as it is written here.
fn theirs_as_ours(text: &str) -> Option<Stroke> {
    let (held, key) = match text.strip_suffix("--") {
        Some(held) => (held, "-"),
        None => text.rsplit_once('-').filter(|(_, key)| !key.is_empty()).unwrap_or(("", text)),
    };
    let has = |name| held.split('-').any(|one| one == name);
    let key = key.to_lowercase();
    let key = match key.strip_prefix("kp_") {
        Some(name) => format!("num{name}"),
        None if key == "back" => "backspace".to_owned(),
        None => key,
    };
    Stroke::new(has("Ctrl"), has("Alt"), has("Shift"), &key).0.parse().ok()
}

/// Binds the keyboard.
pub fn bind(editor: Editor) {
    let bind = move |stroke: &Stroke, command: Command, place: Option<Place>| {
        if stroke.is_of_host() {
            return;
        }
        let is_typing = matches!(place, Some(Place::Text | Place::Translation));
        let options = KeyOptions {
            when: if stroke.is_texts() && !is_typing { When::NotEditing } else { When::Always },
            repeat: command.repeats(),
            // The text field has an undo of its own; the script's includes it.
            over_focused: true.into(),
            ..KeyOptions::default()
        };
        // Delete and the like are about the lines, not about a tool.
        let is_lines = place.is_none() && stroke.is_texts();
        on_key_with(&stroke.0, options, move |_| {
            if !(is_lines && editor.tools.has_keyboard.get_untracked()) {
                command.run(editor);
            }
        });
    };
    // A dialog has all keys for itself.
    let is_open = computed(move || editor.modal.with(Option::is_some));
    effect(move || {
        if is_open.get() {
            return;
        }
        for (stroke, command) in &editor.keys.table().fixed {
            bind(stroke, *command, None);
        }
    });
    let at = computed(move || editor.keyboard.get());
    effect(move || {
        let at = at.get();
        if is_open.get() {
            return;
        }
        for (stroke, command) in editor.keys.table().at(at) {
            bind(stroke, *command, at);
        }
    });
    listen(editor);
}

/// What the keys only the host can tell of do now.
fn of_host(editor: Editor) -> Vec<(Stroke, Command)> {
    // Digits are typed in dialogs and in tools.
    let is_timed = editor.audio.is_open() && !editor.tools.has_keyboard.get();
    let place = editor.keyboard.get();
    let table = editor.keys.table();
    if editor.modal.with(Option::is_some) {
        return Vec::new();
    }
    let mut found: Vec<(Stroke, Command)> = Vec::new();
    for from in Where::of(place) {
        for Hotkey { command, stroke, .. } in table.all.iter().filter(|one| one.place == *from) {
            let Some(stroke) = stroke.as_ref().filter(|stroke| stroke.is_of_host()) else { continue };
            let works = if is_timing(*from, stroke) { is_timed } else { works_at(&table, place, stroke, *command) };
            // Quitting is nsh's.
            if works
                && !found.iter().any(|(known, _)| known == stroke)
                && !(*command == Command::Quit && !stroke.is_on_pad())
            {
                found.push((stroke.clone(), *command));
            }
        }
    }
    found
}

fn works_at(table: &Table, place: Option<Place>, stroke: &Stroke, command: Command) -> bool {
    table.fixed.iter().chain(table.at(place)).any(|(one, does)| one == stroke && *does == command)
}

/// Does what the number pad asks for wherever the keyboard is, where the host
/// can tell its keys from the digits above the letters.
fn listen(editor: Editor) {
    let now = computed(move || of_host(editor));
    effect(move || {
        let quits = editor.keys.table().holder(&Stroke("mod+q".into()), Everywhere) == Some(Command::Quit);
        keys::take(now.with(|now| now.iter().map(|(stroke, _)| stroke.to_string()).collect()), quits);
    });
    spawn(async move {
        loop {
            let (keys, is_repeat) = keys::next().await;
            let stroke = Stroke(keys.into());
            let does = now.with_untracked(|now| now.iter().find(|(one, _)| *one == stroke).map(|(_, does)| *does));
            match does {
                Some(command) if !is_repeat || command.repeats() => command.run(editor),
                None if !is_repeat => editor.keys.told.set(Some(stroke)),
                _ => {}
            }
        }
    });
}

/// Plays and pauses, or what else has such keys, from any program, while the
/// user wants that.
pub fn bind_everywhere(window: Window) {
    let wanted = computed(move || {
        let table = window.keys.table();
        let each = table.all.iter().filter(|one| one.place == System);
        let each = each.filter_map(|one| Some((one.stroke.clone()?, one.command)));
        if window.settings.global_play_key.get() { each.collect::<Vec<_>>() } else { Vec::new() }
    });
    effect(move || {
        for (stroke, command) in wanted.get() {
            let run = move || command.run(window.editor_now());
            let free = nsh_core::element::desktop::register_global_shortcut(&stroke.0, run);
            spawn(async move {
                let free = free.await;
                log::info!("global key {stroke} registered: {free}");
                if !free {
                    window.editor_now().status.set(Status::KeyTaken(stroke));
                }
            });
        }
    });
}

/// All keys but Tab, which goes on to the next control: a rule for all of them
/// would take that too.
fn every_key() -> impl Iterator<Item = Keystroke> {
    let signs = ('a'..='z').chain('0'..='9').chain("-=[]\\;'`,./*+".chars()).map(Key::Char);
    let named = [
        Key::Char(' '),
        Key::Enter,
        Key::Escape,
        Key::Backspace,
        Key::Delete,
        Key::Insert,
        Key::Up,
        Key::Down,
        Key::Left,
        Key::Right,
        Key::Home,
        Key::End,
        Key::PageUp,
        Key::PageDown,
    ];
    let keys = signs.chain(named).chain((1..=24).map(Key::F));
    let tabs = [false, true]
        .map(|shift| Keystroke { modifiers: Modifiers { ctrl: true, shift, ..Modifiers::default() }, key: Key::Tab });
    let keys = keys.flat_map(|key| {
        (0..16).map(move |held| {
            let has = |bit: u8| held & (1 << bit) != 0;
            let modifiers = Modifiers { ctrl: has(0), alt: has(1), shift: has(2), cmd: has(3), ..Modifiers::default() };
            Keystroke { modifiers, key }
        })
    });
    keys.chain(tabs)
}

/// A field that takes the next key pressed while it has the keyboard, and
/// shows it. Escape leaves it by `leave`, Tab goes on.
pub fn recorder(
    editor: Editor,
    this: ElementRef,
    value: impl Fn() -> Option<Stroke> + Copy + 'static,
    label: impl Fn() -> String + Copy + 'static,
    empty: impl Fn() -> String + Copy + 'static,
    take: impl Fn(Stroke) + Copy + 'static,
    leave: impl Fn() + 'static,
) -> View {
    use crate::theme::*;
    let focused = signal(false);
    let told = editor.keys.told;
    effect(move || {
        if !focused.get() {
            return;
        }
        // The keys are its own, the host's too.
        nsh_core::element::suspend_shortcuts();
        keys::ask(true);
        cleanup(|| keys::ask(false));
    });
    effect(move || {
        if let Some(stroke) = told.get().filter(|_| focused.get()) {
            told.set(None);
            take(stroke);
        }
    });
    let shown = move || value().map_or_else(empty, |stroke| stroke.label());
    crate::widgets::field()
        .element_ref(&this)
        .focusable(true)
        .on_press(move |_: &()| this.focus())
        .role(AccessibilityRole::Button)
        .label(label)
        .accessibility_value(move || AccessibilityValue {
            text: Some(value().map_or_else(String::new, |stroke| stroke.label()).into()),
            ..AccessibilityValue::default()
        })
        .capture_keys(KeyCapture::keys(every_key()))
        .px(px(6.0))
        .border_color(move || if focused.get() { ACCENT } else { FIELD_LINE })
        .on_focus(move || {
            told.set(None);

            focused.set(true);
        })
        .on_blur(move || focused.set(false))
        .on_key_down(move |event: &KeyEvent| {
            if event.repeat {
                return;
            }
            if &*event.key == "Escape" {
                return leave();
            }
            if let Some(stroke) = Stroke::pressed(event) {
                take(stroke);
            }
        })
        .child(
            text(shown)
                .text_size(SMALL)
                .truncate()
                .flex_1()
                .text_color(move || if value().is_some() { TEXT } else { FAINT }),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(keys: &Hotkeys) -> Table {
        keys::promise();
        Table::new(keys)
    }

    fn command(name: &str) -> Command {
        Command::ALL.iter().find(|(_, of)| *of == name).unwrap_or_else(|| panic!("no {name}")).0
    }

    fn does(table: &Table, place: Option<Place>, stroke: &str) -> Option<Command> {
        let stroke = Stroke::of(stroke);
        table.fixed.iter().chain(table.at(place)).find(|(one, _)| *one == stroke).map(|(_, command)| *command)
    }

    #[test]
    fn the_first_keys_do_one_thing_in_each_place() {
        let table = table(&Hotkeys::default());
        for (command, _) in Command::ALL {
            // None was lost to another.
            for (keys, place) in command.shortcuts() {
                assert!(table.strokes(*command, *place).contains(&Stroke::of(keys)), "{command:?} {keys}");
                assert_eq!(table.holder(&Stroke::of(keys), *place), Some(*command), "{keys}");
                assert_eq!(refused(&Stroke::of(keys), *place), None, "{keys}");
            }
            assert!(table.all.iter().any(|one| one.command == *command), "{command:?}");
        }
        for place in PLACES {
            let mut here: Vec<_> = table.fixed.iter().chain(table.at(place)).collect();
            here.retain(|(stroke, _)| !stroke.is_of_host());
            let count = here.len();
            here.sort_by(|a, b| a.0.cmp(&b.0));
            here.dedup_by(|a, b| a.0 == b.0);
            assert_eq!(here.len(), count, "{place:?}");
        }
    }

    /// Aegisub's `src/libresrc/default_hotkey.json` (commit b8896988, under
    /// the licence in docs/licensing.md): what it says for commands that are
    /// here already is what they have.
    #[test]
    fn the_first_keys_are_those_of_the_file() {
        let theirs = include_str!("../tests/aegisub_hotkey.json");
        keys::promise();
        let mut keys = Hotkeys::default();
        assert!(copy(&mut keys, theirs).unwrap() > 85);
        assert_eq!(keys, Hotkeys::default());
    }

    #[test]
    fn a_panel_comes_before_the_rest() {
        let table = table(&Hotkeys::default());
        let next = command("video/frame/next");
        assert_eq!(does(&table, Some(Place::Grid), "right"), Some(next));
        assert_eq!(does(&table, Some(Place::Video), "right"), Some(next));
        assert_eq!(does(&table, Some(Place::Audio), "right"), Some(command("time/next")));
        assert_eq!(does(&table, Some(Place::Text), "right"), None);
        // The grid hands on what it has no use for, and keeps what it has.
        assert_eq!(does(&table, Some(Place::Grid), "s"), Some(command("audio/play/selection")));
        assert_eq!(does(&table, Some(Place::Grid), "enter"), None);
        assert_eq!(does(&table, Some(Place::Grid), "mod+down"), None);
        assert_eq!(does(&table, Some(Place::Text), "mod+down"), Some(Command::NextLine));
        assert_eq!(does(&table, Some(Place::Grid), "mod+a"), Some(Command::SelectAll));
        assert_eq!(does(&table, Some(Place::Text), "mod+a"), None);
        for place in PLACES {
            assert_eq!(does(&table, place, "mod+shift+enter"), Some(Command::FitLines), "{place:?}");
        }
        assert_eq!(does(&table, Some(Place::Text), "mod+z"), Some(Command::Undo));
        assert_eq!(does(&table, Some(Place::Translation), "mod+shift+space"), Some(Command::HardSpace));
    }

    #[test]
    fn a_key_given_to_another_is_lost_there_only() {
        let mut keys = Hotkeys::default();
        let save = Stroke::of("mod+s");
        keys::promise();
        Keys::put(&mut keys, Command::Find, Everywhere, std::slice::from_ref(&save));
        let now = table(&keys);
        assert_eq!(now.holder(&save, Everywhere), Some(Command::Find));
        assert_eq!(now.strokes(Command::Save, Everywhere), [Stroke::of("f2")]);
        // Kept as text, with what a newer version may have added.
        let text = keys.to_string().replacen('{', r#"{"moon tool/new":["mod+j"],"#, 1);
        let mut read: Hotkeys = text.parse().unwrap();
        assert_eq!(table(&read), now);
        let firsts = first(Command::Save, Everywhere);
        Keys::put(&mut read, Command::Save, Everywhere, &firsts);
        assert!(table(&read).strokes(Command::Find, Everywhere).is_empty());
        assert!(read.to_string().contains("moon"));
        let firsts = first(Command::Find, Everywhere);
        Keys::put(&mut read, Command::Find, Everywhere, &firsts);
        assert_eq!(table(&read), table(&Hotkeys::default()));
        assert!("[1]".parse::<Hotkeys>().is_err());
    }

    #[test]
    fn keys_of_aegisub_are_read() {
        let one = |text| theirs_as_ours(text).map(|stroke| stroke.to_string());
        keys::promise();
        assert_eq!(one("Ctrl-Shift-KP_2").as_deref(), Some("mod+shift+num2"));
        assert_eq!(one("Ctrl--").as_deref(), Some("mod+-"));
        assert_eq!(one("-").as_deref(), Some("-"));
        assert_eq!(one("PageDown").as_deref(), Some("pagedown"));
        assert_eq!(one("Shift-KP_Add").as_deref(), Some("shift+numadd"));
        assert_eq!(one("Ctrl-Wheel"), None);
        let mut keys = Hotkeys::default();
        assert_eq!(copy(&mut keys, r#"{"Default":{"subtitle/save":["Ctrl-W"],"tool/none":["Ctrl-S"]}}"#), Some(1));
        assert_eq!(table(&keys).strokes(Command::Save, Everywhere), [Stroke::of("mod+w")]);
        assert_eq!(copy(&mut keys, r#"{"a":1}"#), None);
    }

    #[test]
    fn a_letter_is_the_same_key_on_any_keyboard() {
        let pressed = |key: &str, code: &str, shift| {
            let mut event = KeyEvent::default();
            (event.key, event.code) = (key.to_owned().into(), code.to_owned().into());
            event.modifiers.shift = shift;
            Stroke::pressed(&event).map(|stroke| stroke.to_string())
        };
        assert_eq!(pressed("s", "KeyS", false).as_deref(), Some("s"));
        assert_eq!(pressed("ห", "KeyS", false).as_deref(), Some("s"));
        // Where a French keyboard has its A.
        assert_eq!(pressed("a", "KeyQ", false).as_deref(), Some("a"));
        assert_eq!(pressed("!", "Digit1", true).as_deref(), Some("shift+1"));
        assert_eq!(pressed("ArrowRight", "ArrowRight", false).as_deref(), Some("right"));
        assert_eq!(pressed("Delete", "Delete", false).as_deref(), Some("delete"));
        assert_eq!(pressed("Control", "ControlLeft", false), None);
        assert_eq!(pressed("F11", "F11", false), None);
    }
}
