//! How the main window is laid out: which panels show, how large each is, and
//! what of that is remembered.
//!
//! A file opens as it was left, on the line it was left on. Any other opens
//! in the layout chosen last, with the sizes set last.

use std::{
    cell::Cell,
    rc::Rc,
    time::{Duration, Instant},
};

use nsh_core::{Bounds, TouchEvent, TouchPhase, element::View, prelude::*};

use crate::{
    audio::{SYLLABLES, audio},
    edit_box::edit_box,
    editor::{Editor, Place},
    grid::grid,
    platform::settings as store,
    scripts::File,
    settings::Settings,
    theme::*,
    translation::translation,
    video::{Size, video},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layout {
    Subtitles,
    Video,
    Audio,
    Full,
    /// The original and the translation of each line, side by side.
    Translation,
}

impl Layout {
    /// In the order of the menu, with the names they are kept by.
    pub const ALL: [(Layout, &str); 5] = [
        (Layout::Subtitles, "subtitles"),
        (Layout::Video, "video"),
        (Layout::Audio, "audio"),
        (Layout::Full, "full"),
        (Layout::Translation, "translation"),
    ];

    fn name(self) -> &'static str {
        Layout::ALL[self as usize].1
    }

    fn named(name: &str) -> Option<Self> {
        Layout::ALL.iter().find(|(_, known)| *known == name).map(|(layout, _)| *layout)
    }

    pub fn has_video(self) -> bool {
        matches!(self, Layout::Video | Layout::Full | Layout::Translation)
    }

    fn has_audio(self) -> bool {
        matches!(self, Layout::Audio | Layout::Full)
    }

    /// The least height of what is over the lines, where nothing is cut off.
    fn least(self, shows_original: bool) -> f32 {
        let original = if shows_original { 74.0 } else { 0.0 };
        match self {
            Layout::Translation => 230.0,
            Layout::Subtitles => LEAST_TEXT + original,
            Layout::Video => 200_f32.max(LEAST_TEXT + original),
            Layout::Audio | Layout::Full => LEAST_AUDIO + EDGE + LEAST_TEXT + original,
        }
    }
}

/// How large the panels of a layout are.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sizes {
    /// The part of the height that the panels over the lines take.
    top: f32,
    /// The part of the width that the picture takes.
    left: f32,
    /// The height of the audio display.
    audio: f32,
}

impl Sizes {
    fn of(layout: Layout) -> Self {
        let (top, left) = match layout {
            Layout::Subtitles => (0.3, 0.42),
            Layout::Video => (0.5, 0.42),
            Layout::Audio | Layout::Full => (0.55, 0.42),
            Layout::Translation => (0.4, 0.35),
        };
        Sizes { top, left, audio: 203.0 }
    }

    /// Whatever was kept, a panel is never gone.
    fn checked(self) -> Self {
        Sizes {
            top: self.top.clamp(0.05, 0.95),
            left: self.left.clamp(0.05, 0.95),
            audio: self.audio.clamp(LEAST_AUDIO, 2000.0),
        }
    }
}

type All = [Sizes; Layout::ALL.len()];

/// The layout on screen and the sizes in each.
#[derive(Clone, Copy, PartialEq)]
pub struct Arrangement {
    pub layout: Signal<Layout>,
    sizes: Signal<All>,
}

/// What is kept of a file: its key, the layout, its sizes and the active row.
type Seen = (String, String, f32, f32, f32, usize);

/// Files whose view is remembered.
const MOST_SEEN: usize = 200;

const LAYOUT: &str = "layout";
const SIZES: &str = "sizes";
const SEEN: &str = "views";

fn seen() -> Vec<Seen> {
    store::read(SEEN).and_then(|kept| serde_json::from_str(&kept).ok()).unwrap_or_default()
}

