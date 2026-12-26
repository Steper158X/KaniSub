//! A colour of a style: a button that shows it, and what opens there to pick
//! another.

use kanisub_core::Colour;
use nsh_base::{
    ColorChannel, ColorPickerEvent, ColorSpace, PopoverEvent, color_area, color_eye_dropper, color_field, color_picker,
    color_slider, popover,
};
use nsh_core::{
    AccessibilityValue, Color, Hsla,
    element::{StyleRefinement, can_pick_screen_color},
    prelude::*,
};

use crate::{
    editor::Editor,
    fields::number,
    icons::{Icon, icon},
    platform::settings as store,
    settings::once,
    theme::*,
    widgets::{field, hint, popup, text_field},
};

const RECENT: &str = "recent_colours";
/// In rows of eight.
const MOST: usize = 32;

/// The colours chosen last.
#[derive(Clone, Copy, PartialEq)]
pub struct Recent(Signal<Vec<Colour>>);

impl Recent {
    pub fn load() -> Self {
        once(RECENT, || {
            let kept = store::read(RECENT).unwrap_or_default();
            Recent(signal(kept.split(' ').filter_map(Colour::parse).take(MOST).collect()))
        })
    }

    fn add(self, colour: Colour) {
        self.0.update(|all| {
            all.retain(|one| *one != colour);
            all.insert(0, colour);
            all.truncate(MOST);
        });
        let all = self.0.with_untracked(|all| all.iter().map(Colour::to_string).collect::<Vec<_>>());
        store::write(RECENT, all.join(" "));
    }
}

/// Red, green, blue and how far it is seen through.
fn parts(colour: Colour) -> [u8; 4] {
    colour.0.to_le_bytes()
}

fn shown(colour: Colour) -> Hsla {
    let [red, green, blue, through] = parts(colour);
    Color(u32::from_be_bytes([red, green, blue, 255 - through])).into()
}

fn of(shown: Hsla) -> Colour {
    let [red, green, blue, seen] = Color::from(shown).0.to_be_bytes();
    Colour(u32::from_le_bytes([red, green, blue, 255 - seen]))
}

/// The colour as a page writes it, without how far it is seen through.
fn html(colour: Colour) -> String {
    let [red, green, blue, _] = parts(colour);
    format!("#{red:02X}{green:02X}{blue:02X}")
}

/// What was typed: `#RRGGBB`, or as ASS has it. What it says nothing of stays.
fn typed(text: &str, old: Colour, is_html: bool) -> Option<Colour> {
    let digits = text.trim().trim_matches('&').trim_start_matches(['#', 'H', 'h']);
    let value = u32::from_str_radix(digits, 16).ok()?;
    let through = old.0 & 0xFF00_0000;
    match (is_html, digits.len()) {
        (true, 6) => Some(Colour(through | (value << 8).swap_bytes())),
        (false, 8) => Some(Colour(value)),
        (false, 1..=6) => Some(Colour(through | value)),
        _ => None,
    }
}

/// A square of this colour; one that is seen through shows less of it.
fn swatch(colour: impl Fn() -> Colour + 'static) -> View {
    let ground = move || {
        let colour = shown(colour());
        AdaptiveColor { light: colour, dark: colour }
    };
    view()
        .rounded(px(2.0))
        .border_1()
        .border_color(FIELD_LINE)
        .bg(PAPER)
        .overflow_hidden()
        .child(view().flex_1().bg(ground))
}

fn channel(space: ColorSpace, channel: ColorChannel, letter: &'static str) -> impl IntoElement {
    let input = color_field()
        .color_space(space)
        .channel(Some(channel))
        .accessibility_label(move || Some(SharedString::from(letter)))
        .flex_1()
        .min_w(px(0.0))
        .h_full()
        .px(px(3.0))
        .text_size(SMALL)
        .text_color(TEXT);
    view()
        .flex_row()
        .items_center()
        .gap(px(3.0))
        .child(text(letter).w(px(9.0)).text_size(SMALL).text_color(FAINT))
        .child(field().w(px(38.0)).child(input))
}

