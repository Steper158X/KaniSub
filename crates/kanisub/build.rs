//! Puts the icon and the version details into the program, where Windows looks
//! for them. On Linux they are files of the package.

#[cfg(windows)]
fn main() {
    use std::env;

    println!("cargo:rerun-if-changed=kanisub.rc");
    println!("cargo:rerun-if-changed=../kanisub-ui/assets/logo/kanisub.ico");
    if env::var_os("CARGO_CFG_WINDOWS").is_none() {
        return;
    }
    let part = |name: &str| env::var(format!("CARGO_PKG_VERSION_{name}")).unwrap();
    let numbers = format!("NUMBERS={},{},{},0", part("MAJOR"), part("MINOR"), part("PATCH"));
    let version = format!("VERSION=\"{}\"", env!("CARGO_PKG_VERSION"));
    embed_resource::compile("kanisub.rc", [numbers, version]).manifest_required().unwrap();
}

#[cfg(not(windows))]
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
}
