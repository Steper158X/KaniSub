//! Small values by name, still there at the next launch.

use nsh_core::storage::Storage;

pub fn read(key: &str) -> Option<String> {
    Storage::get_item(key)
}

pub fn write(key: &str, value: String) {
    if Storage::set_item(key, value).is_err() {
        log::warn!("the setting {key} could not be kept: the storage is full");
    }
}
