//! A style and all of its parts, as Aegisub's Style Editor. The video shows
//! the script with the style as it is here; the script itself changes only
//! with OK or Apply.

use std::{cell::Cell, rc::Rc};

use kanisub_core::{Document, Line, Span, Style, style::clean, styles};
use nsh_base::{SelectEntry, SelectItem, radio, radio_group, select};
use nsh_core::{element::ImageSrc, prelude::*};

use crate::{
    colours::colour_button,
    dialogs::{Side, cancel, label, shell},
    editor::Editor,
    icons::{Icon, icon},
    platform::{
        fonts,
        preview::{self, Preview},
        work,
    },
    styles::{Editing, List},
    theme::*,
    widgets::{Say, choice, field, live_field, popup, tick},
};

/// Any number a field can hold: the least, the most, a step and the decimals.
type Limits = (f64, f64, f64, i32);

fn encodings() -> Vec<(String, String)> {
    let each = [
        (-1, t!("encoding.auto")),
        (0, "ANSI".to_owned()),
        (1, t!("encoding.default")),
        (2, "Symbol".to_owned()),
        (77, "Mac".to_owned()),
        (128, "Shift_JIS".to_owned()),
        (129, "Hangeul".to_owned()),
        (130, "Johab".to_owned()),
        (134, "GB2312".to_owned()),
        (136, "BIG5".to_owned()),
        (161, t!("encoding.greek")),
        (162, t!("encoding.turkish")),
        (163, t!("encoding.vietnamese")),
        (177, t!("encoding.hebrew")),
        (178, t!("encoding.arabic")),
        (186, t!("encoding.baltic")),
        (204, t!("encoding.russian")),
        (222, t!("encoding.thai")),
        (238, t!("encoding.east_european")),
        (255, "OEM".to_owned()),
    ];
    each.into_iter().map(|(number, name)| (number.to_string(), format!("{number} - {name}"))).collect()
}

fn part(name: fn() -> String, contents: impl IntoElement) -> View {
    let title = label(name).font_weight(FontWeight::BOLD).pb(px(3.0)).border_b_1().border_color(LINE);
    view().gap(px(6.0)).child(title).child(contents)
}

/// A name before a control.
fn named(name: fn() -> String, control: impl IntoElement) -> View {
    view().flex_row().items_center().justify_between().gap(px(6.0)).child(label(name).flex_1()).child(control)
}

fn row() -> View {
    view().flex_row().items_center().gap(px(8.0))
}

/// What a number field holds, or `None` when it is no number.
fn read(text: &str, (least, most, _, decimals): Limits) -> Option<f64> {
    let digit = |c: char| match c {
        '๐'..='๙' => char::from(b'0' + (c as u32 - '๐' as u32) as u8),
        ',' => '.',
        c => c,
    };
    let number: f64 = text.trim().chars().map(digit).collect::<String>().parse().ok()?;
    let ten = 10_f64.powi(decimals);
    number.is_finite().then(|| (number.clamp(least, most) * ten).round() / ten)
}

/// A number that the arrow keys step.
fn amount(
    name: fn() -> String,
    width: f32,
    limits: Limits,
    value: impl Fn() -> f64 + Copy + 'static,
    set: impl Fn(f64) + Copy + 'static,
) -> View {
    let take = move |text: &str| {
        if let Some(number) = read(text, limits) {
            set(number);
        }
    };
    let step = move |event: &KeyEvent| {
        let by = match event.key.as_str() {
            "ArrowUp" => limits.2,
            "ArrowDown" => -limits.2,
            _ => return,
        };
        take(&(untracked(value) + by).to_string());
    };
    let input = live_field(move || value().to_string(), name, take, || (), || ()).on_key_down(step);
    field().w(px(width)).child(input)
}

