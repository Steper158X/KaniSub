//! Which folder KaniSub keeps its data in: docs/decisions/data-folder.md.

use std::{
    fs, io,
    path::{Path, PathBuf},
    process,
};

use kanisub_ui::{APP_ID, platform::home::Home};

use crate::carry::{self, What};

/// This file beside the program says that it is a portable one. Only the two
/// portable archives have it.
pub const MARK: &str = "portable.txt";
/// Beside the program, for all a portable one writes.
const FOLDER: &str = "data";

#[derive(Debug, Default, PartialEq)]
pub struct Data {
    /// `None` for the one the system has for this user.
    pub folder: Option<PathBuf>,
    pub home: Home,
}

impl Data {
    /// `KANISUB_DATA` comes before all else.
    pub fn find() -> Self {
        let set = |name| std::env::var_os(name).filter(|text| !text.is_empty()).map(PathBuf::from);
        let program = std::env::current_exe().ok().and_then(|exe| Some(exe.parent()?.to_owned()));
        let usual = if cfg!(windows) {
            set("APPDATA")
        } else {
            set("XDG_DATA_HOME").or_else(|| Some(set("HOME")?.join(".local/share")))
        };
        Self::choose(set("KANISUB_DATA"), program, &[usual, Some(std::env::temp_dir())])
    }

    /// The folder it is `told`, or for a portable one that beside the
    /// `program`, or if nothing can be written there one in the first of
    /// `others` where it can.
    fn choose(told: Option<PathBuf>, program: Option<PathBuf>, others: &[Option<PathBuf>]) -> Self {
        if told.is_some() {
            return Data { folder: told, ..Data::default() };
        }
        let Some(program) = program.filter(|program| program.join(MARK).is_file()) else { return Data::default() };
        let own = program.join(FOLDER);
        // Never the folder of an installed one, nor that of another portable
        // one.
        let name = format!("{APP_ID}.portable/{:08x}", sum(&own));
        let mut others = others.iter().flatten().map(|other| other.join(&name));
        let failed = match try_out(&own) {
            Ok(()) => {
                // Work that was lost while nothing could be written here.
                for other in others {
                    carry::carry_over(&other, &own, What { settings: false, caches: false });
                }
                return Data { folder: Some(own), home: Home { program: Some(program), ..Home::default() } };
            }
            Err(error) => error,
        };
        log::warn!("{}: {failed}", own.display());
        let instead = others.find(|other| try_out(other).is_ok());
        if let Some(instead) = &instead {
            carry::carry_over(&own, instead, What { settings: true, caches: false });
        }
        Data {
            folder: Some(instead.clone().unwrap_or_else(|| own.clone())),
            home: Home { program: Some(program), missed: Some(own), instead },
        }
    }

    pub fn is_portable(&self) -> bool {
        self.home.program.is_some()
    }
}

/// What tells the KaniSub with one folder of data from others, for the AI
/// programs of each to find it. Unlike [`Data::find`] this touches nothing.
pub fn address() -> String {
    let set = |name| std::env::var_os(name).filter(|text| !text.is_empty()).map(PathBuf::from);
    let program = std::env::current_exe().ok().and_then(|exe| Some(exe.parent()?.to_owned()));
    let portable = program.filter(|program| program.join(MARK).is_file());
    match set("KANISUB_DATA").or(portable) {
        // However the way there was written.
        Some(own) => format!("{:08x}", sum(&fs::canonicalize(&own).unwrap_or(own))),
        None => "installed".to_owned(),
    }
}

/// Whether files can be made in `folder`, and the settings there replaced.
fn try_out(folder: &Path) -> io::Result<()> {
    fs::create_dir_all(folder)?;
    let file = folder.join(format!("try.{}.part", process::id()));
    fs::write(&file, "KaniSub")?;
    fs::remove_file(&file)?;
    for kept in ["storage.json", "storage.log"] {
        match fs::File::options().write(true).open(folder.join(kept)) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
            _ => {}
        }
    }
    Ok(())
}

