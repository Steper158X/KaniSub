//! KaniSub's sound and pictures: decoding any part of a file to the exact sample
//! and any picture of a video, drawing subtitles, what a waveform and a spectrum are drawn from,
//! and playing.
//!
//! Nothing here knows the interface, and nothing here may run on its thread
//! except what says it is quick.
// The web page has no threads to read sound on yet (W-2 in docs/roadmap.md).
#![cfg_attr(target_arch = "wasm32", allow(dead_code, unused_imports))]

mod cache;
#[cfg(not(target_arch = "wasm32"))]
pub mod ffmpeg;
#[cfg(not(target_arch = "wasm32"))]
mod library;
mod missing;
#[cfg(not(target_arch = "wasm32"))]
mod mp3;
#[cfg(not(target_arch = "wasm32"))]
mod native;
#[cfg(not(target_arch = "wasm32"))]
mod player;
#[cfg(not(target_arch = "wasm32"))]
mod priority;
mod sound;
pub mod spectrum;
pub mod subtitles;
pub mod video;
mod wave;

pub use cache::Cache;
pub use missing::Missing;
#[cfg(not(target_arch = "wasm32"))]
pub use player::{Output, Player, Start};
#[cfg(not(target_arch = "wasm32"))]
pub use priority::step_up;
pub use sound::{Error, Made, Reader, Sound, Track};
pub use spectrum::Spectrum;
#[cfg(not(target_arch = "wasm32"))]
pub use video::Video;
pub use wave::Wave;
