// Copyright 2026 KaniSub contributors
// SPDX-License-Identifier: Apache-2.0 AND ISC
//
// Ported from Aegisub src/font_file_lister_gdi.cpp (commit b8896988).
// Copyright (c) 2016, Thomas Goyne <plorkyeran@aegisub.org>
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

//! The files of the fonts on this computer, found as programs that draw
//! subtitles find them: by GDI, which takes the nearest face of a family.

use std::path::{Path, PathBuf};

use kanisub_ui::platform::fonts::Installed;
use nsh_platform_windows::windows::{
    Win32::Graphics::{
        DirectWrite::{
            DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_SIMULATIONS_BOLD, DWRITE_FONT_SIMULATIONS_OBLIQUE,
            DWriteCreateFactory, IDWriteFactory, IDWriteFontFace, IDWriteFontFace3, IDWriteLocalFontFileLoader,
        },
        Gdi::{
            ANTIALIASED_QUALITY, CreateCompatibleDC, CreateFontIndirectW, DEFAULT_CHARSET, DeleteDC, DeleteObject,
            GetTextFaceW, HDC, HFONT, LOGFONTW, OUT_TT_PRECIS, SelectObject,
        },
    },
    core::{Error, Interface, Result},
};

use kanisub_core::fonts::Face;

/// A device with a font chosen; both go when this does.
struct Chosen {
    device: HDC,
    font: HFONT,
}

impl Chosen {
    fn new(wanted: &LOGFONTW) -> Result<Self> {
        // SAFETY: what is made here is freed once, by `drop`.
        unsafe {
            let chosen = Chosen { device: CreateCompatibleDC(None), font: CreateFontIndirectW(wanted) };
            if chosen.device.is_invalid() || chosen.font.is_invalid() {
                return Err(Error::from_thread());
            }
            SelectObject(chosen.device, chosen.font.into());
            Ok(chosen)
        }
    }

    /// The name of the font that was taken.
    fn name(&self) -> String {
        let mut name = [0; 32];
        // SAFETY: the name is written into a place that knows its length.
        let count = unsafe { GetTextFaceW(self.device, Some(&mut name)) };
        // With the 0 at its end.
        String::from_utf16_lossy(&name[..usize::try_from(count).unwrap_or(0).saturating_sub(1)])
    }
}

impl Drop for Chosen {
    fn drop(&mut self) {
        // SAFETY: both are this one's own. The device goes first, as it holds
        // the font. What was not made is no harm to delete.
        unsafe {
            let _ = DeleteDC(self.device);
            let _ = DeleteObject(self.font.into());
        }
    }
}

/// Where the font is as a file, the way its folder writes it.
fn path_of(face: &IDWriteFontFace) -> Result<PathBuf> {
    // SAFETY: each call gets places of its own to write to, as long as it is
    // told; the key belongs to the file, which lives as long.
    let path = unsafe {
        let (mut count, mut file) = (1, None);
        face.GetFiles(&mut count, Some(&mut file))?;
        let file = file.ok_or_else(Error::empty)?;
        let (mut key, mut size) = (std::ptr::null_mut(), 0);
        file.GetReferenceKey(&mut key, &mut size)?;
        let loader: IDWriteLocalFontFileLoader = file.GetLoader()?.cast()?;
        let mut path = vec![0; loader.GetFilePathLengthFromKey(key, size)? as usize + 1];
        loader.GetFilePathFromKey(key, size, &mut path)?;
        path.pop();
        PathBuf::from(String::from_utf16_lossy(&path))
    };
    // DirectWrite gives capitals only.
    let real = std::fs::canonicalize(&path).unwrap_or(path);
    let plain =
        real.to_str().and_then(|path| path.strip_prefix(r"\\?\")).filter(|path| path.as_bytes().get(1) == Some(&b':'));
    Ok(plain.map_or(real.clone(), |plain| Path::new(plain).to_owned()))
}

fn find(wanted: &Face, characters: &[char]) -> Result<Option<Installed>> {
    let mut asked = LOGFONTW {
        lfWeight: wanted.weight,
        lfItalic: u8::from(wanted.italic),
        lfCharSet: DEFAULT_CHARSET,
        lfOutPrecision: OUT_TT_PRECIS,
        lfQuality: ANTIALIASED_QUALITY,
        ..LOGFONTW::default()
    };
    // One place stays for the 0 at the end.
    let name: Vec<u16> = wanted.family.encode_utf16().take(asked.lfFaceName.len() - 1).collect();
    asked.lfFaceName[..name.len()].copy_from_slice(&name);
    let chosen = Chosen::new(&asked)?;
    // GDI always takes a font. One of another name says there is none.
    if chosen.name().to_lowercase() != String::from_utf16_lossy(&name).to_lowercase() {
        return Ok(None);
    }
    // SAFETY: calls of DirectWrite with a device that lives longer.
    unsafe {
        let factory: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
        let face = factory.GetGdiInterop()?.CreateFontFaceFromHdc(chosen.device)?;
        let made = face.GetSimulations().0;
        let newer: IDWriteFontFace3 = face.cast()?;
        let is_missing = |character: &char| !newer.HasCharacter(u32::from(*character)).as_bool();
        Ok(Some(Installed {
            path: path_of(&face).inspect_err(|error| log::warn!("a font has no file: {error}")).ok(),
            fake_bold: made & DWRITE_FONT_SIMULATIONS_BOLD.0 != 0,
            fake_italic: made & DWRITE_FONT_SIMULATIONS_OBLIQUE.0 != 0,
            missing: characters.iter().copied().filter(is_missing).collect(),
        }))
    }
}

/// The font for a face, if there is one of its name.
pub fn look_up(wanted: &Face, characters: &[char]) -> Option<Installed> {
    find(wanted, characters).inspect_err(|error| log::warn!("a font is not known: {error}")).ok().flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_windows_has() {
        let face = |family: &str, weight, italic| Face { family: family.into(), weight, italic };
        let found = look_up(&face("arial", 700, true), &['a', '\u{e000}']).unwrap();
        let path = found.path.unwrap();
        assert!(path.is_file(), "{path:?}");
        assert!(path.file_name().unwrap().eq_ignore_ascii_case("arialbi.ttf"), "{path:?}");
        assert_eq!((found.fake_bold, found.fake_italic, &found.missing[..]), (false, false, &['\u{e000}'][..]));
        assert_eq!(look_up(&face("No font has this name", 400, false), &[]), None);
    }
}
