// Copyright 2026 KaniSub contributors
// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//
// Ported from Aegisub src/audio_renderer_spectrum.cpp,
// src/audio_renderer_waveform.cpp and src/audio_colorscheme.cpp (commit b8896988).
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

//! The pixels of the audio display: the sound as a waveform or a spectrum in
//! the colours of the lines it is under, and the marks of lines at rest.

use std::{ops::Range, sync::Arc};

use kanisub_core::{Sight, Span, peaks::Peak};
use kanisub_media::spectrum::{ONE, TILE, Tile};

use crate::theme::{RAMPS, Ramp, Scheme};

/// What a line is, in the order they are drawn over each other.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum Kind {
    #[default]
    Nothing,
    Inactive,
    Selected,
    Active,
}

/// Everything that is drawn besides the sound.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Lines {
    /// Those with any part showing.
    pub lines: Vec<(Span, Kind)>,
}

type Pixel = [u8; 4];

/// Steps in a palette.
const STEPS: usize = 1024;

#[derive(PartialEq)]
/// The colours of quiet to loud, for every kind of line.
pub struct Palette([Vec<Pixel>; 4]);

impl Palette {
    pub fn new(scheme: Scheme, is_dark: bool) -> Self {
        let ramps = RAMPS[scheme as usize][usize::from(is_dark)];
        Palette(ramps.map(|ramp| (0..=STEPS).map(|step| colour(ramp, step as f32 / STEPS as f32)).collect()))
    }

    fn of(&self, kind: Kind) -> &[Pixel] {
        &self.0[kind as usize]
    }
}

/// Hue, saturation and lightness of 255 each, from `offset` on.
fn colour(ramp: Ramp, at: f32) -> Pixel {
    let [h, s, l] = ramp.map(|(offset, scale)| (offset + scale * at).clamp(0.0, 255.0) / 255.0);
    let channel = |n: f32| {
        let k = (n + h * 12.0) % 12.0;
        let c = l - s * l.min(1.0 - l) * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0);
        (c * 255.0).round() as u8
    };
    [channel(0.0), channel(8.0), channel(4.0), 255]
}

/// How strong each pixel is, in steps of the palette, row after row.
pub struct Strengths {
    width: usize,
    height: usize,
    steps: Vec<u16>,
}

/// The peaks are drawn at this strength of the colours.
const PEAK: u16 = (0.4 * STEPS as f32) as u16;

/// A waveform: a column from the lowest to the highest sample of a pixel.
pub fn waveform(peaks: &[Peak], height: usize, amplitude: f32) -> Strengths {
    let middle = (height / 2) as i32;
    let scale = amplitude * middle as f32 / 32_768.0;
    let end = |sample: i16| ((f32::from(sample) * scale) as i32).clamp(-middle, middle);
    let ends: Vec<(i32, i32)> = peaks.iter().map(|(low, high)| (middle - end(*high), middle - end(*low))).collect();
    let mut steps = Vec::with_capacity(peaks.len() * height);
    for y in 0..height as i32 {
        steps.extend(ends.iter().map(|(top, bottom)| if (*top <= y) & (y <= *bottom) { PEAK } else { 0 }));
    }
    Strengths { width: peaks.len(), height, steps }
}

/// Which frequencies a row shows: a place between two of them, or the
/// loudest of several.
enum Row {
    Between(usize, f32),
    Loudest(Range<usize>),
}

/// Evenly spread, but for the lowest.
fn rows(height: usize, bins: usize) -> Vec<Row> {
    let (low, high) = (1.0, (bins - 1) as f32);
    let place = |row: usize| low + (high - low) * row as f32 / height as f32;
    let row = |row: usize| {
        let (before, here, after) = (place(row.saturating_sub(1)), place(row), place(row + 1));
        if after - before < 2.0 {
            Row::Between((here as usize).min(bins - 2), here.fract())
        } else {
            let from = ((before + here) / 2.0) as usize;
            let until = if row + 1 == height { bins } else { ((here + after) / 2.0) as usize };
            Row::Loudest(from..until.max(from + 1))
        }
    };
    // The highest is at the top.
    (0..height).rev().map(row).collect()
}

