//! The names of the fonts on this computer, as DirectWrite has them.

use nsh_platform_windows::windows::{
    Win32::Graphics::DirectWrite::{
        DWRITE_FACTORY_TYPE_SHARED, DWriteCreateFactory, IDWriteFactory, IDWriteFontCollection,
    },
    core::{BOOL, HSTRING, Result, w},
};

fn names() -> Result<Vec<String>> {
    // SAFETY: calls of DirectWrite with places of their own to write to, each
    // as large as they are told.
    unsafe {
        let factory: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
        let mut fonts: Option<IDWriteFontCollection> = None;
        factory.GetSystemFontCollection(&mut fonts, false)?;
        let Some(fonts) = fonts else { return Ok(Vec::new()) };
        let mut found = Vec::new();
        for at in 0..fonts.GetFontFamilyCount() {
            let names = fonts.GetFontFamily(at)?.GetFamilyNames()?;
            // English is what a style names a font by; else its first name.
            let (mut place, mut is_there) = (0, BOOL::default());
            names.FindLocaleName(w!("en-us"), &mut place, &mut is_there)?;
            let place = if is_there.as_bool() { place } else { 0 };
            let mut name = vec![0; names.GetStringLength(place)? as usize + 1];
            names.GetString(place, &mut name)?;
            name.pop();
            found.push(HSTRING::from_wide(&name).to_string_lossy());
        }
        found.sort_by_key(|name| name.to_lowercase());
        Ok(found)
    }
}

pub fn installed() -> Vec<String> {
    names().inspect_err(|error| log::warn!("the fonts are not known: {error}")).unwrap_or_default()
}
