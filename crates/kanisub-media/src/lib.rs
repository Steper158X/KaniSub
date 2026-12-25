//! KaniSub's sound: decoding any part of a file to the exact sample, what a
//! waveform and a spectrum are drawn from, and playing.
//!
//! Nothing here knows the interface, and nothing here may run on its thread
//! except what says it is quick.

#[cfg(not(target_arch = "wasm32"))]
pub mod ffmpeg;
#[cfg(not(target_arch = "wasm32"))]
mod mp3;
#[cfg(not(target_arch = "wasm32"))]
mod native;
mod sound;

pub use sound::{Error, Made, Reader, Sound, Track};
