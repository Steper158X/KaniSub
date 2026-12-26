//! The panel of the picture: the picture, the slider under it and the row of
//! controls.

use kanisub_core::{time, visual::at};
use nsh_core::{AccessibilityValue, TouchEvent, TouchPhase, prelude::*};

use super::{Loaded, Stage, Video, VideoCommand, visual, zoom::Area};
use crate::{
    command::Command,
    editor::{Editor, Place},
    icons::Icon,
    menu::with_picture_menu,
    platform::{fonts, media::Screen, video as platform},
    theme::*,
    widgets::{choice, field, hint, icon_button, pressed, text_button, text_field},
};

/// Points along the slider that are nobody's: the thumb needs room at both
/// ends.
const EDGE: Points = px(8.0);

/// The picture, by whichever way the host has: its own component, or an
/// image handed over anew for each frame.
fn picture(video: Video) -> impl IntoElement {
    if Screen::provided(Screen::VIDEO).is_some() {
        native(Screen::VIDEO).size_full().into_element()
    } else {
        let shown = move || video.image.get().map(|src| image(src).size_full());
        view().size_full().child(dynamic(shown)).into_element()
    }
}

/// Moves the picture with the middle button and zooms with the wheel, as in
/// Aegisub.
fn screen(editor: Editor) -> impl IntoElement {
    let video = editor.video;
    let bounds = signal(size(px(0.0), px(0.0)));
    let density = computed(|| f64::from(pixel_ratio()));
    effect(move || {
        let (density, bounds) = (density.get(), bounds.get());
        let pixels = |points: Points| (f64::from(f32::from(points)) * density).floor();
        video.room.set((pixels(bounds.width), pixels(bounds.height)));
    });
    let area = computed(move || video.area());
    let points = move |part: fn(Area) -> f64| move || px((part(area.get()) / density.get()) as f32);
    let place = move |point: Point<Points>| {
        let pixels = |x: Points| f64::from(f32::from(x)) * density.get_untracked();
        (pixels(point.x), pixels(point.y))
    };
    let turned = signal(0.0_f32);
    let wheel = move |wheel: &WheelEvent| {
        let along = match wheel.delta {
            WheelDelta::Lines(by) => by.y * 40.0,
            WheelDelta::Points(by) => f32::from(by.y),
        };
        let by = turned.get_untracked() - along;
        let steps = (by / 100.0).trunc();
        turned.set(by - steps * 100.0);
        // What is dragged stays under the pointer.
        if steps != 0.0 && video.is_open_now() && !video.visual.is_held_now() {
            video.zoom_by(steps as i32, Some(place(wheel.position)));
        }
    };
    let from = signal(None::<(f64, f64)>);
    let tools = video.visual;
    let is_on = computed(move || tools.is_on(editor));
    let picture = view()
        .element_ref(&tools.view)
        .size_full()
        .overflow_hidden()
        .bg(VIDEO)
        .on_layout(move |b: &Bounds<Points>| bounds.set(b.size))
        .on_wheel(wheel)
        .label(|| t!("video.picture"))
        .on_touch(move |touch: &TouchEvent| {
            if touch.phase == TouchPhase::Start {
                editor.focus(Place::Video);
            }
            tools.touch(editor, touch, density.get_untracked() as f32);
        })
        .cursor(move || tools.cursor(editor))
        .focusable(move || is_on.get())
        .on_focus(move || editor.has_keyboard(Place::Picture, true))
        .on_blur(move || editor.has_keyboard(Place::Picture, false))
        .accessibility_value(move || AccessibilityValue {
            text: Some(tools.says(editor).into()),
            ..AccessibilityValue::default()
        })
        .on_mouse_leave(move |_: &MouseEvent| tools.leaves())
        .on_mouse_move(move |mouse: &MouseEvent| {
            if mouse.pressed_button != Some(MouseButton::Middle) {
                let (x, y) = place(mouse.position);
                if mouse.pressed_button.is_none() {
                    tools.hover(editor, at(x as f32, y as f32), mouse.modifiers);
                }
                return from.set(None);
            }
            let now = place(mouse.position);
            if let Some(before) = from.get_untracked().filter(|_| !tools.is_held_now()) {
                video.pan((now.0 - before.0, now.1 - before.1));
            }
            from.set(Some(now));
        })
        .child(
            view()
                .absolute()
                .left(points(|area| area.left))
                .top(points(|area| area.top))
                .w(points(|area| area.width))
                .h(points(|area| area.height))
                .pointer_events(PointerEvents::None)
                .child(when(move || video.is_open(), move || picture(video))),
        )
        .child(when(move || is_on.get(), move || visual::overlay(editor)))
        .child(visual::notes(editor))
        .child(when(
            move || editor.keyboard.get() == Some(Place::Picture),
            || view().absolute().inset_0().border_2().border_color(ACCENT).pointer_events(PointerEvents::None),
        ))
        .child(when(move || !video.is_open(), move || nothing(editor)));
    with_picture_menu(editor, picture)
}

