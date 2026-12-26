//! libass, loaded while running from one known folder.
//!
//! What it draws is what players that use libass show, and what Aegisub
//! shows with its own settings.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::{CStr, CString, c_char, c_double, c_int, c_longlong, c_void};
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::sync::{Arc, Mutex, OnceLock};

use kanisub_core::attachment::Font;
use kanisub_core::document::{Line, Span};
use libloading::Library;

use super::{Layer, SubtitleRenderer, part};
use crate::library::{self, open};
use crate::missing::Missing;

/// Names the folder with the libraries when it is not beside the program.
pub const FOLDER_VARIABLE: &str = "KANISUB_LIBASS";
/// The version in the libraries' names.
const VERSION: u32 = 9;
/// The oldest release that behaves as Aegisub's does.
const OLDEST: c_int = 0x0170_0000;

/// What its fields are in `ass.h`; a release may only add to its end.
#[repr(C)]
struct Image {
    width: c_int,
    height: c_int,
    stride: c_int,
    bitmap: *const u8,
    /// Red, green, blue, and how much shows through.
    colour: u32,
    x: c_int,
    y: c_int,
    next: *const Image,
    /// [`LETTERS`], [`OUTLINE`] or a shadow.
    kind: c_int,
}

const LETTERS: c_int = 0;
const OUTLINE: c_int = 1;

/// Where letters of one colour are, from the left of the frame in pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Ink {
    /// Red, green and blue.
    pub colour: u32,
    pub left: i32,
    /// The column after the last.
    pub right: i32,
}

/// How a message comes, with C's own list of arguments.
type Tell = unsafe extern "C" fn(c_int, *const c_char, *mut c_void, *mut c_void);

macro_rules! functions {
    ($($name:ident: fn($($argument:ty),*) $(-> $result:ty)?;)*) => {
        struct Functions { $($name: unsafe extern "C" fn($($argument),*) $(-> $result)?,)* }

        impl Functions {
            /// # Safety
            /// The library is libass of this version.
            unsafe fn of(library: &Library) -> Result<Self, libloading::Error> {
                // SAFETY: the types are those in `ass.h`.
                unsafe { Ok(Functions { $($name: *library.get(concat!(stringify!($name), "\0"))?,)* }) }
            }
        }
    };
}

functions! {
    ass_library_version: fn() -> c_int;
    ass_library_init: fn() -> *mut c_void;
    ass_library_done: fn(*mut c_void);
    ass_set_message_cb: fn(*mut c_void, Tell, *mut c_void);
    ass_set_extract_fonts: fn(*mut c_void, c_int);
    ass_clear_fonts: fn(*mut c_void);
    ass_add_font: fn(*mut c_void, *const c_char, *const c_char, c_int);
    ass_renderer_init: fn(*mut c_void) -> *mut c_void;
    ass_renderer_done: fn(*mut c_void);
    ass_set_frame_size: fn(*mut c_void, c_int, c_int);
    ass_set_storage_size: fn(*mut c_void, c_int, c_int);
    ass_set_font_scale: fn(*mut c_void, c_double);
    ass_set_fonts: fn(*mut c_void, *const c_char, *const c_char, c_int, *const c_char, c_int);
    ass_set_cache_limits: fn(*mut c_void, c_int, c_int);
    ass_new_track: fn(*mut c_void) -> *mut c_void;
    ass_free_track: fn(*mut c_void);
    ass_process_codec_private: fn(*mut c_void, *const c_char, c_int);
    ass_process_data: fn(*mut c_void, *const c_char, c_int);
    ass_flush_events: fn(*mut c_void);
    ass_process_chunk: fn(*mut c_void, *const c_char, c_int, c_longlong, c_longlong);
    ass_set_check_readorder: fn(*mut c_void, c_int);
    ass_render_frame: fn(*mut c_void, *mut c_void, c_longlong, *mut c_int) -> *const Image;
}

struct Loaded {
    call: Functions,
    /// Keeps the functions where they are.
    _libraries: (Option<Library>, Library),
}

fn get() -> Result<&'static Loaded, &'static Missing> {
    static LOADED: OnceLock<Result<Loaded, Missing>> = OnceLock::new();
    LOADED.get_or_init(|| load(&folder())).as_ref()
}

