//! Why FFmpeg or libass cannot be used.

use std::{fmt, path::PathBuf};

/// Why FFmpeg or libass cannot be used.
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
            Missing::Files(folder) => write!(f, "its files are not in {}", folder.display()),
            Missing::Broken(file, reason) => write!(f, "{} does not load: {reason}", file.display()),
            Missing::Version { library, wanted, found } => write!(f, "{library} is {found}, not {wanted}"),
            Missing::License(found) => write!(f, "it is under \"{found}\", not the LGPL"),
        }
    }
}

impl std::error::Error for Missing {}