/// The script that shows a style on a picture of this size.
fn sample(style: &Style, text: &str, (width, height): (usize, usize)) -> Document {
    let mut script = Document::default();
    for (key, value) in [
        ("ScriptType", "v4.00+".to_owned()),
        ("PlayResX", width.to_string()),
        ("PlayResY", height.to_string()),
        ("ScaledBorderAndShadow", "yes".to_owned()),
    ] {
        script.set_value("Script Info", key, Some(&value));
    }
    let style = Style { name: "Default".to_owned(), alignment: 5, margins: [0; 3], ..style.clone() };
    script.set_style(0, &style);
    let line = Line { text: format!("{{\\q2}}{text}").into(), style: "Default".into(), ..Line::default() };
    script.insert(0, [(Span { start: 0, end: 1000 }, line)]);
    script
}

/// The style on a plain ground, drawn as on the video.
fn picture(editor: Editor, style: Signal<Style>) -> impl IntoElement {
    let styling = editor.styling;
    let size = signal((0_usize, 0_usize));
    let shown = signal(None::<ImageSrc>);
    let density = computed(|| f64::from(pixel_ratio()));
    let words = move || {
        let words = styling.sample.get();
        if words.trim().is_empty() { t!("styles.sample") } else { words }
    };
    let ground = move || ground_of(&styling.behind.get());
    let preview = Preview::default();
    // One picture at a time; of those asked for meanwhile only the last.
    let (next, is_drawing) = (Rc::new(Cell::new(None)), signal(false));
    effect(move || {
        let (size, density) = (size.get(), density.get());
        if size.0 == 0 || size.1 == 0 {
            return;
        }
        let pixels = [size.0, size.1].map(|side| (side as f64 * density).round() as usize);
        let fonts = editor.carried.fonts().unwrap_or_default();
        next.set(Some((sample(&style.get(), &words(), size), fonts, (pixels[0], pixels[1]), ground())));
        if is_drawing.get_untracked() {
            return;
        }
        is_drawing.set(true);
        let (preview, next) = (preview.clone(), next.clone());
        spawn(async move {
            while let Some((script, fonts, size, ground)) = next.take() {
                if let Some(pixels) = preview.draw(script, fonts, size, ground).await {
                    shown.set(Some(ImageSrc::rgba(size.0 as u32, size.1 as u32, pixels)));
                }
            }
            is_drawing.set(false);
        });
    });
    view().h(px(96.0)).border_1().border_color(FIELD_LINE).overflow_hidden().label(|| t!("styles.preview")).child(
        view()
            .flex_1()
            .on_layout(move |bounds: &Bounds<Points>| {
                size.set((bounds.size.width.0.max(0.0) as usize, bounds.size.height.0.max(0.0) as usize));
            })
            .child(dynamic(move || shown.get().map(|source| image(source).size_full()))),
    )
}

fn ground_of(text: &str) -> [u8; 3] {
    let value = u32::from_str_radix(text, 16).unwrap_or(0x7D_99_B0);
    [(value >> 16) as u8, (value >> 8) as u8, value as u8]
}

/// The font of a style: any name, or one of those there are.
fn font_field(style: Signal<Style>) -> impl IntoElement {
    let names = signal(Vec::<String>::new());
    spawn(async move { names.set(fonts::installed().await) });
    let now = move || style.with(|style| style.font.clone());
    let set = move |name: &str| style.update(|style| style.font = clean(name));
    let input = live_field(now, || t!("styles.font_face"), set, || (), || ());
    let list = move || {
        select()
            .items(move || {
                names.with(|names| {
                    names.iter().map(|name| SelectItem::new(name.clone(), name.clone())).collect::<Vec<_>>()
                })
            })
            .value(move || Some(SharedString::from(now())))
            .on_change(move |next: &Option<SharedString>| {
                if let Some(next) = next {
                    set(next);
                }
            })
            .accessibility_label(|| Some(SharedString::from(t!("styles.fonts"))))
            .popup_style(|s| popup(s).w(px(300.0)))
            .trigger(
                view()
                    .w(px(18.0))
                    .h_full()
                    .items_center()
                    .justify_center()
                    .text_color(FAINT)
                    .hover(|s| s.bg(HOVER))
                    .focus_visible(|s| s.bg(HOVER))
                    .child(icon(Icon::Down)),
            )
            .item_class("focus:bg-accent selected:font-bold")
            .render_item(|item: &SelectEntry| {
                // Its name in letters that can be read, and some of its own.
                view()
                    .h(px(24.0))
                    .px(px(8.0))
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap(px(10.0))
                    .child(text(item.title.clone()).text_size(SMALL).text_color(TEXT).truncate().flex_1())
                    .child(
                        text("กขค Abc")
                            .font_family(SharedString::from(item.title.to_string()))
                            .text_size(px(13.0))
                            .text_color(FAINT),
                    )
            })
    };
    let list = when(move || !names.with(Vec::is_empty), list);
    field().flex_1().min_w(px(0.0)).child(input).child(list)
}

