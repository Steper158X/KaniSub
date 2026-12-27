//! The audio display: the sound, a ruler over it, the lines in it, and what
//! the mouse does to them.

use std::{rc::Rc, sync::Arc, time::Duration};

use kanisub_core::{Sight, sight::LEVELS, timing::Around};
use kanisub_media::spectrum::TILE;
use nsh_base::{SliderValue, slider};
use nsh_core::{
    TouchEvent, TouchPhase,
    canvas::CanvasTextBaseline,
    element::{ImageSrc, SignalEquals},
    keymap::Modifiers,
    prelude::*,
};

use super::{
    Audio, AudioCommand, Loaded, Options, Stage,
    karaoke::{row, syllables_over},
    paint::{self, Kind, Lines, Marks, Palette},
};
use crate::{
    command::Command,
    editor::{Editor, Place},
    icons::Icon,
    platform::{
        fonts,
        media::{Frame, Screen},
        work,
    },
    theme::*,
    widgets::{divider, hint, icon_button, pressed, text_button},
};

const RULER: Points = px(19.0);
const SCROLLBAR: Points = px(13.0);
/// Half of the width taken by a mark with its feet.
const FOOT: Points = px(6.0);

/// Pixels as the host shows them best.
fn screen(name: &'static str, frame: Signal<Option<Frame>>) -> AnyElement {
    if let Some(screen) = Screen::provided(name) {
        // The property has the window draw it, together with the marks and
        // whatever else changed with it.
        let stamp = move || {
            frame.with(|frame| {
                let frame = frame.as_ref()?;
                screen.keep(frame.clone());
                Some(frame.stamp)
            })
        };
        native(name).prop("stamp", move || nsh_core::JsonValue::from(stamp())).size_full().into_element()
    } else {
        let source = move || frame.get().map(|f| ImageSrc::rgba(f.width as u32, f.height as u32, f));
        view().size_full().child(dynamic(move || source().map(|s| image(s).size_full()))).into_element()
    }
}

/// The lines showing, but for the active one: what is drawn once for all its
/// times.
fn lines_at_rest(editor: Editor) -> Memo<Lines> {
    let audio = editor.audio;
    computed(move || {
        // What is chosen and the script are read as they were followed: on
        // their own they would have the sound drawn once more.
        audio.followed.get();
        let (from, until) = audio.sight.with(Sight::times);
        let others = audio.options.others();
        if audio.sings() {
            // No other lines are shown then.
            return Lines { lines: audio.line().map(|span| (span, Kind::Selected)).into_iter().collect() };
        }
        audio.timing.with(|timing| {
            let Some((active, _)) = timing.active() else { return Lines::default() };
            let moved: Vec<_> = timing.taken().collect();
            let mut lines: Vec<_> = editor
                .with_document_now(|document| others.within(document, active, from, until))
                .into_iter()
                .filter(|(row, _)| !editor.selection.with_untracked(|s| s.contains(*row)))
                .map(|(row, span)| moved.iter().find(|(r, _)| *r == row).copied().unwrap_or((row, span)))
                .map(|(_, span)| (span, Kind::Inactive))
                .collect();
            let shows = |span: &kanisub_core::Span| span.end >= from && span.start <= until;
            lines.extend(timing.selected().map(|(_, span)| span).filter(shows).map(|span| (span, Kind::Selected)));
            Lines { lines }
        })
    })
}

fn rgba(colour: AdaptiveColor) -> [u8; 4] {
    let colour = nsh_core::Rgba::from(now(colour));
    [colour.r, colour.g, colour.b, 1.0].map(|part| (part * 255.0).round() as u8)
}

