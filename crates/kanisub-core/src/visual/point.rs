// Copyright 2026 KaniSub contributors
// SPDX-License-Identifier: Apache-2.0 AND ISC
//
// Ported from Aegisub src/vector2d.cpp and src/visual_tool.cpp (commit
// b8896988).
// Copyright (c) 2011, 2013, Thomas Goyne <plorkyeran@aegisub.org>
// Permission to use, copy, modify, and distribute this software for any
// purpose with or without fee is hereby granted, provided that the above
// copyright notice and this permission notice appear in all copies.
//
// THE SOFTWARE IS PROVIDED "AS IS" AND THE AUTHOR DISCLAIMS ALL WARRANTIES
// WITH REGARD TO THIS SOFTWARE INCLUDING ALL IMPLIED WARRANTIES OF
// MERCHANTABILITY AND FITNESS. IN NO EVENT SHALL THE AUTHOR BE LIABLE FOR
// ANY SPECIAL, DIRECT, INDIRECT, OR CONSEQUENTIAL DAMAGES OR ANY DAMAGES
// WHATSOEVER RESULTING FROM LOSS OF USE, DATA OR PROFITS, WHETHER IN AN
// ACTION OF CONTRACT, NEGLIGENCE OR OTHER TORTIOUS ACTION, ARISING OUT OF
// OR IN CONNECTION WITH THE USE OR PERFORMANCE OF THIS SOFTWARE.

//! Points on the video panel and in the script, and how they are written.
//!
//! All of it is in `f32`, so that a drag writes the same second decimal as it
//! does in Aegisub: with more digits some numbers would round to another one.

use std::ops::{Add, Div, Mul, Sub};

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

pub const fn at(x: f32, y: f32) -> Point {
    Point { x, y }
}

macro_rules! operators {
    ($($name:ident $method:ident $sign:tt;)*) => {$(
        impl $name for Point {
            type Output = Point;

            fn $method(self, other: Point) -> Point {
                at(self.x $sign other.x, self.y $sign other.y)
            }
        }

        impl $name<f32> for Point {
            type Output = Point;

            fn $method(self, by: f32) -> Point {
                at(self.x $sign by, self.y $sign by)
            }
        }
    )*};
}

operators! {
    Add add +;
    Sub sub -;
    Mul mul *;
    Div div /;
}

impl Point {
    pub fn dot(self, other: Point) -> f32 {
        self.x * other.x + self.y * other.y
    }

    pub fn square(self) -> f32 {
        self.dot(self)
    }

    pub fn length(self) -> f32 {
        self.square().sqrt()
    }

    /// In radians, clockwise from the right: `y` grows downwards.
    pub fn angle(self) -> f32 {
        self.y.atan2(self.x)
    }

    /// One long, towards an angle that turns the other way.
    pub fn towards(angle: f32) -> Point {
        at((-angle).cos(), (-angle).sin())
    }

    pub fn unit(self) -> Point {
        let length = self.length();
        if length == 0.0 { Point::default() } else { self / length }
    }

    /// Only the axis it goes further along.
    pub fn along_an_axis(self) -> Point {
        if self.x.abs() < self.y.abs() { at(0.0, self.y) } else { at(self.x, 0.0) }
    }

    pub fn min(self, other: Point) -> Point {
        at(self.x.min(other.x), self.y.min(other.y))
    }

    pub fn max(self, other: Point) -> Point {
        at(self.x.max(other.x), self.y.max(other.y))
    }

    pub fn rounded_to(self, step: f32) -> Point {
        at(rounded_to(self.x, step), rounded_to(self.y, step))
    }

    /// With up to two decimals, as a place is written into a tag.
    pub fn written(self) -> String {
        format!("{},{}", decimals(self.x, 2), decimals(self.y, 2))
    }
}

pub fn rounded_to(value: f32, step: f32) -> f32 {
    (value / step + 0.5).floor() * step
}

/// Up to so many decimals; none that says nothing.
pub fn decimals(value: f32, most: usize) -> String {
    let text = format!("{value:.most$}");
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}