/// Without a video: why, and where to get one.
fn nothing(editor: Editor) -> impl IntoElement {
    let video = editor.video;
    let says = move || match video.stage.get() {
        Stage::Empty | Stage::Open if platform::HERE => t!("video.empty"),
        Stage::Empty | Stage::Open => t!("video.not_here"),
        stage => stage.text(),
    };
    let open = move |command: VideoCommand| {
        text_button(move || command.label(), false, move || command.run(editor)).into_element()
    };
    view()
        .absolute()
        .inset_0()
        .items_center()
        .justify_center()
        .gap(px(10.0))
        .px(px(16.0))
        .child(text(says).text_size(px(12.0)).text_color(FAINT).text_center())
        .child(when(platform::HERE, move || {
            view()
                .flex_row()
                .flex_wrap()
                .justify_center()
                .gap(px(8.0))
                .child(open(VideoCommand::Open))
                .child(open(VideoCommand::Blank))
                .into_element()
        }))
}

/// Where decoding can start, marked over the slider: one mark for each point
/// there is room for.
fn draw_keyframes(video: Video, width: Points) -> Painter {
    let mut p = Painter::new().fill_color(now(FAINT));
    let width = f32::from(width);
    let last = video.last_frame();
    let frames = if video.slider_keyframes.get() { video.keyframes() } else { Default::default() };
    let mut before = -1.0;
    // A file of keyframes can go on after the video ends.
    for frame in frames.iter().take_while(|frame| **frame <= last) {
        let x = (*frame as f32 / last.max(1) as f32 * width).floor();
        if x > before {
            p = std::mem::take(&mut p).fill_rect(px(x), px(0.0), px(1.0), px(5.0));
            before = x;
        }
    }
    p
}

fn slider(editor: Editor) -> impl IntoElement {
    let video = editor.video;
    let bounds = signal(Bounds::<Points>::default());
    let to = move |touch: &TouchEvent| {
        if let Some(point) = touch.points.iter().find(|p| p.changed)
            && touch.phase != TouchPhase::Cancel
        {
            let (last, bounds) = (untracked(|| video.last_frame()), bounds.get_untracked());
            let width = f32::from(bounds.size.width - EDGE - EDGE).max(1.0);
            let part = (f32::from(point.page.x - bounds.origin.x - EDGE) / width).clamp(0.0, 1.0);
            let frame = (part * last as f32).round() as i32;
            // With Shift it stops at the nearest key frame.
            let nearest = || untracked(|| video.keyframes()).iter().copied().min_by_key(|key| key.abs_diff(frame));
            let frame = if touch.modifiers.shift { nearest().unwrap_or(frame) } else { frame };
            editor.seek_frame(frame);
        }
    };
    let frame = computed(move || video.frame_at(editor.time.get()));
    let part = computed(move || frame.get() as f32 / video.last_frame().max(1) as f32);
    let area = editor.slider;
    let turned = signal(0.0_f32);
    view()
        .element_ref(&area)
        .h(px(24.0))
        .flex_none()
        .px(EDGE)
        .justify_center()
        .on_layout(move |_: &Bounds<Points>| {
            // `on_layout` counts from the parent; pointers from the window.
            let measured = area.measure();
            spawn(async move {
                if let Some(measured) = measured.await {
                    bounds.set(Bounds { origin: measured.page, size: measured.frame.size });
                }
            });
        })
        .on_touch(move |touch: &TouchEvent| {
            if touch.phase == TouchPhase::Start {
                editor.focus(Place::Video);
            }
            to(touch);
        })
        .on_wheel(move |wheel: &WheelEvent| {
            let along = match wheel.delta {
                WheelDelta::Lines(by) => by.y,
                WheelDelta::Points(by) => f32::from(by.y) / 40.0,
            };
            let by = turned.get_untracked() + along / 3.0;
            turned.set(by.fract());
            if by.trunc() != 0.0 && video.is_open_now() {
                editor.seek_frame(frame.get_untracked() + by.trunc() as i32);
            }
        })
        .focusable(true)
        .on_focus(move || editor.has_keyboard(Place::Video, true))
        .on_blur(move || editor.has_keyboard(Place::Video, false))
        .label(|| t!("video.position"))
        .accessibility_value(move || AccessibilityValue {
            text: Some(format!("{}, {}", time::format(editor.time.get()), frame.get()).into()),
            ..AccessibilityValue::default()
        })
        .child(
            view()
                .h(px(5.0))
                .child(canvas(move || draw_keyframes(video, bounds.get().size.width - EDGE - EDGE)).size_full()),
        )
        .child(
            view()
                .h(px(4.0))
                .rounded(px(2.0))
                .bg(PRESSED)
                .border_1()
                .border_color(move || if editor.keyboard.get() == Some(Place::Video) { ACCENT } else { FIELD_LINE })
                .child(
                    view()
                        .absolute()
                        .top(px(-6.0))
                        .w(px(8.0))
                        .h(px(14.0))
                        .ml(px(-4.0))
                        .rounded(px(2.0))
                        .bg(move || if video.is_open() { ACCENT } else { DISABLED })
                        .left(move || relative(part.get()))
                        .pointer_events(PointerEvents::None),
                ),
        )
}