/// Where the libraries are: beside the program, or where the environment says.
pub fn folder() -> PathBuf {
    library::folder("libass", FOLDER_VARIABLE)
}

fn load(folder: &Path) -> Result<Loaded, Missing> {
    let folder = std::path::absolute(folder).map_err(|_| Missing::Files(folder.to_owned()))?;
    // FriBidi stays a library of its own, as its licence wants it. On Linux it
    // is the system's, which the text of the window has loaded already.
    let fribidi = if cfg!(target_os = "linux") { None } else { Some(open(&folder, "fribidi", 0)?) };
    let libass = open(&folder, "ass", VERSION)?;
    // SAFETY: the name carries the version, and it is kept below.
    let call = unsafe { Functions::of(&libass) }.map_err(|e| Missing::Broken(folder, e.to_string()))?;
    // SAFETY: only gives a number.
    let found = unsafe { (call.ass_library_version)() };
    if found < OLDEST {
        return Err(Missing::Version { library: "libass", wanted: OLDEST as u32, found: found as u32 });
    }
    Ok(Loaded { call, _libraries: (fribidi, libass) })
}

/// What libass has said about fonts.
#[derive(Default)]
struct Said {
    /// A font is being looked for; none of it is on the picture.
    looking: bool,
    /// Whether the default took the place of the font asked for last.
    defaulted: bool,
    /// What was asked for.
    asked: String,
    /// Whether a font was taken for that before the default was, so for its
    /// name: libass first takes one for no letter, then others for those it
    /// lacks.
    named: bool,
    /// The one that was taken.
    chosen: Option<String>,
    characters: BTreeSet<char>,
}

impl Said {
    fn hear(&mut self, message: &str) {
        let Some(message) = message.strip_prefix("fontselect: ") else { return };
        if message.starts_with("Using default font family:") {
            self.defaulted = true;
        } else if let Some(rest) = message.strip_prefix("failed to find any fallback with glyph 0x") {
            let digits = rest.split(' ').next().unwrap_or_default();
            let character = u32::from_str_radix(digits, 16).ok().and_then(char::from_u32);
            self.characters.extend(character.filter(|_| !self.looking));
        } else if let Some(asked) = message.strip_prefix('(') {
            let is_asked = asked.strip_prefix(&*self.asked).is_some_and(|rest| rest.starts_with(", "));
            self.named |= !self.defaulted && is_asked;
            // (what was asked for, weight, slant) -> file, face, name
            self.chosen = message.split_once(") -> ").map(|(_, chosen)| chosen.to_owned());
        }
    }
}

/// Looks for fonts. It has a default that is there, which libass says when
/// it has to take it; the renderer for the picture has none, as Aegisub's.
struct Finder {
    renderer: *mut c_void,
    /// What is taken for a character when no font was asked for.
    ordinary: BTreeMap<char, Option<String>>,
}

/// libass with one script.
pub struct Libass {
    call: &'static Functions,
    library: *mut c_void,
    renderer: *mut c_void,
    track: *mut c_void,
    finder: Option<Finder>,
    /// Where messages go. libass has its address.
    said: Box<Mutex<Said>>,
    size: (usize, usize),
    layer: Arc<Layer>,
}

// SAFETY: libass has no state of a thread's own, and whoever has this has all
// of its objects.
unsafe impl Send for Libass {}

impl Libass {
    /// Gets ready to draw, which looks through the fonts of the computer.
    pub fn new() -> Result<Self, Missing> {
        let call = &get().map_err(Missing::clone)?.call;
        let said = Box::new(Mutex::new(Said::default()));
        // SAFETY: the box stays where it is until the library is done.
        unsafe {
            let library = (call.ass_library_init)();
            if library.is_null() {
                return Err(Missing::Broken(folder(), "ass_library_init".into()));
            }
            (call.ass_set_message_cb)(library, listen, (&raw const *said).cast_mut().cast());
            let mut libass = Libass {
                call,
                library,
                renderer: null_mut(),
                track: null_mut(),
                finder: None,
                said,
                size: (0, 0),
                layer: Arc::default(),
            };
            libass.renew();
            if libass.renderer.is_null() {
                return Err(Missing::Broken(folder(), "ass_renderer_init".into()));
            }
            Ok(libass)
        }
    }

