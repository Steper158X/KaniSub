// Copyright 2026 KaniSub contributors
// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//
// Ported from Aegisub src/audio_renderer_spectrum.cpp (commit b8896988): how
// long a transform is and how strong its numbers are.
// Copyright (c) 2005-2006, Rodrigo Braz Monteiro
// Copyright (c) 2006-2010, Niels Martin Hansen
// All rights reserved.
//
// Redistribution and use in source and binary forms, with or without
// modification, are permitted provided that the following conditions are met:
//
//   * Redistributions of source code must retain the above copyright notice,
//     this list of conditions and the following disclaimer.
//   * Redistributions in binary form must reproduce the above copyright notice,
//     this list of conditions and the following disclaimer in the documentation
//     and/or other materials provided with the distribution.
//   * Neither the name of the Aegisub Group nor the names of its contributors
//     may be used to endorse or promote products derived from this software
//     without specific prior written permission.
//
// THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS"
// AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE
// IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE
// ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT OWNER OR CONTRIBUTORS BE
// LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR
// CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF
// SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS
// INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN
// CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE)
// ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE
// POSSIBILITY OF SUCH DAMAGE.
//
// Aegisub Project http://www.aegisub.org/

//! What a spectrum is drawn from: how strong each frequency is under every
//! pixel. Made on threads of its own for the part that is showing, then for
//! what lies beside it; it is never worked out for the whole sound.

use std::collections::{HashMap, HashSet, VecDeque};
use std::ops::Range;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};

use realfft::RealFftPlanner;

use crate::wave::mono;
use crate::{Reader, Sound};

/// Pixels in a tile.
pub const TILE: usize = 128;
/// Samples under one transform at usual rates.
const WINDOW: usize = 1024;
/// Transforms start at whole multiples of this.
const STEP: i64 = 64;
#[cfg(not(target_arch = "wasm32"))]
/// What all kept tiles take, in bytes.
const ROOM: usize = 64 * 1024 * 1024;

/// How long the transform is at this rate: the same time everywhere.
fn window(rate: u32) -> (usize, i64) {
    let (mut window, mut step, mut rate) = (WINDOW, STEP, f64::from(rate));
    while rate > 50_000.0 {
        (window, step, rate) = (window * 2, step * 2, rate / 2.0);
    }
    (window, step)
}

/// Which pixels of which zoom: samples to a pixel, and the tile's number from
/// the start of the sound.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Key {
    zoom: u64,
    number: i64,
}

impl Key {
    pub fn new(per_pixel: f64, number: i64) -> Self {
        Key { zoom: per_pixel.to_bits(), number }
    }

    fn per_pixel(self) -> f64 {
        f64::from_bits(self.zoom)
    }
}

/// The frequencies under [`TILE`] pixels, from low to high for each pixel
/// after the other.
pub struct Tile {
    values: Vec<u16>,
    bins: usize,
}

/// One, in a tile: as loud as a full sound at one frequency about is.
pub const ONE: f32 = 32_768.0;

impl Tile {
    /// All frequencies under pixel `x` of the tile, from the lowest.
    pub fn pixel(&self, x: usize) -> &[u16] {
        &self.values[x * self.bins..(x + 1) * self.bins]
    }
}

#[derive(Default)]
struct Work {
    /// To be made, the first one next.
    wanted: VecDeque<Key>,
    making: HashSet<Key>,
    /// With when each was asked for last.
    tiles: HashMap<Key, (Arc<Tile>, u64)>,
    clock: u64,
    stop: bool,
    /// Grows when tiles are thrown away, so that what is being made is too.
    age: u32,
}

struct Shared {
    sound: Arc<Sound>,
    work: Mutex<Work>,
    more: Condvar,
    revision: AtomicU32,
}

/// The spectrum of a sound. Its threads end when this is dropped.
pub struct Spectrum(Arc<Shared>);

