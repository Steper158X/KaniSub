// Copyright 2026 KaniSub contributors
// SPDX-License-Identifier: Apache-2.0 AND ISC
//
// Which face of a family is taken is ported from libass 0.17.5
// (libass/ass_fontconfig.c and ass_fontselect.c).
// Copyright (C) 2006 Evgeniy Stepanov <eugeni.stepanov@gmail.com>
// Copyright (C) 2011 Grigori Goronzy <greg@chown.ath.cx>
//
// Permission to use, copy, modify, and distribute this software for any
// purpose with or without fee is hereby granted, provided that the above
// copyright notice and this permission notice appear in all copies.
//
// THE SOFTWARE IS PROVIDED "AS IS" AND THE AUTHOR DISCLAIMS ALL WARRANTIES
// WITH REGARD TO THIS SOFTWARE INCLUDING ALL IMPLIED WARRANTIES OF
// MERCHANTABILITY AND FITNESS. IN NO EVENT SHALL THE AUTHOR BE LIABLE FOR
// ANY SPECIAL, DIRECT, INDIRECT, OR CONSEQUENTIAL DAMAGES OR ANY DAMAGES
// WHATSOEVER RESULTING FROM LOSS OF USE, DATA OR PROFITS, WHETHER IN AN
// ACTION OF CONTRACT, NEGLIGENCE OR OTHER TORTIOUS ACTION, ARISING OUT OF
// OR IN CONNECTION WITH THE USE OR PERFORMANCE OF THIS SOFTWARE.

//! The fonts on this computer, as Fontconfig has them: libass asks it too, so
//! what is found here is what the subtitles are drawn with.

use std::{
    collections::BTreeMap,
    ffi::{CStr, c_char, c_double, c_int},
    ptr::{null, null_mut},
};

use kanisub_core::fonts::Face;
use kanisub_ui::platform::fonts::Installed;

/// The part of Fontconfig used here. GTK's own text needs it, so it is on
/// every computer that has GTK.
mod sys {
    use super::{c_char, c_double, c_int};

    #[repr(C)]
    pub struct Pattern {
        _private: [u8; 0],
    }

    #[repr(C)]
    pub struct CharSet {
        _private: [u8; 0],
    }

    #[repr(C)]
    pub struct FontSet {
        pub count: c_int,
        pub room: c_int,
        pub fonts: *mut *mut Pattern,
    }

    pub const MATCH: c_int = 0;
    /// `FC_SLANT_ITALIC`; what is more is oblique.
    pub const ITALIC: c_int = 100;

    #[link(name = "fontconfig")]
    unsafe extern "C" {
        pub fn FcNameParse(name: *const c_char) -> *mut Pattern;
        pub fn FcConfigSubstitute(config: *mut std::ffi::c_void, pattern: *mut Pattern, kind: c_int) -> c_int;
        pub fn FcFontMatch(config: *mut std::ffi::c_void, pattern: *mut Pattern, result: *mut c_int) -> *mut Pattern;
        pub fn FcPatternCreate() -> *mut Pattern;
        pub fn FcPatternDestroy(pattern: *mut Pattern);
        pub fn FcDefaultSubstitute(pattern: *mut Pattern);
        pub fn FcFontSort(
            config: *mut std::ffi::c_void,
            pattern: *mut Pattern,
            trim: c_int,
            characters: *mut *mut CharSet,
            result: *mut c_int,
        ) -> *mut FontSet;
        pub fn FcFontSetDestroy(fonts: *mut FontSet);
        pub fn FcPatternGetString(
            pattern: *const Pattern,
            object: *const c_char,
            which: c_int,
            value: *mut *mut c_char,
        ) -> c_int;
        pub fn FcPatternGetInteger(
            pattern: *const Pattern,
            object: *const c_char,
            which: c_int,
            value: *mut c_int,
        ) -> c_int;
        pub fn FcPatternGetDouble(
            pattern: *const Pattern,
            object: *const c_char,
            which: c_int,
            value: *mut c_double,
        ) -> c_int;
        pub fn FcPatternGetBool(
            pattern: *const Pattern,
            object: *const c_char,
            which: c_int,
            value: *mut c_int,
        ) -> c_int;
        pub fn FcPatternGetCharSet(
            pattern: *const Pattern,
            object: *const c_char,
            which: c_int,
            value: *mut *mut CharSet,
        ) -> c_int;
        pub fn FcCharSetHasChar(characters: *const CharSet, character: u32) -> c_int;
        pub fn FcWeightToOpenTypeDouble(weight: c_double) -> c_double;
    }
}

