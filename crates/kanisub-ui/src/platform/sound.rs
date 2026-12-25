//! Opening the sound of a file and playing it. A browser does neither yet:
//! there a sound cannot be opened, and the player here never plays.

use kanisub_media::{Cache, Error, Sound};

use super::files::Place;

/// Whether this machine opens sounds at all.
pub const HERE: bool = cfg!(not(target_arch = "wasm32"));

/// Files that may have sound in them, as Aegisub lists them.
pub const EXTENSIONS: [&str; 30] = [
    "aac", "ac3", "ape", "asf", "avi", "dts", "eac3", "flac", "m2ts", "m4a", "m4v", "mka", "mkv", "mov", "mp3", "mp4",
    "mpeg", "mpg", "ogg", "ogm", "opus", "ts", "vob", "w64", "wav", "webm", "wma", "wmv", "m4b", "oga",
];

#[cfg(not(target_arch = "wasm32"))]
mod here {
    use super::{Cache, Error, Place, Sound};

    pub type Player = kanisub_media::Player;

    /// Takes a moment: not for the interface's thread.
    pub fn open(place: &Place, track: Option<usize>) -> Result<Sound, Error> {
        Sound::open(place.path(), track)
    }

    pub fn player(sound: std::sync::Arc<Sound>) -> Player {
        Player::new(sound, kanisub_media::Output::wanted())
    }

    /// Where waveforms wait for the next time.
    pub fn cache() -> Option<Cache> {
        Some(Cache::new(nsh_core::prelude::data_dir()?.join("audio-cache")))
    }
}

#[cfg(target_arch = "wasm32")]
mod here {
    use super::{Cache, Error, Place, Sound};

    pub struct Player;

    impl Player {
        pub fn play(&self, _: i64, _: i64) {}
        pub fn play_until(&self, _: i64) {}
        pub fn stop(&self) {}
        pub fn position(&self) -> Option<i64> {
            None
        }
        pub fn set_volume(&self, _: f32) {}
        pub fn trouble(&self) -> Option<String> {
            None
        }
    }

    pub fn open(_: &Place, _: Option<usize>) -> Result<Sound, Error> {
        Err(Error::Silent)
    }

    pub fn player(_: std::sync::Arc<Sound>) -> Player {
        Player
    }

    pub fn cache() -> Option<Cache> {
        None
    }
}

pub use here::{Player, cache, open, player};