/// A spectrum of these tiles, `skip` pixels into the first one. What is not
/// there yet is as quiet as can be.
pub fn spectrum(
    tiles: &[Option<Arc<Tile>>],
    skip: usize,
    width: usize,
    height: usize,
    bins: usize,
    amplitude: f32,
) -> Strengths {
    let rows = rows(height, bins);
    let scale = amplitude * STEPS as f32 / ONE;
    let mut steps = vec![0_u16; width * height];
    for x in 0..width {
        let at = x + skip;
        let Some(tile) = tiles.get(at / TILE).and_then(Option::as_ref) else { continue };
        let values = tile.pixel(at % TILE);
        for (y, row) in rows.iter().enumerate() {
            let value = match row {
                Row::Between(bin, part) => f32::from(values[*bin]) * (1.0 - part) + f32::from(values[*bin + 1]) * part,
                Row::Loudest(bins) => f32::from(values[bins.clone()].iter().copied().fold(0, u16::max)),
            };
            steps[y * width + x] = (value * scale).min(STEPS as f32) as u16;
        }
    }
    Strengths { width, height, steps }
}

/// Upright lines over the sound.
pub struct Marks {
    /// Dotted ones, a pixel wide.
    pub seconds: (Vec<i64>, Pixel),
    /// Where other lines start (`true`) and end.
    pub others: (Vec<(i64, bool)>, Pixel),
    /// Where scenes begin.
    pub keys: (Vec<i64>, Pixel),
    /// How wide those are, and how far their feet reach into the line.
    pub thick: i64,
    pub foot: i64,
}

impl Marks {
    pub fn of(sight: &Sight, lines: &Lines, second: Pixel, other: Pixel) -> Self {
        let (from, until) = sight.times();
        let step = 1000.0 / sight.per_pixel();
        // One for every pixel would be a grey wall.
        let seconds = if step >= 4.0 * sight.density { from.div_euclid(1000)..until / 1000 + 1 } else { 0..0 };
        let mut others: Vec<(i64, bool)> = lines
            .lines
            .iter()
            .filter(|(_, kind)| *kind != Kind::Active)
            .flat_map(|(span, _)| [(sight.x(span.start), true), (sight.x(span.end), false)])
            .collect();
        others.sort_unstable();
        others.dedup();
        Marks {
            seconds: (seconds.map(|second| sight.x(second * 1000)).collect(), second),
            others: (others, other),
            keys: (Vec::new(), other),
            thick: (2.0 * sight.density).round() as i64,
            foot: (6.0 * sight.density).round() as i64,
        }
    }

    /// With lines at these times too, one for each pixel at most.
    pub fn and(mut self, sight: &Sight, keys: &[i32], colour: Pixel) -> Self {
        let mut places: Vec<i64> = keys.iter().map(|time| sight.x(*time)).collect();
        places.dedup();
        self.keys = (places, colour);
        self
    }

    fn draw(&self, pixels: &mut [Pixel], width: usize) {
        let height = (pixels.len() / width) as i64;
        for (y, row) in pixels.chunks_exact_mut(width).enumerate() {
            // Longest in the first and the last row.
            let foot = (self.foot - (y as i64).min(height - 1 - y as i64)).max(0);
            if y % 3 == 0 {
                for x in &self.seconds.0 {
                    if let Some(pixel) = usize::try_from(*x).ok().and_then(|x| row.get_mut(x)) {
                        *pixel = self.seconds.1;
                    }
                }
            }
            for x in &self.keys.0 {
                if let Some(pixel) = usize::try_from(*x).ok().and_then(|x| row.get_mut(x)) {
                    *pixel = self.keys.1;
                }
            }
            for (x, is_start) in &self.others.0 {
                let left = x - self.thick / 2;
                let (from, until) = if *is_start { (left, x + foot) } else { (x - foot, left + self.thick) };
                let (from, until) = (from.min(left), until.max(left + self.thick));
                let inside = |x: i64| x.clamp(0, width as i64) as usize;
                row[inside(from)..inside(until)].fill(self.others.1);
            }
        }
    }
}