/// Tahoma where it is installed, as on Windows, or else the font this desktop
/// takes for Thai.
pub fn for_thai() -> Option<String> {
    // SAFETY: the patterns are made and freed here; Fontconfig takes null for
    // its own settings, and 0 is `FcMatchPattern`.
    unsafe {
        let pattern = sys::FcNameParse(c"Tahoma,sans\\-serif:lang=th".as_ptr());
        if pattern.is_null() {
            return None;
        }
        sys::FcConfigSubstitute(null_mut(), pattern, 0);
        sys::FcDefaultSubstitute(pattern);
        let mut result = sys::MATCH;
        let font = sys::FcFontMatch(null_mut(), pattern, &mut result);
        sys::FcPatternDestroy(pattern);
        let family = font.as_ref().and_then(|font| Font(font).string(c"family", 0));
        if !font.is_null() {
            sys::FcPatternDestroy(font);
        }
        family
    }
}

/// Every font there is, the usual ones of a family before the others.
struct Fonts(*mut sys::FontSet);

/// One of them, while [`Fonts`] lives.
#[derive(Clone, Copy)]
struct Font<'a>(&'a sys::Pattern);

impl Fonts {
    fn all() -> Option<Self> {
        // SAFETY: the pattern is made and freed here; Fontconfig takes null
        // for its own settings and reads them the first time.
        let fonts = unsafe {
            let pattern = sys::FcPatternCreate();
            if pattern.is_null() {
                return None;
            }
            sys::FcDefaultSubstitute(pattern);
            let mut result = sys::MATCH;
            let fonts = sys::FcFontSort(null_mut(), pattern, 0, null_mut(), &mut result);
            sys::FcPatternDestroy(pattern);
            fonts
        };
        (!fonts.is_null()).then_some(Fonts(fonts))
    }

    /// Those that are outlines: libass draws with no others.
    fn iter(&self) -> impl Iterator<Item = Font<'_>> {
        // SAFETY: Fontconfig's list of `count` patterns, which live as long.
        let fonts = unsafe {
            let set = &*self.0;
            match usize::try_from(set.count) {
                Ok(count) if count > 0 => std::slice::from_raw_parts(set.fonts, count),
                _ => &[],
            }
        };
        fonts.iter().map(|font| Font(unsafe { &**font })).filter(|font| {
            let mut outline = 0;
            // SAFETY: a pattern of the list, and a place for the answer.
            unsafe { sys::FcPatternGetBool(font.0, c"outline".as_ptr(), 0, &mut outline) == sys::MATCH && outline != 0 }
        })
    }
}

impl Drop for Fonts {
    fn drop(&mut self) {
        // SAFETY: made by Fontconfig and this one's own.
        unsafe { sys::FcFontSetDestroy(self.0) };
    }
}

