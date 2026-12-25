//! Small values by name, still there at the next launch. nsh keeps them in
//! `storage.json`; a file it cannot read it sets aside as
//! `storage.json.corrupt` and starts anew.

use nsh_core::storage::Storage;

pub fn read(key: &str) -> Option<String> {
    Storage::get_item(key)
}

pub fn write(key: &str, value: String) {
    if Storage::set_item(key, value).is_err() {
        log::warn!("the setting {key} could not be kept: the storage is full");
    }
}

pub fn forget(key: &str) {
    Storage::remove_item(key);
}

/// Everything kept, as it is now.
fn all() -> String {
    let each = Storage::get_all_keys().into_iter().filter_map(|key| Some((key.clone(), read(&key)?.into())));
    serde_json::Value::Object(each.collect()).to_string()
}

/// Puts a copy of everything beside it, under a name of its own.
#[cfg(not(target_arch = "wasm32"))]
pub fn keep_copy() {
    let (Some(folder), all) = (nsh_core::prelude::data_dir(), all()) else { return };
    super::work::start(async move {
        let kept = super::work::run(move || {
            let mut names = std::iter::once("settings-old.json".to_owned())
                .chain((2..100).map(|number| format!("settings-old-{number}.json")));
            let file = names.find_map(|name| std::fs::File::create_new(folder.join(name)).ok());
            file.is_some_and(|mut file| std::io::Write::write_all(&mut file, all.as_bytes()).is_ok())
        });
        if kept.await != Some(true) {
            log::warn!("no copy of the old settings could be kept");
        }
    });
}

/// A page may write no files: the copy is one more value.
#[cfg(target_arch = "wasm32")]
pub fn keep_copy() {
    forget("settings_old");
    write("settings_old", all());
}