/// Four digits in all, as C's `%.4g`. What is too small for four decimals is
/// zero, where C would write an exponent.
pub fn four_digits(value: f32) -> String {
    let whole = |value: f32| (value.abs().max(1.0).log10().floor()) as usize;
    let digits = |whole: usize| decimals(value, 3_usize.saturating_sub(whole));
    let text = digits(whole(value));
    // Below one, zeros before the first digit do not count.
    if value != 0.0 && value.abs() < 1.0 {
        let zeros = (-value.abs().log10()).ceil() as usize;
        return if zeros > 4 { "0".to_owned() } else { decimals(value, 3 + zeros) };
    }
    // 999.96 has a digit more once it is rounded.
    match text.parse::<f32>() {
        Ok(rounded) if whole(rounded) > whole(value) => digits(whole(rounded)),
        _ => text,
    }
}

/// Where the picture lies in the panel, in pixels of the screen, and how large
/// it is for the script. The one place that turns points of one into the
/// other.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frame {
    pub start: Point,
    pub size: Point,
    pub script: Point,
    /// Of the whole panel.
    pub panel: Point,
    /// How many pixels a point of the interface has.
    pub density: f32,
}

impl Default for Frame {
    fn default() -> Self {
        let one = at(1.0, 1.0);
        Frame { start: Point::default(), size: one, script: one, panel: one, density: 1.0 }
    }
}

impl Frame {
    pub fn to_script(&self, panel: Point) -> Point {
        (panel - self.start) * self.script / self.size
    }

    pub fn to_panel(&self, script: Point) -> Point {
        script * self.size / self.script + self.start
    }

    /// The nearest point that is on the picture.
    pub fn inside(&self, panel: Point) -> Point {
        self.start.max((self.start + self.size).min(panel))
    }

    /// A place in the words of the Standard tool: a picture that shows larger
    /// than the script is can be pointed at more exactly.
    pub fn said(&self, script: Point) -> String {
        if self.size.x > self.script.x {
            format!("{},{}", decimals(script.x, 3), decimals(script.y, 3))
        } else {
            format!("{},{}", script.x as i32, script.y as i32)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_as_short_as_they_can_be() {
        assert_eq!(
            [10.0, 10.5, 10.256, -0.5, 100.0, 0.004].map(|v| decimals(v, 2)),
            ["10", "10.5", "10.26", "-0.5", "100", "0"]
        );
        assert_eq!(at(640.0, 333.333_34).written(), "640,333.33");
        let four = [0.0, 30.0, 359.96, 359.99, 12.3456, 1.23456, 99.996, 0.5, 0.012_345_6, 0.000_03];
        assert_eq!(four.map(four_digits), ["0", "30", "360", "360", "12.35", "1.235", "100", "0.5", "0.01235", "0"]);
    }

    #[test]
    fn a_point_is_the_same_there_and_back() {
        // A script of 640 × 360 for a wide picture, zoomed and moved.
        let frame = Frame {
            start: at(-40.0, 25.0),
            size: at(1280.0, 720.0),
            script: at(640.0, 480.0),
            panel: at(800.0, 700.0),
            density: 1.25,
        };
        assert_eq!(frame.to_script(at(600.0, 385.0)), at(320.0, 240.0));
        assert_eq!(frame.to_panel(at(320.0, 240.0)), at(600.0, 385.0));
        assert_eq!(frame.inside(at(-500.0, 9999.0)), at(-40.0, 745.0));
        assert_eq!(frame.said(at(12.3456, 7.0)), "12.346,7");
        assert_eq!(Frame { size: at(640.0, 480.0), ..frame }.said(at(12.9, -0.9)), "12,0");
    }

    #[test]
    fn directions_turn_against_the_clock() {
        let up = Point::towards(std::f32::consts::FRAC_PI_2);
        assert!((up - at(0.0, -1.0)).length() < 0.0001);
        assert_eq!(at(3.0, -4.0).along_an_axis(), at(0.0, -4.0));
        assert_eq!(at(-4.0, 4.0).along_an_axis(), at(-4.0, 0.0));
        assert_eq!(at(0.0, 0.0).unit(), at(0.0, 0.0));
        assert_eq!(at(37.0, -13.0).rounded_to(25.0), at(25.0, -25.0));
    }
}
