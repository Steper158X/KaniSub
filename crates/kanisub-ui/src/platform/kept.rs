//! What is remembered about scripts and is not for their files: the proposals
//! that wait, the findings marked as fine, and paths that say who uses this
//! computer. Each has a folder with the app's
//! data, with a file for each script. A browser keeps none.

#[cfg(not(target_arch = "wasm32"))]
mod here {
    use std::{
        collections::HashMap,
        fs,
        path::{Path, PathBuf},
        sync::{LazyLock, Mutex},
        time::SystemTime,
    };

    use super::super::files::write_whole;

    /// The files with what is kept, for `most` scripts. The oldest go first.
    pub struct Folder(PathBuf, usize);

    /// Those of the open app: only its own thread knows where they are.
    pub fn folder(name: &str, most: usize) -> Option<Folder> {
        Some(Folder(nsh_core::prelude::data_dir()?.join(name), most))
    }

    impl Folder {
        /// A name for the file that is the same at every start (FNV-1a).
        fn file(&self, script: &str) -> PathBuf {
            let sum = script
                .bytes()
                .fold(0xCBF2_9CE4_8422_2325_u64, |sum, byte| (sum ^ u64::from(byte)).wrapping_mul(0x0100_0000_01B3));
            self.0.join(format!("{sum:016x}.json"))
        }

        pub fn read(&self, script: &str) -> Option<String> {
            fs::read_to_string(self.file(script)).ok()
        }

        /// Puts `text` in the place of what was kept for the script; `None`
        /// when there is nothing more to keep. A later one has a larger
        /// `number` and is not written over by one that was slower.
        pub fn write(&self, script: &str, number: u64, text: Option<&str>) {
            static LAST: LazyLock<Mutex<HashMap<PathBuf, u64>>> = LazyLock::new(Mutex::default);
            let file = self.file(script);
            let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
            let last = last.entry(file.clone()).or_default();
            if number < *last {
                return;
            }
            *last = number;
            let done = match text {
                Some(text) => fs::create_dir_all(&self.0).and_then(|()| write_whole(&file, text.as_bytes())),
                None if file.exists() => fs::remove_file(&file),
                None => return,
            };
            if let Err(error) = done {
                log::warn!("something about a script could not be kept: {error}");
            }
            prune(&self.0, self.1);
        }
    }

    fn prune(folder: &Path, most: usize) {
        let entries = fs::read_dir(folder).into_iter().flatten().flatten();
        let mut files: Vec<(SystemTime, PathBuf)> =
            entries.filter_map(|entry| Some((entry.metadata().ok()?.modified().ok()?, entry.path()))).collect();
        files.sort();
        for (_, file) in files.iter().take(files.len().saturating_sub(most)) {
            let _ = fs::remove_file(file);
        }
    }
}

#[cfg(target_arch = "wasm32")]
mod here {
    pub enum Folder {}

    pub fn folder(_: &str, _: usize) -> Option<Folder> {
        None
    }

    impl Folder {
        pub fn read(&self, _: &str) -> Option<String> {
            match *self {}
        }

        pub fn write(&self, _: &str, _: u64, _: Option<&str>) {
            match *self {}
        }
    }
}

pub use here::{Folder, folder};

/// Scripts whose proposals and marks are kept.
pub const SCRIPTS: usize = 200;