/// How strong the sound is in each pixel showing, and whether some of that is
/// still to come.
fn strengths(
    loaded: &Loaded,
    sight: &Sight,
    height: usize,
    amplitude: f32,
    is_spectrum: bool,
) -> (paint::Strengths, bool) {
    let per_pixel = sight.per_pixel() * f64::from(loaded.sound.rate()) / 1000.0;
    let width = sight.width as usize;
    let nothing = || (paint::waveform(&vec![(0, 0); width], height, amplitude), false);
    if !is_spectrum {
        let from = sight.left as f64 * per_pixel;
        let Some(wave) = loaded.wave() else { return nothing() };
        let peaks = wave.peaks().columns(from, per_pixel, width);
        return (paint::waveform(&peaks, height, amplitude), false);
    }
    let tile = TILE as i64;
    let numbers = sight.left.div_euclid(tile)..(sight.left + sight.width + tile - 1).div_euclid(tile);
    // A screen more on both sides, for scrolling.
    let Some(works) = loaded.works() else { return nothing() };
    let tiles = works.spectrum.tiles(per_pixel, numbers.clone(), numbers.end - numbers.start);
    let skip = (sight.left - numbers.start * tile) as usize;
    let lacks = tiles.iter().any(Option::is_none);
    (paint::spectrum(&tiles, skip, width, height, works.spectrum.bins(), amplitude), lacks)
}

/// Draws the sound again when what shows of it changes; not when a mark of
/// the active line moves.
fn draw(editor: Editor, height: Signal<usize>) -> [Signal<Option<Frame>>; 2] {
    let audio = editor.audio;
    let frames = [(); 2].map(|()| signal_with(None::<Frame>, SignalEquals::Never));
    let lines = lines_at_rest(editor);
    let palette = computed(move || Rc::new(Palette::new(audio.options.colours(), dark())));
    let stamp = std::cell::Cell::new(0);
    effect(move || {
        audio.fresh.get();
        let (sight, height) = (audio.sight.get(), height.get());
        let amplitude = Options::strength(audio.options.tall.get());
        let is_spectrum = audio.options.spectrum.get();
        let Some(loaded) = audio.loaded.get() else { return };
        if sight.width <= 0 || height == 0 {
            return;
        }
        let (strengths, lacks) = strengths(&loaded, &sight, height, amplitude, is_spectrum);
        let keyframes = audio.keyframes.get();
        let pixels = lines.with(|lines| {
            let keys = super::within(&keyframes, &sight);
            let marks =
                Marks::of(&sight, lines, rgba(AUDIO_SECOND), rgba(AUDIO_OTHER)).and(&sight, keys, rgba(KEYFRAME));
            let kinds = paint::kinds(&sight, lines);
            let palette = palette.get();
            let draw = |kinds| paint::pixels(&strengths, &palette, kinds, &marks);
            [draw(Some(&kinds[..])), draw(None)]
        });
        stamp.set(stamp.get() + 1);
        batch(|| {
            for (frame, pixels) in frames.iter().zip(pixels) {
                let (width, stamp) = (sight.width as usize, stamp.get());
                frame.set(Some(Frame { width, height, stamp, time: 0, pixels: pixels.into(), over: Arc::default() }));
            }
            audio.lacks.set(lacks);
        });
    });
    frames
}

fn draw_ruler(sight: Sight) -> Painter {
    let points = |pixels: i64| px((pixels as f64 / sight.density) as f32);
    let mut p = Painter::new()
        .fill_color(now(GRID_HEADER))
        .fill_rect(px(0.0), px(0.0), points(sight.width), RULER)
        .fill_color(now(FAINT))
        .font(&format!("10px {FONT}"))
        .text_baseline(CanvasTextBaseline::Alphabetic);
    if sight.length == 0 {
        return p;
    }
    for (x, name, is_long) in sight.ruler((48.0 * sight.density) as i64) {
        let long = px(if is_long { 6.0 } else { 3.0 });
        p = p.fill_rect(points(x), RULER - long, px(1.0), long);
        if let Some(name) = name {
            p = p.fill_text(&name, points(x) + px(3.0), px(11.0));
        }
    }
    p
}

/// What the mouse does to the marks. Both buttons end here.
#[derive(Clone, Copy)]
struct Hand {
    editor: Editor,
    audio: Audio,
    snaps: Memo<bool>,
}

