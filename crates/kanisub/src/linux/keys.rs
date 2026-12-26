//! The keys nsh cannot tell of, taken from a window before nsh or a text gets
//! them; see [`kanisub_ui::platform::keys`].

use std::{cell::RefCell, collections::HashSet};

use kanisub_ui::platform::keys::press;
use nsh_platform_linux::gtk4::{self as gtk, gdk, glib, prelude::*};

/// The name of a key, if it is one of these. With Num Lock off, the pad's
/// digits are other keys, as on Windows.
fn name(key: gdk::Key, code: u32) -> Option<&'static str> {
    use gdk::Key;
    let digits = [
        (Key::KP_0, "num0"),
        (Key::KP_1, "num1"),
        (Key::KP_2, "num2"),
        (Key::KP_3, "num3"),
        (Key::KP_4, "num4"),
        (Key::KP_5, "num5"),
        (Key::KP_6, "num6"),
        (Key::KP_7, "num7"),
        (Key::KP_8, "num8"),
        (Key::KP_9, "num9"),
        (Key::KP_Add, "numadd"),
        (Key::KP_Subtract, "numsubtract"),
        (Key::KP_Multiply, "nummultiply"),
        (Key::KP_Divide, "numdivide"),
        (Key::KP_Decimal, "numdecimal"),
        // The same key where numbers have a comma.
        (Key::KP_Separator, "numdecimal"),
        (Key::KP_Enter, "numenter"),
        (Key::q, "q"),
    ];
    let named = |key: gdk::Key| digits.iter().find(|(one, _)| *one == key).map(|(_, name)| *name);
    named(key.to_lower()).or_else(|| {
        // The key of a Thai letter is what it is under the Latin layout.
        let is_other = key.to_unicode().is_some_and(|letter| !letter.is_ascii());
        let all = gdk::Display::default().filter(|_| is_other)?.map_keycode(code)?;
        all.iter().any(|(_, key)| *key == Key::q).then_some("q")
    })
}

/// From now on, for the keys of this window. Once is enough.
pub fn listen(window: &gtk::Widget) {
    const NAME: &str = "kanisub-keys";
    let there = window.observe_controllers();
    let is_there = |at| {
        let controller = there.item(at).and_downcast::<gtk::EventController>();
        controller.is_some_and(|controller| controller.name().as_deref() == Some(NAME))
    };
    if (0..there.n_items()).any(is_there) {
        return;
    }
    let keys = gtk::EventControllerKey::builder().name(NAME).propagation_phase(gtk::PropagationPhase::Capture).build();
    // GTK does not say that a key is held down: it comes again without having
    // been let go.
    let down = std::rc::Rc::new(RefCell::new(HashSet::new()));
    let held = down.clone();
    keys.connect_key_pressed(move |_, key, code, state| {
        let is_repeat = !held.borrow_mut().insert(code);
        let Some(name) = name(key, code) else { return glib::Propagation::Proceed };
        let with = [
            (gdk::ModifierType::CONTROL_MASK, "mod+"),
            (gdk::ModifierType::ALT_MASK, "alt+"),
            (gdk::ModifierType::SHIFT_MASK, "shift+"),
        ];
        let with: String = with.iter().filter(|(one, _)| state.contains(*one)).map(|(_, name)| *name).collect();
        let key = with + name;
        if (name != "q" || key == "mod+q") && press(&key, is_repeat) {
            glib::Propagation::Stop
        } else {
            glib::Propagation::Proceed
        }
    });
    let up = down.clone();
    keys.connect_key_released(move |_, _, code, _| {
        up.borrow_mut().remove(&code);
    });
    // What is let go in another window is not told here.
    let focus = gtk::EventControllerFocus::new();
    focus.connect_leave(move |_| down.borrow_mut().clear());
    window.add_controller(focus);
    window.add_controller(keys);
}
