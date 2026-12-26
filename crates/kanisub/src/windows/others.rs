//! Wakes when another window of KaniSub wrote into a folder:
//! `kanisub_ui::platform::others`.

use std::{io, path::Path, sync::Arc, thread};

use windows::{
    Win32::{
        Foundation::{HANDLE, WAIT_OBJECT_0},
        Storage::FileSystem::{
            FILE_NOTIFY_CHANGE_FILE_NAME, FILE_NOTIFY_CHANGE_LAST_WRITE, FindCloseChangeNotification,
            FindFirstChangeNotificationW, FindNextChangeNotification,
        },
        System::Threading::{INFINITE, WaitForSingleObject},
    },
    core::HSTRING,
};

pub fn watch(folder: &Path, changed: Arc<dyn Fn() + Send + Sync>) -> io::Result<()> {
    let what = FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_LAST_WRITE;
    // SAFETY: a handle for the thread below, which closes it.
    let handle = unsafe { FindFirstChangeNotificationW(&HSTRING::from(folder), false, what)? };
    let place = handle.0 as usize;
    let wait = move || {
        let handle = HANDLE(place as *mut _);
        // SAFETY: nobody else has the handle, and it is closed once.
        unsafe {
            // Set again first, so that nothing is missed while it is read. It
            // fails once the folder is gone.
            while WaitForSingleObject(handle, INFINITE) == WAIT_OBJECT_0 && FindNextChangeNotification(handle).is_ok() {
                changed();
            }
            let _ = FindCloseChangeNotification(handle);
        }
    };
    thread::Builder::new().name("other windows".into()).spawn(wait).map(drop)
}