impl Hand {
    /// The pixel at `x`. Against an edge it is past it: the window ends there.
    fn pixel(self, x: Points) -> i64 {
        let sight = self.audio.sight.get_untracked();
        let pixel = (f64::from(f32::from(x)) * sight.density).floor() as i64;
        if pixel <= 0 {
            pixel.min(-1)
        } else if pixel >= sight.width - 1 {
            pixel.max(sight.width)
        } else {
            pixel
        }
    }

    fn time(self, x: Points) -> i32 {
        let sight = self.audio.sight.get_untracked();
        let x = (f64::from(f32::from(x)) * sight.density).floor() as i64;
        sight.time(x)
    }

    fn press(self, button: MouseButton, x: Points, held: Modifiers) {
        let audio = self.audio;
        if !audio.is_open_now() {
            return;
        }
        let ms = self.time(x);
        if audio.sings_now() {
            return self.press_syllable(button, ms, held.ctrl);
        }
        audio.dragging.set(Some(button));
        audio.pointer.set(None);
        audio.mark(self.editor, self.snaps.get_untracked() != held.shift, |timing, around: Around| match button {
            MouseButton::Right => timing.press_end(ms, around),
            _ => timing.press(ms, held.ctrl, held.alt, around),
        });
    }

    /// The left button takes a border, with Ctrl all after it too,
    /// or chooses a syllable; the right one plays it.
    fn press_syllable(self, button: MouseButton, ms: i32, along: bool) {
        let audio = self.audio;
        batch(|| {
            if button == MouseButton::Right {
                audio.karaoke.update(|karaoke| karaoke.choose(karaoke.at(ms)));
                audio.play_part(self.editor);
                return;
            }
            let mut is_held = false;
            let grip = self.grip();
            audio.karaoke.update(|karaoke| is_held = karaoke.press(ms, along, grip));
            if is_held {
                audio.dragging.set(Some(button));
                audio.pointer.set(None);
            }
        });
    }

    /// How near a mark is to be taken, in milliseconds.
    fn grip(self) -> i32 {
        let sight = self.audio.sight.get_untracked();
        (f64::from(self.audio.options.near.get_untracked()) * sight.density * sight.per_pixel()) as i32
    }

    fn drag(self, button: MouseButton, x: Points, held: Modifiers) {
        let audio = self.audio;
        if audio.dragging.get_untracked() != Some(button) {
            return;
        }
        let ms = audio.sight.get_untracked().time(self.pixel(x));
        if audio.sings_now() {
            audio.karaoke.update(|karaoke| karaoke.drag(ms));
            audio.keep_until();
            return;
        }
        audio.mark(self.editor, self.snaps.get_untracked() != held.shift, |timing, around| timing.drag(ms, around));
        // Past the edge the display follows, after a moment.
        let is_out = move || {
            let (held, sight) = (audio.timing.with_untracked(|t| t.held()), audio.sight.get_untracked());
            held.filter(|ms| !(0..sight.width).contains(&sight.x(*ms)))
        };
        if is_out().is_some() && !audio.scrolls.get_untracked() {
            audio.scrolls.set(true);
            work::start(async move {
                timer(Duration::from_millis(50)).await;
                audio.scrolls.set(false);
                if let Some(ms) = is_out().filter(|_| audio.dragging.get_untracked().is_some()) {
                    audio.sight.update(|sight| *sight = sight.reaching(ms));
                }
            });
        }
    }

    fn release(self, button: MouseButton, x: Points) {
        let audio = self.audio;
        if audio.dragging.get_untracked() != Some(button) {
            return;
        }
        batch(|| {
            self.let_go();
            // Let go near an edge, it goes on to what is beyond it.
            if audio.options.scroll.get_untracked() {
                let pixel = self.pixel(x);
                audio.sight.update(|sight| {
                    let near = sight.width / 20;
                    if pixel < near {
                        *sight = sight.by(-sight.width / 3);
                    } else if sight.width - pixel < near {
                        *sight = sight.by(sight.width / 3);
                    }
                });
            }
        });
    }
}

