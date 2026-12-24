//! The audio display: a waveform, where the lines are in it, and the two
//! markers of the active line.

use std::{cell::Cell, rc::Rc};

use kanisub_core::{Span, peaks::Peaks};
use nsh_core::{TouchEvent, TouchPhase, canvas::CanvasTextBaseline, prelude::*};

use crate::{
    command::Command,
    editor::Editor,
    icons::Icon,
    platform::{fonts, media, work},
    theme::*,
    widgets::{divider, icon_button},
};

const RULER: Points = px(19.0);
/// How near a marker the pointer takes it.
const GRIP: Points = px(9.0);
/// Steps of the zoom, in milliseconds to a point.
const ZOOMS: [f32; 10] = [1.0, 2.0, 3.5, 5.0, 7.5, 10.0, 15.0, 25.0, 50.0, 100.0];

/// The part of the sound that is showing.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Shown {
    from: i32,
    zoom: usize,
    size: Size<Points>,
}

impl Shown {
    fn per_point(self) -> f32 {
        ZOOMS[self.zoom]
    }

    fn x(self, ms: i32) -> Points {
        px((ms - self.from) as f32 / self.per_point())
    }

    fn at(self, x: Points) -> i32 {
        self.from + (f32::from(x) * self.per_point()) as i32
    }

    fn length(self) -> i32 {
        (f32::from(self.size.width) * self.per_point()) as i32
    }

    fn starting(self, from: i32) -> Self {
        Shown { from: from.clamp(0, (media::LENGTH - self.length()).max(0)), ..self }
    }
}

/// The wave as one filled shape, points `from..to` of the display.
fn wave(painter: Painter, peaks: &[(i16, i16)], from: usize, to: usize, middle: f32, colour: AdaptiveColor) -> Painter {
    let to = to.min(peaks.len());
    if from >= to {
        return painter;
    }
    let y = |sample: i16| px(middle - f32::from(sample) / 32_768.0 * middle);
    let mut path = painter.begin_path().move_to(px(from as f32), y(peaks[from].1));
    for (x, peak) in peaks.iter().enumerate().take(to).skip(from) {
        path = path.line_to(px(x as f32 + 0.5), y(peak.1));
    }
    for (x, peak) in peaks.iter().enumerate().take(to).skip(from).rev() {
        // Silence is still a line.
        path = path.line_to(px(x as f32 + 0.5), y(peak.0) + px(1.0));
    }
    path.close_path().fill_color(now(colour)).fill()
}

/// The lines the display shows. The wave is drawn again when these change, not
/// with every edit of the script.
#[derive(Debug, Clone, PartialEq, Default)]
struct Lines {
    active: Option<Span>,
    /// Where the lines around it start and end.
    ends: Vec<i32>,
}

impl Lines {
    fn of(editor: Editor) -> Self {
        let row = editor.active();
        editor.with_document(|d| {
            let near = row.saturating_sub(30)..(row + 30).min(d.len());
            let ends = near.filter(|r| *r != row).filter_map(|r| d.span(r)).flat_map(|s| [s.start, s.end]);
            Lines { active: d.span(row), ends: ends.collect() }
        })
    }
}

fn draw_wave(editor: Editor, lines: &Lines, shown: Shown) -> Painter {
    let (width, height) = (shown.size.width, shown.size.height);
    let mut p = Painter::new().fill_color(now(AUDIO)).fill_rect(px(0.0), px(0.0), width, height);
    let Some(active) = lines.active else { return p };
    let (left, right) = (shown.x(active.start).max(px(0.0)), shown.x(active.end).min(width));
    if right > left {
        p = p.fill_color(now(AUDIO_LINE)).fill_rect(left, px(0.0), right - left, height);
    }
    let middle = f32::from(height) / 2.0;
    p = editor.peaks.with(|peaks| {
        let Some(peaks) = peaks else { return p };
        let samples = f64::from(shown.per_point()) * media::RATE as f64 / 1000.0;
        let columns =
            peaks.columns(f64::from(shown.from) * media::RATE as f64 / 1000.0, samples, f32::from(width) as usize);
        let (left, right) = (f32::from(left).max(0.0) as usize, f32::from(right).max(0.0) as usize);
        let p = wave(p, &columns, 0, left, middle, WAVE);
        let p = wave(p, &columns, left, right, middle, WAVE_LINE);
        wave(p, &columns, right.max(left), columns.len(), middle, WAVE)
    });
    p = p.fill_color(now(AUDIO_OTHER));
    for x in lines.ends.iter().map(|ms| shown.x(*ms)).filter(|x| (px(0.0)..width).contains(x)) {
        p = p.fill_rect(x, px(0.0), px(1.0), height);
    }
    p
}