    /// Starts a renderer, set as Aegisub sets it.
    fn renew(&mut self) {
        self.renderer = self.renderer_with(c"Sans");
        self.size = (0, 0);
    }

    /// Null when there is no memory for it.
    fn renderer_with(&self, family: &CStr) -> *mut c_void {
        let call = self.call;
        // SAFETY: the library is there.
        unsafe {
            let renderer = (call.ass_renderer_init)(self.library);
            if !renderer.is_null() {
                (call.ass_set_font_scale)(renderer, 1.0);
                // Its own numbers are 10,000 glyphs and 128 MB.
                (call.ass_set_cache_limits)(renderer, 0, 32);
                (call.ass_set_fonts)(renderer, null(), family.as_ptr(), 1, null(), 1);
            }
            renderer
        }
    }

    /// Frees the renderers, which have fonts open.
    fn drop_renderers(&mut self) {
        let finder = self.finder.take().map_or(null_mut(), |finder| finder.renderer);
        for renderer in [std::mem::replace(&mut self.renderer, null_mut()), finder] {
            if !renderer.is_null() {
                // SAFETY: made by libass, and not used after this.
                unsafe { (self.call.ass_renderer_done)(renderer) };
            }
        }
    }

    /// Has the finder draw a character in a font and gives what libass said.
    fn look(&self, finder: *mut c_void, family: &str, character: char) -> (bool, Option<String>) {
        let text = format!(
            "[Script Info]\nScriptType: v4.00+\nPlayResX: 64\nPlayResY: 64\n\n[V4+ Styles]\n\
             Format: Name, Fontname, Fontsize\nStyle: Default,Arial,8\n\n[Events]\n\
             Format: Layer, Start, End, Style, Text\n\
             Dialogue: 0,0:00:00.00,0:00:01.00,Default,{{\\fn{family}}}{character}\n"
        );
        {
            let mut said = self.said();
            *said = Said {
                looking: true,
                asked: family.to_owned(),
                characters: std::mem::take(&mut said.characters),
                ..Said::default()
            };
        }
        // SAFETY: libass takes a copy of the text; the images are not looked
        // at.
        unsafe {
            let track = (self.call.ass_new_track)(self.library);
            if !track.is_null() {
                (self.call.ass_process_data)(track, text.as_ptr().cast(), text.len() as c_int);
                (self.call.ass_render_frame)(finder, track, 0, null_mut());
                (self.call.ass_free_track)(track);
            }
        }
        let mut said = self.said();
        said.looking = false;
        (said.defaulted, said.chosen.take())
    }

    /// Draws one line alone, in the middle of a long time, and gives where its
    /// letters are; the outline's place when they have no colour of their own.
    /// Nothing outside the frame is found.
    pub(super) fn ink(&mut self, line: &Line, size: (usize, usize)) -> Vec<Ink> {
        if self.track.is_null() || self.renderer.is_null() {
            return Vec::new();
        }
        // SAFETY: the track is there.
        unsafe { (self.call.ass_flush_events)(self.track) };
        self.add(0, Span { start: 0, end: HOUR }, line);
        self.resize(size);
        // SAFETY: the images hold until the next call.
        unsafe {
            let first = (self.call.ass_render_frame)(self.renderer, self.track, c_longlong::from(HOUR / 2), null_mut());
            let images = Images(first);
            let of = |kind| images.iter().filter(move |image| image.kind == kind && image.colour & 0xFF != 0xFF);
            let ink = |kind| of(kind).filter_map(|image| image.ink()).collect::<Vec<_>>();
            let letters = ink(LETTERS);
            if letters.is_empty() { ink(OUTLINE) } else { letters }
        }
    }

    fn resize(&mut self, size: (usize, usize)) {
        if self.size != size {
            self.size = size;
            let (width, height) = (size.0 as c_int, size.1 as c_int);
            // SAFETY: the renderer is there.
            unsafe {
                (self.call.ass_set_frame_size)(self.renderer, width, height);
                (self.call.ass_set_storage_size)(self.renderer, width, height);
            }
        }
    }

