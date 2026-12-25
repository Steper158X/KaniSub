//! The fonts texts are drawn in. A script's own fonts will be looked up
//! here too, once something renders them.

use std::sync::OnceLock;

use nsh_core::prelude::*;

static INSTALLED: OnceLock<fn() -> Vec<String>> = OnceLock::new();

/// A host tells how to find the names of the fonts on the machine.
pub fn find_with(find: fn() -> Vec<String>) {
    let _ = INSTALLED.set(find);
}

/// The names of the fonts on the machine. None where nobody can tell: a page
/// may not ask for them.
pub async fn installed() -> Vec<String> {
    match INSTALLED.get() {
        Some(find) => super::work::run(*find).await.unwrap_or_default(),
        None => Vec::new(),
    }
}

pub fn interface() -> SharedString {
    crate::theme::FONT.into()
}
