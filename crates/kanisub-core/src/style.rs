// Copyright 2026 KaniSub contributors
// SPDX-License-Identifier: Apache-2.0

//! Styles, and how a file writes them: V4+ of ASS and V4 of SSA.

use std::fmt;

pub(crate) const FORMAT: &str = "Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding";
const SSA_FORMAT: &str = "Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, TertiaryColour, BackColour, Bold, Italic, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, AlphaLevel, Encoding";

/// A colour as ASS has it: `0xAABBGGRR`, where an alpha of 255 is invisible.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub struct Colour(pub u32);

impl Colour {
    /// Reads `&HAABBGGRR&`, any part of it, and the plain numbers of SSA.
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim().trim_matches('&');
        let hex = text.strip_prefix(['H', 'h']);
        let value = match hex {
            Some(hex) => i64::from_str_radix(hex, 16),
            None => text.parse(),
        };
        // SSA writes the top bit as a sign.
        value.ok().filter(|v| (i64::from(i32::MIN)..=i64::from(u32::MAX)).contains(v)).map(|v| Colour(v as u32))
    }
}

impl fmt::Display for Colour {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "&H{:08X}", self.0)
    }
}

/// Only what [`Display`](fmt::Display) writes.
impl std::str::FromStr for Colour {
    type Err = ();

    fn from_str(text: &str) -> Result<Self, ()> {
        Self::parse(text).filter(|colour| colour.to_string() == text).ok_or(())
    }
}

impl fmt::Debug for Colour {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Style {
    pub name: String,
    pub font: String,
    pub size: f64,
    pub primary: Colour,
    pub secondary: Colour,
    pub outline_colour: Colour,
    pub shadow_colour: Colour,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strikeout: bool,
    /// In percent.
    pub scale_x: f64,
    pub scale_y: f64,
    pub spacing: f64,
    pub angle: f64,
    /// 1 is an outline and a shadow, 3 a box.
    pub border_style: i32,
    pub outline: f64,
    pub shadow: f64,
    /// As on a number pad: 2 is bottom centre.
    pub alignment: i32,
    /// Left, right, vertical.
    pub margins: [i32; 3],
    pub encoding: i32,
}

impl Default for Style {
    /// The style of a new file in Aegisub.
    fn default() -> Self {
        Style {
            name: "Default".into(),
            font: "Arial".into(),
            size: 48.0,
            primary: Colour(0x00FF_FFFF),
            secondary: Colour(0x0000_00FF),
            outline_colour: Colour(0),
            shadow_colour: Colour(0),
            bold: false,
            italic: false,
            underline: false,
            strikeout: false,
            scale_x: 100.0,
            scale_y: 100.0,
            spacing: 0.0,
            angle: 0.0,
            border_style: 1,
            outline: 2.0,
            shadow: 2.0,
            alignment: 2,
            margins: [10; 3],
            encoding: 1,
        }
    }
}

/// A name as a file can hold it: a comma would start the next column.
pub fn clean(name: &str) -> String {
    name.replace(',', ";").replace(['\r', '\n'], " ").trim().to_owned()
}

/// SSA counts 1 to 3 from the left, plus 4 at the top and 8 in the middle.
const SSA_ALIGNMENTS: [i32; 9] = [1, 2, 3, 9, 10, 11, 5, 6, 7];

/// The columns of a section of styles.
#[derive(Debug, Clone)]
pub(crate) struct Layout {
    columns: Vec<String>,
    ssa: bool,
}

impl Layout {
    pub fn new(format: Option<&str>, ssa: bool) -> Self {
        let format = format.unwrap_or(if ssa { SSA_FORMAT } else { FORMAT });
        let names = format.split_once(':').map_or(format, |(_, names)| names);
        Layout { columns: names.split(',').map(|name| name.trim().to_ascii_lowercase()).collect(), ssa }
    }

    /// The style in a `Style:` row. What is missing or is not a number is as
    /// in the default style.
    pub fn read(&self, row: &str) -> Option<Style> {
        let mut style = Style::default();
        for (column, value) in self.columns.iter().zip(row.strip_prefix("Style:")?.split(',')) {
            self.set(&mut style, column, value.trim());
        }
        Some(style)
    }

    /// Whether a row has a value for each column.
    pub fn fits(&self, row: &str) -> bool {
        row.split(',').count() == self.columns.len()
    }

