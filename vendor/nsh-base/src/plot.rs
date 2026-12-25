//! Charts, which KaniSub's copy leaves out. `nsh package` guesses from an
//! app's sources which features to build and may turn this one on, so there is
//! a set of components here with nothing in it.
use nsh_core::element::Registry;

pub fn registry() -> Registry {
    Registry::ui_set("nsh/base/plot")
}