fn draw_ruler(shown: Shown) -> Painter {
    let mut p = Painter::new()
        .fill_color(now(GRID_HEADER))
        .fill_rect(px(0.0), px(0.0), shown.size.width, RULER)
        .fill_color(now(FAINT))
        .font(&format!("10px {FONT}"))
        .text_baseline(CanvasTextBaseline::Alphabetic);
    // Names about every 100 points, at a time people count in.
    let wanted = shown.per_point() * 100.0;
    let step = [100, 200, 500, 1000, 2000, 5000, 10_000, 30_000]
        .into_iter()
        .find(|s| *s as f32 >= wanted * 0.6)
        .unwrap_or(30_000);
    let mut ms = shown.from / step * step;
    while ms <= shown.from + shown.length() {
        let x = shown.x(ms);
        p = p.fill_rect(x, RULER - px(7.0), px(1.0), px(7.0));
        let (minutes, seconds, tenths) = (ms / 60_000, ms / 1000 % 60, ms % 1000 / 100);
        let name =
            if step < 1000 { format!("{minutes}:{seconds:02}.{tenths}") } else { format!("{minutes}:{seconds:02}") };
        p = p.fill_text(&name, x + px(3.0), px(11.0));
        for part in 1..5 {
            p = p.fill_rect(shown.x(ms + step * part / 5), RULER - px(3.0), px(1.0), px(3.0));
        }
        ms += step;
    }
    p
}

#[derive(Clone, Copy, PartialEq)]
enum End {
    Start,
    End,
}

impl End {
    fn of(self, span: Span) -> i32 {
        if self == End::Start { span.start } else { span.end }
    }

    /// `span` with this end at `ms`; an end stops at the other one.
    fn moved(self, span: Span, ms: i32) -> Span {
        match self {
            End::Start => Span { start: ms.clamp(0, span.end), ..span },
            End::End => Span { end: ms.max(span.start), ..span },
        }
    }
}

/// A marker: a line with feet that point into the line it belongs to.
fn marker(editor: Editor, shown: Signal<Shown>, end: End) -> impl IntoElement {
    let at = computed(move || {
        let row = editor.active();
        editor.with_document(|d| d.span(row)).map(|span| end.of(span))
    });
    let place = move || at.get().map_or(px(-100.0), |ms| shown.get().x(ms));
    let colour = if end == End::Start { START } else { END };
    let foot = move || {
        let foot = view().absolute().w(px(6.0)).h(px(3.0)).bg(colour);
        if end == End::Start { foot.left(GRIP / 2.0) } else { foot.right(GRIP / 2.0) }
    };
    let from = Rc::new(Cell::new(None::<(Points, i32)>));
    view()
        .absolute()
        .top_0()
        .bottom_0()
        .w(GRIP)
        .left(move || place() - GRIP / 2.0)
        .cursor(Cursor::EwResize)
        .on_touch(move |touch: &TouchEvent| {
            let Some(point) = touch.points.iter().find(|p| p.changed) else { return };
            match touch.phase {
                TouchPhase::Start => from.set(at.get_untracked().map(|ms| (point.page.x, ms))),
                TouchPhase::Move => {
                    if let Some(((x, ms), (span, _))) = from.get().zip(untracked(|| editor.active_line())) {
                        let by = f32::from(point.page.x - x) * shown.get_untracked().per_point();
                        editor.drag_span(end.moved(span, ms + by as i32));
                    }
                }
                _ => {
                    from.set(None);
                    editor.seal();
                }
            }
        })
        .child(view().absolute().top_0().bottom_0().left(GRIP / 2.0 - px(1.0)).w(px(2.0)).bg(colour))
        .child(foot().top_0())
        .child(foot().bottom_0())
}