/// The sizes offered, and the one that is.
fn zoom_choice(video: Video) -> impl IntoElement {
    let now = move || video.zoom.get().percent.map_or_else(|| "fit".to_owned(), |percent| percent.to_string());
    let items = move || {
        let mut items = vec![("fit".to_owned(), t!("video.fit_short"))];
        let chosen = video.zoom.get().percent;
        let mut each = vec![25.0, 50.0, 75.0, 100.0, 150.0, 200.0, 400.0];
        if let Some(percent) = chosen.filter(|percent| !each.contains(percent)) {
            each.push(percent);
            each.sort_by(f64::total_cmp);
        }
        items.extend(each.into_iter().map(|percent| (percent.to_string(), format!("{percent}%"))));
        items
    };
    choice(items, now, || t!("video.zoom"), px(76.0), move |name| video.zoom_to(name.parse().ok(), None))
}

/// The script is written for a picture of another shape: what to do about it,
/// without holding up the work.
fn apart(editor: Editor) -> impl IntoElement {
    let video = editor.video;
    let shapes = computed(move || video.apart(editor));
    let size = |(width, height): (i32, i32)| format!("{width} × {height}");
    dynamic(move || {
        shapes.get().map(|shapes| {
            let says = move || t!("video.apart", script = size(shapes.script), video = size(shapes.video));
            let mend = move || {
                let (width, height) = shapes.mended();
                let mut script = editor.document();
                script.set_value("Script Info", "PlayResX", Some(&width.to_string()));
                script.set_value("Script Info", "PlayResY", Some(&height.to_string()));
                editor.replace(script);
            };
            view()
                .flex_none()
                .flex_row()
                .flex_wrap()
                .items_center()
                .gap(px(6.0))
                .px(px(8.0))
                .py(px(4.0))
                .border_t_1()
                .border_color(LINE)
                .child(text(says).flex_1().min_w(px(150.0)).text_size(SMALL).text_color(TEXT))
                .child(text_button(move || t!("video.apart_mend", size = size(shapes.mended())), true, mend))
                .child(text_button(|| t!("video.apart_leave"), false, move || video.left_apart.set(Some(shapes))))
                .into_element()
        })
    })
}