impl Hand {
    /// What was dragged stays there. A border goes into the script now, all of
    /// the way in one step.
    fn let_go(self) {
        let audio = self.audio;
        audio.timing.update(|timing| timing.release());
        audio.dragging.set(None);
        if audio.sings_now() {
            audio.karaoke.update(kanisub_core::Karaoke::release);
            if audio.options.commit.get_untracked() && audio.karaoke.with_untracked(kanisub_core::Karaoke::waits) {
                audio.put_syllables(self.editor, true);
            }
        }
    }
}

/// Upright over the sound, `x` pixels from the left.
fn upright(audio: Audio, x: impl Fn(Sight) -> Option<i64> + 'static) -> View {
    let place = move || {
        let sight = audio.sight.get();
        x(sight).filter(|_| audio.is_open()).map_or(px(-1000.0), |x| px((x as f64 / sight.density) as f32))
    };
    view().absolute().top_0().bottom_0().left(place).pointer_events(PointerEvents::None)
}

/// A mark of the active line, with feet that point into the line.
fn mark(audio: Audio, is_start: bool) -> impl IntoElement {
    let at = computed(move || audio.line().map(|span| if is_start { span.start } else { span.end }));
    let colour = if is_start { START } else { END };
    // Shaped from bars: each a point shorter than the one before.
    let feet = move |at_top: bool| {
        let mut feet = view().absolute().left(px(-6.0)).w(px(12.0)).h(FOOT);
        feet = if at_top { feet.top_0() } else { feet.bottom_0() };
        for step in 0..6 {
            let bar = view().absolute().h(px(1.0)).w(px((6 - step) as f32)).bg(colour);
            let bar = if at_top { bar.top(px(step as f32)) } else { bar.bottom(px(step as f32)) };
            feet = feet.child(if is_start { bar.left(px(6.0)) } else { bar.right(px(6.0)) });
        }
        feet
    };
    upright(audio, move |sight| at.get().map(|ms| sight.x(ms)))
        .child(view().absolute().top_0().bottom_0().left(px(-1.0)).w(px(2.0)).bg(colour))
        .child(feet(true))
        .child(feet(false))
}

/// The line under the pointer, or where it plays, with its time.
fn cursor(audio: Audio) -> impl IntoElement {
    let at = move |sight: Sight| match audio.played.get() {
        Some(ms) => Some(sight.x(ms)),
        None => audio.pointer.get(),
    };
    let says = move || {
        let sight = audio.sight.get();
        let ms = audio.played.get().or_else(|| audio.pointer.get().map(|x| sight.time(x)));
        ms.map_or_else(String::new, kanisub_core::time::format)
    };
    // Beside the line, on the side there is room for it.
    let is_far = computed(move || {
        let sight = audio.sight.get();
        at(sight).is_some_and(|x| x as f64 / sight.density > sight.width as f64 / sight.density - 70.0)
    });
    upright(audio, at).w(px(1.0)).bg(PLAYHEAD).child(
        text(says)
            .absolute()
            .top(px(2.0))
            .left(move || if is_far.get() { px(-66.0) } else { px(3.0) })
            .w(px(63.0))
            .px(px(3.0))
            .bg(WINDOW)
            .opacity(0.88)
            .rounded(px(2.0))
            .text_size(px(10.0))
            .font_weight(FontWeight::BOLD)
            .text_color(TEXT)
            .text_center()
            .truncate(),
    )
}

