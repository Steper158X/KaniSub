//! The fonts texts are drawn in, and those on the machine.

use std::{path::PathBuf, sync::OnceLock};

use kanisub_core::fonts::Face;
use nsh_core::prelude::*;

/// A font on the machine that is drawn with for a face.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Installed {
    /// `None` when it is in no file that could be read.
    pub path: Option<PathBuf>,
    /// It is made bold or slanted because there is no such face.
    pub fake_bold: bool,
    pub fake_italic: bool,
    /// Those of the characters it does not have.
    pub missing: Vec<char>,
}

/// How a host finds fonts on the machine.
#[derive(Clone, Copy)]
pub struct Finder {
    /// The names of all of them.
    pub names: fn() -> Vec<String>,
    /// The one for a face, and which of the characters it lacks. Not for the
    /// interface's thread.
    pub look_up: fn(&Face, &[char]) -> Option<Installed>,
}

static FINDER: OnceLock<Finder> = OnceLock::new();

pub fn find_with(finder: Finder) {
    let _ = FINDER.set(finder);
}

/// `None` where nobody can tell: a page may not ask for them.
pub fn finder() -> Option<Finder> {
    FINDER.get().copied()
}

/// The names of the fonts on the machine. None where nobody can tell.
pub async fn installed() -> Vec<String> {
    match finder() {
        Some(finder) => super::work::run(finder.names).await.unwrap_or_default(),
        None => Vec::new(),
    }
}

pub fn interface() -> SharedString {
    crate::theme::FONT.into()
}