/// The layout chosen last, and the sizes set last.
fn last() -> (Layout, All) {
    let layout = store::read(LAYOUT).and_then(|name| Layout::named(&name)).unwrap_or(Layout::Full);
    let mut sizes = Layout::ALL.map(|(layout, _)| Sizes::of(layout));
    let kept: Vec<(String, f32, f32, f32)> =
        store::read(SIZES).and_then(|kept| serde_json::from_str(&kept).ok()).unwrap_or_default();
    for (name, top, left, audio) in kept {
        if let Some(layout) = Layout::named(&name) {
            sizes[layout as usize] = Sizes { top, left, audio }.checked();
        }
    }
    (layout, sizes)
}

impl Arrangement {
    pub fn load() -> Self {
        let (layout, sizes) = last();
        Arrangement { layout: signal(layout), sizes: signal(sizes) }
    }

    fn sizes(&self) -> Sizes {
        let layout = self.layout.get();
        self.sizes.with(|sizes| sizes[layout as usize])
    }

    fn change(&self, change: impl FnOnce(&mut Sizes)) {
        let layout = self.layout.get_untracked();
        self.sizes.update(|sizes| change(&mut sizes[layout as usize]));
    }

    /// Keeps the sizes for files not seen yet.
    fn keep_sizes(&self) {
        let kept: Vec<_> = self.sizes.with_untracked(|sizes| {
            Layout::ALL.iter().zip(sizes).map(|((_, name), s)| (*name, s.top, s.left, s.audio)).collect()
        });
        store::write(SIZES, serde_json::json!(kept).to_string());
    }
}

/// What a file is known by here. One restored from a recovery copy is still
/// the one the copy is of.
pub(crate) fn key(file: &File) -> Option<String> {
    match &file.place {
        Some(place) => place.key(),
        None => Some(file.origin.clone()).filter(|origin| !origin.is_empty()),
    }
}

impl Editor {
    pub fn choose_layout(self, layout: Layout) {
        batch(|| {
            self.seal();
            self.settings.panels.layout.set(layout);
            self.video.size.set(Size::Beside);
        });
        store::write(LAYOUT, layout.name().to_owned());
        if layout == Layout::Translation {
            self.begin_translation();
        }
        self.remember_view();
        // The panels are others from now on.
        spawn(async move {
            timer(Duration::from_millis(20)).await;
            self.focus(Place::Text);
        });
    }

    /// Shows the panel of the video, or that of the sound, when one is opened
    /// in a layout without it.
    pub(crate) fn make_room(&self, for_video: bool) {
        if self.keeps_layout.get_untracked() {
            return;
        }
        let layout = self.settings.panels.layout;
        let to = match (layout.get_untracked(), for_video) {
            (Layout::Subtitles, true) => Layout::Video,
            (Layout::Subtitles, false) => Layout::Audio,
            (Layout::Audio, true) | (Layout::Video, false) => Layout::Full,
            _ => return,
        };
        batch(|| {
            self.seal();
            layout.set(to);
        });
    }

    /// Keeps how the open file is seen now.
    pub(crate) fn remember_view(&self) {
        let Some(key) = self.file.with_untracked(key) else { return };
        let panels = self.settings.panels;
        let (layout, sizes) = untracked(|| (panels.layout.get(), panels.sizes()));
        let row = self.selection.with_untracked(kanisub_core::Selection::active);
        let mut seen = seen();
        seen.retain(|other| other.0 != key);
        seen.insert(0, (key, layout.name().to_owned(), sizes.top, sizes.left, sizes.audio, row));
        seen.truncate(MOST_SEEN);
        store::write(SEEN, serde_json::json!(seen).to_string());
    }

    /// Lays the window out for `file`, and says which row it was left on.
    pub(crate) fn recall_view(&self, file: &File) -> usize {
        let (mut layout, mut sizes) = last();
        let mut row = 0;
        let known = key(file).and_then(|key| seen().into_iter().find(|seen| seen.0 == key));
        if let Some((_, name, top, left, audio, at)) = known
            && let Some(known) = Layout::named(&name)
        {
            layout = known;
            sizes[layout as usize] = Sizes { top, left, audio }.checked();
            row = at;
        }
        batch(|| {
            self.settings.panels.sizes.set(sizes);
            self.settings.panels.layout.set(layout);
            if !layout.has_video() {
                self.video.size.set(Size::Beside);
            }
        });
        row
    }

