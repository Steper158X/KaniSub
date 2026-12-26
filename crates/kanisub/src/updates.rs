//! Asking GitHub for the versions there are, and how this copy came here:
//! docs/decisions/updates.md. The question itself is `web.rs` of each system.

use std::{path::Path, time::Duration};

use kanisub_ui::platform::updates::{Answer, Host, Package, Trouble};

use crate::{data, host::web};

/// Who is asked, and for what.
pub struct Server {
    pub name: &'static str,
    pub port: u16,
    /// With a certificate that the system trusts. Only tests go without.
    pub is_secure: bool,
    pub path: &'static str,
    /// For each step of the way, and for all of it.
    pub step: Duration,
    pub whole: Duration,
}

/// The newest twenty, of which some may be test versions or drafts.
const GITHUB: Server = Server {
    name: "api.github.com",
    port: 443,
    is_secure: true,
    path: "/repos/Steper158X/KaniSub/releases?per_page=20",
    step: Duration::from_secs(10),
    whole: Duration::from_secs(30),
};

/// All that is said about who asks.
pub const AGENT: &str = "KaniSub";

fn ask(etag: Option<&str>) -> Result<Answer, Trouble> {
    web::ask(&GITHUB, etag)
}

/// What a Flatpak may do does not include the network, and the program that
/// installed it looks for new versions of it.
pub fn host() -> Option<Host> {
    let is_boxed = cfg!(target_os = "linux") && Path::new("/.flatpak-info").exists();
    (!is_boxed).then(|| Host { ask, package: package() })
}

fn package() -> Option<Package> {
    let exe = std::env::current_exe().ok()?;
    package_of(exe.parent()?, std::env::var_os("APPIMAGE").is_some(), Path::new("/"))
}

/// What put the program into `folder`, on a system with this `root`.
fn package_of(folder: &Path, is_image: bool, root: &Path) -> Option<Package> {
    if folder.join(data::MARK).is_file() {
        return Some(Package::Portable);
    }
    if cfg!(windows) {
        // Only the installer puts one there: tools/win/setup.iss.
        return folder.join("unins000.exe").is_file().then_some(Package::Installer);
    }
    if is_image {
        return Some(Package::AppImage);
    }
    if !folder.ends_with("usr/lib/kanisub") {
        return None;
    }
    if root.join("var/lib/dpkg/info/kanisub.list").is_file() {
        return Some(Package::Deb);
    }
    let has_rpm = ["usr/lib/sysimage/rpm", "var/lib/rpm"].iter().any(|place| root.join(place).is_dir());
    has_rpm.then_some(Package::Rpm)
}

#[cfg(test)]
mod tests;