/// The sound with the colours of the lines at rest, or all of it in those of
/// the active one.
pub fn pixels(strengths: &Strengths, palette: &Palette, kinds: Option<&[Kind]>, marks: &Marks) -> Vec<u8> {
    let Strengths { width, height, steps } = strengths;
    let mut pixels: Vec<Pixel> = Vec::with_capacity(width * height);
    // The same kind for many pixels: each stretch looks up one palette.
    let mut stretches: Vec<(Range<usize>, &[Pixel])> = Vec::new();
    match kinds {
        None => stretches.push((0..*width, palette.of(Kind::Active))),
        Some(kinds) => {
            let mut from = 0;
            for stretch in kinds.chunk_by(|a, b| a == b) {
                stretches.push((from..from + stretch.len(), palette.of(stretch[0])));
                from += stretch.len();
            }
        }
    }
    for row in steps.chunks_exact((*width).max(1)) {
        for (stretch, palette) in &stretches {
            let palette: &[Pixel; STEPS + 1] = (*palette).try_into().expect("palettes have all steps");
            pixels.extend(row[stretch.clone()].iter().map(|step| palette[usize::from(*step).min(STEPS)]));
        }
    }
    if *width > 0 {
        marks.draw(&mut pixels, *width);
    }
    pixels.into_flattened()
}

/// What is under each pixel.
pub fn kinds(sight: &Sight, lines: &Lines) -> Vec<Kind> {
    let width = sight.width.max(0);
    let mut kinds = vec![Kind::Nothing; width as usize];
    for (span, kind) in &lines.lines {
        let (from, until) = (sight.x(span.start).clamp(0, width), sight.x(span.end).clamp(0, width));
        if from < until {
            for under in &mut kinds[from as usize..until as usize] {
                *under = (*under).max(*kind);
            }
        }
    }
    kinds
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_go_from_quiet_to_loud() {
        // The ends of the green, and the icy blue in the middle.
        let green = [(85.0, 0.0), (255.0, 0.0), (0.0, 200.0)];
        assert_eq!(colour(green, 0.0), [0, 0, 0, 255]);
        assert_eq!(colour(green, 0.4), [0, 160, 0, 255]);
        let blue = [(191.0, -128.0), (127.0, 128.0), (0.0, 255.0)];
        let [red, green, blue, _] = colour(blue, 0.5);
        assert!(blue > red && green > red, "{red} {green} {blue}");
    }

    #[test]
    fn a_wave_reaches_as_far_as_its_peaks() {
        let wave = waveform(&[(-16_384, 16_384), (0, 0), (-32_768, 32_767)], 100, 1.0);
        let column = |x: usize| (0..100).filter(|y| wave.steps[y * 3 + x] > 0).count();
        assert_eq!((column(0), column(1), column(2)), (51, 1, 99));
        let loud = waveform(&[(-16_384, 16_384)], 100, 8.0);
        assert!(loud.steps.iter().all(|step| *step == PEAK));
    }

    #[test]
    fn every_frequency_is_in_some_row() {
        for (height, bins) in [(150, 512), (150, 64), (40, 1024)] {
            let mut seen = vec![false; bins];
            for row in rows(height, bins) {
                match row {
                    Row::Between(bin, _) => seen[bin..bin + 2].fill(true),
                    Row::Loudest(range) => seen[range].fill(true),
                }
            }
            assert!(seen[2..bins - 4].iter().all(|seen| *seen), "{height} of {bins}");
        }
    }

    #[test]
    fn the_active_line_is_over_the_others() {
        let sight = Sight { width: 100, length: 10_000, ..Sight::default() };
        let span = |start, end| Span { start, end };
        let lines = Lines { lines: vec![(span(200, 1000), Kind::Selected), (span(0, 400), Kind::Inactive)] };
        let kinds = kinds(&sight, &lines);
        assert_eq!(
            (kinds[5], kinds[15], kinds[49], kinds[50]),
            (Kind::Inactive, Kind::Selected, Kind::Selected, Kind::Nothing)
        );
        let marks = Marks::of(&sight, &lines, [1; 4], [2; 4]).and(&sight, &[1500, 1510], [3; 4]);
        assert_eq!(marks.keys.0, [75]);
        assert_eq!(marks.others.0, [(0, true), (10, true), (20, false), (50, false)]);
        assert_eq!(marks.seconds.0, [0, 50, 100]);
        let wave = waveform(&[(0, 0); 100], 10, 1.0);
        let pixels = pixels(&wave, &Palette::new(Scheme::Green, true), Some(&kinds), &marks);
        assert_eq!(pixels.len(), 100 * 10 * 4);
        assert_eq!(pixels[(2 * 100 + 20) * 4], 2);
        assert_eq!([0, 9].map(|y| pixels[(y * 100 + 75) * 4]), [3, 3]);
        // The feet are inside their line: after a start, before an end.
        assert_eq!((pixels[13 * 4], pixels[(4 * 100 + 13) * 4]), (2, 2));
        assert_eq!((pixels[46 * 4], pixels[53 * 4]), (2, 0));
    }
}
