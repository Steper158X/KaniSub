//! A waveform at any zoom: the lowest and highest sample of ever longer
//! stretches, so drawing a pixel never reads more than a few numbers.

/// Samples in a stretch of the finest level.
const BASE: usize = 64;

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

impl Peaks {
    pub fn build(samples: &[i16]) -> Self {
        let mut level: Vec<Peak> =
            samples.chunks(BASE).map(|c| c.iter().fold((i16::MAX, i16::MIN), |p, &s| join(p, (s, s)))).collect();
        let mut levels = Vec::new();
        while level.len() > 1 {
            let next = level.chunks(2).map(|c| c.iter().copied().reduce(join).unwrap_or(SILENCE)).collect();
            levels.push(std::mem::replace(&mut level, next));
        }
        levels.push(level);
        Peaks { levels, samples: samples.len() }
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
    fn outside_the_sound_is_silent() {
        let peaks = Peaks::build(&[9; 1000]);
        let columns = peaks.columns(-500.0, 100.0, 20);
        assert_eq!((columns[0], columns[7], columns[19]), (SILENCE, (9, 9), SILENCE));
        assert_eq!(Peaks::build(&[]).columns(0.0, 10.0, 2), [SILENCE; 2]);
    }
}
