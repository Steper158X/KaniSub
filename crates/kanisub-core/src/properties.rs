// Copyright 2026 KaniSub contributors
// SPDX-License-Identifier: Apache-2.0

//! What a script says of itself: who made it, the size of the picture it is
//! written for, and how it is to be drawn. The fields are those of Aegisub's
//! Script Properties, and the collisions.

use crate::document::Document;

/// A row of `[Script Info]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Property {
    Title,
    Script,
    Translation,
    Editing,
    Timing,
    SynchPoint,
    UpdatedBy,
    UpdateDetails,
    /// The size positions and fonts are measured in.
    Width,
    Height,
    /// The size of the video it was made on, where that is another.
    LayoutWidth,
    LayoutHeight,
    Matrix,
    Wrap,
    Collisions,
    ScaledBorder,
}

use Property::*;

/// What `YCbCr Matrix` can be, apart from missing.
pub const MATRICES: [&str; 9] =
    ["None", "TV.601", "PC.601", "TV.709", "PC.709", "TV.FCC", "PC.FCC", "TV.240M", "PC.240M"];
pub const COLLISIONS: [&str; 2] = ["Normal", "Reverse"];

impl Property {
    pub const ALL: [Property; 16] = [
        Title,
        Script,
        Translation,
        Editing,
        Timing,
        SynchPoint,
        UpdatedBy,
        UpdateDetails,
        Width,
        Height,
        LayoutWidth,
        LayoutHeight,
        Matrix,
        Wrap,
        Collisions,
        ScaledBorder,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Title => "Title",
            Script => "Original Script",
            Translation => "Original Translation",
            Editing => "Original Editing",
            Timing => "Original Timing",
            SynchPoint => "Synch Point",
            UpdatedBy => "Script Updated By",
            UpdateDetails => "Update Details",
            Width => "PlayResX",
            Height => "PlayResY",
            LayoutWidth => "LayoutResX",
            LayoutHeight => "LayoutResY",
            Matrix => "YCbCr Matrix",
            Wrap => "WrapStyle",
            Collisions => "Collisions",
            ScaledBorder => "ScaledBorderAndShadow",
        }
    }
}

/// The values as the file has them; empty where it has none.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Properties([String; Property::ALL.len()]);

impl Properties {
    pub fn of(document: &Document) -> Self {
        Properties(Property::ALL.map(|one| document.value("Script Info", one.key()).unwrap_or_default().to_owned()))
    }

    /// The value as it is written.
    pub fn text(&self, one: Property) -> &str {
        &self.0[one as usize]
    }

    /// The value as it is understood, and as KaniSub would write it: `yes`
    /// for `Yes`, `0` for a wrap style that is missing.
    pub fn meant(&self, one: Property) -> &str {
        let text = self.text(one);
        let among = |known: &[&'static str]| known.iter().copied().find(|name| name.eq_ignore_ascii_case(text));
        match one {
            Wrap => match text.trim_start_matches('0') {
                "1" => "1",
                "2" => "2",
                "3" => "3",
                _ => "0",
            },
            Collisions => among(&COLLISIONS).unwrap_or(COLLISIONS[0]),
            ScaledBorder => among(&["yes"]).unwrap_or("no"),
            Matrix => among(&MATRICES).unwrap_or(text),
            _ => text,
        }
    }

    pub fn set(&mut self, one: Property, text: &str) {
        let rows = text.split(['\r', '\n']).map(str::trim).filter(|row| !row.is_empty());
        self.0[one as usize] = rows.collect::<Vec<_>>().join(" ");
    }

    /// Writes what means something else than `before` into the script; the
    /// rest stays as it was written. As in Aegisub, an empty value takes the
    /// row out.
    pub fn write(&self, before: &Properties, document: &mut Document) {
        for one in Property::ALL {
            let text = self.text(one);
            if self.meant(one) != before.meant(one) {
                document.set_value("Script Info", one.key(), (!text.is_empty()).then_some(text));
            }
        }
    }
}

/// A side of a picture as the user typed it: empty is none, and what is no
/// size is refused.
pub fn side(text: &str) -> Option<String> {
    match text.trim() {
        "" => Some(String::new()),
        text => text.parse::<u32>().ok().filter(|side| *side <= 100_000).map(|side| match side {
            0 => String::new(),
            _ => side.to_string(),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ass;

    const FILE: &str = "\u{feff}[Script Info]\r\n; a remark\r\ntitle:  Two  words \r\nX-Own: 1\r\nScaledBorderAndShadow: Yes\r\n\
        WrapStyle: 9\r\nPlayResX: 1280\r\nplayresy: 720\r\nyCbCr Matrix: tv.709\r\nUpdate Details:\r\n\r\n\
        [Events]\r\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\r\n\
        Dialogue: 0,0:00:01.00,0:00:02.00,Default,,0,0,0,,a\r\n";

    fn file() -> Document {
        ass::read(FILE).unwrap().document
    }

    #[test]
    fn every_value_is_read_and_written() {
        for (at, one) in Property::ALL.into_iter().enumerate() {
            assert_eq!(one as usize, at);
        }
        let (mut document, before) = (file(), Properties::of(&file()));
        let mut after = before.clone();
        let value = |one: Property| match one {
            Matrix => "PC.601".to_owned(),
            Wrap => "2".to_owned(),
            Collisions => "Reverse".to_owned(),
            ScaledBorder => "no".to_owned(),
            Width | Height | LayoutWidth | LayoutHeight => (100 + one as usize).to_string(),
            _ => format!("ไทย: {}", one.key()),
        };
        Property::ALL.into_iter().for_each(|one| after.set(one, &value(one)));
        after.write(&before, &mut document);
        let written = ass::write(&document);
        let again = ass::read(&written).unwrap().document;
        for one in Property::ALL {
            assert_eq!(Properties::of(&again).text(one), value(one));
            assert_eq!(written.matches(&format!("{}: ", one.key())).count(), 1, "{written}");
        }
        assert!(written.starts_with("\u{feff}[Script Info]\r\n; a remark\r\n") && written.contains("\r\nX-Own: 1\r\n"));
    }

    #[test]
    fn what_was_not_changed_stays_as_it_was_written() {
        let (mut document, before) = (file(), Properties::of(&file()));
        assert_eq!(
            [ScaledBorder, Wrap, Matrix, Collisions].map(|one| before.meant(one)),
            ["yes", "0", "TV.709", "Normal"]
        );
        let mut after = before.clone();
        // Chosen again, but no change.
        Property::ALL.into_iter().for_each(|one| after.set(one, before.meant(one)));
        after.write(&before, &mut document);
        assert_eq!(ass::write(&document), FILE);

        after.set(Title, " One\nrow ");
        after.set(Width, "");
        after.write(&before, &mut document);
        let wanted = FILE.replace("title:  Two  words ", "Title: One row").replace("PlayResX: 1280\r\n", "");
        assert_eq!(ass::write(&document), wanted);
    }

    #[test]
    fn a_side_is_a_number() {
        assert_eq!(["1920", " 0720 ", "", "0"].map(|text| side(text).unwrap()), ["1920", "720", "", ""]);
        assert_eq!(["-1", "a", "12.5", "9999999"].map(side), [const { None }; 4]);
    }
}