/// Which part of the sound shows, and how much of it is read.
fn scrollbar(audio: Audio, has_focus: Signal<bool>) -> impl IntoElement {
    let whole = move |sight: Sight| (sight.whole() as f32).max(1.0);
    let part = move |ms: i32| {
        let sight = audio.sight.get();
        (sight.place(ms) as f32 / whole(sight)).clamp(0.0, 1.0)
    };
    let line = computed(move || audio.line().unwrap_or_default());
    let to = move |touch: &TouchEvent| {
        if let Some(point) = touch.points.iter().find(|p| p.changed)
            && touch.phase != TouchPhase::Cancel
        {
            // The middle of the thumb goes there.
            audio.sight.update(|s| {
                let pixel = f64::from(f32::from(point.location.x)) * s.density / s.width.max(1) as f64;
                *s = s.at((pixel * s.whole() as f64) as i64 - s.width / 2);
            });
        }
    };
    let accent = move || if has_focus.get() { ACCENT } else { FIELD_LINE };
    view()
        .h(SCROLLBAR)
        .flex_none()
        .overflow_hidden()
        .bg(PAPER)
        .border_t_1()
        .border_color(LINE)
        .on_touch(to)
        .label(|| t!("audio.scrollbar"))
        .child(
            view()
                .absolute()
                .top_0()
                .bottom_0()
                .left_0()
                .w(move || relative(audio.percent.get() as f32 / 100.0))
                .bg(move || if audio.percent.get() < 100 { HOVER } else { PAPER })
                .pointer_events(PointerEvents::None),
        )
        .child(
            view()
                .absolute()
                .top_0()
                .bottom_0()
                .left(move || relative(part(line.get().start)))
                .right(move || relative(1.0 - part(line.get().end)))
                .min_w(px(1.0))
                .bg(TEXT_SELECTED)
                .opacity(move || if audio.is_open() { 1.0_f32 } else { 0.0 })
                .pointer_events(PointerEvents::None),
        )
        .child(
            view()
                .absolute()
                .top(px(2.0))
                .bottom(px(2.0))
                .min_w(px(6.0))
                .rounded(px(3.0))
                .left(move || relative(audio.sight.with(|s| s.left as f32 / whole(*s))))
                .w(move || relative(audio.sight.with(|s| (s.width as f32 / whole(*s)).min(1.0))))
                .bg(accent)
                .opacity(move || if audio.is_open() { 0.75_f32 } else { 0.0 })
                .pointer_events(PointerEvents::None),
        )
}

/// An upright slider with its lowest value at the bottom.
fn upright_slider(
    label: impl Fn() -> String + Clone + 'static,
    values: std::ops::RangeInclusive<i32>,
    value: impl Fn() -> i32 + 'static,
    enabled: impl Fn() -> bool + Clone + 'static,
    change: impl Fn(i32) + 'static,
) -> impl IntoElement {
    let said = label.clone();
    let is_on = enabled.clone();
    let thumb = move || if is_on() { ACCENT } else { DISABLED };
    view().w(px(18.0)).h_full().py(px(5.0)).items_center().tooltip(hint(label)).child(
        slider()
            .axis(nsh_core::geometry::Axis::Vertical)
            .min(f64::from(*values.start()))
            .max(f64::from(*values.end()))
            .value(move || Some(SliderValue::Single(f64::from(value()))))
            .on_change(move |value: &SliderValue| change(value.start().round() as i32))
            .disabled(move || !enabled())
            .accessibility_label(move || Some(SharedString::from(said())))
            .track_style(|s| s.w(px(16.0)).h_full().items_center())
            .indicator_style(|s| s.w(px(4.0)).h_full().rounded(px(2.0)).bg(PRESSED).border_1().border_color(FIELD_LINE))
            .thumb_style(move |s| s.w(px(14.0)).h(px(7.0)).rounded(px(2.0)).bg(thumb()))
            .h_full(),
    )
}

fn sliders(audio: Audio) -> impl IntoElement {
    let options = audio.options;
    let value = |value: crate::settings::Kept<u32>| move || value.get() as i32;
    let set = |value: crate::settings::Kept<u32>| move |to: i32| value.set(to.clamp(1, 100) as u32);
    let volume = move || if options.link.get() { options.tall.get() } else { options.loud.get() } as i32;
    let link = icon_button(
        || Icon::Link,
        || AudioCommand::Link.label(),
        || true,
        move || options.link.update(|on| *on = !*on),
    );
    view()
        .w(px(57.0))
        .flex_none()
        .border_l_1()
        .border_color(LINE)
        .child(
            view()
                .flex_1()
                .min_h(px(0.0))
                .flex_row()
                .child(upright_slider(
                    || t!("audio.zoom"),
                    LEVELS,
                    move || options.zoom.get(),
                    || true,
                    move |level| audio.zoom(level),
                ))
                .child(upright_slider(|| t!("audio.tall"), 0..=100, value(options.tall), || true, set(options.tall)))
                .child(upright_slider(
                    || t!("audio.loud"),
                    0..=100,
                    volume,
                    move || !options.link.get(),
                    set(options.loud),
                )),
        )
        .child(view().h(FIELD).flex_none().items_end().px(px(6.0)).child(pressed(link, move || options.link.get())))
}

