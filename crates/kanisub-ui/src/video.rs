//! The picture and what moves through it.

use std::{cell::Cell, rc::Rc};

use kanisub_core::time;
use nsh_core::{TouchEvent, TouchPhase, element::ImageSrc, prelude::*};

use crate::{
    command::Command,
    editor::{Editor, Place},
    icons::Icon,
    platform::{
        fonts,
        media::{self, FPS, Frame, HEIGHT, LENGTH, Screen, WIDTH},
        work,
    },
    theme::*,
    widgets::{field, hint, icon_button, text_field},
};

/// The pixels of a frame, lent to nsh.
struct Pixels(Frame);

impl AsRef<[u8]> for Pixels {
    fn as_ref(&self) -> &[u8] {
        &self.0.pixels
    }
}

/// The picture, by whichever way the host has: its own component, or an
/// image handed over anew for each frame.
fn picture(editor: Editor) -> impl IntoElement {
    let image_shown = signal_with(None::<ImageSrc>, nsh_core::element::SignalEquals::Never);
    let busy = Rc::new(Cell::new(false));
    let wanted = computed(move || editor.time.get() * FPS / 1000);
    let made = signal(-1);
    effect(move || {
        // One picture at a time: a machine that cannot keep up skips some
        // rather than falling behind.
        let (wanted, last) = (wanted.get(), made.get());
        if busy.get() || wanted == last {
            return;
        }
        busy.set(true);
        let busy = busy.clone();
        spawn(async move {
            let frame = work::run(move || media::picture(wanted * 1000 / FPS)).await;
            busy.set(false);
            if let Some(frame) = frame {
                match Screen::provided() {
                    Some(screen) => screen.show(frame),
                    None => image_shown.set(Some(ImageSrc::rgba(WIDTH as u32, HEIGHT as u32, Pixels(frame)))),
                }
            }
            made.set(wanted);
        });
    });
    let shape = WIDTH as f32 / HEIGHT as f32;
    if Screen::provided().is_some() {
        native(Screen::COMPONENT).w_full().aspect_ratio(shape).into_element()
    } else {
        view()
            .w_full()
            .aspect_ratio(shape)
            .child(dynamic(move || image_shown.get().map(|src| image(src).size_full())))
            .into_element()
    }
}

fn slider(editor: Editor) -> impl IntoElement {
    let bounds = signal(Bounds::<Points>::default());
    let to = move |touch: &TouchEvent| {
        if let Some(point) = touch.points.iter().find(|p| p.changed)
            && touch.phase != TouchPhase::Cancel
        {
            let width = f32::from(bounds.get_untracked().size.width).max(1.0);
            let x = f32::from(point.page.x - bounds.get_untracked().origin.x) / width;
            editor.seek((x.clamp(0.0, 1.0) * LENGTH as f32) as i32);
        }
    };
    let part = computed(move || editor.time.get() as f32 / LENGTH as f32);
    let area = editor.slider;
    view()
        .element_ref(&area)
        .h(px(22.0))
        .flex_none()
        .mx(px(8.0))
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
        .focusable(true)
        .on_focus(move || editor.has_keyboard(Place::Video, true))
        .on_blur(move || editor.has_keyboard(Place::Video, false))
        .label(|| t!("video.position"))
        .child(
            view()
                .h(px(4.0))
                .rounded(px(2.0))
                .bg(PRESSED)
                .border_1()
                .border_color(move || if editor.keyboard.get() == Some(Place::Video) { ACCENT } else { FIELD_LINE }),
        )
        .child(
            view()
                .absolute()
                .top(px(4.0))
                .w(px(8.0))
                .h(px(14.0))
                .ml(px(-4.0))
                .rounded(px(2.0))
                .bg(ACCENT)
                .left(move || relative(part.get()))
                .pointer_events(PointerEvents::None),
        )
}

pub fn video(editor: Editor) -> impl IntoElement {
    let readout = computed(move || time::format(editor.time.get()));
    let from_line = computed(move || {
        let now = editor.time.get();
        editor
            .active_line()
            .map_or_else(String::new, |(span, _)| format!("{:+} ms; {:+} ms", now - span.start, now - span.end))
    });
    let command = move |command: Command, icon: Icon| {
        icon_button(move || icon, move || command.label(), move || command.enabled(editor), move || command.run(editor))
    };
    view()
        .flex_1()
        .bg(WINDOW)
        .font_family(fonts::interface())
        .child(
            view()
                .flex_1()
                .min_h(px(0.0))
                .overflow_hidden()
                .bg(VIDEO)
                .justify_center()
                .on_touch(move |touch: &TouchEvent| {
                    if touch.phase == TouchPhase::Start {
                        editor.focus(Place::Video);
                    }
                })
                .child(picture(editor))
                .child(
                    text(|| t!("video.placeholder"))
                        .absolute()
                        .left(px(6.0))
                        .top(px(6.0))
                        .px(px(6.0))
                        .py(px(2.0))
                        .bg(WINDOW)
                        .text_size(SMALL)
                        .text_color(TEXT)
                        .pointer_events(PointerEvents::None),
                ),
        )
        .child(slider(editor))
        .child(
            view()
                .h(px(27.0))
                .flex_none()
                .flex_row()
                .items_center()
                .px(px(3.0))
                .gap(px(2.0))
                .child(icon_button(
                    move || if editor.playing.get() { Icon::Pause } else { Icon::Play },
                    || Command::PlayPause.label(),
                    || true,
                    move || editor.play_pause(),
                ))
                .child(command(Command::PlayLine, Icon::Next))
                .child(field().w(px(90.0)).child(text_field(
                    move || readout.get(),
                    || t!("video.time"),
                    move |text| {
                        if let Some(ms) = time::parse(text) {
                            editor.seek(ms);
                        }
                    },
                )))
                .child(
                    text(move || from_line.get())
                        .tooltip(hint(|| t!("video.from_line")))
                        .ml(px(6.0))
                        .text_size(SMALL)
                        .text_color(FAINT),
                ),
        )
}
