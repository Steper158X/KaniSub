//! The licences of what is in the program. Its packages have them in a folder;
//! a page has nothing beside it that a user could see, so it shows them itself.

/// Whether this shows them.
pub const HERE: bool = cfg!(target_arch = "wasm32");

/// Opens them in a tab of their own.
pub fn show() {
    super::work::start(async {
        let shown = nsh_core::prelude::host_call("licences.show", serde_json::Value::Null).await;
        if let Err(error) = shown {
            log::error!("the licences were not shown: {error}");
        }
    });
}
