// Copyright 2026 KaniSub contributors
// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//
// Ported from Aegisub src/spline.cpp and src/spline_curve.cpp (commit
// b8896988).
// Copyright (c) 2007, Rodrigo Braz Monteiro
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

//! Bold, italic and the like, switched at the caret or around selected text.

//! The outline of a vector clip, in pixels of the panel.

use super::{
    point::{Frame, Point, at},
    tags::number,
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Curve {
    /// The outline starts again here.
    Start(Point),
    Line(Point, Point),
    /// From, two points it bends towards, to.
    Bent(Point, Point, Point, Point),
}

use Curve::*;

impl Curve {
    pub fn start(&self) -> Point {
        let (Start(start) | Line(start, _) | Bent(start, ..)) = *self;
        start
    }

    pub fn end(&self) -> Point {
        let (Start(end) | Line(_, end) | Bent(.., end)) = *self;
        end
    }

    fn start_mut(&mut self) -> &mut Point {
        let (Start(start) | Line(start, _) | Bent(start, ..)) = self;
        start
    }

    pub fn end_mut(&mut self) -> &mut Point {
        let (Start(end) | Line(_, end) | Bent(.., end)) = self;
        end
    }

    /// Bent as a line that is made one, without a bend yet.
    pub fn bend(from: Point, to: Point) -> Curve {
        Bent(from, from * 0.75 + to * 0.25, from * 0.25 + to * 0.75, to)
    }

    pub fn point(&self, part: f32) -> Point {
        let left = 1.0 - part;
        match *self {
            Start(from) => from,
            Line(from, to) => from * left + to * part,
            Bent(a, b, c, d) => {
                a * left * left * left
                    + b * 3.0 * part * left * left
                    + c * 3.0 * part * part * left
                    + d * part * part * part
            }
        }
    }

    /// How far along it is nearest to `to`.
    fn nearest(&self, to: Point) -> f32 {
        match *self {
            Start(_) => 0.0,
            // Not a number when both ends are one point: nearest at none.
            Line(a, b) => ((to - a).dot(b - a) / (b - a).square()).clamp(0.0, 1.0),
            Bent(..) => {
                let distance = |step: i32| (self.point(step as f32 / 100.0) - to).square();
                (0..=100).min_by(|a, b| distance(*a).total_cmp(&distance(*b))).unwrap_or(0) as f32 / 100.0
            }
        }
    }

    pub fn split(&self, part: f32) -> (Curve, Curve) {
        let between = |a: Point, b: Point| a * (1.0 - part) + b * part;
        match *self {
            Start(from) => (*self, Start(from)),
            Line(a, b) => (Line(a, between(a, b)), Line(between(a, b), b)),
            Bent(a, b, c, d) => {
                let (ab, bc, cd) = (between(a, b), between(b, c), between(c, d));
                let (abc, bcd) = (between(ab, bc), between(bc, cd));
                let middle = between(abc, bcd);
                (Bent(a, ab, abc, middle), Bent(middle, bcd, cd, d))
            }
        }
    }

    /// A line bent to meet the one before it, that comes from `before`, and
    /// the one after it, that goes to `after`, without a corner.
    fn smooth(&mut self, before: Point, after: Point) {
        let Line(a, b) = *self else { return };
        if a == b {
            return;
        }
        let (middle_before, middle, middle_after) = ((before + a) / 2.0, (a + b) / 2.0, (b + after) / 2.0);
        let lengths = [(a - before).length(), (b - a).length(), (after - b).length()];
        let at_start = middle_before + (middle - middle_before) * (lengths[0] / (lengths[0] + lengths[1]));
        let at_end = middle + (middle_after - middle) * (lengths[1] / (lengths[1] + lengths[2]));
        // One after another: the sums round differently.
        let near = |at: Point, end: Point| at + (middle - at) * 1.0 + end - at;
        *self = Bent(a, near(at_start, a), near(at_end, b), b);
    }
}

/// Which point of a curve: 0 starts it, the last ends it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Place {
    pub curve: usize,
    pub point: usize,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Outline(pub Vec<Curve>);

/// A drawing at scale `n` has 2 to the `n - 1` units a pixel.
fn units(scale: i32) -> f32 {
    2_f32.powi((scale - 1).clamp(0, 30))
}

impl Outline {
    pub fn read(drawing: &str, scale: i32, frame: &Frame) -> Self {
        let mut curves: Vec<Curve> = Vec::new();
        let (mut command, mut numbers) = ('m', Vec::new());
        let mut from = Point::default();
        let place = |numbers: &[f32]| frame.to_panel(at(numbers[0], numbers[1]) / units(scale));
        for word in drawing.split(' ') {
            if word.starts_with(|c: char| c.is_ascii_digit() || matches!(c, '-' | '+' | '.')) {
                numbers.push(number(word) as f32);
            } else {
                let mut letters = word.chars();
                if let (Some(letter), None) = (letters.next(), letters.next()) {
                    command = letter;
                    numbers.clear();
                }
                continue;
            }
            let next = match (command, &numbers[..]) {
                ('m', to @ [_, _]) => Start(place(to)),
                ('l', to @ [_, _]) => Line(from, place(to)),
                ('b', [bends @ .., _, _]) if bends.len() == 4 => {
                    Bent(from, place(&numbers[..2]), place(&numbers[2..4]), place(&numbers[4..]))
                }
                _ => continue,
            };
            if curves.is_empty() && command != 'm' {
                curves.push(Start(from));
            }
            from = next.end();
            curves.push(next);
            numbers.clear();
        }
        Outline(curves)
    }

    pub fn written(&self, scale: i32, frame: &Frame) -> String {
        let (mut text, mut before) = (String::new(), ' ');
        let mut say = |command: char, points: &[Point]| {
            if before != command {
                text.push(command);
                text.push(' ');
                before = command;
            }
            for point in points {
                text.push_str(&(frame.to_script(*point) * units(scale)).written().replace(',', " "));
                text.push(' ');
            }
        };
        for curve in &self.0 {
            match *curve {
                Start(at) => say('m', &[at]),
                Line(_, to) => say('l', &[to]),
                Bent(_, a, b, to) => say('b', &[a, b, to]),
            }
        }
        text.truncate(text.trim_end().len());
        text
    }

    /// Moves one point, and with it the ends that touch it.
    pub fn move_point(&mut self, place: Place, to: Point) {
        let Some(curve) = self.0.get_mut(place.curve) else { return };
        let is_end = match (curve, place.point) {
            (Bent(_, bend, ..), 1) | (Bent(_, _, bend, _), 2) => {
                *bend = to;
                false
            }
            (curve, _) => {
                *curve.end_mut() = to;
                true
            }
        };
        if is_end && let Some(next @ (Line(..) | Bent(..))) = self.0.get_mut(place.curve + 1) {
            *next.start_mut() = to;
        }
    }

    /// Takes a point away. A bend taken away leaves a line.
    pub fn remove(&mut self, place: Place) {
        let Some(curve) = self.0.get(place.curve).copied() else { return };
        if let (Bent(from, _, _, to), 1 | 2) = (curve, place.point) {
            self.0[place.curve] = Line(from, to);
            return;
        }
        match (curve, self.0.get_mut(place.curve + 1)) {
            // The outline starts at the next point instead.
            (Start(_), Some(next)) => *next = Start(next.end()),
            (_, Some(next @ (Line(..) | Bent(..)))) => *next.start_mut() = curve.start(),
            _ => {}
        }
        self.0.remove(place.curve);
    }

    /// The curve nearest to a point, how far along, and where that is. The
    /// one after the last is the line that closes the outline.
    pub fn nearest(&self, to: Point) -> Option<(usize, f32, Point)> {
        let closing = Line(self.0.last()?.end(), self.0.first()?.start());
        let mut best = None;
        let mut least = f32::INFINITY;
        for (index, curve) in self.0.iter().chain([&closing]).enumerate() {
            let part = curve.nearest(to);
            let place = curve.point(part);
            let distance = (place - to).square();
            if distance < least {
                (least, best) = (distance, Some((index, part, place)));
            }
        }
        best
    }

    /// A line becomes a curve, and a curve a line.
    pub fn convert(&mut self, index: usize) {
        if let Some(curve) = self.0.get_mut(index) {
            *curve = match *curve {
                Line(from, to) => Curve::bend(from, to),
                Bent(from, _, _, to) => Line(from, to),
                Start(_) => *curve,
            };
        }
    }

    /// A new point on a curve, so far along it.
    pub fn insert(&mut self, index: usize, part: f32) {
        if let Some(curve) = self.0.get(index) {
            let (first, second) = curve.split(part);
            self.0.splice(index..=index, [first, second]);
        } else if let (Some(first), Some(last)) = (self.0.first(), self.0.last()) {
            let closing = Line(last.end(), first.start());
            self.0.push(Line(last.end(), closing.point(part)));
        }
    }

    pub fn smooth(&mut self) {
        let count = self.0.len();
        if count < 3 {
            return;
        }
        for index in 0..count {
            let before = self.0[(index + count - 1) % count].start();
            let after = self.0[(index + 1) % count].end();
            self.0[index].smooth(before, after);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn same() -> Frame {
        let size = at(1280.0, 720.0);
        Frame { start: at(10.0, 20.0), size, script: size, panel: size, density: 1.0 }
    }

    fn read(drawing: &str) -> Outline {
        Outline::read(drawing, 1, &same())
    }

    fn written(outline: &Outline) -> String {
        outline.written(1, &same())
    }

    #[test]
    fn a_drawing_is_the_same_there_and_back() {
        for drawing in ["m 1 2 l 3 4 5 6 b 1 1 2 2 3.5 3.25 m 7 8 l 9 9", ""] {
            assert_eq!(written(&read(drawing)), drawing);
        }
        // A drawing that starts without a place, words nobody knows, and more
        // spaces than one.
        assert_eq!(written(&read("l 3 4")), "m -10 -20 l 3 4");
        assert_eq!(written(&read("m  1 2 zz l 3 4 5")), "m 1 2 l 3 4");
        let frame = same();
        let quarter = Outline::read("m 4 8 l 12 16", 3, &frame);
        assert_eq!(quarter.0[0], Start(at(11.0, 22.0)));
        assert_eq!(quarter.written(3, &frame), "m 4 8 l 12 16");
    }

    #[test]
    fn points_that_touch_move_together() {
        let mut outline = read("m 0 0 l 10 0 b 11 1 12 2 13 3 l 20 20 m 30 30");
        let there = |x: f32, y: f32| at(x + 10.0, y + 20.0);
        outline.move_point(Place { curve: 1, point: 1 }, there(10.0, 5.0));
        assert_eq!(outline.0[2].start(), there(10.0, 5.0));
        outline.move_point(Place { curve: 2, point: 2 }, there(14.0, 2.0));
        outline.move_point(Place { curve: 2, point: 3 }, there(13.0, 9.0));
        outline.move_point(Place { curve: 3, point: 1 }, there(21.0, 21.0));
        outline.move_point(Place { curve: 0, point: 0 }, there(1.0, 1.0));
        assert_eq!(outline.0[1].start(), there(1.0, 1.0));
        assert_eq!(written(&outline), "m 1 1 l 10 5 b 11 1 14 2 13 9 l 21 21 m 30 30");
    }

    #[test]
    fn points_can_be_taken_away() {
        let without = |curve, point| {
            let mut outline = read("m 0 0 l 10 0 b 11 1 12 2 13 3 m 30 30 l 40 40");
            outline.remove(Place { curve, point });
            written(&outline)
        };
        assert_eq!(without(0, 0), "m 10 0 b 11 1 12 2 13 3 m 30 30 l 40 40");
        assert_eq!(without(1, 1), "m 0 0 b 11 1 12 2 13 3 m 30 30 l 40 40");
        assert_eq!(without(2, 1), "m 0 0 l 10 0 13 3 m 30 30 l 40 40");
        // The next outline stays where it is.
        assert_eq!(without(2, 3), "m 0 0 l 10 0 m 30 30 l 40 40");
        assert_eq!(without(4, 1), "m 0 0 l 10 0 b 11 1 12 2 13 3 m 30 30");
    }

    #[test]
    fn the_nearest_curve_is_split_or_converted() {
        let mut outline = read("m 0 0 l 100 0 100 100");
        let near = |outline: &Outline, x: f32, y: f32| outline.nearest(at(x + 10.0, y + 20.0)).unwrap();
        let (index, part, place) = near(&outline, 25.0, -5.0);
        assert_eq!((index, part, place), (1, 0.25, at(35.0, 20.0)));
        outline.insert(index, part);
        assert_eq!(written(&outline), "m 0 0 l 25 0 100 0 100 100");
        // The line back to the start is not there yet.
        let (index, part, _) = near(&outline, 40.0, 60.0);
        assert_eq!(index, 4);
        outline.insert(index, part);
        assert_eq!(written(&outline), "m 0 0 l 25 0 100 0 100 100 50 50");
        outline.convert(1);
        assert_eq!(written(&outline), "m 0 0 b 6.25 0 18.75 0 25 0 l 100 0 100 100 50 50");
        outline.insert(1, 0.5);
        assert_eq!(outline.0.len(), 6);
        outline.convert(1);
        assert!(written(&outline).starts_with("m 0 0 l 12.5 0 b "));
        assert_eq!(Outline::default().nearest(at(0.0, 0.0)), None);
    }

    #[test]
    fn smooth_lines_have_no_corners() {
        let mut outline = read("m 0 0 l 100 0 100 100 0 100");
        outline.smooth();
        let [Bent(..), Bent(a, _, before, b), Bent(_, after, ..)] = outline.0[1..] else { panic!("{outline:?}") };
        assert_eq!((a, b), (at(110.0, 20.0), at(110.0, 120.0)));
        let turn = (b - before).angle() - (after - b).angle();
        assert!(turn.abs() < 0.001, "{turn}");
    }
}