const TOOLBAR: &[Option<AudioCommand>] = &[
    Some(AudioCommand::PlaySelection),
    Some(AudioCommand::PlayLine),
    Some(AudioCommand::Stop),
    None,
    Some(AudioCommand::PlayBefore),
    Some(AudioCommand::PlayAfter),
    Some(AudioCommand::PlayFirst),
    Some(AudioCommand::PlayLast),
    Some(AudioCommand::PlayToEnd),
    None,
    Some(AudioCommand::LeadIn),
    Some(AudioCommand::LeadOut),
    None,
    Some(AudioCommand::Commit),
    Some(AudioCommand::GoTo),
    None,
    Some(AudioCommand::AutoCommit),
    Some(AudioCommand::AutoNext),
    Some(AudioCommand::AutoScroll),
    Some(AudioCommand::Spectrum),
    None,
    Some(AudioCommand::Karaoke),
];

fn toolbar(editor: Editor) -> impl IntoElement {
    // The keyboard stays with the work.
    let then = move |run: Box<dyn Fn()>| {
        move || {
            let asked = editor.tools.asked.get_untracked();
            run();
            editor.back_to_work(asked);
        }
    };
    let line = move |command: Command, icon: Icon| {
        let run = then(Box::new(move || command.run(editor)));
        icon_button(move || icon, move || command.label(), move || command.enabled(editor), run)
    };
    let mut bar = view()
        .h(px(27.0))
        .flex_none()
        .flex_row()
        .items_center()
        .px(px(3.0))
        .gap(px(1.0))
        .border_t_1()
        .border_b_1()
        .border_color(LINE)
        .child(line(Command::PreviousLine, Icon::Previous))
        .child(line(Command::NextLine, Icon::Next));
    for command in TOOLBAR {
        let Some(command) = *command else {
            bar = bar.child(divider());
            continue;
        };
        // What is off says why, where that is known.
        let label = move || match command.reason(editor) {
            Some(why) => format!("{} – {why}", command.label()),
            None => Command::Audio(command).hint(editor),
        };
        let run = then(Box::new(move || command.run(editor)));
        let button = icon_button(move || command.icon(), label, move || command.enabled(editor), run);
        bar = match untracked(|| command.is_on(editor)) {
            Some(_) => bar.child(pressed(button, move || command.is_on(editor) == Some(true))),
            None => bar.child(button),
        };
    }
    bar
}

/// Without a sound: why, and where to get one.
fn nothing(editor: Editor) -> impl IntoElement {
    let audio = editor.audio;
    let says = move || match audio.stage.get() {
        Stage::Empty | Stage::Open if crate::platform::sound::HERE => t!("audio.empty"),
        Stage::Empty | Stage::Open => t!("audio.not_here"),
        stage => stage.text(),
    };
    let open = move |command: AudioCommand| {
        text_button(move || command.label(), false, move || command.run(editor)).into_element()
    };
    view()
        .absolute()
        .inset_0()
        .bg(AUDIO)
        .items_center()
        .justify_center()
        .gap(px(10.0))
        .px(px(16.0))
        .child(text(says).text_size(px(12.0)).text_color(FAINT).text_center())
        .child(when(crate::platform::sound::HERE, move || {
            view()
                .flex_row()
                .gap(px(8.0))
                .child(open(AudioCommand::Open))
                .child(open(AudioCommand::Blank))
                .into_element()
        }))
}