    /// The open file was laid out before.
    pub(crate) fn has_view(&self) -> bool {
        self.file.with_untracked(key).is_some_and(|key| seen().iter().any(|seen| seen.0 == key))
    }

    pub(crate) fn forget_views() {
        store::write(SEEN, "[]".to_owned());
    }
}

/// The least heights and widths of the panels.
const LEAST_AUDIO: f32 = 118.0;
const LEAST_TEXT: f32 = 168.0;
const LEAST_LINES: f32 = 110.0;
const LEAST_WIDTH: f32 = 230.0;
/// The fields beside the picture wrap down to this.
const LEAST_TEXT_WIDTH: f32 = 400.0;

/// How thick the edge between two panels is.
const EDGE: f32 = 5.0;

/// The size of a panel as it was laid out last. It is only read while an edge
/// is dragged, so nothing depends on it.
#[derive(Clone, Default)]
struct Measured(Rc<Cell<(f32, f32)>>);

impl Measured {
    fn of(&self, panel: View) -> View {
        let measured = self.0.clone();
        panel.on_layout(move |bounds: &Bounds<Points>| {
            measured.set((f32::from(bounds.size.width), f32::from(bounds.size.height)));
        })
    }
}

/// An edge that is dragged to make the panel before it larger or smaller; a
/// double click gives it its first size again. `resize` hears how large it is
/// to be, `None` for that.
fn edge(
    editor: Editor,
    is_upright: bool,
    label: fn() -> String,
    panel: &Measured,
    resize: impl Fn(Option<f32>) + 'static,
) -> View {
    let panel = panel.clone();
    let from = Cell::new(None::<(f32, f32)>);
    let last_press = Cell::new(None::<Instant>);
    let is_held = signal(false);
    let edge = view().flex_none().bg(move || if is_held.get() { ACCENT } else { WINDOW }).border_color(LINE);
    let edge = if is_upright {
        edge.w(px(EDGE)).border_l_1().cursor(Cursor::ColResize)
    } else {
        edge.h(px(EDGE)).border_t_1().cursor(Cursor::RowResize)
    };
    edge.label(label).on_touch(move |touch: &TouchEvent| {
        let Some(point) = touch.points.iter().find(|p| p.changed) else { return };
        let at = f32::from(if is_upright { point.page.x } else { point.page.y });
        match touch.phase {
            TouchPhase::Start => {
                let now = Instant::now();
                let is_second = last_press.get().is_some_and(|last| now - last < Duration::from_millis(400));
                last_press.set((!is_second).then_some(now));
                if is_second {
                    from.set(None);
                    resize(None);
                    return;
                }
                let (width, height) = panel.0.get();
                from.set(Some((at, if is_upright { width } else { height })));
                is_held.set(true);
            }
            TouchPhase::Move => {
                if let Some((start, size)) = from.get()
                    && (at - start).abs() >= 1.0
                {
                    last_press.set(None);
                    resize(Some(size + at - start));
                }
            }
            _ => {
                from.set(None);
                is_held.set(false);
                editor.settings.panels.keep_sizes();
                editor.remember_view();
            }
        }
    })
}

fn within(size: f32, least: f32, room: f32) -> f32 {
    size.min(room).max(least)
}

