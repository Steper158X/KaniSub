//! The number pad: Aegisub's keys for timing work there wherever the keyboard
//! is, so they are taken from this thread's messages before a text gets them.

use std::sync::Once;

use kanisub_ui::platform::keys::press;
use nsh_platform_windows::windows::Win32::{
    Foundation::{LPARAM, LRESULT, WPARAM},
    System::Threading::GetCurrentThreadId,
    UI::{
        Input::KeyboardAndMouse::{GetKeyState, VK_CONTROL, VK_MENU, VK_NUMPAD0, VK_NUMPAD9, VK_RETURN},
        WindowsAndMessaging::{
            CallNextHookEx, HC_ACTION, MSG, PM_REMOVE, SetWindowsHookExW, WH_GETMESSAGE, WM_KEYDOWN, WM_NULL,
        },
    },
};

const DIGITS: [&str; 10] =
    ["Numpad0", "Numpad1", "Numpad2", "Numpad3", "Numpad4", "Numpad5", "Numpad6", "Numpad7", "Numpad8", "Numpad9"];

/// The key a `WM_KEYDOWN` is about, if it is one of the number pad.
fn code(key: u16, flags: isize) -> Option<&'static str> {
    if (VK_NUMPAD0.0..=VK_NUMPAD9.0).contains(&key) {
        return Some(DIGITS[usize::from(key - VK_NUMPAD0.0)]);
    }
    // Enter beside the letters is not extended.
    (key == VK_RETURN.0 && flags & (1 << 24) != 0).then_some("NumpadEnter")
}

unsafe extern "system" fn look(what: i32, removed: WPARAM, message: LPARAM) -> LRESULT {
    if what == HC_ACTION as i32 && removed.0 == PM_REMOVE.0 as usize {
        // SAFETY: Windows passes a MSG, which is this thread's to change.
        let message = unsafe { &mut *(message.0 as *mut MSG) };
        if message.message == WM_KEYDOWN
            && let Some(code) = code(message.wParam.0 as u16, message.lParam.0)
            // SAFETY: asks for the state of keys only.
            && [VK_CONTROL, VK_MENU].iter().all(|held| unsafe { GetKeyState(held.0.into()) } >= 0)
            && press(code, message.lParam.0 & (1 << 30) != 0)
        {
            message.message = WM_NULL;
        }
    }
    // SAFETY: passes on what came.
    unsafe { CallNextHookEx(None, what, removed, message) }
}

/// From now on, for the messages of this thread, which has to be the one
/// with the window: nsh starts its own. Once is enough.
pub fn listen() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        // SAFETY: `look` is a hook of this kind and lives as long as the program.
        if let Err(error) = unsafe { SetWindowsHookExW(WH_GETMESSAGE, Some(look), None, GetCurrentThreadId()) } {
            log::warn!("the number pad types digits only: {error}");
        }
    });
}
