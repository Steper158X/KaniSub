//! Text to and from other programs.

use nsh_core::prelude::*;

pub fn write(text: String) {
    super::work::start(async move {
        set_clipboard_text(text).await;
    });
}

pub async fn read() -> String {
    clipboard_text().await
}