/// The panels of a layout: what is about the active line, over the lines.
///
/// A window too small for the sizes set takes from the panels over the lines
/// first, down to where something would be cut off. A larger video takes the
/// room of what matters less while it is watched.
pub fn panels(editor: Editor, settings: Settings, layout: Layout) -> impl IntoElement {
    let arrangement = settings.panels;
    let size = editor.video.size;
    let is = move |which: Size| move || size.get() == which;
    let is_larger = move || size.get() != Size::Beside;
    let (whole, top, left, sound) = <(Measured, Measured, Measured, Measured)>::default();
    // The row of syllables takes its height from what is below.
    let row = move || if layout.has_audio() && editor.audio.sings() { SYLLABLES } else { 0.0 };
    // A proposal stands between the original and the translation.
    let has_proposals = computed(move || layout == Layout::Translation && editor.programs.waiting.get() > 0);
    let proposal = move || if has_proposals.get() { 78.0 } else { 0.0 };
    let least = move || layout.least(settings.show_original.get()) + row() + proposal();
    // An edge between panels that stand as the user set them.
    let when_beside = move |edge: View| edge.style_when(is_larger, |s| s.hidden());

    let below = if layout == Layout::Translation { 230.0 } else { 170.0 };
    let mut line = view()
        .flex_1()
        .min_w(px(LEAST_TEXT_WIDTH))
        .style_when(is(Size::Large), move |s| s.flex_none().basis(px(below)))
        .style_when(is(Size::Whole), |s| s.hidden());
    if layout.has_audio() {
        let above = top.clone();
        let panel = view()
            .h(move || px(arrangement.sizes().audio))
            .flex_shrink(1.0)
            .min_h(move || px(LEAST_AUDIO + row()))
            .style_when(is_larger, |s| s.hidden())
            .child(audio(editor));
        let resize = move |size: Option<f32>| {
            let least_audio = LEAST_AUDIO + untracked(row);
            let of_text = untracked(least) - least_audio - EDGE;
            let room = above.0.get().1 - EDGE - of_text;
            let height = size.map_or(Sizes::of(layout).audio, |size| within(size, least_audio, room));
            arrangement.change(|sizes| sizes.audio = height);
        };
        line = line.child(sound.of(panel)).child(when_beside(edge(
            editor,
            false,
            || t!("layout.audio_edge"),
            &sound,
            resize,
        )));
    }
    line = if layout == Layout::Translation {
        line.child(translation(editor, settings))
    } else {
        line.child(edit_box(editor, settings))
    };

    let height = move || match size.get() {
        Size::Beside => arrangement.sizes().top,
        Size::Large => 0.84,
        Size::Whole => 1.0,
    };
    let mut over = view()
        .h(move || relative(height()))
        .flex_shrink(1.0)
        .min_h(move || px(least()))
        .flex_row()
        .style_when(is_larger, |s| s.flex_col());
    if layout.has_video() {
        let across = whole.clone();
        let panel = view()
            .w(move || relative(arrangement.sizes().left))
            .flex_shrink(1.0)
            .min_w(px(LEAST_WIDTH))
            .min_h(px(0.0))
            .style_when(is_larger, |s| s.w_full().flex_1())
            .child(video(editor));
        let resize = move |size: Option<f32>| {
            let width = across.0.get().0.max(1.0);
            let of_text = EDGE + LEAST_TEXT_WIDTH;
            let share = |size| within(size, LEAST_WIDTH, width - of_text) / width;
            arrangement.change(|sizes| sizes.left = size.map_or(Sizes::of(layout).left, share));
        };
        over = over.child(left.of(panel)).child(when_beside(edge(
            editor,
            true,
            || t!("layout.video_edge"),
            &left,
            resize,
        )));
    }

    let all = whole.clone();
    let resize = move |size: Option<f32>| {
        let height = all.0.get().1.max(1.0);
        let share = |size| within(size, untracked(least), height - EDGE - LEAST_LINES) / height;
        arrangement.change(|sizes| sizes.top = size.map_or(Sizes::of(layout).top, share));
    };
    let lines = view().flex_1().min_h(px(LEAST_LINES)).style_when(is(Size::Whole), |s| s.hidden()).child(grid(
        editor,
        settings,
        layout == Layout::Translation,
    ));
    let panels = view()
        .flex_1()
        .min_w(px(0.0))
        .child(top.of(over.child(line)))
        .child(when_beside(edge(editor, false, || t!("layout.top_edge"), &top, resize)))
        .child(lines);
    whole.of(panels)
}
