//! Every colour and size of the interface. Views name a token; no colour is
//! written anywhere else.

use nsh_core::{platform::Appearance, prelude::*};

use crate::settings::by_name;

macro_rules! colours {
    ($($(#[$doc:meta])* $name:ident = $light:literal, $dark:literal;)*) => {
        $($(#[$doc])* pub const $name: AdaptiveColor = AdaptiveColor::rgb($light, $dark);)*

        /// Every token with its light and its dark value.
        pub const ALL: &[(&str, u32, u32)] = &[$((stringify!($name), $light, $dark)),*];
    };
}

colours! {
    // Surfaces, from the furthest back to the nearest.
    /// Behind bars and panels.
    WINDOW = 0xf3f3f3, 0x2a2a2a;
    /// Behind text that is read or typed.
    PAPER = 0xffffff, 0x1c1c1c;
    /// Menus and dialogs, over everything else.
    RAISED = 0xffffff, 0x333333;
    LINE = 0xd2d2d2, 0x434343;
    FIELD_LINE = 0x8c8c8c, 0x767676;
    HOVER = 0xe4e4e4, 0x3f3f3f;
    PRESSED = 0xd4d4d4, 0x4c4c4c;

    TEXT = 0x1a1a1a, 0xe8e8e8;
    /// Labels and what matters less.
    FAINT = 0x595959, 0xb4b4b4;
    /// Text and icons of what cannot be used now.
    DISABLED = 0x9b9b9b, 0x757575;
    /// Focus, the active line and what is switched on.
    ACCENT = 0x0a62ad, 0x74b6f2;
    ON_ACCENT = 0xffffff, 0x101010;
    /// Selected text in a field.
    TEXT_SELECTED = 0xb9d7f2, 0x2b557b;
    ERROR = 0xa82018, 0xffaaa0;

    // The grid. Each state also changes something other than its colour:
    // the active row has a frame, comments are italic, rows in the picture
    // have a mark and overlapping times are underlined.
    GRID_HEADER = 0xe6e6e6, 0x383838;
    GRID_NUMBERS = 0xf3f3f3, 0x262626;
    ROW_SELECTED = 0xcfe3f6, 0x254765;
    ROW_COMMENT = 0xececec, 0x2c2c2c;
    ROW_SELECTED_COMMENT = 0xbdd3e8, 0x2e4e6a;
    /// Rows showing at the time of the picture.
    ROW_IN_FRAME = 0xdedede, 0x404040;

    /// Behind reading speeds that are too fast; paler for those less so.
    CPS_FAST = 0xf4a59c, 0x8c2f28;

    // The parts of override tags in the edit box, Aegisub's hues.
    TAG = 0x5a5a5a, 0xb8b8b8;
    TAG_BRACE = 0x1432ff, 0x94aaff;
    /// Backslashes, parentheses and commas.
    TAG_MARK = 0xb80093, 0xff8ae0;
    TAG_VALUE = 0x285a28, 0x9ad29a;
    LINE_BREAK = 0x707070, 0x9c9c9c;
    KARAOKE = 0x8000c0, 0xd2a5ff;
    DRAWING_X = 0x7a3030, 0xe8b0a8;
    DRAWING_Y = 0x285a28, 0x9ad29a;
    /// Behind what cannot stand in a tag.
    ERROR_BACK = 0xffd0d0, 0x5a2020;

    // The audio display. The sound itself has ramps of its own, below.
    AUDIO = 0xfafafa, 0x141414;
    /// Where the lines around the active one start and end.
    AUDIO_OTHER = 0x6e6e6e, 0xbebebe;
    /// Every second.
    AUDIO_SECOND = 0x4a8cff, 0x0064ff;
    /// Where scenes of the video begin.
    KEYFRAME = 0xb800b8, 0xff50ff;
    PLAYHEAD = 0x000000, 0xffffff;
    /// Between the syllables of a karaoke.
    SYLLABLE = 0x8a6500, 0xffff00;
    START = 0xb3261e, 0xff8a7e;
    END = 0x0a62ad, 0x74b6f2;

    /// Around the picture.
    VIDEO = 0xdcdcdc, 0x0e0e0e;
    /// Over the window while a dialog is open.
    SCRIM = 0x404040, 0x000000;
}

/// Hue, saturation and lightness of a sound: how much of each at silence, and
/// how much more at the loudest, of 255.
pub type Ramp = [(f32, f32); 3];

const fn ramp(hue: (f32, f32), saturation: (f32, f32), lightness: (f32, f32)) -> Ramp {
    [hue, saturation, lightness]
}

/// The sound under no line, under others, under selected ones and under the
/// active one, by [`Scheme`] and in the light and the dark theme. The dark
/// ones are Aegisub's Green and Icy Blue, which the waveform and the spectrum
/// have at first; in
/// the light ones a loud sound is dark instead.
pub const RAMPS: [[[Ramp; 4]; 2]; 2] = [
    [
        [
            ramp((85.0, 0.0), (90.0, 0.0), (250.0, -420.0)),
            ramp((85.0, 0.0), (90.0, 0.0), (240.0, -210.0)),
            ramp((80.0, 0.0), (120.0, 0.0), (222.0, -350.0)),
            ramp((85.0, 0.0), (110.0, 0.0), (200.0, -370.0)),
        ],
        [
            ramp((85.0, 0.0), (255.0, 0.0), (0.0, 200.0)),
            ramp((85.0, 0.0), (255.0, 0.0), (0.0, 100.0)),
            ramp((80.0, 0.0), (255.0, 0.0), (10.0, 175.0)),
            ramp((85.0, 0.0), (128.0, 0.0), (25.0, 300.0)),
        ],
    ],
    [
        [
            ramp((150.0, 41.0), (127.0, 128.0), (252.0, -235.0)),
            ramp((150.0, 41.0), (40.0, 100.0), (238.0, -170.0)),
            ramp((150.0, 41.0), (127.0, 128.0), (226.0, -195.0)),
            ramp((150.0, 41.0), (127.0, 128.0), (200.0, -190.0)),
        ],
        [
            ramp((191.0, -128.0), (127.0, 128.0), (0.0, 255.0)),
            ramp((191.0, -128.0), (63.0, 192.0), (32.0, 192.0)),
            ramp((191.0, -128.0), (127.0, 128.0), (32.0, 192.0)),
            ramp((191.0, -128.0), (127.0, 128.0), (64.0, 192.0)),
        ],
    ],
];

/// The colour for drawing now; reading it follows the theme.
pub fn now(colour: AdaptiveColor) -> Hsla {
    if dark() { colour.dark } else { colour.light }
}

/// The same colours by the names nsh's own components know (shadcn's).
pub fn tokens() -> nsh_core::element::Tokens {
    const NAMES: [(&str, &str); 12] = [
        ("background", "WINDOW"),
        ("foreground", "TEXT"),
        ("popover", "RAISED"),
        ("popover-foreground", "TEXT"),
        ("primary", "ACCENT"),
        ("primary-foreground", "ON_ACCENT"),
        ("accent", "HOVER"),
        ("accent-foreground", "TEXT"),
        ("muted-foreground", "FAINT"),
        ("border", "LINE"),
        ("input", "FIELD_LINE"),
        ("ring", "ACCENT"),
    ];
    let side = |dark: bool| {
        let colours = NAMES.iter().filter_map(|(name, token)| {
            let (_, light, in_dark) = ALL.iter().find(|(t, ..)| t == token)?;
            Some(((*name).to_owned(), format!("#{:06x}", if dark { in_dark } else { light }).into()))
        });
        serde_json::Value::Object(colours.collect())
    };
    let json = serde_json::json!({ "cssVars": { "light": side(false), "dark": side(true) } }).to_string();
    nsh_base::Theme::from_json(&json).unwrap_or_default().into_tokens()
}

/// On Linux the one the desktop has for its own texts: which there are differs.
pub const FONT: &str = if cfg!(target_os = "linux") { "system-ui" } else { "Tahoma" };
pub const SMALL: Points = px(11.0);
/// Height of a one-line field or a button beside it.
pub const FIELD: Points = px(23.0);

/// The colours of a sound: the place of its ramps in [`RAMPS`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scheme {
    Green,
    Blue,
}

impl Scheme {
    pub const ALL: [(Scheme, &str); 2] = [(Scheme::Green, "green"), (Scheme::Blue, "blue")];
}

by_name!(Scheme);
by_name!(Theme);

/// The user's choice of theme.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Theme {
    System,
    Light,
    Dark,
}

impl Theme {
    pub const ALL: [(Theme, &str); 3] = [(Theme::System, "system"), (Theme::Light, "light"), (Theme::Dark, "dark")];

    pub fn show(self) {
        set_color_scheme(match self {
            Theme::System => Appearance::System,
            Theme::Light => Appearance::Light,
            Theme::Dark => Appearance::Dark,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn luminance(colour: u32) -> f64 {
        let channel = |shift: u32| {
            let c = f64::from(colour >> shift & 0xff) / 255.0;
            if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * channel(16) + 0.7152 * channel(8) + 0.0722 * channel(0)
    }

    fn contrast(a: u32, b: u32) -> f64 {
        let (a, b) = (luminance(a), luminance(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    fn both(name: &str) -> [u32; 2] {
        let (_, light, dark) = ALL.iter().find(|(n, ..)| *n == name).unwrap();
        [*light, *dark]
    }

    #[test]
    fn both_themes_define_every_token() {
        for (name, light, dark) in ALL {
            assert_ne!(light, dark, "{name} is the same in both themes");
        }
    }

    #[test]
    fn text_is_readable_on_what_it_is_drawn_on() {
        let rows = ["PAPER", "ROW_SELECTED", "ROW_COMMENT", "ROW_SELECTED_COMMENT", "ROW_IN_FRAME"];
        let mut pairs = vec![
            ("ON_ACCENT", "ACCENT"),
            ("TEXT", "TEXT_SELECTED"),
            ("ERROR", "ERROR_BACK"),
            ("TEXT", "CPS_FAST"),
            ("TEXT", "GRID_HEADER"),
        ];
        for surface in ["WINDOW", "PAPER", "RAISED", "HOVER", "PRESSED"] {
            pairs.push(("TEXT", surface));
        }
        for surface in ["WINDOW", "PAPER", "RAISED", "GRID_NUMBERS", "AUDIO", "VIDEO"] {
            pairs.push(("FAINT", surface));
        }
        for tag in ["TAG", "TAG_BRACE", "TAG_MARK", "TAG_VALUE", "LINE_BREAK", "KARAOKE", "DRAWING_X", "DRAWING_Y"] {
            pairs.push((tag, "PAPER"));
        }
        for row in rows {
            pairs.extend([("TEXT", row), ("ERROR", row)]);
        }
        for (text, surface) in pairs {
            for (theme, (t, s)) in ["light", "dark"].iter().zip(both(text).into_iter().zip(both(surface))) {
                let contrast = contrast(t, s);
                assert!(contrast >= 4.5, "{text} on {surface} in {theme}: {contrast:.2}");
            }
        }
    }

    #[test]
    fn markers_stand_out_from_the_waveform_panel() {
        for mark in ["PLAYHEAD", "START", "END", "ACCENT", "AUDIO_OTHER", "FIELD_LINE"] {
            for surface in ["AUDIO", "PAPER"] {
                for (m, s) in both(mark).into_iter().zip(both(surface)) {
                    assert!(contrast(m, s) >= 3.0, "{mark} on {surface}: {:.2}", contrast(m, s));
                }
            }
        }
    }

    #[test]
    fn greys_have_no_tint() {
        for name in [
            "WINDOW",
            "PAPER",
            "RAISED",
            "LINE",
            "TEXT",
            "FAINT",
            "GRID_HEADER",
            "ROW_COMMENT",
            "ROW_IN_FRAME",
            "AUDIO",
            "VIDEO",
        ] {
            for colour in both(name) {
                assert!(colour >> 16 == (colour >> 8 & 0xff) && colour & 0xff == colour >> 16, "{name}");
            }
        }
    }
}