impl Font<'_> {
    fn string(self, object: &CStr, which: c_int) -> Option<String> {
        let mut value = null_mut();
        // SAFETY: a place for the answer, which the pattern keeps.
        unsafe {
            let result = sys::FcPatternGetString(self.0, object.as_ptr(), which, &mut value);
            (result == sys::MATCH && !value.is_null()).then(|| CStr::from_ptr(value).to_string_lossy().into_owned())
        }
    }

    fn strings(self, object: &CStr) -> impl Iterator<Item = String> {
        (0..).map_while(move |which| self.string(object, which))
    }

    fn slant(self) -> c_int {
        let mut slant = 0;
        // SAFETY: a place for the answer.
        unsafe { sys::FcPatternGetInteger(self.0, c"slant".as_ptr(), 0, &mut slant) };
        slant
    }

    /// From 1 to 1000, as fonts say it.
    fn weight(self) -> Option<i32> {
        let mut weight = 0.0;
        // SAFETY: a place for the answer. One that can be of any weight has
        // no single one and is not taken, as libass does.
        let is_there = unsafe { sys::FcPatternGetDouble(self.0, c"weight".as_ptr(), 0, &mut weight) == sys::MATCH };
        // SAFETY: only counts.
        is_there.then(|| (unsafe { sys::FcWeightToOpenTypeDouble(weight) } + 0.5) as i32)
    }

    fn characters(self) -> *const sys::CharSet {
        let mut set = null_mut();
        // SAFETY: a place for the answer, which the pattern keeps.
        let result = unsafe { sys::FcPatternGetCharSet(self.0, c"charset".as_ptr(), 0, &mut set) };
        if result == sys::MATCH { set } else { null() }
    }

    /// What this font drawn for the face is unlike it; the least is taken.
    fn unlike(self, wanted: &Face, weight: i32) -> i32 {
        let is_italic = self.slant() >= sys::ITALIC;
        let slant = match (wanted.italic, is_italic) {
            (true, false) => 1,
            (false, true) => 4,
            _ => 0,
        };
        let made = if wanted.weight > weight + 150 { 120 } else { 0 };
        slant + 73 * (weight + made - wanted.weight).abs() / 256
    }
}

pub fn installed() -> Vec<String> {
    let Some(fonts) = Fonts::all() else {
        log::warn!("the fonts are not known: Fontconfig has none");
        return Vec::new();
    };
    let mut found = BTreeMap::new();
    for font in fonts.iter() {
        // English is what a style names a font by; else its first name.
        let mut languages = font.strings(c"familylang");
        let place = languages.position(|language| language == "en").unwrap_or(0);
        let name = font.string(c"family", place as c_int).or_else(|| font.string(c"family", 0));
        if let Some(name) = name.filter(|name| !name.starts_with('.')) {
            found.entry(name.to_lowercase()).or_insert(name);
        }
    }
    found.into_values().collect()
}

/// The font for a face, if there is one of its name.
pub fn look_up(wanted: &Face, characters: &[char]) -> Option<Installed> {
    let fonts = Fonts::all()?;
    let name = wanted.family.to_lowercase();
    let is_named = |font: Font, object: &CStr| font.strings(object).any(|one| one.to_lowercase() == name);
    let mut best: Option<(i32, Font, i32)> = None;
    for font in fonts.iter() {
        let Some(weight) = font.weight() else { continue };
        let unlike = if is_named(font, c"family") {
            font.unlike(wanted, weight)
        } else if is_named(font, c"fullname") || is_named(font, c"postscriptname") {
            0
        } else {
            continue;
        };
        if best.is_none_or(|(least, ..)| unlike < least) {
            best = Some((unlike, font, weight));
        }
        if unlike == 0 {
            break;
        }
    }
    let (_, font, weight) = best?;
    let has = font.characters();
    // SAFETY: the set belongs to the font, which still lives.
    let is_missing =
        |character: &char| has.is_null() || unsafe { sys::FcCharSetHasChar(has, u32::from(*character)) } == 0;
    Some(Installed {
        path: font.string(c"file", 0).map(Into::into),
        fake_bold: wanted.weight > weight + 150,
        fake_italic: wanted.italic && font.slant() < sys::ITALIC,
        missing: characters.iter().copied().filter(is_missing).collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// With whatever fonts are here: some always are, or GTK shows nothing.
    #[test]
    fn what_fontconfig_has() {
        let names = installed();
        let name = names.first().expect("a font");
        let face = |family: &str| Face { family: family.into(), weight: 400, italic: false };
        let found = look_up(&face(&name.to_uppercase()), &['\u{10fffe}']).unwrap();
        assert!(found.path.as_ref().is_some_and(|path| path.is_file()), "{found:?}");
        assert_eq!(found.missing, ['\u{10fffe}']);
        assert_eq!(look_up(&face("No font has this name"), &[]), None);
        // It is one that the check for missing fonts finds.
        let font = for_thai().unwrap();
        assert!(look_up(&face(&font), &[]).is_some(), "{font}");
    }
}
