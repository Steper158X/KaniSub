//! Dialogs. They are drawn in the window over everything else, never as a
//! window of their own, so they work the same in a browser tab.

use std::{sync::Arc, time::Duration};

use kanisub_core::{
    charset::{self, Candidate, Charset, Detection},
    edit::Field,
    format::{Loss, LossKind},
    matroska::Track,
    original::Tally,
    plain::Import,
    time,
};
use kanisub_media::{Made, video::Blank};
use nsh_base::{dialog, radio};
use nsh_core::{keymap::When, prelude::*};

use crate::{
    ask::Answer,
    attachments::attachments,
    audio::karaoke_help,
    collector::collector,
    editor::{Editor, Modal},
    glossary,
    icons::logo,
    kanji::kanji_timer,
    linked::{Linked, Source},
    platform::{files::Place, home},
    preferences::preferences,
    properties::properties,
    recovery,
    scripts::{Discard, Lossy},
    settings::{Kept, LinkedFiles, Settings},
    style_editor::style_editor,
    styles,
    tabs::Leave,
    theme::{self, *},
    tracks::{Purpose, kind},
    updates,
    video::{blank, visual_help},
    wide::fit_all,
    widgets::{self, choice, field, one_of, text_field, tick, tick_of},
};

/// What pasting over can change, in the order it is offered. The place says
/// which bit of the setting it is.
const FIELDS: [(Field, fn() -> String); 11] = [
    (Field::Comment, || t!("edit.comment")),
    (Field::Layer, || t!("sort.layer")),
    (Field::Start, || t!("paste_over.start")),
    (Field::End, || t!("paste_over.end")),
    (Field::Style, || t!("grid.style")),
    (Field::Actor, || t!("grid.actor")),
    (Field::MarginLeft, || t!("edit.margin_left")),
    (Field::MarginRight, || t!("edit.margin_right")),
    (Field::MarginVertical, || t!("edit.margin_vertical")),
    (Field::Effect, || t!("grid.effect")),
    (Field::Text, || t!("grid.text")),
];

/// A button beside a dialog's main one, and what it does.
type Choice = (fn() -> String, Box<dyn Fn()>);

/// A dialog whose contents scroll when the window is too low for them.
pub fn frame(
    editor: Editor,
    title: impl Fn() -> String + Clone + 'static,
    width: f32,
    contents: impl IntoElement,
    ok: (impl Fn() -> String + 'static, impl Fn() + Clone + 'static),
    others: Vec<Choice>,
) -> impl IntoElement {
    let contents = scroll().flex_shrink(1.0).flex_grow(0.0).child(view().p(px(14.0)).gap(px(12.0)).child(contents));
    shell(editor, title, width, contents, view(), ok, others)
}

/// What all dialogs have: the place in the middle, the dimmed window behind
/// them, title, contents, buttons: what is `aside`, `ok`, then the others.
/// Escape closes it; Enter does `ok`.
pub fn shell(
    editor: Editor,
    title: impl Fn() -> String + Clone + 'static,
    width: f32,
    contents: impl IntoElement,
    aside: impl IntoElement,
    ok: (impl Fn() -> String + 'static, impl Fn() + Clone + 'static),
    others: Vec<Choice>,
) -> impl IntoElement {
    shell_closing(editor, title, width, contents, aside, ok, others, move || editor.modal.set(None))
}

