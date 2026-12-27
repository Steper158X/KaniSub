//! The menu bar and the toolbar.
//!
//! The menu bar is drawn by the app rather than by Windows: the system's own
//! has no dark version, nsh's GPUI target has none to give, and a browser
//! tab has none either. One bar serves all three.

use kanisub_core::{
    edit::{Join, SortBy},
    karaoke::Kind,
};
use nsh_base::{
    ContextMenuEvents, MenuEvent, context_menu,
    editor::{EditorApi, EditorCommand, EditorContextMenuEvent},
    menu, menu_item, menu_separator, submenu,
};
use nsh_core::{keymap::When, overlay::Align, prelude::*};

use crate::{
    audio::AudioCommand as Sound,
    check::Checks,
    command::{
        Command::{self, *},
        LONG,
    },
    editor::Editor,
    glossary::{Term, original_items},
    grid::Column,
    icons::{Icon, icon},
    layout::Layout,
    platform::updates,
    programs::Review,
    settings::{Kept, Settings, Tags, languages as languages_there},
    spelling::word_items,
    theme::{self, *},
    translation::Translate,
    video::{TableKind, VideoCommand as Picture, VisualCommand as Visual},
    widgets::{divider, hint, icon_button, popup},
};

/// What a menu is made of.
enum Entry {
    Do(Command),
    /// A line between groups.
    Line,
    More(fn() -> String, &'static [Entry]),
    /// The files opened last.
    Recents,
    /// One of the sounds in the open file.
    Tracks,
    /// How many of the other lines show over the sound.
    Others,
    /// Something kept on or off.
    Switch(fn() -> String, fn(Editor) -> Kept<bool>),
    /// There while the user wants a glossary.
    OfGlossary(&'static [Entry]),
}

use Entry::{Do, Line, More, OfGlossary, Others, Recents, Switch, Tracks};

const FILE: &[Entry] = &[
    Do(New),
    Do(Open),
    Recents,
    Do(FromVideo),
    Do(OpenCopy),
    Do(Reopen),
    Line,
    Do(Save),
    Do(SaveAs),
    Do(SaveAll),
    Line,
    Do(Properties),
    Do(Attachments),
    Do(Fonts),
    Line,
    Do(ShowInFolder),
    Do(CopyPath),
    Line,
    Do(CloseTab),
    Do(CloseOthers),
    Do(Quit),
];
const EDIT: &[Entry] = &[
    Do(Undo),
    Do(Redo),
    Line,
    Do(Cut),
    Do(Copy),
    Do(Paste),
    Do(PasteOver),
    Do(SelectAll),
    Do(SelectVisible),
    Line,
    Do(Find),
    Do(FindNext),
    Do(FindReplace),
    Do(SelectLines),
];
const SUBTITLE: &[Entry] = &[
    Do(Styles),
    Do(Spelling),
    More(|| t!("menu.wide"), WIDE),
    Line,
    More(|| t!("menu.insert"), INSERT),
    Do(Duplicate),
    Do(Delete),
    Line,
    More(|| t!("menu.split"), SPLIT),
    More(|| t!("menu.join"), JOIN),
    Do(Recombine),
    Line,
    More(|| t!("menu.sort_all"), &sorting(false)),
    More(|| t!("menu.sort_selected"), &sorting(true)),
    Do(Swap),
    Do(MoveUp),
    Do(MoveDown),
    Line,
    Do(PreviousLine),
    Do(NextLine),
];
const WIDE: &[Entry] = &[Do(NextWide), Do(FitLines), Do(FitAll)];
const INSERT: &[Entry] = &[Do(InsertBefore), Do(Insert), Do(InsertBeforeAtTime), Do(InsertAtTime)];
const SPLIT: &[Entry] = &[
    Do(SplitKeep),
    Do(SplitEstimate),
    Do(SplitAtFrame),
    Line,
    Do(SplitBefore),
    Do(SplitAfter),
    Line,
    Do(SplitKaraoke),
];
const JOIN: &[Entry] =
    &[Do(Command::Join(Join::Texts)), Do(Command::Join(Join::First)), Do(Command::Join(Join::Karaoke))];
const TIMING: &[Entry] = &[
    Do(Shift),
    Do(PostProcess),
    Do(KanjiTimer),
    Line,
    Do(SnapStart),
    Do(SnapEnd),
    Do(SnapScene),
    Do(MoveToFrame),
    More(|| t!("menu.continuous"), CONTINUOUS),
    Line,
    Do(Audio(Sound::LeadBoth)),
    Do(Audio(Sound::LeadIn)),
    Do(Audio(Sound::LeadOut)),
    Line,
    Do(Audio(Sound::Longer)),
    Do(Audio(Sound::Shorter)),
    Do(Audio(Sound::StartLater)),
    Do(Audio(Sound::StartEarlier)),
];
const AUDIO_MENU: &[Entry] = &[
    Do(Audio(Sound::Open)),
    Do(Video(Picture::OpenSound)),
    Do(Audio(Sound::Close)),
    Tracks,
    Line,
    Do(Audio(Sound::Spectrum)),
    Do(Audio(Sound::Waveform)),
    Line,
    More(|| t!("menu.play"), PLAY),
    More(|| t!("menu.commit"), COMMIT),
    Do(Audio(Sound::GoTo)),
    Do(Audio(Sound::GoToStart)),
    Do(Audio(Sound::GoToEnd)),
    Line,
    Do(Audio(Sound::Karaoke)),
    Line,
    Do(Audio(Sound::AutoCommit)),
    Do(Audio(Sound::AutoNext)),
    Do(Audio(Sound::AutoScroll)),
    Switch(|| t!("audio.snap"), |editor| editor.audio.options.snap),
    Switch(|| t!("audio.keyframes"), |editor| editor.audio.options.keyframes),
    Switch(|| t!("audio.karaoke_keyframes"), |editor| editor.audio.options.karaoke_keyframes),
    Switch(|| t!("audio.wheel_zooms"), |editor| editor.audio.options.wheel_zooms),
    Switch(|| t!("audio.hover_focus"), |editor| editor.audio.options.focus),
    Others,
    Line,
    Do(Audio(Sound::Blank)),
    Do(Audio(Sound::Noise)),
];
const PLAY: &[Entry] = &[
    Do(Audio(Sound::PlayLine)),
    Do(Audio(Sound::PlaySelection)),
    Do(Audio(Sound::PlayOrStop)),
    Line,
    Do(Audio(Sound::PlayBefore)),
    Do(Audio(Sound::PlayAfter)),
    Do(Audio(Sound::PlayFirst)),
    Do(Audio(Sound::PlayLast)),
    Do(Audio(Sound::PlayToEnd)),
    Line,
    Do(Audio(Sound::Stop)),
];
const COMMIT: &[Entry] = &[
    Do(Audio(Sound::Commit)),
    Do(Audio(Sound::CommitNext)),
    Do(Audio(Sound::CommitDefault)),
    Do(Audio(Sound::CommitStay)),
];
const CONTINUOUS: &[Entry] = &[Do(CloseBefore), Do(CloseAfter)];
const VIDEO_MENU: &[Entry] = &[
    Do(Video(Picture::Open)),
    Do(Video(Picture::Blank)),
    Do(Video(Picture::Close)),
    Do(Video(Picture::Details)),
    Do(Video(Picture::SaveFonts)),
    Line,
    Do(Video(Picture::OpenTable(TableKind::Timecodes))),
    Do(Video(Picture::CloseTable(TableKind::Timecodes))),
    Do(Video(Picture::OpenTable(TableKind::Keyframes))),
    Do(Video(Picture::CloseTable(TableKind::Keyframes))),
    Line,
    Do(Video(Picture::Enlarge)),
    Do(Video(Picture::Fill)),
    More(|| t!("menu.zoom"), ZOOM),
    Do(Video(Picture::AutoScroll)),
    Line,
    More(|| t!("menu.visual"), VISUAL),
    Do(Video(Picture::Visual(Visual::CopyPlace))),
    Line,
    Do(PlayPause),
    Do(PlayLine),
    Do(Video(Picture::Stop)),
    Line,
    Do(Jump),
    Do(ToStart),
    Do(ToEnd),
    Line,
    Do(Step(-1)),
    Do(Step(1)),
    Do(PreviousEdge),
    Do(NextEdge),
    Do(Video(Picture::PreviousKey)),
    Do(Video(Picture::NextKey)),
    Do(Step(-LONG)),
    Do(Step(LONG)),
    Line,
    Do(Slider),
];
const VISUAL: &[Entry] = &[
    Do(Video(Picture::Visual(Visual::TOOLS[0]))),
    Do(Video(Picture::Visual(Visual::TOOLS[1]))),
    Do(Video(Picture::Visual(Visual::TOOLS[2]))),
    Do(Video(Picture::Visual(Visual::TOOLS[3]))),
    Do(Video(Picture::Visual(Visual::TOOLS[4]))),
    Do(Video(Picture::Visual(Visual::TOOLS[5]))),
    Do(Video(Picture::Visual(Visual::TOOLS[6]))),
    More(|| t!("menu.vector_clip"), VECTOR_CLIP),
    Line,
    Do(Video(Picture::Visual(Visual::ToggleMove))),
    Do(Video(Picture::Visual(Visual::Keyboard))),
    Line,
    Do(Video(Picture::Visual(Visual::Bar))),
];
const VECTOR_CLIP: &[Entry] = &[
    Do(Video(Picture::Visual(Visual::MODES[0]))),
    Do(Video(Picture::Visual(Visual::MODES[1]))),
    Do(Video(Picture::Visual(Visual::MODES[2]))),
    Do(Video(Picture::Visual(Visual::MODES[3]))),
    Do(Video(Picture::Visual(Visual::MODES[4]))),
    Do(Video(Picture::Visual(Visual::MODES[5]))),
    Do(Video(Picture::Visual(Visual::MODES[6]))),
    Do(Video(Picture::Visual(Visual::MODES[7]))),
];
/// On the picture.
const PICTURE: &[Entry] = &[
    Do(Video(Picture::Visual(Visual::CopyPlace))),
    Line,
    More(|| t!("menu.visual"), VISUAL),
    More(|| t!("menu.zoom"), ZOOM),
];
const ZOOM: &[Entry] = &[
    Do(Video(Picture::ZoomIn)),
    Do(Video(Picture::ZoomOut)),
    Line,
    Do(Video(Picture::Fit)),
    Do(Video(Picture::ZoomTo(50))),
    Do(Video(Picture::ZoomTo(100))),
    Do(Video(Picture::ZoomTo(200))),
];
const TOOLS: &[Entry] = &[
    Do(Arrange(Layout::Translation)),
    More(|| t!("menu.original"), ORIGINAL),
    Do(Command::Translate(Translate::NextWaiting)),
    Do(Command::Translate(Translate::Finish)),
    More(|| t!("menu.proposals"), PROPOSALS),
    OfGlossary(&[Line, Do(Command::Term(Term::Open)), Do(Command::Term(Term::Add)), Do(Command::Term(Term::Insert))]),
    Line,
    Do(Command::Check(Checks::Open)),
    Do(Command::Check(Checks::Next)),
    Do(Command::Check(Checks::Previous)),
    Do(Command::Check(Checks::Fine)),
    Line,
    Do(Preferences),
];
const ORIGINAL: &[Entry] = &[Do(Command::Translate(Translate::FromFile)), Do(Command::Translate(Translate::FromText))];
const PROPOSALS: &[Entry] = &[
    Do(Command::Review(Review::TakeNext)),
    Do(Command::Review(Review::Take)),
    Do(Command::Review(Review::Change)),
    Do(Command::Review(Review::ThrowAway)),
    Do(Command::Review(Review::Next)),
    Line,
    Do(Command::Review(Review::TakeChosen)),
    Do(Command::Review(Review::TakeAll)),
    Do(Command::Review(Review::ThrowAwayChosen)),
    Do(Command::Review(Review::ThrowAwayAll)),
];
/// About a tab.
const TAB: &[Entry] = &[Do(Save), Line, Do(CloseTab), Do(CloseOthers), Line, Do(ShowInFolder), Do(CopyPath)];
/// About a text.
const ADD: &[Entry] = &[Do(Command::Term(Term::Add))];
const IN_TEXT: &[Entry] = &[OfGlossary(ADD), Do(SplitKeep), Do(SplitEstimate), Do(SplitAtFrame)];
const HELP: &[Entry] =
    &[Do(Video(Picture::Visual(Visual::Help))), Do(Audio(Sound::KaraokeHelp)), Line, Do(CheckForUpdates), Do(About)];
/// About the selected lines.
const LINES: &[Entry] = &[
    Do(InsertBefore),
    Do(Insert),
    Do(InsertBeforeAtTime),
    Do(InsertAtTime),
    Line,
    Do(Duplicate),
    Do(SplitBefore),
    Do(SplitAfter),
    Do(SplitKaraoke),
    Do(FitLines),
    Line,
    Do(Swap),
    More(|| t!("menu.join"), JOIN),
    More(|| t!("menu.continuous"), CONTINUOUS),
    Do(Recombine),
    More(|| t!("menu.sort_selected"), &sorting(true)),
    More(|| t!("menu.proposals"), PROPOSALS),
    OfGlossary(&[Do(Command::Term(Term::Leave))]),
    Line,
    Do(Cut),
    Do(Copy),
    Do(Paste),
    Do(PasteOver),
    Line,
    Do(Delete),
];

const fn sorting(only_selected: bool) -> [Entry; 6] {
    [
        Do(Sort(SortBy::Start, only_selected)),
        Do(Sort(SortBy::End, only_selected)),
        Do(Sort(SortBy::Style, only_selected)),
        Do(Sort(SortBy::Actor, only_selected)),
        Do(Sort(SortBy::Effect, only_selected)),
        Do(Sort(SortBy::Layer, only_selected)),
    ]
}

/// What entries are called that are no commands.
#[cfg(test)]
pub fn names() -> Vec<String> {
    fn of(entries: &[Entry], names: &mut Vec<String>) {
        for entry in entries {
            match entry {
                More(name, inside) => {
                    names.push(name());
                    of(inside, names);
                }
                Switch(name, _) => names.push(name()),
                OfGlossary(inside) => of(inside, names),
                Do(_) | Line | Recents | Tracks | Others => {}
            }
        }
    }
    let mut names = vec![t!("menu.recent"), t!("menu.forget_recent"), t!("theme.system"), t!("language.system")];
    names.extend([t!("audio.track"), t!("audio.others"), t!("audio.others_previous"), t!("audio.others_neighbours")]);
    names.extend(Column::ALL.map(Column::name));
    for menu in [FILE, EDIT, SUBTITLE, TIMING, AUDIO_MENU, VIDEO_MENU, PICTURE, TOOLS, HELP, LINES, TAB] {
        of(menu, &mut names);
    }
    names
}

const TOOLBAR: &[Option<Command>] = &[
    Some(New),
    Some(Open),
    Some(Save),
    None,
    Some(Undo),
    Some(Redo),
    None,
    Some(Insert),
    Some(Duplicate),
    Some(Delete),
    None,
    Some(Jump),
    Some(ToStart),
    Some(ToEnd),
    Some(SnapStart),
    Some(SnapEnd),
    Some(MoveToFrame),
    None,
    Some(Styles),
    Some(Properties),
    Some(Shift),
    Some(PostProcess),
    Some(Spelling),
    Some(Command::Check(Checks::Open)),
    Some(FindReplace),
    Some(SelectLines),
    None,
    Some(CycleTags),
    Some(Arrange(Layout::Translation)),
    None,
    Some(Preferences),
];

/// The inside of an item: what is before the label, the label, the keys.
fn row(before: AnyElement, label: impl IntoReactive<SharedString>, after: AnyElement, enabled: Memo<bool>) -> View {
    view()
        .h(px(24.0))
        .px(px(8.0))
        .gap(px(8.0))
        .flex_row()
        .items_center()
        .text_color(move || if enabled.get() { TEXT } else { DISABLED })
        .child(view().size(px(16.0)).child(before))
        .child(text(label).text_size(px(12.0)).flex_1().mr(px(24.0)))
        .child(after)
}

/// The inside of an item that is no command.
pub fn plain_row(before: Option<Icon>, label: Reactive<SharedString>, enabled: bool) -> View {
    let before = before.map_or_else(nothing, |shown| icon(shown).into_element());
    row(before, label, nothing(), computed(move || enabled))
}

/// The keys of `command`, at the end of its item.
fn printed(editor: Editor, command: Command) -> AnyElement {
    text(move || command.keys(editor).unwrap_or_default()).text_size(SMALL).text_color(FAINT).into_element()
}

fn nothing() -> AnyElement {
    view().into_element()
}

fn item(editor: Editor, command: Command) -> AnyElement {
    let enabled = computed(move || command.enabled(editor));
    // What is off says why, where that is known.
    let label = move || match command.reason(editor) {
        Some(why) => format!("{} – {why}", command.label()),
        None => command.label(),
    };
    if untracked(|| command.is_on(editor)).is_some() {
        let is_on = move || command.is_on(editor) == Some(true);
        return option_if(enabled, label, is_on, printed(editor, command), move || command.run(editor)).into_element();
    }
    let before = icon(command.icon()).into_element();
    let keys = printed(editor, command);
    menu_item()
        .disabled(move || !enabled.get())
        .on_select(move || command.run(editor))
        .focus(|s| s.bg(HOVER))
        .child(row(before, label, keys, enabled))
        .into_element()
}

/// An item of a group only one of which is chosen.
fn option(
    label: impl IntoReactive<SharedString>,
    chosen: impl Fn() -> bool + Clone + 'static,
    keys: AnyElement,
    choose: impl Fn() + 'static,
) -> impl IntoElement {
    option_if(computed(|| true), label, chosen, keys, choose)
}

fn option_if(
    enabled: Memo<bool>,
    label: impl IntoReactive<SharedString>,
    chosen: impl Fn() -> bool + Clone + 'static,
    keys: AnyElement,
    choose: impl Fn() + 'static,
) -> impl IntoElement {
    let mark = when(chosen.clone(), || icon(Icon::Check)).into_element();
    menu_item()
        .disabled(move || !enabled.get())
        .checked(move || Some(chosen()))
        .on_select(choose)
        .focus(|s| s.bg(HOVER))
        .child(row(mark, label, keys, enabled))
}

pub fn separator() -> impl IntoElement {
    menu_separator().h(px(1.0)).my(px(3.0)).bg(LINE)
}

fn title(label: impl IntoReactive<SharedString>) -> View {
    view()
        .h(px(20.0))
        .px(px(7.0))
        .items_center()
        .justify_center()
        .rounded(px(3.0))
        .hover(|s| s.bg(HOVER))
        .focus_visible(|s| s.bg(HOVER))
        .child(text(label).text_size(px(12.0)).text_color(TEXT))
}

fn entry(editor: Editor, what: &'static Entry) -> AnyElement {
    match what {
        Do(CheckForUpdates) if !updates::are_possible() => nothing(),
        Do(command) => item(editor, *command),
        Line => separator().into_element(),
        // A browser has no files to come back to.
        Tracks => when(move || editor.audio.tracks().0.len() > 1, move || tracks(editor)).into_element(),
        Others => others(editor).into_element(),
        Switch(label, value) => {
            let value = value(editor);
            option(*label, move || value.get(), nothing(), move || value.update(|on| *on = !*on)).into_element()
        }
        OfGlossary(entries) => of_glossary(editor, entries).into_element(),
        Recents => when(!cfg!(target_arch = "wasm32"), move || recents(editor)).into_element(),
        More(label, entries) => {
            let mut more = submenu().trigger(nested(None, *label));
            for inside in *entries {
                more = more.child(entry(editor, inside));
            }
            more.into_element()
        }
    }
}

fn of_glossary(editor: Editor, entries: &'static [Entry]) -> impl IntoElement {
    when(
        move || editor.glossary.is_on.get(),
        move || entries.iter().fold(view(), |all, inside| all.child(entry(editor, inside))),
    )
}

fn tracks(editor: Editor) -> impl IntoElement {
    let audio = editor.audio;
    submenu().trigger(nested(None, || t!("audio.track"))).child(dynamic(move || {
        let mut items = view();
        for (at, track) in audio.tracks().0.into_iter().enumerate() {
            let track = track.to_string();
            let name = move || t!("audio.track_name", number = at + 1, name = track);
            items =
                items.child(option(name, move || audio.tracks().1 == at, nothing(), move || audio.choose(editor, at)));
        }
        items
    }))
}

fn others(editor: Editor) -> impl IntoElement {
    let shown = editor.audio.options.others;
    let mut menu = submenu().trigger(nested(None, || t!("audio.others")));
    let labels: [fn() -> String; 4] = [
        || t!("audio.others_none"),
        || t!("audio.others_previous"),
        || t!("audio.others_neighbours"),
        || t!("audio.others_all"),
    ];
    for (at, label) in (0..).zip(labels) {
        menu = menu.child(option(label, move || shown.get() == at, nothing(), move || shown.set(at)));
    }
    menu
}

fn recents(editor: Editor) -> impl IntoElement {
    let always = computed(|| true);
    let any = computed(move || editor.recent.with(|recent| !recent.is_empty()));
    let plain = move |label: Reactive<SharedString>, enabled: Memo<bool>, choose: Box<dyn Fn()>| {
        menu_item().disabled(move || !enabled.get()).on_select(choose).focus(|s| s.bg(HOVER)).child(row(
            view().into_element(),
            label,
            view().into_element(),
            enabled,
        ))
    };
    submenu()
        .trigger(nested(Some(Icon::History), || t!("menu.recent")))
        .child(dynamic(move || {
            let mut files = view();
            for key in editor.recent.get().into_iter().take(editor.settings.recent_files.get() as usize) {
                let shown = short(&key);
                files = files.child(plain(
                    shown.into_reactive(),
                    always,
                    Box::new(move || editor.open_recent(key.clone())),
                ));
            }
            files
        }))
        .child(separator())
        .child(plain((|| t!("menu.forget_recent")).into_reactive(), any, Box::new(move || editor.forget_recent())))
}

/// A path with its middle left out when it is long: the name tells most.
fn short(path: &str) -> String {
    const MOST: usize = 70;
    let count = path.chars().count();
    if count <= MOST {
        return path.to_owned();
    }
    let start: String = path.chars().take(15).collect();
    let end: String = path.chars().skip(count - (MOST - 16)).collect();
    format!("{start}…{end}")
}

fn commands(editor: Editor, label: impl IntoReactive<SharedString>, entries: &'static [Entry]) -> impl IntoElement {
    let follow = follow_menu(editor);
    let mut menu = menu()
        .popup_style(|s| popup(s).min_w(px(230.0)))
        .on_open_change(move |event: &MenuEvent| {
            if let MenuEvent::OpenChange(open, _) = event {
                follow(*open);
            }
        })
        .trigger(title(label));
    for inside in entries {
        menu = menu.child(entry(editor, inside));
    }
    menu
}

/// `about` with the menu of its lines at the right mouse button.
pub fn with_line_menu(editor: Editor, about: impl IntoElement) -> impl IntoElement {
    with_menu(editor, about, LINES)
}

/// A tab with the menu of what can be done with its file.
pub fn with_tab_menu(editor: Editor, about: impl IntoElement) -> impl IntoElement {
    with_menu(editor, about, TAB)
}

/// The picture with the menu of what can be done on it.
pub fn with_picture_menu(editor: Editor, about: impl IntoElement) -> impl IntoElement {
    with_menu(editor, about, PICTURE)
}

fn with_menu(editor: Editor, about: impl IntoElement, entries: &'static [Entry]) -> impl IntoElement {
    let follow = follow_menu(editor);
    let mut menu = context_menu()
        .popup_style(|s| popup(s).min_w(px(230.0)))
        .on_open_change(move |event: &ContextMenuEvents| {
            if let ContextMenuEvents::OpenChange(open, _) = event {
                follow(*open);
            }
        })
        .trigger(about);
    for inside in entries {
        menu = menu.child(entry(editor, inside));
    }
    menu
}

/// The tag of all syllables, one of three.
fn tags(editor: Editor) -> Vec<AnyElement> {
    let audio = editor.audio;
    let heading = view().px(px(8.0)).py(px(4.0)).child(text(|| t!("karaoke.tag")).text_size(SMALL).text_color(FAINT));
    let mut items = vec![heading.into_element()];
    for kind in Kind::EACH {
        let is_on = move || audio.karaoke.with(|karaoke| karaoke.kind() == kind);
        let label = move || match kind {
            Kind::K => t!("karaoke.k"),
            Kind::Kf => t!("karaoke.kf"),
            Kind::Ko => t!("karaoke.ko"),
        };
        items.push(option(label, is_on, nothing(), move || audio.tag_syllables(editor, kind)).into_element());
    }
    items
}

/// The row of syllables with the menu of their tags.
pub fn with_tag_menu(editor: Editor, about: impl IntoElement) -> View {
    let follow = follow_menu(editor);
    let mut menu = context_menu()
        .popup_style(|s| popup(s).min_w(px(200.0)))
        .on_open_change(move |event: &ContextMenuEvents| {
            if let ContextMenuEvents::OpenChange(open, _) = event {
                follow(*open);
            }
        })
        .trigger(about);
    for item in tags(editor) {
        menu = menu.child(item);
    }
    view().child(menu)
}

/// The same menu where it is seen, on a button that says which tag it is.
pub fn tag_button(editor: Editor) -> impl IntoElement {
    let follow = follow_menu(editor);
    let shown = move || editor.audio.karaoke.with(|karaoke| karaoke.kind().tag().to_owned());
    let button = view()
        .h(FIELD)
        .flex_none()
        .flex_row()
        .items_center()
        .gap(px(3.0))
        .px(px(6.0))
        .rounded(px(3.0))
        .border_1()
        .border_color(FIELD_LINE)
        .text_color(TEXT)
        .hover(|s| s.bg(HOVER))
        .focus_visible(|s| s.border_color(ACCENT))
        .tooltip(hint(|| t!("karaoke.tag")))
        .child(text(shown).text_size(SMALL))
        .child(icon(Icon::Down));
    // It is at the right edge of the window.
    let mut menu = menu()
        .align(Align::End)
        .popup_style(|s| popup(s).min_w(px(200.0)))
        .on_open_change(move |event: &MenuEvent| {
            if let MenuEvent::OpenChange(open, _) = event {
                follow(*open);
            }
        })
        .trigger(button);
    for item in tags(editor) {
        menu = menu.child(item);
    }
    menu
}

/// `about` with the menu that shows and hides the columns of the grid.
pub fn with_column_menu(editor: Editor, hidden: Signal<u32>, about: impl IntoElement) -> impl IntoElement {
    let follow = follow_menu(editor);
    let mut menu = context_menu()
        .popup_style(|s| popup(s).min_w(px(200.0)))
        .on_open_change(move |event: &ContextMenuEvents| {
            if let ContextMenuEvents::OpenChange(open, _) = event {
                follow(*open);
            }
        })
        .trigger(about);
    for column in Column::ALL {
        let is_shown = move || hidden.get() & column.bit() == 0;
        let switch = move || hidden.update(|hidden| *hidden ^= column.bit());
        menu = menu.child(option(move || column.name(), is_shown, nothing(), switch));
    }
    menu
}

/// `about` with the menu of the edit box's text at the right mouse button. A
/// word that looks wrong, or is selected, has the first items.
///
/// nsh's editor keeps a press on its text for itself and only tells of it, so
/// there is a second menu for that, about a spot that goes to the pointer.
pub fn with_text_menu(editor: Editor, about: impl IntoElement) -> impl IntoElement {
    let (area, spot, marker) = pointed(editor.spelling.pressed);
    view().element_ref(&area).flex_1().child(text_menu(editor, None, about)).child(text_menu(
        editor,
        Some(spot),
        marker,
    ))
}

type Spot = Signal<Option<Point<Points>>>;

/// Where in the area that comes first the text was `pressed`, and what goes
/// there for a menu to be about.
fn pointed(pressed: Signal<Option<EditorContextMenuEvent>>) -> (ElementRef, Spot, View) {
    let (area, spot) = (element_ref(), signal(None::<Point<Points>>));
    effect(move || {
        let Some(event) = pressed.get() else { return };
        spawn(async move {
            if let Some(area) = area.measure().await {
                let (at, size) = (Point::new(event.x - area.page.x, event.y - area.page.y), area.frame.size);
                // Not on a field in another layout.
                let is_here = at.x >= px(0.0) && at.y >= px(0.0) && at.x <= size.width && at.y <= size.height;
                spot.set(is_here.then_some(at));
            }
        });
    });
    let left = move || spot.get().map_or(px(0.0), |spot| spot.x);
    let top = move || spot.get().map_or(px(0.0), |spot| spot.y);
    (area, spot, view().absolute().left(left).top(top).size(px(1.0)))
}

/// The original with a menu about its text: the word of the glossary that was
/// pressed, a new one, and copying.
pub fn with_original_menu(editor: Editor, about: impl IntoElement) -> impl IntoElement {
    let pressed = editor.translation.pressed;
    let (area, spot, marker) = pointed(pressed);
    let follow = follow_menu(editor);
    let is_open = computed(move || spot.with(Option::is_some));
    effect(move || {
        if is_open.get() {
            follow(true);
        }
    });
    let copy = move || {
        if let Some(field) = editor.translation.original.api::<EditorApi>() {
            field.run(EditorCommand::Copy);
        }
    };
    let copy = menu_item().on_select(copy).focus(|s| s.bg(HOVER)).child(row(
        icon(Icon::Copy).into_element(),
        || t!("text.copy"),
        text("Ctrl+C").text_size(SMALL).text_color(FAINT).into_element(),
        computed(|| true),
    ));
    let menu = context_menu()
        .popup_style(|s| popup(s).min_w(px(230.0)))
        .on_open_change(move |event: &ContextMenuEvents| {
            if let ContextMenuEvents::OpenChange(false, _) = event {
                spot.set(None);
                follow(false);
            }
        })
        .trigger(marker)
        .child(dynamic(move || {
            spot.with(Option::is_some).then_some(())?;
            let field = editor.translation.original.api::<EditorApi>()?;
            let at = field.position_to_offset(pressed.get_untracked()?.position);
            let at = crate::editor::to_bytes(&field.value(), at);
            Some(original_items(editor, at)?.child(separator()))
        }))
        .child(of_glossary(editor, ADD))
        .child(copy)
        .open(move || Some(is_open.get()));
    view().element_ref(&area).flex_1().child(about).child(menu)
}

fn text_menu(editor: Editor, spot: Option<Signal<Option<Point<Points>>>>, about: impl IntoElement) -> impl IntoElement {
    let follow = follow_menu(editor);
    let of_text = move |icon_shown: Icon, label: fn() -> String, keys: &'static str, command: EditorCommand| {
        let keys = text(keys).text_size(SMALL).text_color(FAINT).into_element();
        let choose = move || {
            if let Some(field) = editor.text_api() {
                field.run(command);
            }
        };
        menu_item().on_select(choose).focus(|s| s.bg(HOVER)).child(row(
            icon(icon_shown).into_element(),
            label,
            keys,
            computed(|| true),
        ))
    };
    let mut menu = context_menu()
        .popup_style(|s| popup(s).min_w(px(230.0)))
        .on_open_change(move |event: &ContextMenuEvents| {
            if let ContextMenuEvents::OpenChange(open, _) = event {
                if let Some(spot) = spot.filter(|_| !open) {
                    spot.set(None);
                }
                if spot.is_none() && *open {
                    editor.look_at_word(None);
                }
                follow(*open);
            }
        })
        .trigger(about)
        .child(word_items(editor))
        .child(of_text(Icon::Cut, || t!("text.cut"), "Ctrl+X", EditorCommand::Cut))
        .child(of_text(Icon::Copy, || t!("text.copy"), "Ctrl+C", EditorCommand::Copy))
        .child(of_text(Icon::Paste, || t!("text.paste"), "Ctrl+V", EditorCommand::Paste))
        .child(of_text(Icon::SelectAll, || t!("text.select_all"), "Ctrl+A", EditorCommand::SelectAll))
        .child(separator());
    for inside in IN_TEXT {
        menu = menu.child(entry(editor, inside));
    }
    match spot {
        // The app opened it, so nothing else says that it did.
        Some(spot) => {
            let is_open = computed(move || spot.with(Option::is_some));
            effect(move || {
                if is_open.get() {
                    follow(true);
                }
            });
            menu.open(move || Some(is_open.get()))
        }
        None => menu,
    }
}

fn nested(before: Option<Icon>, label: impl IntoReactive<SharedString>) -> View {
    let next = view().text_color(FAINT).child(text("›").text_size(px(14.0))).into_element();
    let before = before.map_or_else(|| view().into_element(), |i| icon(i).into_element());
    row(before, label, next, computed(|| true)).hover(|s| s.bg(HOVER)).focus(|s| s.bg(HOVER))
}

/// For a menu to tell whether it opened or closed. The keyboard goes back to
/// the work once none is open, unless what was chosen took it.
pub fn follow_menu(editor: Editor) -> impl Fn(bool) + std::marker::Copy {
    let asked = signal(0);
    move |open| {
        editor.menus.update(|n| *n = if open { *n + 1 } else { n.saturating_sub(1) });
        if open {
            asked.set(editor.tools.asked.get_untracked());
        } else {
            // Another tab may be in view by now.
            editor.window.editor_now().back_to_work(asked.get_untracked());
        }
    }
}

fn view_menu(editor: Editor, settings: Settings) -> impl IntoElement {
    let mut themes = submenu().trigger(nested(None, move || t!("menu.theme")));
    for (theme, _) in Theme::ALL {
        let label = move || match theme {
            Theme::System => t!("theme.system"),
            Theme::Light => t!("theme.light"),
            Theme::Dark => t!("theme.dark"),
        };
        themes = themes.child(option(
            label,
            move || settings.theme.get() == theme,
            nothing(),
            move || settings.theme.set(theme),
        ));
    }
    let language = move |label: Reactive<SharedString>, tag: String| {
        let of = tag.clone();
        let is_on = move || settings.language.with(|chosen| *chosen == of);
        option(label, is_on, nothing(), move || settings.language.set(tag.clone()))
    };
    let mut languages = submenu()
        .trigger(nested(None, move || t!("menu.language")))
        .child(language((|| t!("language.system")).into_reactive(), String::new()));
    for (tag, name) in untracked(languages_there) {
        languages = languages.child(language(name.into_reactive(), tag));
    }
    let show = move |tags: Tags| {
        let label = move || Show(tags).label();
        option(label, move || settings.tags.get() == tags, printed(editor, Show(tags)), move || settings.tags.set(tags))
    };
    let follow = follow_menu(editor);
    let mut menu = menu()
        .popup_style(|s| popup(s).min_w(px(200.0)))
        .on_open_change(move |event: &MenuEvent| {
            if let MenuEvent::OpenChange(open, _) = event {
                follow(*open);
            }
        })
        .trigger(title(move || t!("menu.view")));
    for (layout, _) in Layout::ALL {
        let choose = Arrange(layout);
        let is_on = move || editor.panels.layout.get() == layout;
        menu = menu.child(option(move || choose.label(), is_on, printed(editor, choose), move || choose.run(editor)));
    }
    menu.child(separator())
        .child(themes)
        .child(languages)
        .child(separator())
        .child(show(Tags::Show))
        .child(show(Tags::Sign))
        .child(show(Tags::Hide))
        .child(separator())
        .child(item(editor, NextTab))
        .child(item(editor, PreviousTab))
}

/// The menus. F10 brings the keyboard to them, as in every Windows program;
/// the arrows go along them and Escape goes back to the work.
pub fn menu_bar(editor: Editor, settings: Settings) -> impl IntoElement {
    let menus = [
        commands(editor, move || t!("menu.file"), FILE).into_element(),
        commands(editor, move || t!("menu.edit"), EDIT).into_element(),
        commands(editor, move || t!("menu.subtitle"), SUBTITLE).into_element(),
        commands(editor, move || t!("menu.timing"), TIMING).into_element(),
        commands(editor, move || t!("menu.video"), VIDEO_MENU).into_element(),
        commands(editor, move || t!("menu.audio"), AUDIO_MENU).into_element(),
        view_menu(editor, settings).into_element(),
        commands(editor, move || t!("menu.tools"), TOOLS).into_element(),
        commands(editor, move || t!("menu.help"), HELP).into_element(),
    ];
    let count = menus.len();
    // What stands before each: the keyboard goes to the stop after it.
    let before: std::rc::Rc<[ElementRef]> = menus.iter().map(|_| element_ref()).collect();
    let at = signal(None::<usize>);
    let mut bar = view().h(px(22.0)).flex_none().flex_row().items_center().px(px(2.0)).bg(theme::WINDOW);
    for (n, menu) in menus.into_iter().enumerate() {
        let place = element_ref();
        place.on_focus_in(move || at.set(Some(n)));
        place.on_focus_out(move || at.update(|at| *at = at.filter(|at| *at != n)));
        bar = bar
            .child(view().element_ref(&before[n]).flex_none())
            .child(view().element_ref(&place).flex_none().child(menu));
    }
    let to = move |n: usize| before[n].focus_past(None, true);
    let first = to.clone();
    let options = || KeyOptions { when: When::Always, over_focused: true.into(), ..KeyOptions::default() };
    effect(move || {
        if editor.menus_asked.get() > 0 {
            first(0);
        }
    });
    effect(move || {
        // An open menu has these keys itself.
        let Some(n) = at.get().filter(|_| editor.menus.get() == 0) else { return };
        let (left, right) = (to.clone(), to.clone());
        on_key_with("left", options(), move |_| left((n + count - 1) % count));
        on_key_with("right", options(), move |_| right((n + 1) % count));
        on_key_with("escape", options(), move |_| editor.back_to_work(editor.tools.asked.get_untracked()));
    });
    bar
}

pub fn toolbar(editor: Editor) -> impl IntoElement {
    let mut bar = view()
        .h(px(27.0))
        .flex_none()
        .flex_row()
        .items_center()
        .px(px(3.0))
        .gap(px(1.0))
        .bg(theme::WINDOW)
        .border_b_1()
        .border_color(LINE);
    for command in TOOLBAR {
        bar = match command {
            Some(command) => {
                let command = *command;
                bar.child(icon_button(
                    move || command.icon(),
                    move || command.hint(editor),
                    move || command.enabled(editor),
                    move || {
                        let asked = editor.tools.asked.get_untracked();
                        command.run(editor);
                        editor.back_to_work(asked);
                    },
                ))
            }
            None => bar.child(divider()),
        };
    }
    bar
}

#[cfg(test)]
mod tests {
    use super::*;

    fn commands(entries: &[Entry]) -> Vec<Command> {
        let of = |entry: &Entry| match entry {
            Do(command) => vec![*command],
            More(_, entries) | OfGlossary(entries) => commands(entries),
            Line | Recents | Tracks | Others | Switch(..) => Vec::new(),
        };
        entries.iter().flat_map(of).collect()
    }

    /// The keyboard only knows of the commands in [`Command::ALL`].
    #[test]
    fn every_command_shown_has_a_name() {
        let menus = [FILE, EDIT, SUBTITLE, TIMING, AUDIO_MENU, VIDEO_MENU, TOOLS, HELP, LINES];
        let layouts = Layout::ALL.iter().map(|(layout, _)| Arrange(*layout));
        let shown = menus.into_iter().flat_map(commands).chain(layouts).chain(TOOLBAR.iter().copied().flatten());
        for command in shown {
            assert!(Command::ALL.iter().any(|(named, _)| *named == command), "{command:?}");
        }
    }
}