/// Where the lines go, as on the keys of a number pad.
fn alignment(style: Signal<Style>) -> impl IntoElement {
    let mut rows = radio_group().accessibility_label(|| Some(SharedString::from(t!("styles.alignment")))).gap(px(3.0));
    for first in [7, 4, 1] {
        let mut row = view().flex_row().gap(px(3.0));
        for place in first..first + 3 {
            let is_on = move || style.with(|style| style.alignment == place);
            let one = radio()
                .checked(is_on)
                .on_change(move |_: &bool| style.update(|style| style.alignment = place))
                .accessibility_label(move || Some(SharedString::from(place.to_string())))
                .size(px(23.0))
                .items_center()
                .justify_center()
                .rounded(px(2.0))
                .border_1()
                .border_color(move || if is_on() { ACCENT } else { FIELD_LINE })
                .bg(move || if is_on() { ACCENT } else { PAPER })
                .hover(|s| s.border_color(ACCENT))
                .focus_visible(|s| s.border_2().border_color(TEXT))
                .child(
                    text(place.to_string()).text_size(SMALL).text_color(move || if is_on() { ON_ACCENT } else { TEXT }),
                );
            row = row.child(one);
        }
        rows = rows.child(row);
    }
    rows
}

pub fn style_editor(editor: Editor, first: Editing) -> impl IntoElement {
    let styling = editor.styling;
    let editing = signal(first.clone());
    let style = signal(first.style.clone());
    let renames = signal(true);
    let uses = signal(0);
    // Lines that would lose their style with another name for it.
    let count = move || {
        let Editing { list, at, style } = editing.get_untracked();
        let script = editor.document();
        spawn(async move {
            let is_used = list == List::Script && at.is_some();
            let count = work::run(move || if is_used { script.lines_with_style(&style.name) } else { 0 }).await;
            uses.set(count.unwrap_or(0));
        });
    };
    count();
    effect(move || {
        let Editing { list, at, style: old } = editing.get();
        let now = style.get();
        let trying = at.filter(|_| list == List::Script && now != old);
        // The lines still have the old name.
        styling.trying.set(trying.map(|at| (at, Style { name: old.name, ..now })));
    });
    cleanup(move || styling.trying.set(None));

    let name = move || style.with(|style| clean(&style.name));
    let is_taken = move || {
        let Editing { list, at, .. } = editing.get();
        styles::find(&styling.of(list), &name()).is_some_and(|there| Some(there) != at)
    };
    let is_renamed = move || {
        let old = editing.with(|editing| editing.style.name.clone());
        uses.get() > 0 && !name().is_empty() && name() != old
    };
    let warning = move || {
        if name().is_empty() { Some(t!("styles.no_name")) } else { is_taken().then(|| t!("styles.name_there")) }
    };
    let warning = dynamic(move || {
        if let Some(says) = warning() {
            return Some(label(says).text_color(ERROR).into_element());
        }
        is_renamed().then(|| {
            let says = move || t!("styles.rename_lines", count = uses.get());
            tick(says, move || renames.get(), move |on| renames.set(on)).into_element()
        })
    });
    let apply = move || {
        if name().is_empty() || is_taken() {
            return false;
        }
        let now = Style { name: name(), ..style.get() };
        let old = editing.get();
        let at = old.at.unwrap_or_else(|| styling.of(old.list).len());
        if now != old.style || old.at.is_none() {
            let changes_lines = is_renamed() && renames.get();
            batch(|| {
                styling.trying.set(None);
                editor.finish_style(&old, &now, changes_lines);
                editing.set(Editing { at: Some(at), style: now.clone(), ..old });
                style.set(now);
            });
            count();
        }
        true
    };
    let ok = move || {
        if untracked(apply) {
            editor.modal.set(None);
        }
    };

    macro_rules! number {
        ($name:literal, $width:literal, $limits:expr, $($of:tt)+) => {
            amount(
                || t!($name),
                $width,
                $limits,
                move || style.with(|style| style.$($of)+),
                move |number| style.update(|style| style.$($of)+ = number),
            )
        };
    }
    macro_rules! switch {
        ($name:literal, $of:ident) => {
            tick(|| t!($name), move || style.with(|style| style.$of), move |on| style.update(|style| style.$of = on))
        };
    }
    macro_rules! colour {
        ($name:literal, $title:literal, $of:ident) => {
            view().items_center().gap(px(4.0)).child(label(|| t!($name)).text_size(SMALL)).child(colour_button(
                editor,
                || t!($title),
                true,
                move || style.with(|style| style.$of),
                move |colour| style.update(|style| style.$of = colour),
            ))
        };
    }

    let name_input = live_field(
        move || style.with(|style| style.name.clone()),
        || t!("styles.name"),
        move |text| style.update(|style| text.clone_into(&mut style.name)),
        || (),
        || (),
    );
    let mut margins = row();
    let sides: [fn() -> String; 3] =
        [|| t!("edit.margin_left"), || t!("edit.margin_right"), || t!("edit.margin_vertical")];
    let short: [fn() -> String; 3] = [|| t!("styles.left"), || t!("styles.right"), || t!("styles.vertical")];
    for side in 0..3 {
        margins = margins.child(view().gap(px(4.0)).child(label(short[side]).text_size(SMALL)).child(amount(
            sides[side],
            50.0,
            (-9999.0, 99_999.0, 1.0, 0),
            move || f64::from(style.with(|style| style.margins[side])),
            move |number| style.update(|style| style.margins[side] = number as i32),
        )));
    }
    let left = view()
        .flex_1()
        .min_w(px(0.0))
        .gap(px(12.0))
        .child(part(
            || t!("styles.name"),
            view()
                .gap(px(4.0))
                .child(field().child(name_input.auto_focus(true)))
                .child(view().min_h(px(17.0)).justify_center().child(warning)),
        ))
        .child(part(
            || t!("styles.font"),
            view()
                .gap(px(7.0))
                .child(row().child(font_field(style)).child(number!(
                    "styles.font_size",
                    52.0,
                    (0.0, 10_000.0, 1.0, 3),
                    size
                )))
                .child(
                    view()
                        .flex_row()
                        .flex_wrap()
                        .gap_x(px(12.0))
                        .gap_y(px(5.0))
                        .child(switch!("edit.bold", bold))
                        .child(switch!("edit.italic", italic))
                        .child(switch!("edit.underline", underline))
                        .child(switch!("edit.strike", strikeout)),
                ),
        ))
        .child(part(
            || t!("styles.colours"),
            view()
                .flex_row()
                .justify_between()
                .child(colour!("styles.primary", "styles.pick_primary", primary))
                .child(colour!("styles.secondary", "styles.pick_secondary", secondary))
                .child(colour!("styles.outline", "styles.pick_outline", outline_colour))
                .child(colour!("styles.shadow", "styles.pick_shadow", shadow_colour)),
        ))
        .child(
            view()
                .flex_row()
                .gap(px(14.0))
                .child(part(|| t!("styles.margins"), margins).flex_1())
                .child(part(|| t!("styles.alignment"), alignment(style))),
        );
    let borders = || {
        vec![
            ("1".to_owned(), t!("styles.border_outline")),
            ("3".to_owned(), t!("styles.border_box")),
            ("4".to_owned(), t!("styles.border_shadow")),
        ]
    };
    let encodings = move || {
        let mut all = encodings();
        let own = style.with(|style| style.encoding).to_string();
        if !all.iter().any(|(number, _)| *number == own) {
            all.push((own.clone(), own));
        }
        all
    };
    let pair = || view().flex_1().min_w(px(0.0));
    let mut right = view()
        .flex_1()
        .min_w(px(0.0))
        .gap(px(12.0))
        .child(part(
            || t!("styles.outline"),
            view()
                .gap(px(6.0))
                .child(
                    row()
                        .gap(px(14.0))
                        .child(pair().child(named(
                            || t!("styles.outline"),
                            number!("styles.outline_width", 56.0, (0.0, 1000.0, 0.1, 2), outline),
                        )))
                        .child(pair().child(named(
                            || t!("styles.shadow"),
                            number!("styles.shadow_width", 56.0, (0.0, 1000.0, 0.1, 2), shadow),
                        ))),
                )
                .child(named(
                    || t!("styles.border"),
                    choice(
                        borders,
                        move || match style.with(|style| style.border_style) {
                            3 => "3".to_owned(),
                            4 => "4".to_owned(),
                            _ => "1".to_owned(),
                        },
                        || t!("styles.border"),
                        px(170.0),
                        move |kind| style.update(|style| style.border_style = kind.parse().unwrap_or(1)),
                    ),
                )),
        ))
        .child(part(
            || t!("styles.more"),
            view()
                .gap(px(6.0))
                .child(
                    row()
                        .gap(px(14.0))
                        .child(pair().child(named(
                            || t!("styles.scale_x"),
                            number!("styles.scale_x", 56.0, (0.0, 10_000.0, 1.0, 2), scale_x),
                        )))
                        .child(pair().child(named(
                            || t!("styles.scale_y"),
                            number!("styles.scale_y", 56.0, (0.0, 10_000.0, 1.0, 2), scale_y),
                        ))),
                )
                .child(
                    row()
                        .gap(px(14.0))
                        .child(pair().child(named(
                            || t!("styles.angle"),
                            number!("styles.angle", 56.0, (-360.0, 360.0, 1.0, 2), angle),
                        )))
                        .child(pair().child(named(
                            || t!("styles.spacing"),
                            number!("styles.spacing", 56.0, (0.0, 1000.0, 0.1, 3), spacing),
                        ))),
                )
                .child(named(
                    || t!("styles.encoding"),
                    choice(
                        encodings,
                        move || style.with(|style| style.encoding).to_string(),
                        || t!("styles.encoding"),
                        px(170.0),
                        move |number| style.update(|style| style.encoding = number.parse().unwrap_or(1)),
                    ),
                )),
        ));
    if preview::HERE {
        let words = live_field(
            move || {
                let words = styling.sample.get();
                if words.is_empty() { t!("styles.sample") } else { words }
            },
            || t!("styles.sample_text"),
            move |text| styling.sample.set(text.to_owned()),
            || (),
            || (),
        );
        let ground = colour_button(
            editor,
            || t!("styles.ground"),
            false,
            move || {
                let [red, green, blue] = ground_of(&styling.behind.get()).map(u32::from);
                kanisub_core::Colour(blue << 16 | green << 8 | red)
            },
            move |colour| {
                let [red, green, blue, _] = colour.0.to_le_bytes();
                styling.behind.set(format!("{red:02X}{green:02X}{blue:02X}"));
            },
        );
        right = right.child(part(
            || t!("styles.preview"),
            view()
                .gap(px(6.0))
                .child(picture(editor, style))
                .child(row().child(field().flex_1().child(words)).child(ground)),
        ));
    }
    let contents = scroll()
        .flex_shrink(1.0)
        .flex_grow(0.0)
        .child(view().p(px(14.0)).flex_row().gap(px(18.0)).child(left).child(right));
    let apply_too: (Say, Box<dyn Fn()>) = (
        || t!("styles.apply"),
        Box::new(move || {
            untracked(apply);
        }),
    );
    // Beside the video, which shows what changes here.
    let title = || t!("styles.editor");
    shell(
        editor,
        title,
        (640.0, Side::Right),
        contents,
        view(),
        (|| t!("dialog.ok"), ok),
        vec![cancel(editor), apply_too],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_stay_in_their_limits() {
        let limits = (0.0, 1000.0, 0.1, 2);
        let each = ["2.5", "๒,๕", "-1", "99999", "1.239", "", "x", "inf"].map(|text| read(text, limits));
        assert_eq!(each, [Some(2.5), Some(2.5), Some(0.0), Some(1000.0), Some(1.24), None, None, None]);
    }
}
