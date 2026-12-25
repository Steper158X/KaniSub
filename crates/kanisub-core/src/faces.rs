// Copyright 2026 KaniSub contributors
// SPDX-License-Identifier: Apache-2.0

//! The faces in fonts that a script or a video carries, and which of them is
//! drawn with for what a script asks for.

use skrifa::{
    FontRef, MetadataProvider,
    raw::{FileRef, TableProvider},
    string::StringId,
};

use crate::{attachment::Font, fonts::Face};

/// A face in a file.
struct One<'a> {
    /// Its file among those given.
    file: usize,
    font: FontRef<'a>,
    /// In lower case: what programs call it, and its whole names.
    families: Vec<String>,
    names: Vec<String>,
    weight: i32,
    italic: bool,
}

/// All faces of some fonts.
pub struct Faces<'a>(Vec<One<'a>>);

/// What a face was found as.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Match {
    /// The number of its file.
    pub file: usize,
    /// It is made bold or slanted because the file has no such face.
    pub fake_bold: bool,
    pub fake_italic: bool,
    /// The characters that it does not have.
    pub missing: Vec<char>,
}

impl<'a> Faces<'a> {
    /// Files that are no fonts, or broken ones, have none.
    pub fn new(files: &'a [Font]) -> Self {
        let faces = files.iter().enumerate().flat_map(|(file, font)| {
            let fonts: Vec<_> = FileRef::new(&font.data).map(|data| data.fonts().collect()).unwrap_or_default();
            fonts.into_iter().filter_map(Result::ok).map(move |font| {
                let named = |id: StringId| font.localized_strings(id).map(|name| name.to_string().to_lowercase());
                let bits = font.os2().map(|table| table.fs_selection().bits()).unwrap_or_default();
                let weight = font.os2().map_or(400, |table| i32::from(table.us_weight_class()));
                One {
                    file,
                    families: named(StringId::FAMILY_NAME).chain(named(StringId::TYPOGRAPHIC_FAMILY_NAME)).collect(),
                    names: named(StringId::FULL_NAME).chain(named(StringId::POSTSCRIPT_NAME)).collect(),
                    // Old fonts count from 1 to 9.
                    weight: if weight < 10 { weight * 100 } else { weight },
                    italic: bits & 1 != 0,
                    font,
                }
            })
        });
        Faces(faces.collect())
    }

    /// The face that is drawn with: the nearest of the family, or the one
    /// with this very name.
    pub fn find(&self, wanted: &Face, characters: &[char]) -> Option<Match> {
        let family = wanted.family.to_lowercase();
        let far = |one: &One<'_>| {
            let slant = match (wanted.italic, one.italic) {
                (true, false) => 1,
                (false, true) => 4,
                _ => 0,
            };
            (one.weight - wanted.weight).abs() * 73 / 256 + slant
        };
        let named = |one: &&One<'_>| one.names.contains(&family);
        let of_family = self.0.iter().filter(|one| one.families.contains(&family)).min_by_key(|one| far(one));
        let one = of_family.or_else(|| self.0.iter().find(named))?;
        let charmap = one.font.charmap();
        Some(Match {
            file: one.file,
            fake_bold: wanted.weight > one.weight + 150,
            fake_italic: wanted.italic && !one.italic,
            missing: characters.iter().copied().filter(|character| charmap.map(*character).is_none()).collect(),
        })
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;

    const BOX: &[u8] = include_bytes!("../../kanisub-media/tests/data/box.ttf");

    fn font(data: &[u8]) -> Font {
        Font { name: "a.ttf".into(), data: Arc::new(data.to_vec()) }
    }

    fn face(family: &str, weight: i32, italic: bool) -> Face {
        Face { family: family.into(), weight, italic }
    }

    #[test]
    fn a_face_by_its_names() {
        let files = [font(b"no font"), font(BOX)];
        let faces = Faces::new(&files);
        let found = faces.find(&face("kanisub box", 700, true), &['a', 'ก']).unwrap();
        assert_eq!((found.file, found.fake_bold, found.fake_italic), (1, true, true));
        assert!(found.missing.contains(&'ก'), "{:?}", found.missing);
        assert_eq!(faces.find(&face("KaniSub", 400, false), &[]), None);
    }

    #[test]
    fn broken_fonts_have_no_say() {
        for end in 0..BOX.len() {
            let files = [font(&BOX[..end])];
            let _ = Faces::new(&files).find(&face("KaniSub Box", 400, false), &['a', 'z']);
        }
        for at in 0..BOX.len() {
            let mut data = BOX.to_vec();
            data[at] ^= 0xff;
            let files = [font(&data)];
            let _ = Faces::new(&files).find(&face("KaniSub Box", 400, false), &['a', 'z']);
        }
    }
}