    fn drop_track(&mut self) {
        if !self.track.is_null() {
            // SAFETY: made by libass, and not used after this.
            unsafe { (self.call.ass_free_track)(self.track) };
            self.track = null_mut();
        }
    }

    fn said(&self) -> std::sync::MutexGuard<'_, Said> {
        self.said.lock().unwrap_or_else(|e| e.into_inner())
    }
}

impl Drop for Libass {
    fn drop(&mut self) {
        self.drop_track();
        self.drop_renderers();
        // SAFETY: nothing of it is left.
        unsafe { (self.call.ass_library_done)(self.library) };
    }
}

impl SubtitleRenderer for Libass {
    fn set_fonts(&mut self, fonts: &str, attached: &[Font]) {
        let call = self.call;
        self.drop_track();
        // Before the fonts they have open.
        self.drop_renderers();
        let text = format!("[Script Info]\nScriptType: v4.00+\n\n[Fonts]\n{fonts}\n");
        // SAFETY: nobody uses the old fonts any more, and libass takes a copy
        // of the text.
        unsafe {
            (call.ass_clear_fonts)(self.library);
            if !fonts.trim().is_empty() {
                // Only while reading this.
                (call.ass_set_extract_fonts)(self.library, 1);
                let track = (call.ass_new_track)(self.library);
                if !track.is_null() {
                    (call.ass_process_codec_private)(track, text.as_ptr().cast(), text.len() as c_int);
                    (call.ass_free_track)(track);
                }
                (call.ass_set_extract_fonts)(self.library, 0);
            }
            for font in attached {
                let Ok(size) = c_int::try_from(font.data.len()) else { continue };
                let name = CString::new(font.name.replace('\0', "")).unwrap_or_default();
                // It takes a copy of both.
                (call.ass_add_font)(self.library, name.as_ptr(), font.data.as_ptr().cast(), size);
            }
        }
        self.renew();
        *self.said() = Said::default();
    }

    fn start(&mut self, script: &str) {
        self.drop_track();
        let text = format!(
            "{}\n[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\n",
            script.replace('\0', " ")
        );
        // SAFETY: libass takes a copy of the text.
        unsafe {
            self.track = (self.call.ass_new_track)(self.library);
            if !self.track.is_null() {
                (self.call.ass_process_codec_private)(self.track, text.as_ptr().cast(), text.len() as c_int);
                (self.call.ass_set_check_readorder)(self.track, 0);
            }
        }
    }

    fn add(&mut self, row: usize, span: Span, line: &Line) {
        if self.track.is_null() {
            return;
        }
        let field = |text: &str| text.replace(',', ";").replace(['\r', '\n', '\0'], "");
        let [left, right, vertical] = line.margins;
        let text = format!(
            "{row},{},{},,{left},{right},{vertical},{},{}",
            line.layer,
            field(&line.style),
            field(&line.effect),
            line.text.replace(['\r', '\n', '\0'], "")
        );
        let start = c_longlong::from(span.start);
        let length = c_longlong::from(span.end) - start;
        // SAFETY: libass takes a copy of the text.
        unsafe { (self.call.ass_process_chunk)(self.track, text.as_ptr().cast(), text.len() as c_int, start, length) };
    }

    fn draw(&mut self, milliseconds: i32, size: (usize, usize)) -> Arc<Layer> {
        if self.track.is_null() || self.renderer.is_null() {
            return Arc::default();
        }
        self.resize(size);
        let mut changed = 0;
        // SAFETY: the images hold until the next call.
        unsafe {
            let first = (self.call.ass_render_frame)(self.renderer, self.track, milliseconds.into(), &raw mut changed);
            if changed != 0 {
                self.layer = Arc::new(Images(first).layer(size));
            }
        }
        self.layer.clone()
    }

