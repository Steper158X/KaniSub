//! FFmpeg, loaded while running from one known folder.
//!
//! KaniSub is not linked with it: it starts without these files and says what
//! is missing. Only an LGPL build of the version in [`abi`] is taken, never
//! one that happens to be on `PATH`.

pub mod abi;
mod source;

use std::ffi::{CStr, c_char, c_int};
use std::fmt;
use std::path::{Path, PathBuf};
use std::ptr::null_mut;
use std::sync::OnceLock;

use abi::{Functions, Libraries};
pub use source::Source;

/// Names the folder with the libraries when it is not beside the program.
pub const FOLDER_VARIABLE: &str = "KANISUB_FFMPEG";

/// Why FFmpeg cannot be used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Missing {
    /// It is not in this folder.
    Files(PathBuf),
    /// This file is there and does not load.
    Broken(PathBuf, String),
    /// This library has another major version.
    Version { library: &'static str, wanted: u32, found: u32 },
    /// It is under other terms than the LGPL.
    License(String),
}

impl fmt::Display for Missing {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Missing::Files(folder) => write!(f, "no FFmpeg in {}", folder.display()),
            Missing::Broken(file, reason) => write!(f, "{} does not load: {reason}", file.display()),
            Missing::Version { library, wanted, found } => write!(f, "{library} is {found}, not {wanted}"),
            Missing::License(found) => write!(f, "FFmpeg is under \"{found}\", not the LGPL"),
        }
    }
}

impl std::error::Error for Missing {}

/// FFmpeg, ready for use.
pub struct Ffmpeg {
    pub(crate) call: Functions,
    /// Keeps the functions where they are.
    _libraries: Libraries,
}

/// FFmpeg from its folder, loaded the first time it is asked for.
pub fn get() -> Result<&'static Ffmpeg, &'static Missing> {
    static LOADED: OnceLock<Result<Ffmpeg, Missing>> = OnceLock::new();
    LOADED.get_or_init(|| Ffmpeg::load(&folder())).as_ref()
}

/// Where the libraries are: beside the program, or where the environment says.
pub fn folder() -> PathBuf {
    let beside = std::env::current_exe().ok().and_then(|program| Some(program.parent()?.join("ffmpeg")));
    match (beside, std::env::var_os(FOLDER_VARIABLE)) {
        (Some(beside), _) if beside.is_dir() => beside,
        (_, Some(named)) => PathBuf::from(named),
        (beside, None) => beside.unwrap_or_default(),
    }
}

impl Ffmpeg {
    /// Loads the libraries in `folder`.
    pub fn load(folder: &Path) -> Result<Self, Missing> {
        // Whole, or Windows would look for the name on PATH.
        let folder = std::path::absolute(folder).map_err(|_| Missing::Files(folder.to_owned()))?;
        // In the order they need each other.
        let avutil = open(&folder, "avutil", abi::AVUTIL)?;
        let swresample = open(&folder, "swresample", abi::SWRESAMPLE)?;
        let avcodec = open(&folder, "avcodec", abi::AVCODEC)?;
        let avformat = open(&folder, "avformat", abi::AVFORMAT)?;
        let libraries = Libraries { avutil, swresample, avcodec, avformat };
        // SAFETY: the names carry the major versions, and they are kept below.
        let call = unsafe { Functions::of(&libraries) }.map_err(|e| Missing::Broken(folder, e.to_string()))?;
        let ffmpeg = Ffmpeg { call, _libraries: libraries };
        ffmpeg.check()?;
        // SAFETY: takes any level. What goes wrong comes back as an error.
        unsafe { (ffmpeg.call.av_log_set_level)(abi::LOG_QUIET) };
        Ok(ffmpeg)
    }

