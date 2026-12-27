//! A waveform at any zoom: the lowest and highest sample of ever longer
//! stretches, so drawing a pixel never reads more than a few numbers.

use std::ops::Range;

/// Samples in a stretch of the finest level.
pub const BASE: usize = 64;

/// The lowest and the highest sample of a stretch.
pub type Peak = (i16, i16);

const SILENCE: Peak = (0, 0);

#[derive(Debug, Default)]
pub struct Peaks {
    /// Each level's stretches are twice as long as the one before.
    levels: Vec<Vec<Peak>>,
    samples: usize,
}

fn join(a: Peak, b: Peak) -> Peak {
    (a.0.min(b.0), a.1.max(b.1))
}

/// The lowest and highest sample of every stretch.
pub fn of(samples: &[i16]) -> impl Iterator<Item = Peak> {
    samples.chunks(BASE).map(|c| c.iter().fold((i16::MAX, i16::MIN), |p, &s| join(p, (s, s))))
}

impl Peaks {
    pub fn build(samples: &[i16]) -> Self {
        let mut peaks = Peaks::silent(samples.len());
        peaks.fill(0, &of(samples).collect::<Vec<_>>());
        peaks
    }

    /// Those of a sound that has yet to be read: [`fill`](Self::fill) says
    /// what is in it, in any order.
    pub fn silent(samples: usize) -> Self {
        let mut peaks = Peaks::default();
        peaks.resize(samples);
        peaks
    }

    /// Of the finest level.
    pub fn len(&self) -> usize {
        self.levels.first().map_or(0, Vec::len)
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Cuts the sound to another length, or goes on with silence.
    pub fn resize(&mut self, samples: usize) {
        self.samples = samples;
        let mut count = samples.div_ceil(BASE);
        let mut depth = 0;
        loop {
            if self.levels.len() == depth {
                self.levels.push(Vec::new());
            }
            self.levels[depth].resize(count, SILENCE);
            depth += 1;
            if count <= 1 {
                break;
            }
            count = count.div_ceil(2);
        }
        self.levels.truncate(depth);
        // A level that is new knows nothing yet, and the last stretch of
        // each may have lost its other half.
        let whole = 0..self.levels[0].len();
        self.raise(whole);
    }

    /// Puts the peaks of the finest level in, from the stretch `at`. What is
    /// past the end is left out.
    pub fn fill(&mut self, at: usize, peaks: &[Peak]) {
        let end = (at + peaks.len()).min(self.levels.first().map_or(0, Vec::len));
        if at < end {
            self.levels[0][at..end].copy_from_slice(&peaks[..end - at]);
            self.raise(at..end);
        }
    }

    /// Makes the longer stretches agree with a part of the finest level.
    fn raise(&mut self, mut part: Range<usize>) {
        for depth in 1..self.levels.len() {
            part = part.start / 2..part.end.div_ceil(2);
            let (fine, coarse) = self.levels.split_at_mut(depth);
            for i in part.clone() {
                let pair = &fine[depth - 1][i * 2..];
                coarse[0][i] = pair.get(1).map_or(pair[0], |&second| join(pair[0], second));
            }
        }
    }

    /// The finest level, to keep in a file.
    pub fn finest(&self) -> &[Peak] {
        self.levels.first().map_or(&[], Vec::as_slice)
    }

    pub fn samples(&self) -> usize {
        self.samples
    }

    /// One peak per pixel for `width` pixels of `per_pixel` samples, from
    /// sample `from`. Pixels outside the sound are silent.
    pub fn columns(&self, from: f64, per_pixel: f64, width: usize) -> Vec<Peak> {
        // The coarsest level that still has a stretch or more per pixel.
        let fits = (per_pixel / BASE as f64).max(1.0).log2() as usize;
        let level = fits.min(self.levels.len().saturating_sub(1));
        let Some(peaks) = self.levels.get(level) else { return vec![SILENCE; width] };
        let stretch = (BASE << level) as f64;
        (0..width)
            .map(|x| {
                let start = from + x as f64 * per_pixel;
                let end = start + per_pixel;
                if end <= 0.0 || start >= self.samples as f64 {
                    return SILENCE;
                }
                let first = (start.max(0.0) / stretch) as usize;
                let last = ((end / stretch).ceil() as usize).clamp(first + 1, peaks.len().max(first + 1));
                peaks.get(first..last).and_then(|p| p.iter().copied().reduce(join)).unwrap_or(SILENCE)
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_spike_shows_at_every_zoom() {
        let mut samples = vec![0_i16; 1_000_000];
        samples[700_000] = 20_000;
        samples[700_001] = -10_000;
        let peaks = Peaks::build(&samples);
        for per_pixel in [16.0, 100.0, 1000.0, 5000.0, 50_000.0] {
            let width = (1_000_000.0 / per_pixel) as usize;
            let columns = peaks.columns(0.0, per_pixel, width);
            let x = (700_000.0 / per_pixel) as usize;
            assert_eq!(columns[x], (-10_000, 20_000), "at {per_pixel}");
            // Never smeared further than the stretch the pixel falls in.
            assert_eq!(columns[x + (BASE as f64 / per_pixel) as usize + 2], SILENCE);
        }
    }

    #[test]
    fn filled_in_any_order_is_the_same() {
        let samples: Vec<i16> = (0..100_003_i64).map(|i| (i * i * 7919 % 60_001 - 30_000) as i16).collect();
        let whole = Peaks::build(&samples);
        let all: Vec<Peak> = of(&samples).collect();
        // The length was not known at first.
        let mut parts = Peaks::silent(150_000);
        for start in [1000, 0, 500, 1500] {
            parts.fill(start, &all[start..(start + 500).min(all.len())]);
        }
        parts.fill(0, &all[..10]);
        parts.resize(samples.len());
        assert_eq!(parts.levels, whole.levels);
        let mut grown = Peaks::silent(70);
        grown.resize(samples.len());
        grown.fill(0, &all);
        assert_eq!(grown.levels, whole.levels);
    }

    #[test]
    fn outside_the_sound_is_silent() {
        let peaks = Peaks::build(&[9; 1000]);
        let columns = peaks.columns(-500.0, 100.0, 20);
        assert_eq!((columns[0], columns[7], columns[19]), (SILENCE, (9, 9), SILENCE));
        assert_eq!(Peaks::build(&[]).columns(0.0, 10.0, 2), [SILENCE; 2]);
    }
}
