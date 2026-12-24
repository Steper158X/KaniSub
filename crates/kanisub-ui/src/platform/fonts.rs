//! The fonts texts are drawn in. A script's own fonts will be looked up
//! here too, once something renders them.

use nsh_core::prelude::*;

pub fn interface() -> SharedString {
    crate::theme::FONT.into()
}
