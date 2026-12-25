//! The keys nsh cannot tell of, taken from this thread's messages before nsh
//! or a text gets them; see [`kanisub_ui::platform::keys`].

use std::sync::Once;

use kanisub_ui::platform::keys::press;
use nsh_platform_windows::windows::Win32::{
    Foundation::{LPARAM, LRESULT, WPARAM},
    System::Threading::GetCurrentThreadId,
    UI::{
        Input::KeyboardAndMouse::{
            GetKeyState, VK_ADD, VK_CONTROL, VK_DECIMAL, VK_DIVIDE, VK_MENU, VK_MULTIPLY, VK_NUMPAD0, VK_NUMPAD9, VK_Q,
            VK_RETURN, VK_SHIFT, VK_SUBTRACT,
        },
        WindowsAndMessaging::{
            CallNextHookEx, HC_ACTION, MSG, PM_REMOVE, SetWindowsHookExW, WH_GETMESSAGE, WM_KEYDOWN, WM_NULL,
            WM_SYSKEYDOWN,
        },
    },
};

const DIGITS: [&str; 10] = ["num0", "num1", "num2", "num3", "num4", "num5", "num6", "num7", "num8", "num9"];

/// The name of the key a message is about, if it is one of these.
fn name(key: u16, flags: isize) -> Option<&'static str> {
    if (VK_NUMPAD0.0..=VK_NUMPAD9.0).contains(&key) {
        return Some(DIGITS[usize::from(key - VK_NUMPAD0.0)]);
    }
    let signs = [
        (VK_ADD, "numadd"),
        (VK_SUBTRACT, "numsubtract"),
        (VK_MULTIPLY, "nummultiply"),
        (VK_DIVIDE, "numdivide"),
        (VK_DECIMAL, "numdecimal"),
    ];
    // Enter beside the letters is not extended.
    let is_pads_enter = key == VK_RETURN.0 && flags & (1 << 24) != 0;
    let sign = signs.iter().find(|(sign, _)| sign.0 == key).map(|(_, name)| *name);
    sign.or(is_pads_enter.then_some("numenter")).or((key == VK_Q.0).then_some("q"))
}

unsafe extern "system" fn look(what: i32, removed: WPARAM, message: LPARAM) -> LRESULT {
    if what == HC_ACTION as i32 && removed.0 == PM_REMOVE.0 as usize {
        // SAFETY: Windows passes a MSG, which is this thread's to change.
        let message = unsafe { &mut *(message.0 as *mut MSG) };
        if matches!(message.message, WM_KEYDOWN | WM_SYSKEYDOWN)
            && let Some(name) = name(message.wParam.0 as u16, message.lParam.0)
        {
            // SAFETY: asks for the state of a key only.
            let is_held = |key: u16| unsafe { GetKeyState(key.into()) } < 0;
            let held = [(VK_CONTROL, "mod+"), (VK_MENU, "alt+"), (VK_SHIFT, "shift+")];
            let held: String = held.iter().filter(|(key, _)| is_held(key.0)).map(|(_, name)| *name).collect();
            let key = held + name;
            if (name != "q" || key == "mod+q") && press(&key, message.lParam.0 & (1 << 30) != 0) {
                message.message = WM_NULL;
            }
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
