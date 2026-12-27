//! What a page has of its own, and a window of the system does not need.

/// Puts the title of the window on the tab of the browser. nsh does so only
/// for an app whose pages are in the browser's history.
#[cfg(target_arch = "wasm32")]
pub fn title(title: impl Fn() -> String + 'static) {
    use nsh_core::prelude::*;
    effect(move || {
        let title = title();
        super::work::start(async move {
            if let Err(error) = host_call("page.title", serde_json::json!({ "title": title })).await {
                log::error!("the tab of the page has no title: {error}");
            }
        });
    });
}

#[cfg(not(target_arch = "wasm32"))]
pub fn title(_: impl Fn() -> String + 'static) {}