fn picker(
    recent: Recent,
    has_alpha: bool,
    value: impl Fn() -> Colour + Copy + 'static,
    set: impl Fn(Colour) + Copy + 'static,
) -> impl IntoElement {
    use ColorChannel::*;
    // Seen on any colour, in both themes.
    let thumb = |s: StyleRefinement| {
        s.size(px(12.0))
            .rounded_full()
            .border_2()
            .border_color(AdaptiveColor::rgb(0x40_40_40, 0x40_40_40))
            .bg(AdaptiveColor::rgb(0xFF_FF_FF, 0xFF_FF_FF))
    };
    let track = |s: StyleRefinement| s.absolute().inset_0().rounded(px(3.0)).border_1().border_color(FIELD_LINE);
    let slider = move |channel, name: fn() -> String| {
        color_slider()
            .channel(channel)
            .accessibility_label(move || Some(SharedString::from(name())))
            .track_style(track)
            .thumb_style(thumb)
            .h(px(14.0))
            .mx(px(6.0))
    };
    let columns = [
        (ColorSpace::Rgb, [(Red, "R"), (Green, "G"), (Blue, "B")]),
        (ColorSpace::Hsl, [(Hue, "H"), (Saturation, "S"), (Lightness, "L")]),
        (ColorSpace::Hsb, [(Hue, "H"), (Saturation, "S"), (Brightness, "V")]),
    ];
    let mut numbers = view().flex_row().justify_between();
    for (space, channels) in columns {
        let mut column = view().gap(px(4.0));
        for (one, letter) in channels {
            column = column.child(channel(space, one, letter));
        }
        numbers = numbers.child(column);
    }
    let written = move |name: fn() -> String, is_html: bool, width: f32| {
        let now = move || if is_html { html(value()) } else { value().to_string() };
        let take = move |text: &str| {
            if let Some(colour) = typed(text, untracked(value), is_html) {
                set(if has_alpha { colour } else { Colour(colour.0 & 0xFF_FFFF) });
            }
        };
        view()
            .flex_row()
            .items_center()
            .gap(px(4.0))
            .child(text(name).text_size(SMALL).text_color(FAINT))
            .child(field().w(px(width)).child(text_field(now, name, take)))
    };
    let texts = view()
        .flex_row()
        .items_center()
        .justify_between()
        .child(written(|| t!("colour.ass"), false, 82.0))
        .child(written(|| t!("colour.html"), true, 62.0));
    let alpha = move || {
        let take = move |text: &str| {
            if let Some(through) = number(text) {
                let through = through.clamp(0, 255) as u32;
                set(Colour(untracked(value).0 & 0xFF_FFFF | through << 24));
            }
        };
        let input = text_field(move || (value().0 >> 24).to_string(), || t!("colour.alpha"), take);
        view()
            .flex_row()
            .items_center()
            .gap(px(4.0))
            .child(text(|| t!("colour.alpha")).text_size(SMALL).text_color(FAINT))
            .child(view().flex_1().child(slider(Alpha, || t!("colour.opacity"))))
            .child(field().w(px(38.0)).child(input))
    };
    let squares = dynamic(move || {
        let mut all = view().flex_row().flex_wrap().gap(px(4.0));
        for colour in recent.0.get() {
            let choose = move || set(if has_alpha { colour } else { Colour(colour.0 & 0xFF_FFFF) });
            let square = swatch(move || colour).size(px(20.0)).focus_visible(|s| s.border_color(ACCENT));
            let square = square.accessible(true).role(AccessibilityRole::Button);
            all = all.child(square.label(move || SharedString::from(colour.to_string())).on_press(choose));
        }
        all
    });
    // Windows has none.
    let drop = move || {
        color_eye_dropper()
            .accessibility_label(|| Some(SharedString::from(t!("colour.pick"))))
            .size(FIELD)
            .items_center()
            .justify_center()
            .hover(|s| s.bg(HOVER))
            .tooltip(hint(|| t!("colour.pick")))
            .text_color(TEXT)
            .child(icon(Icon::Pick))
    };
    color_picker()
        .value(move || Some(shown(value())))
        .on_change(move |event: &ColorPickerEvent| {
            if let ColorPickerEvent::Change(next, _) = event {
                let next = of(*next);
                // The parts have the alpha in hundredths: what it was stays
                // until it is the alpha that moves.
                let old = untracked(value);
                let hundredth = |colour: Colour| (u32::from(255 - parts(colour)[3]) * 100 + 127) / 255;
                let through = if hundredth(next) == hundredth(old) { old } else { next };
                set(Colour(next.0 & 0xFF_FFFF | through.0 & 0xFF00_0000));
            }
        })
        .w(px(232.0))
        .p(px(10.0))
        .gap(px(9.0))
        .child(
            color_area()
                .accessibility_label(|| Some(SharedString::from(t!("colour.area"))))
                .panel_style(track)
                .thumb_style(thumb)
                .h(px(130.0)),
        )
        .child(slider(Hue, || t!("colour.hue")))
        .child(has_alpha.then(alpha))
        .child(numbers)
        .child(texts)
        .child(
            view()
                .flex_row()
                .gap(px(6.0))
                .child(view().flex_1().child(squares))
                .child(when(can_pick_screen_color, drop)),
        )
}