    fn check(&self) -> Result<(), Missing> {
        // SAFETY: these take nothing and only read constants.
        let versions = unsafe {
            [
                ("avutil", abi::AVUTIL, (self.call.avutil_version)()),
                ("swresample", abi::SWRESAMPLE, (self.call.swresample_version)()),
                ("avcodec", abi::AVCODEC, (self.call.avcodec_version)()),
                ("avformat", abi::AVFORMAT, (self.call.avformat_version)()),
            ]
        };
        for (library, wanted, found) in versions {
            if found >> 16 != wanted {
                return Err(Missing::Version { library, wanted, found: found >> 16 });
            }
        }
        let license = self.license();
        if license.starts_with("LGPL") { Ok(()) } else { Err(Missing::License(license)) }
    }

    /// The terms this build is under, as it says itself.
    pub fn license(&self) -> String {
        // SAFETY: a constant string.
        unsafe { text((self.call.avcodec_license)()) }
    }

    /// The options it was built with.
    pub fn configuration(&self) -> String {
        // SAFETY: a constant string.
        unsafe { text((self.call.avcodec_configuration)()) }
    }

    /// Whether a decoder of this name is there and starts.
    pub fn opens(&self, name: &CStr) -> bool {
        // SAFETY: the context is made for the decoder, and freed here.
        unsafe {
            let decoder = (self.call.avcodec_find_decoder_by_name)(name.as_ptr());
            if decoder.is_null() {
                return false;
            }
            let mut context = (self.call.avcodec_alloc_context3)(decoder);
            // Some want to know this before anything else.
            for (option, value) in [(c"ar", c"48000"), (c"channel_layout", c"stereo"), (c"b", c"128000")] {
                (self.call.av_opt_set)(context, option.as_ptr(), value.as_ptr(), 0);
            }
            let result = (self.call.avcodec_open2)(context, decoder, null_mut());
            (self.call.avcodec_free_context)(&mut context);
            result >= 0
        }
    }

    /// What an error number of FFmpeg's means.
    fn explain(&self, error: c_int) -> String {
        let mut words = [0 as c_char; 128];
        // SAFETY: writes a string that ends within the given length.
        unsafe {
            (self.call.av_strerror)(error, words.as_mut_ptr(), words.len());
            text(words.as_ptr())
        }
    }
}

/// A copy of a C string; empty for null.
///
/// # Safety
/// `at` is null or a string that ends with a zero.
unsafe fn text(at: *const c_char) -> String {
    if at.is_null() {
        return String::new();
    }
    // SAFETY: the caller's promise.
    unsafe { CStr::from_ptr(at) }.to_string_lossy().into_owned()
}

fn open(folder: &Path, name: &str, version: u32) -> Result<libloading::Library, Missing> {
    let file = folder.join(if cfg!(windows) {
        format!("{name}-{version}.dll")
    } else if cfg!(target_os = "macos") {
        format!("lib{name}.{version}.dylib")
    } else {
        format!("lib{name}.so.{version}")
    });
    if !file.is_file() {
        return Err(Missing::Files(folder.to_owned()));
    }
    // SAFETY: FFmpeg's libraries only set up their own tables when loading.
    unsafe { load(&file) }.map_err(|e| Missing::Broken(file, e.to_string()))
}

/// # Safety
/// What the library does on loading is sound.
#[cfg(windows)]
unsafe fn load(file: &Path) -> Result<libloading::Library, libloading::Error> {
    use libloading::os::windows::{LOAD_LIBRARY_SEARCH_DEFAULT_DIRS, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR, Library};
    // Its folder and the system's, so not PATH or the current one.
    let places = LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_DEFAULT_DIRS;
    // SAFETY: the caller's promise.
    unsafe { Library::load_with_flags(file, places) }.map(Into::into)
}

/// # Safety
/// What the library does on loading is sound.
#[cfg(not(windows))]
unsafe fn load(file: &Path) -> Result<libloading::Library, libloading::Error> {
    // SAFETY: the caller's promise.
    unsafe { libloading::Library::new(file) }
}