/// The same for a dialog where Escape does more than close it.
#[allow(clippy::too_many_arguments, reason = "those of a shell, and one")]
pub fn shell_closing(
    editor: Editor,
    title: impl Fn() -> String + Clone + 'static,
    width: f32,
    contents: impl IntoElement,
    aside: impl IntoElement,
    ok: (impl Fn() -> String + 'static, impl Fn() + Clone + 'static),
    others: Vec<Choice>,
    close: impl Fn() + 'static,
) -> impl IntoElement {
    let title = move || widgets::title(title());
    let (ok_label, ok) = ok;
    let enter = ok.clone();
    // Enter on a button presses that button; anywhere else, on a choice
    // too, it is `ok`. The first focus of a window may not be told.
    let on_button = editor.on_button;
    on_button.set(false);
    editor.on_choice.set(None);
    editor.keeps_enter.set(0);
    let done = move || {
        let ok = enter.clone();
        // A field takes what was typed when it loses the keyboard.
        dismiss_keyboard();
        spawn(async move {
            a_moment().await;
            ok();
        });
    };
    effect(move || {
        let on_choice = editor.on_choice.get();
        if editor.keeps_enter.get() > 0 || on_choice == Some(true) {
            return;
        }
        let done = done.clone();
        let options = KeyOptions {
            when: When::Always,
            for_focus: !on_button.get(),
            over_focused: on_choice.is_some().into(),
            ..KeyOptions::default()
        };
        on_key_with("enter", options, move |_| done());
    });
    let mut buttons = view()
        .flex_none()
        .flex_row()
        .justify_end()
        .gap(px(8.0))
        .p(px(12.0))
        .border_t_1()
        .border_color(LINE)
        .child(aside)
        .child(text_button(editor, ok_label, true, ok));
    for (label, run) in others {
        buttons = buttons.child(text_button(editor, label, false, run));
    }
    dialog()
        .animation(ModalAnimation::None)
        .label(title.clone())
        .close_on_backdrop_press(false)
        .on_cancel(close)
        .flex_1()
        .child(view().test_id("behind-dialog").absolute().inset_0().bg(SCRIM).opacity(0.45))
        .child(
            view()
                .test_id("dialog")
                .m(auto())
                .w(px(width))
                .max_w(relative(0.98))
                .max_h(relative(0.94))
                .flex_shrink(1.0)
                .bg(theme::WINDOW)
                .border_1()
                .border_color(FIELD_LINE)
                .rounded(px(5.0))
                .shadow_lg()
                .font_family(crate::platform::fonts::interface())
                .child(
                    text(title)
                        .flex_none()
                        .px(px(14.0))
                        .py(px(10.0))
                        .text_size(px(13.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(TEXT)
                        .border_b_1()
                        .border_color(LINE),
                )
                .child(contents)
                .child(buttons),
        )
}

/// Until what was just changed is on the screen. Not the next frame: a
/// display that sleeps has none.
async fn a_moment() {
    timer(Duration::from_millis(20)).await;
}

/// A button that keeps Enter while it has the keyboard.
fn text_button(
    editor: Editor,
    label: impl IntoReactive<SharedString>,
    main: bool,
    run: impl Fn() + 'static,
) -> impl IntoElement {
    button(editor, widgets::text_button(label, main, run))
}

/// `button` keeps Enter while it has the keyboard.
pub fn button(editor: Editor, button: impl IntoElement) -> impl IntoElement {
    let place = element_ref();
    place.on_focus_in(move || editor.on_button.set(true));
    place.on_focus_out(move || editor.on_button.set(false));
    view().element_ref(&place).child(button)
}

pub fn cancel(editor: Editor) -> Choice {
    (|| t!("dialog.cancel"), Box::new(move || editor.modal.set(None)))
}

pub fn label(content: impl IntoReactive<SharedString>) -> Text {
    text(content).text_size(px(12.0)).text_color(TEXT)
}

fn setting(name: fn() -> String, control: impl IntoElement) -> impl IntoElement {
    view().flex_row().items_center().justify_between().gap(px(12.0)).child(label(name).flex_1()).child(control)
}

/// To a frame of the video, by its number or its time; each follows the other.
fn jump(editor: Editor) -> impl IntoElement {
    let video = editor.video;
    let frame = signal(untracked(|| video.frame_at(editor.time.get())));
    let contents = view()
        .gap(px(12.0))
        .child(setting(
            || t!("jump.frame"),
            field().w(px(110.0)).child(
                text_field(
                    move || frame.get().to_string(),
                    || t!("jump.frame"),
                    move |text| {
                        if let Some(number) = crate::fields::number(text) {
                            frame.set(number.max(0));
                        }
                    },
                )
                .auto_focus(true),
            ),
        ))
        .child(setting(
            || t!("jump.time"),
            field().w(px(110.0)).child(text_field(
                move || time::format(video.time_of(frame.get())),
                || t!("jump.time"),
                move |text| {
                    if let Some(ms) = time::parse(text) {
                        frame.set(untracked(|| video.frame_at(ms)));
                    }
                },
            )),
        ));
    let ok = move || {
        editor.seek_frame(frame.get_untracked());
        editor.modal.set(None);
    };
    self::frame(editor, || t!("command.jump"), 320.0, contents, (|| t!("jump.ok"), ok), vec![cancel(editor)])
}

/// A video of one colour. What is chosen is kept for the next time.
fn blank_video(editor: Editor) -> impl IntoElement {
    let wanted = editor.video.blank;
    let blank = signal(blank::read(&wanted.get_untracked()).unwrap_or(blank::FIRST));
    let length = move || {
        let Blank { rate: (num, den), count, .. } = blank.get();
        (count as i64 * 1000 * den / num) as i32
    };
    let set = move |change: &dyn Fn(&mut Blank)| blank.update(change);
    let row = |name: fn() -> String, value: Input| setting(name, field().w(px(110.0)).child(value));
    let sizes = [(640, 480), (720, 480), (720, 576), (1280, 720), (1920, 1080), (2560, 1440), (3840, 2160)];
    let hex = move || blank.get().colour.iter().map(|part| format!("{part:02X}")).collect::<String>();
    let colour = move || {
        let [r, g, b] = blank.get().colour.map(u32::from);
        AdaptiveColor::rgb(r << 16 | g << 8 | b, r << 16 | g << 8 | b)
    };
    let contents = view()
        .gap(px(12.0))
        .child(row(
            || t!("blank.rate"),
            text_field(
                move || blank::rate_text(blank.get().rate),
                || t!("blank.rate"),
                move |text| {
                    // As long as before.
                    if let Some(rate) = blank::rate(text) {
                        let ms = i64::from(untracked(length));
                        let count = (ms * rate.0 / rate.1 / 1000).clamp(1, blank::MOST as i64) as usize;
                        set(&|blank| (blank.rate, blank.count) = (rate, count));
                    }
                },
            )
            .auto_focus(true),
        ))
        .child(setting(
            || t!("blank.size"),
            choice(
                move || {
                    let mut sizes = sizes.to_vec();
                    let now = blank.with(|blank| (blank.width, blank.height));
                    if !sizes.contains(&now) {
                        sizes.push(now);
                    }
                    sizes.iter().map(|(w, h)| (format!("{w}x{h}"), format!("{w} × {h}"))).collect()
                },
                move || blank.with(|blank| format!("{}x{}", blank.width, blank.height)),
                || t!("blank.size"),
                px(110.0),
                move |name| {
                    if let Some((w, h)) = name.split_once('x').and_then(|(w, h)| w.parse().ok().zip(h.parse().ok())) {
                        set(&|blank| (blank.width, blank.height) = (w, h));
                    }
                },
            ),
        ))
        .child(row(
            || t!("blank.width"),
            text_field(
                move || blank.with(|blank| blank.width.to_string()),
                || t!("blank.width"),
                move |text| {
                    if let Ok(wide) = text.trim().parse() {
                        set(&|blank| blank.width = blank::size(wide));
                    }
                },
            ),
        ))
        .child(row(
            || t!("blank.height"),
            text_field(
                move || blank.with(|blank| blank.height.to_string()),
                || t!("blank.height"),
                move |text| {
                    if let Ok(high) = text.trim().parse() {
                        set(&|blank| blank.height = blank::size(high));
                    }
                },
            ),
        ))
        .child(row(
            || t!("blank.length"),
            text_field(
                move || time::format(length()),
                || t!("blank.length"),
                move |text| {
                    if let Some(ms) = time::parse(text) {
                        let (num, den) = untracked(|| blank.get().rate);
                        let count = (i64::from(ms) * num / den / 1000).clamp(1, blank::MOST as i64) as usize;
                        set(&|blank| blank.count = count);
                    }
                },
            ),
        ))
        .child(setting(
            || t!("blank.colour"),
            view()
                .flex_row()
                .gap(px(6.0))
                .child(view().size(px(23.0)).rounded(px(2.0)).border_1().border_color(FIELD_LINE).bg(colour))
                .child(field().w(px(81.0)).child(text_field(
                    hex,
                    || t!("blank.colour"),
                    move |text| {
                        let text = text.trim().trim_start_matches('#');
                        if let Some(value) = u32::from_str_radix(text, 16).ok().filter(|_| text.len() == 6) {
                            let [_, colour @ ..] = value.to_be_bytes();
                            set(&|blank| blank.colour = colour);
                        }
                    },
                ))),
        ))
        .child(tick(
            || t!("blank.squares"),
            move || blank.with(|blank| blank.squares),
            move |on| set(&|blank| blank.squares = on),
        ));
    let ok = move || {
        let blank = blank.get_untracked();
        wanted.set(blank::write(blank));
        editor.modal.set(None);
        editor.video.open_blank(editor, blank);
    };
    frame(editor, || t!("blank.title"), 360.0, contents, (|| t!("blank.ok"), ok), vec![cancel(editor)])
}

/// What is known of the open video, and which fonts its subtitles lack.
fn details(editor: Editor) -> impl IntoElement {
    let video = editor.video;
    let row = |name: fn() -> String, value: Reactive<SharedString>| {
        view()
            .flex_row()
            .gap(px(12.0))
            .child(label(name).w(px(130.0)).flex_none().text_color(FAINT))
            .child(label(value).flex_1())
    };
    let plain = |value: String| value.into_reactive();
    let mut contents = view().gap(px(8.0));
    if let Some(loaded) = video.loaded.get_untracked() {
        let info = &loaded.info;
        let known = video.known.get_untracked();
        let is_variable = known.whole && known.rate.is_variable();
        let (fps, rate) = (known.rate.fps(), info.rate.unwrap_or((0, 1)));
        let rate = move || {
            if is_variable { t!("details.variable", rate = format!("{fps:.3}")) } else { blank::rate_text(rate) }
        };
        let (length, frames) = (untracked(|| video.length()), known.count);
        let length = move || t!("details.length_is", time = time::format(length), frames = frames);
        contents = contents
            .child(row(|| t!("details.file"), plain(loaded.name())))
            .child(row(|| t!("details.size"), plain(format!("{} × {}", info.width, info.height))))
            .child(row(|| t!("details.rate"), rate.into_reactive()))
            .child(row(|| t!("details.length"), length.into_reactive()))
            .child(row(|| t!("details.keyframes"), plain(untracked(|| video.keyframes()).len().to_string())));
        for (name, file) in [
            (
                (|| t!("linked.timecodes")) as fn() -> String,
                video.timecodes.with_untracked(|f| f.as_ref().map(|f| f.name.clone())),
            ),
            (|| t!("linked.keyframes"), video.keyframe_file.with_untracked(|f| f.as_ref().map(|f| f.name.clone()))),
        ] {
            if let Some(file) = file {
                contents = contents.child(row(name, plain(file)));
            }
        }
        let script = untracked(|| video.script_size(editor));
        contents = contents.child(row(|| t!("details.script"), plain(format!("{} × {}", script.0, script.1))));
        if loaded.place.is_some() {
            let (is_hardware, colours) = (info.hardware, info.colours());
            let (is_guessed, is_wide) = (info.matrix.is_none(), info.wide);
            let decoder = move || if is_hardware { t!("details.hardware") } else { t!("details.software") };
            let said = move || {
                let range = if colours.full { t!("details.full") } else { t!("details.limited") };
                let mut said = format!("{:?}, {range}", colours.matrix);
                if is_guessed {
                    said = t!("details.guessed", colours = said);
                }
                if is_wide {
                    said = t!("details.wide", colours = said);
                }
                said
            };
            contents = contents
                .child(row(|| t!("details.codec"), plain(info.codec.clone())))
                .child(row(|| t!("details.decoder"), decoder.into_reactive()))
                .child(row(|| t!("details.colours"), said.into_reactive()));
        }
    }
    let carried = untracked(|| editor.carried.count());
    if carried > 0 {
        let used = move || t!("details.carried_is", count = carried);
        contents = contents.child(row(|| t!("details.carried"), used.into_reactive()));
    }
    match video.lacking.get_untracked() {
        Some(Err(missing)) => {
            let why = move || t!("video.no_subtitles", missing = crate::video::missing(missing.clone()));
            contents = contents.child(label(why).text_color(ERROR));
        }
        Some(Ok(lacking)) => {
            if !lacking.fonts.is_empty() {
                contents = contents
                    .child(row(|| t!("details.fonts"), plain(lacking.fonts.join("\n"))))
                    .child(label(|| t!("details.fonts_what")).text_color(FAINT));
            }
            if !lacking.characters.is_empty() {
                let each: Vec<String> =
                    lacking.characters.iter().take(20).map(|c| format!("{c} (U+{:04X})", u32::from(*c))).collect();
                contents = contents.child(row(|| t!("details.characters"), plain(each.join(", "))));
            }
        }
        None => {}
    }
    let ok = move || editor.modal.set(None);
    frame(editor, || t!("video.details"), 460.0, contents, (|| t!("dialog.close"), ok), Vec::new())
}

fn paste_over(editor: Editor, settings: Settings) -> impl IntoElement {
    let chosen = settings.paste_over;
    let bits = |fields: &[Field]| {
        FIELDS.iter().enumerate().filter(|(_, (f, _))| fields.contains(f)).map(|(n, _)| 1 << n).sum::<u32>()
    };
    let all = (1 << FIELDS.len()) - 1;
    let mut ticks = view().gap(px(8.0));
    for (n, (_, name)) in FIELDS.iter().enumerate() {
        let on = move || chosen.get() & 1 << n != 0;
        ticks = ticks.child(tick(*name, on, move |_| chosen.update(|c| *c ^= 1 << n)));
    }
    let quick = move |name: fn() -> String, bits: u32| text_button(editor, name, false, move || chosen.set(bits));
    let contents = view().gap(px(12.0)).child(label(|| t!("paste_over.what"))).child(ticks).child(
        view()
            .flex_row()
            .gap(px(6.0))
            .child(quick(|| t!("paste_over.all"), all))
            .child(quick(|| t!("paste_over.none"), 0))
            .child(quick(|| t!("paste_over.times"), bits(&[Field::Start, Field::End])))
            .child(quick(|| t!("grid.text"), bits(&[Field::Text]))),
    );
    let ok = move || {
        let chosen = chosen.get_untracked();
        let fields = FIELDS.iter().enumerate().filter(|(n, _)| chosen & 1 << n != 0);
        editor.modal.set(None);
        editor.paste_over(fields.map(|(_, (field, _))| *field).collect());
    };
    frame(editor, || t!("command.paste_over"), 400.0, contents, (|| t!("paste_over.ok"), ok), vec![cancel(editor)])
}

fn about(editor: Editor) -> impl IntoElement {
    let words = view()
        .flex_shrink(1.0)
        .gap(px(8.0))
        .child(label(format!("{} {}", crate::NAME, env!("CARGO_PKG_VERSION"))).font_weight(FontWeight::BOLD))
        .child(label(|| t!("about.what")))
        .child(label(|| t!("about.licence")).text_color(FAINT))
        .child(label(|| t!("about.icons")).text_color(FAINT));
    let words = match home::folder() {
        Some(folder) => words.child(label(move || t!("about.data", folder = folder.clone())).text_color(FAINT)),
        None => words,
    };
    let contents = view().flex_row().items_center().gap(px(16.0)).child(logo(72.0)).child(words);
    let ok = move || editor.modal.set(None);
    frame(editor, || t!("command.about"), 380.0, contents, (|| t!("dialog.close"), ok), Vec::new())
}

/// The folder for the data cannot be written to.
fn missed(editor: Editor, folder: String, instead: Option<String>, answer: Answer<()>) -> impl IntoElement {
    let what = move || match &instead {
        Some(instead) => t!("missed.instead", instead = instead),
        None => t!("missed.nowhere", folder = folder),
    };
    let ok = move || {
        answer.give(());
        editor.modal.set(None);
    };
    frame(editor, || t!("missed.title"), 480.0, label(what), (|| t!("dialog.close"), ok), vec![])
}

fn discard(editor: Editor, answer: Answer<Discard>) -> impl IntoElement {
    let give = move |what: Discard| {
        let answer = answer.clone();
        move || {
            answer.give(what);
            editor.modal.set(None);
        }
    };
    let others: Vec<Choice> = vec![(|| t!("discard.ok"), Box::new(give(Discard::Lose))), cancel(editor)];
    let save = give(Discard::Save);
    frame(editor, || t!("discard.title"), 420.0, label(|| t!("discard.text")), (|| t!("command.save"), save), others)
}

/// A few rows of a file, as one charset has them.
fn sample(rows: impl IntoReactive<SharedString>) -> impl IntoElement {
    view()
        .bg(PAPER)
        .border_1()
        .border_color(FIELD_LINE)
        .rounded(px(2.0))
        .px(px(8.0))
        .py(px(5.0))
        .child(label(rows).line_height(px(20.0)))
}

fn which_charset(
    editor: Editor,
    (name, bytes): (String, Arc<Vec<u8>>),
    found: &Detection,
    answer: Answer<Charset>,
) -> impl IntoElement {
    let chosen = signal(found.charset);
    let mut likely = view().gap(px(10.0));
    for Candidate { charset, preview } in found.candidates.clone() {
        let rows: Vec<&str> = preview.lines().take(3).collect();
        likely = likely.child(
            view()
                .gap(px(4.0))
                .child(one_of(
                    move || charset.name().to_owned(),
                    move || chosen.get() == charset,
                    move || chosen.set(charset),
                ))
                .child(sample(rows.join("\n"))),
        );
    }
    let is_likely = {
        let likely: Vec<Charset> = found.candidates.iter().map(|c| c.charset).collect();
        move |charset: Charset| likely.contains(&charset)
    };
    let others = {
        let is_likely = is_likely.clone();
        move || {
            let others = Charset::all().filter(|charset| !is_likely(*charset));
            others.map(|charset| (charset.name().to_owned(), charset.name().to_owned())).collect()
        }
    };
    let other = computed(move || Some(chosen.get()).filter(|charset| !is_likely(*charset)));
    let contents = view()
        .gap(px(12.0))
        .child(label(move || t!("charset.which", name = name.clone())))
        .child(likely)
        .child(setting(
            || t!("charset.other"),
            choice(
                others,
                move || other.get().map_or_else(String::new, |charset| charset.name().to_owned()),
                || t!("charset.other"),
                px(180.0),
                move |name| {
                    if let Some(charset) = Charset::from_name(name) {
                        chosen.set(charset);
                    }
                },
            ),
        ))
        .child(when(
            move || other.get().is_some(),
            move || {
                let bytes = bytes.clone();
                sample(move || other.get().map_or_else(String::new, |other| charset::preview(&bytes, other)))
            },
        ));
    let ok = move || {
        answer.give(chosen.get_untracked());
        editor.modal.set(None);
    };
    frame(editor, || t!("charset.title"), 520.0, contents, (|| t!("charset.ok"), ok), vec![cancel(editor)])
}

fn import(editor: Editor, settings: Settings, answer: Answer<Import>) -> impl IntoElement {
    let live = |value: Kept<String>, name: fn() -> String| {
        setting(
            name,
            field().w(px(70.0)).child(text_field(move || value.get(), name, move |text| value.set(text.to_owned()))),
        )
    };
    let contents = view()
        .gap(px(12.0))
        .child(label(|| t!("import.what")))
        .child(live(settings.import_actor, || t!("import.actor")))
        .child(live(settings.import_comment, || t!("import.comment")))
        .child(tick(
            || t!("import.blank"),
            move || settings.import_blank.get(),
            move |on| settings.import_blank.set(on),
        ));
    let ok = move || {
        answer.give(Import {
            actor_separator: settings.import_actor.get_untracked(),
            comment_starter: settings.import_comment.get_untracked(),
            blank_rows: settings.import_blank.get_untracked(),
        });
        editor.modal.set(None);
    };
    frame(editor, || t!("import.title"), 440.0, contents, (|| t!("import.ok"), ok), vec![cancel(editor)])
}

fn lost(kind: LossKind) -> String {
    match kind {
        LossKind::Times => t!("loss.times"),
        LossKind::Comments => t!("loss.comments"),
        LossKind::EmptyLines => t!("loss.empty_lines"),
        LossKind::Tags => t!("loss.tags"),
        LossKind::Drawings => t!("loss.drawings"),
        LossKind::Styles => t!("loss.styles"),
        LossKind::Actors => t!("loss.actors"),
        LossKind::Layers => t!("loss.layers"),
        LossKind::Margins => t!("loss.margins"),
        LossKind::Effects => t!("loss.effects"),
        LossKind::Attachments => t!("loss.attachments"),
        LossKind::Extradata => t!("loss.extradata"),
        LossKind::Script => t!("loss.script"),
    }
}

fn losses(editor: Editor, name: String, losses: Vec<Loss>, answer: Answer<Lossy>) -> impl IntoElement {
    let give = move |what: Lossy| {
        let answer = answer.clone();
        move || {
            answer.give(what);
            editor.modal.set(None);
        }
    };
    let mut list = view().gap(px(5.0));
    for Loss { kind, lines, first } in losses {
        let where_ = move || {
            if lines == 0 { String::new() } else { t!("loss.lines", lines = lines, first = first + 1) }
        };
        list = list.child(
            view()
                .flex_row()
                .justify_between()
                .gap(px(12.0))
                .child(label(move || lost(kind)).flex_1())
                .child(label(where_).text_color(FAINT)),
        );
    }
    let contents = view().gap(px(12.0)).child(label(move || t!("loss.what", name = name.clone()))).child(list);
    let others: Vec<Choice> = vec![(|| t!("loss.write"), Box::new(give(Lossy::Write))), cancel(editor)];
    frame(editor, || t!("loss.title"), 480.0, contents, (|| t!("loss.keep"), give(Lossy::KeepAss)), others)
}

/// The files with unsaved changes, each with a tick: those that have none
/// lose their changes.
fn leave(editor: Editor, unsaved: Vec<Editor>, answer: Answer<Leave>) -> impl IntoElement {
    let all: Leave = unsaved.iter().map(|one| one.tab).collect();
    let chosen = signal(all.clone());
    let mut list = view().border_1().border_color(FIELD_LINE).rounded(px(2.0)).bg(PAPER).py(px(3.0));
    for one in unsaved {
        let tab = one.tab;
        let on = move || chosen.with(|chosen| chosen.contains(&tab));
        let set = move |on: bool| {
            chosen.update(|chosen| {
                chosen.retain(|other| *other != tab);
                chosen.extend(on.then_some(tab));
            });
        };
        list = list.child(view().px(px(8.0)).py(px(4.0)).child(tick(move || one.tab_name(), on, set)));
    }
    let give = move |what: &'static dyn Fn(Leave) -> Leave| {
        let answer = answer.clone();
        move || {
            answer.give(what(chosen.get_untracked()));
            editor.modal.set(None);
        }
    };
    let count = all.len();
    let label_of = move || match chosen.with(Vec::len) {
        0 => t!("discard.ok"),
        some if some < count => t!("leave.save_some"),
        _ => t!("leave.save_all"),
    };
    let others: Vec<Choice> = vec![(|| t!("discard.ok"), Box::new(give(&|_| Leave::new()))), cancel(editor)];
    let contents = view().gap(px(12.0)).child(label(|| t!("leave.text"))).child(list);
    frame(editor, || t!("discard.title"), 460.0, contents, (label_of, give(&|chosen| chosen)), others)
}

/// Copies to open. After a crash those of all tabs are ticked, else one is
/// chosen.
fn copies(
    editor: Editor,
    crashed: bool,
    copies: Vec<recovery::Copy>,
    answer: Answer<Vec<recovery::Copy>>,
) -> impl IntoElement {
    let has_ticks = crashed && copies.len() > 1 && editor.window.uses_tabs();
    let chosen = signal(if has_ticks { (0..copies.len()).collect() } else { vec![0_usize] });
    let part = |content: Text, width: f32| content.w(px(width)).flex_none().truncate();
    let mut list = view().border_1().border_color(FIELD_LINE).rounded(px(2.0)).bg(PAPER);
    for (n, copy) in copies.iter().enumerate() {
        let on = move || chosen.with(|chosen| chosen.contains(&n));
        let (is_original, lines) = (copy.is_original(), copy.lines);
        let kind = move || if is_original { t!("copies.original") } else { t!("copies.autosave") };
        let spoken = format!("{} {}", copy.name, copy.time);
        let about = view()
            .flex_1()
            .flex_row()
            .items_center()
            .gap(px(10.0))
            .child(label(copy.name.clone()).flex_1().min_w(px(0.0)).truncate())
            .child(part(label(copy.time.clone()), 130.0))
            .child(part(label(kind).text_color(FAINT), 120.0))
            .child(part(label(move || t!("copies.lines", lines = lines)), 90.0).text_right());
        let row = view().px(px(8.0)).py(px(5.0)).bg(move || if on() { ROW_SELECTED } else { PAPER });
        list = list.child(if has_ticks {
            let set = move |on: bool| {
                chosen.update(|chosen| {
                    chosen.retain(|other| *other != n);
                    chosen.extend(on.then_some(n));
                    chosen.sort_unstable();
                });
            };
            row.child(tick_of(move || spoken.clone(), on, set, about)).into_element()
        } else {
            radio()
                .checked(on)
                .on_change(move |_: &bool| chosen.set(vec![n]))
                .accessibility_label(move || Some(SharedString::from(spoken.clone())))
                .child(row.child(about))
                .into_element()
        });
    }
    let what = move || if crashed { t!("copies.crashed") } else { t!("copies.what") };
    let contents = view().gap(px(12.0)).child(label(what)).child(list);
    let ok = move || {
        let wanted: Vec<_> = chosen.get_untracked().iter().filter_map(|&n| copies.get(n).cloned()).collect();
        if !wanted.is_empty() {
            answer.give(wanted);
        }
        editor.modal.set(None);
    };
    let later: Choice = (|| t!("copies.later"), Box::new(move || editor.modal.set(None)));
    let others = if crashed { vec![later] } else { vec![cancel(editor)] };
    let title = move || if crashed { t!("copies.crashed_title") } else { t!("command.open_copy") };
    frame(editor, title, 640.0, contents, (|| t!("copies.ok"), ok), others)
}

/// What a script names, all of it in one question.
fn linked_files(
    editor: Editor,
    settings: Settings,
    linked: Linked,
    missing: Vec<String>,
    answer: Answer<()>,
) -> impl IntoElement {
    let every_time = signal(false);
    let place = |place: Place| place.key().unwrap_or_else(|| place.name()).into_reactive();
    let row = |name: fn() -> String, value: Reactive<SharedString>, colour: AdaptiveColor| {
        let name = label(name).w(px(90.0)).flex_none().text_color(FAINT);
        view().flex_row().gap(px(12.0)).child(name).child(label(value).flex_1().text_color(colour))
    };
    let mut rows = view().gap(px(6.0));
    let video = linked.video.map(|video| match video {
        Source::File(file) => place(file),
        Source::Made(_) => (|| t!("video.blank_name")).into_reactive(),
    });
    let audio = linked.audio.map(|audio| match audio {
        Source::File(file) => place(file),
        Source::Made(Made::Blank) => (|| t!("linked.blank")).into_reactive(),
        Source::Made(Made::Noise) => (|| t!("linked.noise")).into_reactive(),
    });
    let names: [fn() -> String; 4] =
        [|| t!("linked.video"), || t!("linked.audio"), || t!("linked.timecodes"), || t!("linked.keyframes")];
    for (name, value) in names.into_iter().zip([video, audio, linked.timecodes.map(place), linked.keyframes.map(place)])
    {
        if let Some(value) = value {
            rows = rows.child(row(name, value, TEXT));
        }
    }
    for name in missing {
        rows = rows.child(row(|| t!("linked.missing"), name.into_reactive(), ERROR));
    }
    let mut contents = view().gap(px(12.0)).child(label(|| t!("linked.what"))).child(rows);
    if linked.is_far {
        contents = contents.child(label(|| t!("linked.far")).text_color(ERROR));
    }
    let contents =
        contents.child(tick(|| t!("linked.every_time"), move || every_time.get(), move |on| every_time.set(on)));
    let done = move |chosen: LinkedFiles| {
        if every_time.get_untracked() {
            settings.linked_files.set(chosen);
        }
        editor.modal.set(None);
    };
    let ok = move || {
        answer.give(());
        done(LinkedFiles::Always);
    };
    let not_now: Choice = (|| t!("linked.not_now"), Box::new(move || done(LinkedFiles::Never)));
    frame(editor, || t!("linked.title"), 520.0, contents, (|| t!("linked.ok"), ok), vec![not_now])
}

fn finish(editor: Editor, answer: Answer<()>) -> impl IntoElement {
    let (done, all) = Tally::default().of(&editor.document());
    let place = editor.file.with_untracked(|file| file.original_place().filter(|_| file.has_original));
    let mut contents = view()
        .gap(px(12.0))
        .child(label(move || if done < all { t!("finish.waiting", lines = all - done) } else { t!("finish.all") }));
    if let Some(name) = place.map(|place| place.name()) {
        contents = contents.child(label(move || t!("finish.what", name = name.clone())));
    }
    let ok = move || {
        answer.give(());
        editor.modal.set(None);
    };
    frame(editor, || t!("translate.finish"), 440.0, contents, (|| t!("finish.ok"), ok), vec![cancel(editor)])
}

/// Files that are in the way of those to write. To leave them is the first
/// choice: nothing is lost by it.
fn replace(editor: Editor, folder: String, names: &[String], answer: Answer<bool>) -> impl IntoElement {
    const SHOWN: usize = 8;
    let more = names.len().saturating_sub(SHOWN);
    let mut list = names.iter().take(SHOWN).cloned().collect::<Vec<_>>().join("\n");
    if more > 0 {
        list.push_str("\n…");
    }
    let count = names.len();
    let contents = view()
        .gap(px(12.0))
        .child(label(move || t!("replace.what", folder = folder.clone(), count = count)))
        .child(view().p(px(8.0)).border_1().border_color(FIELD_LINE).rounded(px(2.0)).bg(PAPER).child(label(list)));
    let give = move |replaces: bool| {
        let answer = answer.clone();
        move || {
            answer.give(replaces);
            editor.modal.set(None);
        }
    };
    let others: Vec<Choice> = vec![(|| t!("replace.replace"), Box::new(give(true))), cancel(editor)];
    frame(editor, || t!("replace.title"), 460.0, contents, (|| t!("replace.keep"), give(false)), others)
}

fn tracks(
    editor: Editor,
    name: String,
    tracks: Arc<Vec<Track>>,
    purpose: Purpose,
    answer: Answer<(usize, Purpose)>,
) -> impl IntoElement {
    let first = tracks.iter().position(|track| track.format.is_some());
    let chosen = signal(first);
    let rows: Vec<ElementRef> = tracks.iter().map(|_| element_ref()).collect();
    let can: Vec<usize> = (0..tracks.len()).filter(|n| tracks[*n].format.is_some()).collect();
    let places = rows.clone();
    let step = move |down: bool| {
        let now = chosen.get_untracked();
        let mut usable = can.iter().copied();
        let next = if down { usable.find(|n| Some(*n) > now) } else { usable.rfind(|n| Some(*n) < now) };
        if let Some(next) = next {
            chosen.set(Some(next));
            places[next].focus();
        }
    };
    for (key, down) in [("up", false), ("down", true)] {
        let step = step.clone();
        on_key_with(key, KeyOptions { when: When::Always, for_focus: true, ..KeyOptions::default() }, move |_| {
            step(down)
        });
    }
    let mut list = view().border_1().border_color(FIELD_LINE).rounded(px(2.0)).bg(PAPER);
    for (n, track) in tracks.iter().enumerate() {
        let on = move || chosen.get() == Some(n);
        let can = track.format.is_some();
        let colour = if can { TEXT } else { DISABLED };
        let (code, title) = (track.language.clone(), track.name.clone());
        let (is_default, is_forced) = (track.is_default, track.is_forced);
        let shown = {
            let track = track.clone();
            move || kind(&track)
        };
        let marks = move || {
            let marks = [(is_default, t!("tracks.default")), (is_forced, t!("tracks.forced"))];
            marks.into_iter().filter(|(is, _)| *is).map(|(_, mark)| mark).collect::<Vec<_>>().join(", ")
        };
        let spoken = format!("{} {title}", crate::tracks::language(&code));
        list = list.child(
            radio()
                .element_ref(&rows[n])
                .checked(on)
                .disabled(!can)
                .on_change(move |_: &bool| chosen.set(Some(n)))
                .accessibility_label(move || Some(SharedString::from(spoken.trim().to_owned())))
                .flex_row()
                .items_center()
                .gap(px(10.0))
                .px(px(8.0))
                .py(px(5.0))
                .bg(move || if on() { ROW_SELECTED } else { PAPER })
                .child(
                    label(move || crate::tracks::language(&code))
                        .text_color(colour)
                        .w(px(150.0))
                        .flex_none()
                        .truncate(),
                )
                .child(label(title).text_color(colour).flex_1().min_w(px(0.0)).truncate())
                .child(label(marks).text_color(FAINT).w(px(110.0)).flex_none().truncate())
                .child(label(shown).text_color(colour).w(px(90.0)).flex_none().text_right().truncate()),
        );
    }
    let what = move || match first {
        Some(_) => t!("tracks.what", name = name.clone()),
        None => t!("tracks.only_pictures", name = name.clone()),
    };
    let contents = view().gap(px(12.0)).child(label(what)).child(list);
    let give = move |purpose: Purpose| {
        let answer = answer.clone();
        move || {
            if let Some(at) = chosen.get_untracked() {
                answer.give((at, purpose));
            }
            editor.modal.set(None);
        }
    };
    let title = || t!("command.from_video");
    if first.is_none() {
        let close = move || editor.modal.set(None);
        return frame(editor, title, 600.0, contents, (|| t!("dialog.close"), close), vec![]).into_element();
    }
    let original: fn() -> String = || t!("tracks.as_original");
    if purpose == Purpose::Original {
        return frame(editor, title, 600.0, contents, (original, give(purpose)), vec![cancel(editor)]).into_element();
    }
    let others: Vec<Choice> = vec![(original, Box::new(give(Purpose::Original))), cancel(editor)];
    frame(editor, title, 600.0, contents, (|| t!("tracks.open"), give(purpose)), others).into_element()
}

fn taking(editor: Editor, name: String, share: Signal<u32>, answer: Answer<()>) -> impl IntoElement {
    let contents = view()
        .gap(px(10.0))
        .child(label(move || t!("tracks.taking", name = name.clone(), percent = share.get())))
        .child(
            view()
                .h(px(8.0))
                .rounded(px(2.0))
                .border_1()
                .border_color(FIELD_LINE)
                .bg(PAPER)
                .child(view().h_full().w(move || relative(share.get() as f32 / 100.0)).bg(ACCENT)),
        );
    let stop = move || {
        answer.give(());
        editor.modal.set(None);
    };
    frame(editor, || t!("command.from_video"), 440.0, contents, (|| t!("dialog.cancel"), stop), vec![])
}

pub fn dialogs(editor: Editor, settings: Settings) -> impl IntoElement {
    // The keyboard goes back to where it was.
    let open = computed(move || editor.modal.with(Option::is_some));
    let (was_open, of_tool) = (std::cell::Cell::new(false), std::cell::Cell::new(false));
    effect(move || {
        let open = open.get();
        let was_open = was_open.replace(open);
        if open && !was_open {
            of_tool.set(editor.tools.has_keyboard.get_untracked());
        }
        if was_open && !open {
            editor.back_from_dialog(of_tool.get());
        }
    });
    dynamic(move || {
        editor.modal.get().map(|modal| match modal {
            Modal::Jump => jump(editor).into_element(),
            Modal::PasteOver => paste_over(editor, settings).into_element(),
            Modal::Preferences => preferences(editor).into_element(),
            Modal::About => about(editor).into_element(),
            Modal::BlankVideo => blank_video(editor).into_element(),
            Modal::Details => details(editor).into_element(),
            Modal::VisualHelp => visual_help(editor).into_element(),
            Modal::Update(shown) => updates::dialog(editor, shown),
            Modal::Properties => properties(editor).into_element(),
            Modal::Attachments => attachments(editor).into_element(),
            Modal::Fit => fit_all(editor).into_element(),
            Modal::Glossary(at) => glossary::look_after(editor, at).into_element(),
            Modal::Term(draft) => glossary::add_entry(editor, draft).into_element(),
            Modal::Fonts => collector(editor).into_element(),
            Modal::Kanji => kanji_timer(editor).into_element(),
            Modal::KaraokeHelp => karaoke_help(editor).into_element(),
            Modal::Missed { folder, instead, answer } => missed(editor, folder, instead, answer).into_element(),
            Modal::Style(editing) => style_editor(editor, editing).into_element(),
            Modal::NewStorage => styles::new_storage(editor).into_element(),
            Modal::AskStyles(ask, answer) => styles::ask(editor, ask, answer).into_element(),
            Modal::ImportStyles { name, styles, answer } => styles::import(editor, name, styles, answer).into_element(),
            Modal::Discard(answer) => discard(editor, answer).into_element(),
            Modal::Leave { unsaved, answer } => leave(editor, unsaved, answer).into_element(),
            Modal::Charset { file, found, answer } => which_charset(editor, file, &found, answer).into_element(),
            Modal::Import(answer) => import(editor, settings, answer).into_element(),
            Modal::Losses { name, losses: lost, answer } => losses(editor, name, lost, answer).into_element(),
            Modal::Finish(answer) => finish(editor, answer).into_element(),
            Modal::Tracks { name, tracks: found, purpose, answer } => {
                tracks(editor, name, found, purpose, answer).into_element()
            }
            Modal::Replace { folder, names, answer } => replace(editor, folder, &names, answer).into_element(),
            Modal::Taking { name, share, answer } => taking(editor, name, share, answer).into_element(),
            Modal::Linked { linked, missing, answer } => {
                linked_files(editor, settings, linked, missing, answer).into_element()
            }
            Modal::Copies { crashed, copies: found, answer } => copies(editor, crashed, found, answer).into_element(),
        })
    })
}