/// The row under the slider. What matters less goes first when there is no
/// room for all of it.
fn controls(editor: Editor) -> impl IntoElement {
    let video = editor.video;
    let width = signal(px(0.0));
    let has_room = move |needed: f32| computed(move || width.get() >= px(needed));
    let readout = computed(move || time::format(editor.time.get()));
    let frame = computed(move || video.frame_at(editor.time.get()));
    let is_key = computed(move || {
        let frame = frame.get();
        video.keyframes().binary_search(&frame).is_ok()
    });
    let from_line = computed(move || {
        let now = editor.time.get();
        editor
            .active_line()
            .map_or_else(String::new, |(span, _)| format!("{:+} ms; {:+} ms", now - span.start, now - span.end))
    });
    // The keyboard stays with the work.
    let run = move |command: Command| {
        move || {
            let asked = editor.tools.asked.get_untracked();
            command.run(editor);
            editor.back_to_work(asked);
        }
    };
    let command = move |command: Command, icon: Icon| {
        icon_button(move || icon, move || command.label(), move || command.enabled(editor), run(command))
    };
    let switch = move |what: VideoCommand| {
        let is_on = move || what.is_on(editor) == Some(true);
        let says = move || match what {
            VideoCommand::Fill if is_on() => t!("video.leave_fill"),
            _ => what.label(),
        };
        let command = Command::Video(what);
        pressed(icon_button(move || what.icon(), says, move || command.enabled(editor), run(command)), is_on)
    };
    // A key frame has a colour and a line under it.
    let back = move || if is_key.get() { ROW_SELECTED } else { PAPER };
    let (has_frame, has_zoom) = (has_room(270.0), has_room(360.0));
    let (has_line, has_switches) = (has_room(560.0), has_room(200.0));
    let lacks =
        move || video.lacking.with(|l| l.as_ref().is_some_and(|l| l.as_ref().map_or(true, |l| !l.fonts.is_empty())));
    view()
        .h(px(27.0))
        .flex_none()
        .flex_row()
        .items_center()
        .overflow_hidden()
        .px(px(3.0))
        .gap(px(2.0))
        .on_layout(move |bounds: &Bounds<Points>| width.set(bounds.size.width))
        .child(icon_button(
            move || if editor.playing.get() { Icon::Pause } else { Icon::Play },
            || Command::PlayPause.label(),
            move || Command::PlayPause.enabled(editor),
            run(Command::PlayPause),
        ))
        .child(command(Command::PlayLine, Icon::PlayLine))
        .child(field().w(px(76.0)).bg(back).child(text_field(
            move || readout.get(),
            || t!("video.time"),
            move |text| {
                if let Some(ms) = time::parse(text) {
                    editor.seek(ms);
                }
            },
        )))
        .child(when(
            move || has_frame.get(),
            move || {
                field()
                    .w(px(62.0))
                    .bg(back)
                    .tooltip(hint(move || match is_key.get() {
                        true => t!("video.keyframe"),
                        false => t!("video.frame"),
                    }))
                    .child(text_field(
                        move || frame.get().to_string(),
                        || t!("video.frame"),
                        move |text| {
                            if let Some(frame) = crate::fields::number(text) {
                                editor.seek_frame(frame);
                            }
                        },
                    ))
            },
        ))
        .child(view().flex_1().min_w(px(0.0)).child(when(
            move || has_line.get(),
            move || {
                text(move || from_line.get())
                    .tooltip(hint(|| t!("video.from_line")))
                    .ml(px(6.0))
                    .text_size(SMALL)
                    .text_color(FAINT)
                    .truncate()
            },
        )))
        .child(when(lacks, move || {
            view().text_color(ERROR).child(icon_button(
                || Icon::Warning,
                || VideoCommand::Details.label(),
                || true,
                move || VideoCommand::Details.run(editor),
            ))
        }))
        .child(when(move || has_zoom.get(), move || zoom_choice(video)))
        .child(when(
            move || has_switches.get(),
            move || {
                view()
                    .flex_row()
                    .child(switch(VideoCommand::AutoScroll))
                    .child(switch(VideoCommand::Enlarge))
                    .child(switch(VideoCommand::Fill))
            },
        ))
}

pub fn video(editor: Editor) -> impl IntoElement {
    let video = editor.video;
    video.follow(editor);
    video.visual.follow(editor);
    view()
        .flex_1()
        .min_w(px(0.0))
        .bg(WINDOW)
        .font_family(fonts::interface())
        .child(
            view()
                .flex_1()
                .min_h(px(0.0))
                .flex_row()
                .child(when(move || video.visual.is_shown.get(), move || visual::bar(editor)))
                .child(view().flex_1().min_w(px(0.0)).child(screen(editor))),
        )
        .child(apart(editor))
        .child(slider(editor))
        .child(controls(editor))
}

impl Loaded {
    pub fn name(&self) -> String {
        self.place.as_ref().map_or_else(|| t!("video.blank_name"), crate::platform::files::Place::name)
    }
}