    fn has(&mut self, family: &str) -> bool {
        if family.contains(['\0', '\n', '\r', '}', '\\']) {
            return false;
        }
        if self.finder.is_none() {
            let renderer = self.renderer_with(c"Arial");
            if renderer.is_null() {
                return true;
            }
            // SAFETY: it was just made.
            unsafe { (self.call.ass_set_frame_size)(renderer, 64, 64) };
            self.finder = Some(Finder { renderer, ordinary: BTreeMap::new() });
        }
        let Some(mut finder) = self.finder.take() else { return true };
        let found = !self.look(finder.renderer, family, 'a').0
            || self.said().named
            // It may be there with none of these letters, as one of symbols.
            || ['\u{f061}', 'ก', '一', 'あ', '가', 'ا'].into_iter().any(|character| {
                let ordinary = finder.ordinary.entry(character).or_insert_with(|| {
                    self.look(finder.renderer, "No font has this name", character).1
                });
                let chosen = self.look(finder.renderer, family, character).1;
                chosen.is_some() && chosen != *ordinary
            });
        self.finder = Some(finder);
        found
    }

    fn without_glyph(&self) -> Vec<char> {
        self.said().characters.iter().copied().collect()
    }
}

/// In milliseconds.
const HOUR: i32 = 3_600_000;

impl Image {
    /// Its first and last column that can be seen.
    ///
    /// # Safety
    /// libass still has it.
    unsafe fn ink(&self) -> Option<Ink> {
        /// Of 255. A column with less is the soft edge of a letter.
        const SEEN: u8 = 64;
        if self.width <= 0 || self.height <= 0 {
            return None;
        }
        let (mut left, mut right) = (usize::MAX, 0);
        for row in 0..self.height as usize {
            // SAFETY: a row has `width` bytes, also the last.
            let row =
                unsafe { std::slice::from_raw_parts(self.bitmap.add(row * self.stride as usize), self.width as usize) };
            // Only what is beyond those already found.
            if let Some(at) = row[..left.min(row.len())].iter().position(|&cover| cover >= SEEN) {
                left = at;
            }
            if let Some(at) = row[right..].iter().rposition(|&cover| cover >= SEEN) {
                right += at + 1;
            }
        }
        (right > 0).then(|| Ink { colour: self.colour >> 8, left: self.x + left as i32, right: self.x + right as i32 })
    }
}

/// The images of a frame, from the bottom to the top.
struct Images(*const Image);

impl Images {
    /// # Safety
    /// libass still has them.
    unsafe fn iter(&self) -> impl Iterator<Item = &Image> {
        // SAFETY: the caller's promise; the last one ends in null.
        let next = |image: &&Image| unsafe { image.next.as_ref() };
        std::iter::successors(unsafe { self.0.as_ref() }, next)
    }

    /// One layer of them all, no larger than they are.
    ///
    /// # Safety
    /// libass still has them.
    unsafe fn layer(&self, (width, height): (usize, usize)) -> Layer {
        // SAFETY: the caller's promise.
        let images = || {
            unsafe { self.iter() }.filter(|image| {
                let inside = image.x >= 0 && image.y >= 0;
                inside
                    && image.width > 0
                    && image.height > 0
                    && (image.x + image.width) as usize <= width
                    && (image.y + image.height) as usize <= height
            })
        };
        let Some(left) = images().map(|image| image.x).min() else { return Layer::default() };
        let top = images().map(|image| image.y).min().unwrap_or(0);
        let right = images().map(|image| image.x + image.width).max().unwrap_or(0);
        let bottom = images().map(|image| image.y + image.height).max().unwrap_or(0);
        let (width, height) = ((right - left) as usize, (bottom - top) as usize);
        let mut pixels = vec![0; width * height * 4];
        for image in images() {
            let [red, green, blue, through] = image.colour.to_be_bytes();
            let opacity = 255 - u32::from(through);
            // What each strength of the shape comes to.
            let shades: [[u8; 4]; 256] = std::array::from_fn(|cover| {
                let alpha = cover as u32 * opacity / 255;
                [red, green, blue, 255].map(|value| part(value.into(), alpha) as u8)
            });
            let (x, y) = ((image.x - left) as usize, (image.y - top) as usize);
            for row in 0..image.height as usize {
                // SAFETY: a row has `width` bytes, also the last.
                let cover = unsafe {
                    std::slice::from_raw_parts(image.bitmap.add(row * image.stride as usize), image.width as usize)
                };
                let start = ((y + row) * width + x) * 4;
                let under = pixels[start..start + cover.len() * 4].as_chunks_mut::<4>().0;
                for (under, cover) in under.iter_mut().zip(cover).filter(|(_, cover)| **cover != 0) {
                    let over = shades[usize::from(*cover)];
                    if over[3] == 255 {
                        *under = over;
                    } else {
                        let through = 255 - u32::from(over[3]);
                        for (under, over) in under.iter_mut().zip(over) {
                            *under = (u32::from(over) + part(u32::from(*under), through)).min(255) as u8;
                        }
                    }
                }
            }
        }
        Layer { x: left as usize, y: top as usize, width, height, pixels }
    }
}