pub fn audio(editor: Editor) -> impl IntoElement {
    let shown = signal(Shown { from: 0, zoom: 4, size: size(px(0.0), px(0.0)) });

    spawn(async move {
        let peaks = work::run(|| Peaks::build(&media::sound())).await;
        editor.peaks.set(peaks.map(Rc::new));
    });

    // Follows the active line, and the time while playing.
    effect(move || {
        editor.opened.get();
        let row = editor.active();
        let Some(span) = untracked(|| editor.with_document(|d| d.span(row))) else { return };
        shown.update(|s| {
            if span.start < s.from || span.end > s.from + s.length() {
                *s = s.starting(span.start - s.length() / 5);
            }
        });
    });
    effect(move || {
        let time = editor.time.get();
        if editor.playing.get() {
            shown.update(|s| {
                if s.size.width > px(0.0) && !(s.from..s.from + s.length()).contains(&time) {
                    *s = s.starting(time);
                }
            });
        }
    });

    let lines = computed(move || Lines::of(editor));
    let zoom = move |by: isize| {
        shown.update(|s| {
            let middle = s.from + s.length() / 2;
            s.zoom = s.zoom.saturating_add_signed(by).min(ZOOMS.len() - 1);
            *s = s.starting(middle - s.length() / 2);
        });
    };
    let set_end = move |end: End, x: Points| {
        if let Some((span, _)) = untracked(|| editor.active_line()) {
            let ms = shown.get_untracked().at(x);
            // Past the other end, the other end goes along.
            editor.set_span(match end {
                End::Start => Span { start: ms, end: span.end.max(ms) },
                End::End => Span { start: span.start.min(ms), end: ms },
            });
        }
    };
    let command = move |command: Command, icon: Icon| {
        icon_button(move || icon, move || command.label(), move || command.enabled(editor), move || command.run(editor))
    };

    view()
        .h(px(203.0))
        .flex_none()
        .bg(WINDOW)
        .font_family(fonts::interface())
        .child(canvas(move || draw_ruler(shown.get())).h(RULER).flex_none().label(|| t!("audio.ruler")))
        .child(
            view()
                .flex_1()
                .overflow_hidden()
                .on_layout(move |bounds: &Bounds<Points>| shown.update(|s| s.size = bounds.size))
                .on_wheel(move |wheel: &WheelEvent| {
                    let steps = match wheel.delta {
                        WheelDelta::Lines(by) => by.y + by.x,
                        WheelDelta::Points(by) => f32::from(by.y + by.x) / 40.0,
                    };
                    if wheel.modifiers.ctrl {
                        zoom(if steps > 0.0 { 1 } else { -1 });
                    } else {
                        shown.update(|s| *s = s.starting(s.from + (steps * 60.0 * s.per_point()) as i32));
                    }
                })
                .child(
                    // The left button sets the start, the right one the end.
                    canvas(move || lines.with(|l| draw_wave(editor, l, shown.get())))
                        .absolute()
                        .inset_0()
                        .label(|| t!("audio.wave"))
                        .on_touch(move |touch: &TouchEvent| {
                            if touch.phase == TouchPhase::Start
                                && let Some(point) = touch.points.first()
                            {
                                set_end(End::Start, point.location.x);
                            }
                        })
                        .on_aux_click(move |click: &AuxClickEvent| {
                            if click.button == AuxClickButton::Right {
                                set_end(End::End, click.position.x);
                            }
                        }),
                )
                .child(marker(editor, shown, End::Start))
                .child(marker(editor, shown, End::End))
                .child(
                    view()
                        .absolute()
                        .top_0()
                        .bottom_0()
                        .w(px(1.0))
                        .left(move || shown.get().x(editor.time.get()))
                        .bg(PLAYHEAD)
                        .pointer_events(PointerEvents::None),
                )
                .child(
                    text(|| t!("audio.placeholder"))
                        .absolute()
                        .right(px(4.0))
                        .bottom(px(3.0))
                        .px(px(4.0))
                        .bg(WINDOW)
                        .text_size(px(10.0))
                        .text_color(FAINT)
                        .pointer_events(PointerEvents::None),
                ),
        )
        .child(
            view()
                .h(px(27.0))
                .flex_none()
                .flex_row()
                .items_center()
                .px(px(3.0))
                .gap(px(1.0))
                .border_t_1()
                .border_b_1()
                .border_color(LINE)
                .child(command(Command::PreviousLine, Icon::Previous))
                .child(command(Command::NextLine, Icon::Next))
                .child(command(Command::PlayLine, Icon::Play))
                .child(divider())
                .child(icon_button(
                    || Icon::ZoomIn,
                    || t!("audio.zoom_in"),
                    move || shown.with(|s| s.zoom > 0),
                    move || zoom(-1),
                ))
                .child(icon_button(
                    || Icon::ZoomOut,
                    || t!("audio.zoom_out"),
                    move || shown.with(|s| s.zoom + 1 < ZOOMS.len()),
                    move || zoom(1),
                )),
        )
}
