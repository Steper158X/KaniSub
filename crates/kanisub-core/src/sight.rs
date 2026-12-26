// Copyright 2026 KaniSub contributors
// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//
// Ported from Aegisub src/audio_display.cpp (commit b8896988).
// Copyright (c) 2005, Rodrigo Braz Monteiro
// Copyright (c) 2009-2010, Niels Martin Hansen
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

//! Which part of a sound shows in a picture so many pixels wide, and the
//! marks on the ruler over it.

/// How far the zoom goes. 0 is 20 ms to a point.
pub const LEVELS: std::ops::RangeInclusive<i32> = -30..=50;

/// How large a level shows the sound, in percent: ever smaller steps the
/// farther out it is.
fn factor(level: i32) -> i32 {
    match level {
        0.. => 100 + 25 * level,
        -5..0 => 100 + 10 * level,
        -11..-5 => 50 + (level + 5) * 5,
        _ => (20 + level + 11).max(1),
    }
}

/// A part of a sound. Places in it are whole pixels from its start, so that
/// what is drawn for a pixel can be used again wherever the pixel shows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sight {
    /// The first pixel showing.
    pub left: i64,
    /// How many show.
    pub width: i64,
    pub level: i32,
    /// Pixels to a point of the display.
    pub density: f64,
    /// How long the sound is, in milliseconds.
    pub length: i64,
}

impl Default for Sight {
    fn default() -> Self {
        Sight { left: 0, width: 0, level: 0, density: 1.0, length: 0 }
    }
}

impl Sight {
    /// Milliseconds in a pixel.
    pub fn per_pixel(&self) -> f64 {
        2000.0 / f64::from(factor(self.level)) / self.density
    }

    /// Pixels in the whole sound.
    pub fn whole(&self) -> i64 {
        ((self.length as f64 / self.per_pixel()) as i64).max(1)
    }

    /// The pixel of a time, from the start of the sound.
    pub fn place(&self, ms: i32) -> i64 {
        (f64::from(ms) / self.per_pixel()) as i64
    }

    /// The pixel of a time, from the left of what shows.
    pub fn x(&self, ms: i32) -> i64 {
        self.place(ms) - self.left
    }

    /// The time at a pixel, counted from the left of what shows.
    pub fn time(&self, x: i64) -> i32 {
        ((self.left + x) as f64 * self.per_pixel()) as i32
    }

    /// The times showing, the last one just outside.
    pub fn times(&self) -> (i32, i32) {
        (self.time(0), self.time(self.width))
    }

    /// Never past either end of the sound.
    #[must_use]
    pub fn at(self, left: i64) -> Self {
        Sight { left: left.min(self.whole() - self.width).max(0), ..self }
    }

    #[must_use]
    pub fn by(self, pixels: i64) -> Self {
        self.at(self.left + pixels)
    }

    /// With this time in the middle.
    #[must_use]
    pub fn around(self, ms: i32) -> Self {
        self.at(self.place(ms) - self.width / 2)
    }

    /// At another zoom, with the time at `x` where it was.
    #[must_use]
    pub fn zoomed(self, level: i32, x: i64) -> Self {
        let level = level.clamp(*LEVELS.start(), *LEVELS.end());
        let ms = (self.left + x) as f64 * self.per_pixel();
        let to = Sight { level, ..self };
        to.at((ms / to.per_pixel()).round() as i64 - x)
    }

    /// Moved so that these times show, if they do not: whole in the middle
    /// when they fit between margins of a twentieth, else as much as fits.
    #[must_use]
    pub fn showing(self, from: i32, until: i32) -> Self {
        let (from, until) = (self.place(from), self.place(until));
        let margin = self.width / 20;
        let (left, room) = (self.left + margin, self.width * 9 / 10);
        if from >= left && until <= left + room {
            self
        } else if until - from < room {
            self.at(from - (room - (until - from)) / 2 - margin)
        } else if from < left && until > left + room {
            self
        } else if until >= left && until < left + room {
            self.at(until - room - margin)
        } else {
            self.at(from - margin)
        }
    }

    /// How far to scroll for `ms` to show again, a twentieth from the edge it
    /// is past.
    #[must_use]
    pub fn reaching(self, ms: i32) -> Self {
        let x = self.x(ms);
        if x < 0 {
            self.by(x - self.width / 20)
        } else if x >= self.width {
            self.by(x - self.width + self.width / 20)
        } else {
            self
        }
    }