impl Shared {
    fn work(&self) -> MutexGuard<'_, Work> {
        self.work.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Spectrum {
    pub fn new(sound: Arc<Sound>) -> Self {
        let shared =
            Arc::new(Shared { sound, work: Mutex::default(), more: Condvar::new(), revision: AtomicU32::new(0) });
        #[cfg(not(target_arch = "wasm32"))]
        for _ in 0..std::thread::available_parallelism().map_or(1, usize::from).div_ceil(4).clamp(1, 4) {
            let shared = shared.clone();
            if let Err(e) = std::thread::Builder::new().name("spectrum".into()).spawn(move || make(&shared)) {
                log::error!("no thread for the spectrum: {e}");
            }
        }
        Spectrum(shared)
    }

    /// Frequencies in a pixel; the last is just under half the sound's rate.
    pub fn bins(&self) -> usize {
        window(self.0.sound.rate()).0 / 2
    }

    /// The tiles that are there of those numbered, and the wish for the rest
    /// of them and then for `beside` more on both sides. Quick.
    pub fn tiles(&self, per_pixel: f64, numbers: Range<i64>, beside: i64) -> Vec<Option<Arc<Tile>>> {
        let mut work = self.0.work();
        work.clock += 1;
        let clock = work.clock;
        work.wanted.clear();
        let there = numbers.clone().map(|number| {
            let key = Key::new(per_pixel, number);
            let tile = work.tiles.get_mut(&key).map(|(tile, used)| {
                *used = clock;
                tile.clone()
            });
            if tile.is_none() && !work.making.contains(&key) {
                work.wanted.push_back(key);
            }
            tile
        });
        let there = there.collect();
        for by in 0..beside {
            for number in [numbers.end + by, numbers.start - 1 - by] {
                let key = Key::new(per_pixel, number);
                if number >= 0 && !work.making.contains(&key) && !work.tiles.contains_key(&key) {
                    work.wanted.push_back(key);
                }
            }
        }
        drop(work);
        self.0.more.notify_all();
        there
    }

    /// Those of the tiles that are there, without a wish for the others.
    pub fn kept(&self, per_pixel: f64, number: i64) -> Option<Arc<Tile>> {
        self.0.work().tiles.get(&Key::new(per_pixel, number)).map(|(tile, _)| tile.clone())
    }

    /// Another number than before when there is more to draw.
    pub fn revision(&self) -> u32 {
        self.0.revision.load(Ordering::Acquire)
    }

    /// Makes everything again, now that the sound knows its exact places.
    pub fn forget(&self) {
        let mut work = self.0.work();
        work.tiles.clear();
        work.age += 1;
        drop(work);
        self.0.revision.fetch_add(1, Ordering::Release);
    }
}

impl Drop for Spectrum {
    fn drop(&mut self) {
        self.0.work().stop = true;
        self.0.more.notify_all();
    }
}

/// Makes tiles until the spectrum is gone.
#[cfg(not(target_arch = "wasm32"))]
fn make(shared: &Shared) {
    crate::priority::step_back();
    let mut maker: Option<Maker> = None;
    let mut age = 0;
    loop {
        let key = {
            let mut work = shared.work();
            loop {
                if work.stop {
                    return;
                }
                if let Some(key) = work.wanted.pop_front() {
                    work.making.insert(key);
                    if age != work.age {
                        maker = None;
                        age = work.age;
                    }
                    break key;
                }
                work = shared.more.wait(work).unwrap_or_else(PoisonError::into_inner);
            }
        };
        if maker.is_none() {
            match Maker::new(&shared.sound) {
                Ok(new) => maker = Some(new),
                Err(e) => {
                    log::warn!("no spectrum: {e}");
                    return;
                }
            }
        }
        let tile = maker.as_mut().map(|maker| Arc::new(maker.tile(key)));
        let mut work = shared.work();
        work.making.remove(&key);
        let Some(tile) = tile.filter(|_| age == work.age) else { continue };
        let clock = work.clock;
        let size = tile.values.len() * 2;
        work.tiles.insert(key, (tile, clock));
        // The ones that were not asked for in the longest time go.
        while work.tiles.len() * size > ROOM {
            let Some(oldest) = work.tiles.iter().min_by_key(|(_, (_, used))| *used).map(|(key, _)| *key) else { break };
            work.tiles.remove(&oldest);
        }
        drop(work);
        shared.revision.fetch_add(1, Ordering::Release);
    }
}

#[cfg(not(target_arch = "wasm32"))]
struct Maker {
    reader: Reader,
    channels: usize,
    window: usize,
    step: i64,
    transform: Arc<dyn realfft::RealToComplex<f32>>,
    samples: Vec<f32>,
    mono: Vec<i16>,
}

#[cfg(not(target_arch = "wasm32"))]
impl Maker {
    fn new(sound: &Sound) -> Result<Self, crate::Error> {
        let (window, step) = window(sound.rate());
        Ok(Maker {
            reader: sound.reader()?,
            channels: sound.channels(),
            window,
            step,
            transform: RealFftPlanner::new().plan_fft_forward(window),
            samples: Vec::new(),
            mono: Vec::new(),
        })
    }

    /// Reads `count` samples from `from` as one channel.
    fn read(&mut self, from: i64, count: usize) {
        self.samples.resize(count * self.channels, 0.0);
        self.reader.read(from, &mut self.samples);
        mono(&self.samples, self.channels, &mut self.mono);
    }

    fn tile(&mut self, key: Key) -> Tile {
        let bins = self.window / 2;
        let mut values = vec![0; TILE * bins];
        let mut input = self.transform.make_input_vec();
        let mut output = self.transform.make_output_vec();
        let mut scratch = self.transform.make_scratch_vec();
        // The same sound has the same brightness, however long the transform.
        let scale = 9.0 / (2.0 * WINDOW as f32).sqrt() / (self.window as f32 / WINDOW as f32).sqrt();
        let start = |x: usize| {
            let sample = ((key.number * TILE as i64 + x as i64) as f64 * key.per_pixel()) as i64;
            sample / self.step * self.step - self.window as i64 / 2
        };
        let starts: Vec<i64> = (0..TILE).map(start).collect();
        let total = (starts[TILE - 1] - starts[0]) as usize + self.window;
        // Read whole when windows are near each other, else one by one.
        let whole = total <= TILE * self.window * 8;
        if whole {
            self.read(starts[0], total);
        }
        for (x, &from) in starts.iter().enumerate() {
            if !whole {
                self.read(from, self.window);
            }
            let part = if whole { &self.mono[(from - starts[0]) as usize..][..self.window] } else { &self.mono[..] };
            for (to, sample) in input.iter_mut().zip(part) {
                *to = f32::from(*sample) / 32_768.0;
            }
            // Fails only for lengths that are not its own.
            if self.transform.process_with_scratch(&mut input, &mut output, &mut scratch).is_err() {
                continue;
            }
            for (to, strength) in values[x * bins..][..bins].iter_mut().zip(&output) {
                *to = ((strength.norm() * scale + 1.0).log10() * ONE).min(65_535.0) as u16;
            }
        }
        Tile { values, bins }
    }
}