pub fn audio(editor: Editor) -> impl IntoElement {
    let audio = editor.audio;
    audio.follow(editor);

    let height = signal(0_usize);
    let has_focus = signal(false);
    let [at_rest, active] = draw(editor, height);
    let options = audio.options;
    let hand = Hand { editor, audio, snaps: computed(move || options.snap.get()) };
    let density = computed(|| f64::from(pixel_ratio()));
    let bounds = signal(size(px(0.0), px(0.0)));
    effect(move || {
        let (density, bounds) = (density.get(), bounds.get());
        let pixels = |points: Points| (f64::from(f32::from(points)) * density).round() as i64;
        // Where it was when the tab was left, once there is room again.
        let left = audio.left.get_untracked();
        batch(|| {
            height.set(pixels(bounds.height).max(0) as usize);
            let width = pixels(bounds.width);
            audio.sight.update(|s| *s = Sight { width, density, ..*s }.at(left.unwrap_or(s.left)));
        });
        if left.is_none() {
            untracked(|| audio.show_line());
        } else if bounds.width > px(0.0) {
            audio.left.set(None);
        }
    });

    let points = move |pixels: i64| px((pixels as f64 / audio.sight.with(|s| s.density)) as f32);
    // Between the marks of the active line or the syllable, inside what shows.
    let line = computed(move || {
        let sight = audio.sight.get();
        let span = audio.part().unwrap_or_default();
        (sight.x(span.start).clamp(0, sight.width), sight.x(span.end).clamp(0, sight.width))
    });
    let is_near = computed(move || {
        audio.dragging.get().is_some()
            || audio.pointer.get().is_some_and(|x| {
                let sight = audio.sight.get();
                let grip = (f64::from(options.near.get()) * sight.density * sight.per_pixel()) as i32;
                match audio.sings() {
                    true => audio.karaoke.with(|karaoke| karaoke.near(sight.time(x), grip).is_some()),
                    false => audio.timing.with(|t| t.is_near(sight.time(x), grip)),
                }
            })
    });
    let wheel = move |wheel: &WheelEvent| {
        // A notch is 120 pixels.
        let (across, along) = match wheel.delta {
            WheelDelta::Lines(by) => (by.x * 40.0, by.y * 40.0),
            WheelDelta::Points(by) => (f32::from(by.x), f32::from(by.y)),
        };
        if wheel.modifiers.ctrl != options.wheel_zooms.get_untracked() {
            let turned = audio.turned.get_untracked() - along;
            let steps = (turned / 100.0).trunc();
            audio.turned.set(turned - steps * 100.0);
            if steps != 0.0 {
                audio.zoom(audio.sight.with_untracked(|s| s.level) + steps as i32);
            }
        } else {
            audio.turned.set(0.0);
            audio.sight.update(|s| *s = s.by((f64::from(across + along) * s.density) as i64));
        }
    };
    // These would do something else besides.
    let ruler_from = signal(None::<(Points, i64)>);

    let display = view()
        .flex_1()
        .min_h(px(0.0))
        .overflow_hidden()
        .bg(AUDIO)
        .on_layout(move |b: &Bounds<Points>| bounds.set(b.size))
        .on_wheel(wheel)
        .cursor(move || if is_near.get() { Cursor::EwResize } else { Cursor::Default })
        .label(|| t!("audio.wave"))
        .on_touch(move |touch: &TouchEvent| {
            let Some(point) = touch.points.iter().find(|p| p.changed) else { return };
            match touch.phase {
                TouchPhase::Start => {
                    audio.view.focus();
                    hand.press(MouseButton::Left, point.location.x, touch.modifiers);
                }
                TouchPhase::Move => hand.drag(MouseButton::Left, point.location.x, touch.modifiers),
                _ => hand.release(MouseButton::Left, point.location.x),
            }
        })
        // Told when the right button goes down, not when it comes up.
        .on_context_menu(move |press: &ContextMenuEvent| {
            if press.pointer_type.is_some() {
                audio.view.focus();
                hand.press(MouseButton::Right, press.position.x, press.modifiers);
            }
        })
        .on_mouse_move(move |mouse: &MouseEvent| match mouse.pressed_button {
            None => {
                // The release was missed: outside the window, say.
                if audio.dragging.get_untracked().is_some() {
                    hand.let_go();
                }
                let sight = audio.sight.get_untracked();
                audio.pointer.set(Some((f64::from(f32::from(mouse.position.x)) * sight.density) as i64));
            }
            Some(MouseButton::Right) => hand.drag(MouseButton::Right, mouse.position.x, mouse.modifiers),
            Some(MouseButton::Middle) if audio.is_open_now() => editor.seek(hand.time(mouse.position.x)),
            _ => {}
        })
        .on_mouse_up(move |mouse: &MouseEvent| {
            if mouse.button == Some(MouseButton::Right) {
                hand.release(MouseButton::Right, mouse.position.x);
            }
        })
        .on_aux_click(move |click: &AuxClickEvent| {
            if click.button == AuxClickButton::Middle && audio.is_open_now() {
                editor.seek(hand.time(click.position.x));
            }
        })
        .on_mouse_leave(move |_: &MouseEvent| audio.pointer.set(None))
        .on_mouse_enter(move |_: &MouseEvent| {
            if options.focus.get_untracked() {
                audio.view.focus();
            }
        })
        .child(view().absolute().inset_0().pointer_events(PointerEvents::None).child(screen(Screen::SOUND, at_rest)))
        .child(
            // A window onto the same sound in the active line's colours: as
            // the marks move, only this does.
            view()
                .absolute()
                .top_0()
                .bottom_0()
                .overflow_hidden()
                .left(move || points(line.get().0))
                .w(move || points(line.get().1 - line.get().0))
                .pointer_events(PointerEvents::None)
                .child(
                    view()
                        .absolute()
                        .top_0()
                        .bottom_0()
                        .left(move || points(-line.get().0))
                        .w(move || points(audio.sight.with(|s| s.width)))
                        .child(screen(Screen::SOUND_OF_LINE, active)),
                ),
        )
        .child(upright(audio, move |sight| Some(sight.x(editor.time.get()))).w(px(1.0)).bg(PLAYHEAD).opacity(0.45))
        .child(syllables_over(audio))
        .child(mark(audio, true))
        .child(mark(audio, false))
        .child(cursor(audio))
        .child(when(move || !audio.is_open(), move || nothing(editor)));

    let ruler = canvas(move || draw_ruler(audio.sight.get()))
        .h(RULER)
        .flex_none()
        .cursor(Cursor::EwResize)
        .label(|| t!("audio.ruler"))
        .on_touch(move |touch: &TouchEvent| {
            let Some(point) = touch.points.iter().find(|p| p.changed) else { return };
            match touch.phase {
                TouchPhase::Start => {
                    ruler_from.set(Some((point.page.x, audio.sight.with_untracked(|s| s.left))));
                }
                TouchPhase::Move => {
                    if let Some((x, left)) = ruler_from.get_untracked() {
                        let by = f64::from(f32::from(x - point.page.x));
                        audio.sight.update(|s| *s = s.at(left + (by * s.density) as i64));
                    }
                }
                _ => ruler_from.set(None),
            }
        });

    view()
        .flex_1()
        .min_h(px(0.0))
        .bg(WINDOW)
        .font_family(fonts::interface())
        .child(
            view()
                .flex_1()
                .min_h(px(0.0))
                .flex_row()
                .child(
                    view()
                        .element_ref(&audio.view)
                        .focusable(true)
                        .on_focus(move || {
                            editor.has_keyboard(Place::Audio, true);
                            has_focus.set(true);
                        })
                        .on_blur(move || {
                            editor.has_keyboard(Place::Audio, false);
                            has_focus.set(false);
                        })
                        .flex_1()
                        .min_w(px(0.0))
                        .child(ruler)
                        .child(display)
                        .child(scrollbar(audio, has_focus)),
                )
                .child(sliders(audio)),
        )
        .child(toolbar(editor))
        .child(when(move || audio.sings(), move || row(editor)))
}
