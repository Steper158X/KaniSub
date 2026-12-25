//! Ctrl with the number pad, which nsh takes for Ctrl with the digits above
//! the letters. The keys are changed among this thread's messages, before nsh
//! sees them; see [`kanisub_ui::platform::keypad`].

use std::sync::Once;

use kanisub_ui::platform::keypad::STAND_INS;
use nsh_platform_windows::windows::Win32::{
    Foundation::{LPARAM, LRESULT, WPARAM},
    System::Threading::GetCurrentThreadId,
    UI::{
        Input::KeyboardAndMouse::{GetKeyState, VK_ADD, VK_CONTROL, VK_F1, VK_MENU, VK_NUMPAD0, VK_SUBTRACT},
        WindowsAndMessaging::{
            CallNextHookEx, HC_ACTION, MSG, PM_REMOVE, SetWindowsHookExW, WH_GETMESSAGE, WM_KEYDOWN, WM_KEYUP,
        },
    },
};

/// The key that stands for `key`, if it is one of those of the number pad.
fn stand_in(key: usize) -> Option<usize> {
    let of = |name: &str| match name {
        "numadd" => Some(VK_ADD.0),
        "numsubtract" => Some(VK_SUBTRACT.0),
        _ => Some(VK_NUMPAD0.0 + name.strip_prefix("num")?.parse::<u16>().ok()?),
    };
    let (_, function) = STAND_INS.iter().find(|(name, _)| of(name).map(usize::from) == Some(key))?;
    Some(usize::from(VK_F1.0) + usize::from(*function) - 1)
}

unsafe extern "system" fn look(what: i32, removed: WPARAM, message: LPARAM) -> LRESULT {
    if what == HC_ACTION as i32 && removed.0 == PM_REMOVE.0 as usize {
        // SAFETY: Windows passes a MSG, which is this thread's to change.
        let message = unsafe { &mut *(message.0 as *mut MSG) };
        // SAFETY: asks for the state of a key only.
        let is_held = |key: u16| unsafe { GetKeyState(key.into()) } < 0;
        if matches!(message.message, WM_KEYDOWN | WM_KEYUP)
            && let Some(key) = stand_in(message.wParam.0)
            && is_held(VK_CONTROL.0)
            && !is_held(VK_MENU.0)
        {
            message.wParam = WPARAM(key);
        }
    }
    // SAFETY: passes on what came.
    unsafe { CallNextHookEx(None, what, removed, message) }
}

/// From now on, for the messages of this thread, which has to be the one
/// with the window: nsh starts its own. Once is enough.
pub fn tell_apart() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        // SAFETY: `look` is a hook of this kind and lives as long as the program.
        if let Err(error) = unsafe { SetWindowsHookExW(WH_GETMESSAGE, Some(look), None, GetCurrentThreadId()) } {
            log::warn!("Ctrl with the number pad acts as with the digits: {error}");
        }
    });
}