    /// The marks of the ruler, each with its pixel and, for a long one that
    /// can have it, its time. `room` is how wide a time is.
    pub fn ruler(&self, room: i64) -> Vec<(i64, Option<String>, bool)> {
        let second = 1000.0 / self.per_pixel() / self.density;
        // Milliseconds between marks, marks between long ones, and decimals.
        let (step, long, decimals) = match second {
            3000.0.. => (1, 10, 2),
            300.0.. => (10, 10, 1),
            30.0.. => (100, 10, 0),
            3.0.. => (1000, 10, 0),
            0.333.. => (10_000, 6, 0),
            0.111.. => (60_000, 10, 0),
            0.0111.. => (600_000, 6, 0),
            _ => (3_600_000, 10, 0),
        };
        let (from, until) = self.times();
        let mut marks = Vec::new();
        let (mut free, mut named) = (0, None);
        for ms in (i64::from(from) / step..=i64::from(until) / step).map(|mark| mark * step) {
            let x = (ms as f64 / self.per_pixel()) as i64 - self.left;
            let is_long = ms / step % long == 0;
            let mut name = None;
            if is_long && x >= free {
                let (hour, minute, part) = (ms / 3_600_000, ms / 60_000 % 60, ms % 60_000);
                let seconds = match decimals {
                    0 => format!("{:02}", part / 1000),
                    1 => format!("{:02}.{}", part / 1000, part % 1000 / 100),
                    _ => format!("{:02}.{:02}", part / 1000, part % 1000 / 10),
                };
                // Only what is another than on the mark before.
                let text = match named {
                    Some((h, m)) if (h, m) == (hour, minute) => seconds,
                    Some((h, _)) if h == hour => format!("{minute}:{seconds}"),
                    None if hour == 0 => format!("{minute}:{seconds}"),
                    _ => format!("{hour}:{minute:02}:{seconds}"),
                };
                named = Some((hour, minute));
                free = x + room * text.len() as i64 / 7;
                name = Some(text);
            }
            marks.push((x, name, is_long));
        }
        marks
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sight() -> Sight {
        Sight { width: 1000, length: 7_200_000, ..Sight::default() }
    }

    #[test]
    fn zoom_levels_have_their_sizes() {
        let factors = [(0, 100), (2, 150), (50, 1350), (-1, 90), (-5, 50), (-6, 45), (-11, 20), (-12, 19), (-30, 1)];
        for (level, percent) in factors {
            assert_eq!(factor(level), percent, "{level}");
        }
        assert!(LEVELS.zip(LEVELS.skip(1)).all(|(near, far)| factor(near) < factor(far)));
        assert_eq!(sight().per_pixel(), 20.0);
        assert_eq!(Sight { density: 1.5, ..sight() }.per_pixel() * 1.5, 20.0);
    }

    #[test]
    fn zooming_keeps_the_time_under_the_pointer() {
        let sight = sight().at(5000);
        for level in [-20, -5, 3, 50] {
            let zoomed = sight.zoomed(level, 300);
            assert!((zoomed.time(300) - sight.time(300)).abs() <= zoomed.per_pixel() as i32 + 1, "{level}");
        }
        assert_eq!(sight.zoomed(99, 0).level, 50);
        // All of it fits: it starts at the left.
        assert_eq!(Sight { length: 10_000, ..sight }.zoomed(-10, 900).left, 0);
    }

    #[test]
    fn never_past_an_end() {
        assert_eq!(sight().at(-5).left, 0);
        assert_eq!(sight().at(i64::MAX / 2).left, 360_000 - 1000);
        assert_eq!(sight().around(3_600_000).time(500), 3_600_000);
    }

    #[test]
    fn a_line_out_of_sight_comes_to_the_middle() {
        let sight = sight();
        assert_eq!(sight.showing(2000, 4000), sight);
        let shown = sight.showing(100_000, 104_000);
        assert_eq!((shown.x(100_000), shown.x(104_000)), (400, 600));
        // Too long to fit: from its start.
        assert_eq!(sight.showing(100_000, 200_000).x(100_000), 50);
        let inside = sight.at(6000);
        assert_eq!(inside.showing(100_000, 200_000), inside);
        assert_eq!(sight.reaching(21_000).x(21_000), 950);
        assert_eq!(sight.at(500).reaching(8000).x(8000), 50);
    }

    #[test]
    fn the_ruler_says_what_changes() {
        let names =
            |sight: Sight| -> Vec<String> { sight.ruler(40).into_iter().filter_map(|(_, name, _)| name).collect() };
        assert_eq!(names(sight().at(2900))[..3], ["0:58", "59", "1:00"]);
        assert_eq!(names(sight().at(179_990))[..2], ["1:00:00", "01"]);
        let far = names(sight().zoomed(-30, 0));
        assert_eq!(far[..2], ["0:00", "1:00"]);
        assert!(names(sight().zoomed(50, 0))[1].len() <= 4);
        let marks = sight().ruler(40);
        assert_eq!((marks[0].0, marks[1].0, marks[10].2, marks[9].2), (0, 5, true, false));
    }
}