    /// The row of a style. Values the row `old` has already stay as they are
    /// written there, as do those of unknown columns.
    pub fn write(&self, style: &Style, old: &str) -> String {
        let was = self.read(old);
        let mut old = old.split_once(':').map_or("", |(_, values)| values).split(',');
        let values = self.columns.iter().map(|column| {
            let old = old.next().filter(|_| was.is_some()).map(str::trim);
            let new = self.get(style, column);
            let same = was.as_ref().is_some_and(|was| self.get(was, column) == new);
            match (old, new) {
                (Some(old), _) if same => old.to_owned(),
                (_, new) => new.unwrap_or_else(|| "0".into()),
            }
        });
        format!("Style: {}", values.collect::<Vec<_>>().join(","))
    }

    fn set(&self, style: &mut Style, column: &str, value: &str) {
        fn put<T>(field: &mut T, value: Option<T>) {
            if let Some(value) = value {
                *field = value;
            }
        }
        let number = || value.parse::<f64>().ok().filter(|n| n.is_finite());
        let whole = || value.parse::<i32>().ok().or_else(|| number().map(|n| n as i32));
        let flag = || whole().map(|n| n != 0);
        let margin = || whole().map(|n| n.clamp(-9999, 99_999));
        match column {
            "name" => value.clone_into(&mut style.name),
            "fontname" => value.clone_into(&mut style.font),
            "fontsize" => put(&mut style.size, number()),
            "primarycolour" => put(&mut style.primary, Colour::parse(value)),
            "secondarycolour" => put(&mut style.secondary, Colour::parse(value)),
            "outlinecolour" => put(&mut style.outline_colour, Colour::parse(value)),
            "backcolour" => {
                put(&mut style.shadow_colour, Colour::parse(value));
                if self.ssa {
                    style.outline_colour = style.shadow_colour;
                }
            }
            "bold" => put(&mut style.bold, flag()),
            "italic" => put(&mut style.italic, flag()),
            "underline" => put(&mut style.underline, flag()),
            "strikeout" => put(&mut style.strikeout, flag()),
            "scalex" => put(&mut style.scale_x, number()),
            "scaley" => put(&mut style.scale_y, number()),
            "spacing" => put(&mut style.spacing, number()),
            "angle" => put(&mut style.angle, number()),
            "borderstyle" => put(&mut style.border_style, whole()),
            "outline" => put(&mut style.outline, number()),
            "shadow" => put(&mut style.shadow, number()),
            "alignment" if self.ssa => {
                let place = whole().and_then(|n| SSA_ALIGNMENTS.iter().position(|&ssa| ssa == n));
                style.alignment = place.map_or(2, |place| place as i32 + 1);
            }
            "alignment" => put(&mut style.alignment, whole()),
            "marginl" => put(&mut style.margins[0], margin()),
            "marginr" => put(&mut style.margins[1], margin()),
            "marginv" => put(&mut style.margins[2], margin()),
            "encoding" => put(&mut style.encoding, whole()),
            _ => {}
        }
    }

    /// `None` for a column KaniSub does not know.
    fn get(&self, style: &Style, column: &str) -> Option<String> {
        let flag = |on: bool| if on { "-1" } else { "0" }.to_owned();
        let colour = |colour: Colour| if self.ssa { (colour.0 as i32).to_string() } else { colour.to_string() };
        Some(match column {
            "name" => clean(&style.name),
            "fontname" => clean(&style.font),
            "fontsize" => style.size.to_string(),
            "primarycolour" => colour(style.primary),
            "secondarycolour" => colour(style.secondary),
            "outlinecolour" => colour(style.outline_colour),
            "backcolour" => colour(style.shadow_colour),
            "bold" => flag(style.bold),
            "italic" => flag(style.italic),
            "underline" => flag(style.underline),
            "strikeout" => flag(style.strikeout),
            "scalex" => style.scale_x.to_string(),
            "scaley" => style.scale_y.to_string(),
            "spacing" => style.spacing.to_string(),
            "angle" => style.angle.to_string(),
            "borderstyle" => style.border_style.to_string(),
            "outline" => style.outline.to_string(),
            "shadow" => style.shadow.to_string(),
            "alignment" if self.ssa => {
                let place = usize::try_from(style.alignment - 1).ok().and_then(|place| SSA_ALIGNMENTS.get(place));
                place.unwrap_or(&2).to_string()
            }
            "alignment" => style.alignment.to_string(),
            "marginl" => style.margins[0].to_string(),
            "marginr" => style.margins[1].to_string(),
            "marginv" => style.margins[2].to_string(),
            "encoding" => style.encoding.to_string(),
            _ => return None,
        })
    }
}