/// Shows a colour, and opens the picker when it is pressed. A change is told
/// at once.
pub fn colour_button(
    editor: Editor,
    name: impl Fn() -> String + Copy + 'static,
    has_alpha: bool,
    value: impl Fn() -> Colour + Copy + 'static,
    set: impl Fn(Colour) + Copy + 'static,
) -> impl IntoElement {
    let recent = editor.styling.recent;
    let before = signal(Colour::default());
    popover()
        .popup_style(popup)
        .offset(px(3.0))
        .on_open_change(move |event: &PopoverEvent| {
            let PopoverEvent::OpenChange(open, _) = event else { return };
            editor.keeps_enter.set(usize::from(*open));
            let now = untracked(value);
            if *open {
                before.set(now);
            } else if before.get_untracked() != now {
                recent.add(now);
            }
        })
        .trigger(
            swatch(value)
                .accessible(true)
                .role(AccessibilityRole::Button)
                .label(move || SharedString::from(name()))
                .accessibility_value(move || AccessibilityValue {
                    text: Some(value().to_string().into()),
                    ..AccessibilityValue::default()
                })
                .tooltip(hint(name))
                .w(px(55.0))
                .h(px(20.0))
                .hover(|s| s.border_color(ACCENT))
                .focus_visible(|s| s.border_2().border_color(ACCENT)),
        )
        .child(dynamic(move || picker(recent, has_alpha, value, set)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_colour_is_the_same_there_and_back() {
        for colour in [0x00FF_FFFF, 0xFF00_0000, 0x8012_3456, 0x0100_00FF, 0x7F0A_0B0C].map(Colour) {
            assert_eq!(of(shown(colour)), colour);
        }
        assert_eq!(html(Colour(0x8012_3456)), "#563412");
    }

    #[test]
    fn colours_can_be_typed() {
        let old = Colour(0x8000_0000);
        assert_eq!(typed("#563412", old, true), Some(Colour(0x8012_3456)));
        assert_eq!(typed(" 563412", old, true), Some(Colour(0x8012_3456)));
        assert_eq!(typed("&H123456&", old, false), Some(Colour(0x8012_3456)));
        assert_eq!(typed("&H01123456", old, false), Some(Colour(0x0112_3456)));
        assert_eq!(typed("&HFF&", old, false), Some(Colour(0x8000_00FF)));
        assert_eq!([typed("", old, false), typed("red", old, true), typed("#12345", old, true)], [None; 3]);
    }
}