/// A short name for a path, the same at every start (FNV-1a).
fn sum(path: &Path) -> u32 {
    path.to_string_lossy().bytes().fold(0x811c_9dc5, |sum, byte| (sum ^ u32::from(byte)).wrapping_mul(0x0100_0193))
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Folders(PathBuf);

    impl Folders {
        fn new(name: &str) -> Self {
            let all = std::env::temp_dir().join(format!("kanisub-test-home-{name}-{}", process::id()));
            let _ = fs::remove_dir_all(&all);
            fs::create_dir_all(all.join("program")).unwrap();
            fs::create_dir_all(all.join("usual").join(APP_ID)).unwrap();
            fs::write(all.join("usual").join(APP_ID).join("storage.json"), "installed").unwrap();
            Folders(all)
        }

        fn portable(name: &str) -> Self {
            let folders = Folders::new(name);
            fs::write(folders.program().join(MARK), "").unwrap();
            folders
        }

        fn program(&self) -> PathBuf {
            self.0.join("program")
        }

        fn choose(&self, told: Option<&str>) -> Data {
            Data::choose(told.map(PathBuf::from), Some(self.program()), &[None, Some(self.0.join("usual"))])
        }

        /// As on a stick that can only be read, for every user: a file is
        /// where the folder should be.
        fn close(&self) {
            fs::rename(self.program().join(FOLDER), self.0.join("away")).unwrap_or_default();
            fs::write(self.program().join(FOLDER), "").unwrap();
        }

        fn open(&self) {
            fs::remove_file(self.program().join(FOLDER)).unwrap();
            fs::rename(self.0.join("away"), self.program().join(FOLDER)).unwrap_or_default();
        }
    }

    impl Drop for Folders {
        fn drop(&mut self) {
            // Nobody touched the data of the installed one.
            let installed = self.0.join("usual").join(APP_ID);
            let names: Vec<_> = fs::read_dir(&installed).unwrap().map(|file| file.unwrap().file_name()).collect();
            let text = fs::read_to_string(installed.join("storage.json")).unwrap();
            let _ = fs::remove_dir_all(&self.0);
            if !std::thread::panicking() {
                assert_eq!((names, &*text), (vec!["storage.json".into()], "installed"));
            }
        }
    }

    #[test]
    fn an_installed_one_leaves_it_to_the_system() {
        let folders = Folders::new("installed");
        assert_eq!(folders.choose(None), Data::default());
        assert!(!folders.program().join(FOLDER).exists());
    }

    #[test]
    fn a_portable_one_has_it_beside_itself() {
        let folders = Folders::portable("portable");
        let data = folders.choose(None);
        assert_eq!(data.folder, Some(folders.program().join("data")));
        assert!(data.is_portable() && data.home.missed.is_none());
        assert_eq!(fs::read_dir(folders.program().join("data")).unwrap().count(), 0);
        assert_eq!(fs::read_dir(folders.0.join("usual")).unwrap().count(), 1);
    }

    #[test]
    fn what_it_is_told_comes_first() {
        let folders = Folders::portable("told");
        let data = folders.choose(Some("elsewhere"));
        assert_eq!(data, Data { folder: Some("elsewhere".into()), home: Home::default() });
        assert!(!folders.program().join(FOLDER).exists());
    }

    #[test]
    fn one_that_cannot_write_beside_itself_has_another_place_and_says_so() {
        let folders = Folders::portable("closed");
        folders.close();
        let data = folders.choose(None);
        let instead = data.folder.clone().unwrap();
        assert!(instead.starts_with(folders.0.join("usual").join(format!("{APP_ID}.portable"))));
        assert_eq!(data.home.missed, Some(folders.program().join("data")));
        assert_eq!(data.home.instead, Some(instead.clone()));
        // At the next start again.
        assert_eq!(folders.choose(None).folder, Some(instead));
    }

    #[test]
    fn without_any_place_it_still_starts() {
        let folders = Folders::portable("nowhere");
        folders.close();
        let data = Data::choose(None, Some(folders.program()), &[None]);
        assert!(data.home.missed.is_some() && data.home.instead.is_none() && data.folder.is_some());
    }

    #[test]
    fn work_lost_elsewhere_is_offered_once_it_can_write_again() {
        let folders = Folders::portable("again");
        let own = folders.choose(None).folder.unwrap();
        fs::write(own.join("storage.json"), "own").unwrap();
        folders.close();
        let instead = folders.choose(None).folder.unwrap();
        fs::create_dir_all(instead.join("recovery")).unwrap();
        fs::write(instead.join("recovery/1-2.session"), "work").unwrap();
        fs::write(instead.join("storage.json"), "other").unwrap();
        folders.open();
        for _ in 0..2 {
            assert_eq!(folders.choose(None).folder, Some(own.clone()));
        }
        assert_eq!(fs::read_to_string(own.join("recovery/1-2.session")).unwrap(), "work");
        assert_eq!(fs::read_to_string(own.join("storage.json")).unwrap(), "own");
    }
}