/// Takes a message of libass's.
///
/// # Safety
/// `format` and `arguments` are as `vsnprintf` wants them, and `data` is the
/// `Mutex<Said>` that was given with this function.
unsafe extern "C" fn listen(level: c_int, format: *const c_char, arguments: *mut c_void, data: *mut c_void) {
    // Up to which font was taken; what is beyond comes for every line.
    if level > 4 || format.is_null() {
        return;
    }
    let mut words = [0 as c_char; 512];
    // SAFETY: the caller's promise. It writes no more than it is told, with a
    // zero at the end.
    let message = unsafe {
        write(&mut words, format, arguments);
        words[words.len() - 1] = 0;
        CStr::from_ptr(words.as_ptr()).to_string_lossy()
    };
    log::debug!("libass: {}", message.trim_end());
    // SAFETY: the caller's promise.
    let said = unsafe { &*data.cast::<Mutex<Said>>() };
    said.lock().unwrap_or_else(|e| e.into_inner()).hear(&message);
}

/// # Safety
/// As for [`listen`].
#[cfg(windows)]
unsafe fn write(words: &mut [c_char], format: *const c_char, arguments: *mut c_void) {
    #[link(name = "ucrt")]
    unsafe extern "C" {
        fn __stdio_common_vsprintf(
            options: u64,
            words: *mut c_char,
            length: usize,
            format: *const c_char,
            locale: *const c_void,
            arguments: *mut c_void,
        ) -> c_int;
    }
    /// Ends with a zero also when it does not fit.
    const STANDARD: u64 = 2;
    // SAFETY: the caller's promise.
    unsafe { __stdio_common_vsprintf(STANDARD, words.as_mut_ptr(), words.len(), format, null(), arguments) };
}

/// # Safety
/// As for [`listen`].
#[cfg(not(windows))]
unsafe fn write(words: &mut [c_char], format: *const c_char, arguments: *mut c_void) {
    unsafe extern "C" {
        fn vsnprintf(words: *mut c_char, length: usize, format: *const c_char, arguments: *mut c_void) -> c_int;
    }
    // SAFETY: the caller's promise; where this runs, a list of arguments is
    // passed as a pointer.
    unsafe { vsnprintf(words.as_mut_ptr(), words.len(), format, arguments) };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_about_fonts() {
        let mut said = Said { asked: "Such".into(), ..Said::default() };
        said.hear("fontselect: (Such, 400, 0) -> C:\\such.ttf, 0, Such-Regular");
        assert!(!said.defaulted && said.chosen.as_deref() == Some("C:\\such.ttf, 0, Such-Regular"));
        said.hear("fontselect: Using default font family: (No, such (font), 400, 0) -> C:\\x.ttf, 0, ArialMT");
        said.hear("fontselect: failed to find any fallback with glyph 0xE01 for font: (Tahoma, 400, 0)");
        said.hear("something else");
        assert!(said.defaulted && said.named);
        assert_eq!(said.characters.into_iter().collect::<Vec<_>>(), ['ก']);
        let mut said = Said { asked: "No".into(), ..Said::default() };
        said.hear("fontselect: (Style, 400, 0) -> C:\\s.ttf, 0, Style");
        said.hear("fontselect: Using default font family: (No, 400, 0) -> C:\\x.ttf, 0, ArialMT");
        said.hear("fontselect: (No, 400, 0) -> C:\\x.ttf, 0, ArialMT");
        assert!(said.defaulted && !said.named);
    }
}
