// Copyright 2026 KaniSub contributors
// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause AND ISC
//
// Ported from Aegisub src/visual_tool*.cpp, src/gl_wrap.cpp and
// src/visual_feature.cpp (commit b8896988).
//
// What the tools draw, and turning it in space:
// Copyright (c) 2011, 2013, Thomas Goyne <plorkyeran@aegisub.org>
//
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
//
// The handles, from visual_feature.cpp:
// Copyright (c) 2007, Rodrigo Braz Monteiro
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

//! Handles and guide lines over the picture, with a pale or dark edge so that they show on any picture. All places are in
//! pixels of the screen, all sizes in points.

use std::{f32::consts::PI, mem};

use kanisub_core::{
    Colour,
    visual::{Curve, Found, Frame, Handle, Kind, Mark, Mode, Outline, Point as Place, Tool, at},
};
use nsh_core::{
    Color,
    canvas::{Composite, FillRule},
    element::text_metrics,
    prelude::*,
};

use super::Visual;
use crate::editor::Editor;

const WHITE: Colour = Colour(0x00FF_FFFF);
const BLACK: Colour = Colour(0);
const DASH: f32 = 6.0;
const DEGREES: f32 = PI / 180.0;

fn paint(colour: Colour, alpha: f32) -> Color {
    let [red, green, blue, _] = colour.0.to_le_bytes();
    Color(u32::from_be_bytes([red, green, blue, (alpha.clamp(0.0, 1.0) * 255.0).round() as u8]))
}

/// What is seen beside `colour` on a picture as light or as dark as it.
fn edge(colour: Colour) -> Colour {
    let [red, green, blue, _] = colour.0.to_le_bytes().map(f32::from);
    if 0.3 * red + 0.59 * green + 0.11 * blue < 140.0 { WHITE } else { BLACK }
}

struct Pen {
    painter: Painter,
    /// Pixels of a point.
    density: f32,
}

impl Pen {
    fn with(&mut self, change: impl FnOnce(Painter) -> Painter) {
        self.painter = change(mem::take(&mut self.painter));
    }

    fn points(&self, place: Place) -> (Points, Points) {
        (px(place.x / self.density), px(place.y / self.density))
    }

    fn path(&mut self, places: &[Place], is_closed: bool) {
        for (index, place) in places.iter().enumerate() {
            let (x, y) = self.points(*place);
            self.with(|p| if index == 0 { p.move_to(x, y) } else { p.line_to(x, y) });
        }
        if is_closed {
            self.with(Painter::close_path);
        }
    }

    /// Strokes what `path` made, with an edge around it.
    fn stroke(&mut self, colour: Colour, alpha: f32, width: f32) {
        self.with(|p| {
            let p = p.stroke_style(paint(edge(colour), alpha * 0.45)).line_width(px(width + 2.0)).stroke();
            p.stroke_style(paint(colour, alpha)).line_width(px(width)).stroke()
        });
    }

    fn line(&mut self, places: &[Place], colour: Colour, alpha: f32, width: f32) {
        self.with(Painter::begin_path);
        self.path(places, false);
        self.stroke(colour, alpha, width);
    }

    fn dashed(&mut self, places: &[Place], colour: Colour, alpha: f32, width: f32) {
        self.with(|p| p.line_dash(&[px(DASH), px(DASH)]));
        self.line(places, colour, alpha, width);
        self.with(|p| p.line_dash(&[]));
    }

    fn fill(&mut self, colour: Colour, alpha: f32, rule: FillRule) {
        self.with(|p| p.fill_style(paint(colour, alpha)).fill_with(rule));
    }

    /// A shape with a filled inside.
    fn shape(&mut self, places: &[Place], inside: (Colour, f32), line: (Colour, f32, f32)) {
        self.with(Painter::begin_path);
        self.path(places, true);
        self.fill(inside.0, inside.1, FillRule::NonZero);
        self.stroke(line.0, line.1, line.2);
    }
}

/// A flat drawing in space, turned as libass turns a line and looked at from
/// as far away.
struct Turned {
    origin: Place,
    /// Of the depth.
    depth: f32,
    turn: [f32; 3],
    /// Before and after the turning.
    inner: Place,
    outer: Place,
    shear: Place,
}

impl Turned {
    fn new(origin: Place, turn: [f32; 3]) -> Self {
        let one = at(1.0, 1.0);
        Turned { origin, depth: 8.0, turn, inner: one, outer: one, shear: Place::default() }
    }

    fn place(&self, [x, y, z]: [f32; 3]) -> Place {
        const AWAY: f32 = 2500.0;
        let (x, y) = (x + self.shear.x * y, self.shear.y * x + y);
        let (x, y) = (x * self.inner.x, y * self.inner.y);
        let [around_x, around_y, around_z] = self.turn.map(|angle| (angle * DEGREES).sin_cos());
        let (sin, cos) = around_z;
        let (x, y) = (x * cos + y * sin, y * cos - x * sin);
        let (sin, cos) = around_x;
        let (y, z) = (y * cos + z * sin, z * cos - y * sin);
        let (sin, cos) = around_y;
        let (x, z) = (x * cos - z * sin, x * sin + z * cos);
        // Never behind the eye.
        let near = AWAY / (z * self.depth + AWAY).max(1.0);
        at(x, y) * near * self.outer + self.origin
    }

    fn flat(&self, place: Place) -> Place {
        self.place([place.x, place.y, 0.0])
    }
}

fn circle(middle: Place, radius: f32) -> Vec<Place> {
    arc(middle, radius, 0.0, 360.0).collect()
}

/// From one angle to another, in degrees.
fn arc(middle: Place, radius: f32, from: f32, to: f32) -> impl Iterator<Item = Place> {
    let count = ((to - from).abs() / 6.0).ceil().max(2.0) as i32;
    (0..=count).map(move |part| {
        let angle = from + (to - from) * part as f32 / count as f32;
        middle + Place::towards(angle * DEGREES) * radius
    })
}

fn around(middle: Place, half: f32) -> [Place; 4] {
    corners(middle - half, middle + half)
}

fn corners(from: Place, to: Place) -> [Place; 4] {
    [from, at(to.x, from.y), to, at(from.x, to.y)]
}

/// What the tool draws, in the colours the user chose.
struct Sketch<'a> {
    pen: Pen,
    tool: &'a Tool,
    found: &'a Found,
    frame: Frame,
    handle: Colour,
    over: Colour,
    line: Colour,
    guide: Colour,
    shade: f32,
}

impl Sketch<'_> {
    /// So many points, in pixels.
    fn px(&self, points: f32) -> f32 {
        points * self.pen.density
    }

    fn handle(&mut self, index: usize, one: &Handle) {
        let colour = match one.is_chosen {
            _ if self.tool.over == Some(index) => self.over,
            true => self.line,
            false => self.handle,
        };
        let (at_, unit) = (one.at, self.px(1.0));
        let by = |x: f32, y: f32| at_ + at(x, y) * unit;
        let (places, arms) = match one.mark {
            Mark::Square => {
                (around(at_, 6.0 * unit).to_vec(), vec![by(0.0, -12.0), by(0.0, 12.0), by(-12.0, 0.0), by(12.0, 0.0)])
            }
            Mark::Circle => {
                (circle(at_, 6.0 * unit), vec![by(0.0, -12.0), by(0.0, 12.0), by(-12.0, 0.0), by(12.0, 0.0)])
            }
            Mark::Triangle => (
                vec![by(-9.0, -6.0), by(9.0, -6.0), by(0.0, 10.0)],
                vec![at_, by(0.0, -16.0), at_, by(-14.0, 8.0), at_, by(14.0, 8.0)],
            ),
            Mark::SmallSquare | Mark::SmallCircle => return,
        };
        self.pen.shape(&places, (colour, 0.45), (self.guide, 1.0, 1.0));
        self.pen.with(Painter::begin_path);
        for arm in arms.chunks(2) {
            self.pen.path(arm, false);
        }
        self.pen.stroke(self.guide, 1.0, 1.0);
    }

    fn handles(&mut self) {
        for (index, one) in self.tool.handles.iter().enumerate() {
            self.handle(index, one);
        }
    }

    fn cross(&mut self, has_shift: bool) {
        let Some(place) = self.tool.pointer else { return };
        let panel = self.frame.panel;
        for ends in [[at(0.0, place.y), at(panel.x, place.y)], [at(place.x, 0.0), at(place.x, panel.y)]] {
            // Sharp: on whole pixels.
            let ends = ends.map(|end| at(end.x.floor() + 0.5, end.y.floor() + 0.5));
            self.pen.line(&ends, WHITE, 1.0, 1.0);
        }
        // With Shift, from the other corner of the picture.
        let from = if has_shift { self.frame.start * 2.0 + self.frame.size - place } else { place };
        let says = self.frame.said(self.frame.to_script(from));
        const FONT: &str = "bold 12px Verdana, Tahoma, sans-serif";
        let size = text_metrics(FONT, &says);
        let (width, height) = (f32::from(size.width) + 8.0, f32::from(size.ascent + size.descent) + 4.0);
        let middle = panel / 2.0;
        // Beside the cross, towards the middle.
        let (x, y) = self.pen.points(place);
        let (x, y) = (f32::from(x), f32::from(y));
        let left = if place.x > middle.x { x - width - 4.0 } else { x + 4.0 };
        let top = if place.y < middle.y { y + 4.0 } else { y - height - 4.0 };
        let ascent = f32::from(size.ascent);
        self.pen.with(|p| {
            let p = p.fill_style(paint(BLACK, 0.7)).fill_rect(px(left), px(top), px(width), px(height));
            p.font(FONT).fill_style(paint(WHITE, 1.0)).fill_text(&says, px(left + 4.0), px(top + 2.0 + ascent))
        });
    }

    fn drag(&mut self) {
        let tool = self.tool;
        for (start, end) in tool.starts() {
            let is_move = end.mark == Mark::Circle;
            let arrow = self.px(if is_move { 10.0 } else { 0.0 });
            let way = end.at - start.at;
            let least = self.px(20.0) + arrow;
            if way.square() < least * least {
                continue;
            }
            let way = way.unit();
            let (from, to) = (start.at + way * self.px(10.0), end.at - way * (self.px(10.0) + arrow));
            if is_move {
                self.pen.line(&[from, to], self.line, 0.8, 2.0);
                let across = at(-way.y, way.x) * self.px(4.0);
                self.pen.shape(&[to + way * arrow, to + across, to - across], (self.line, 0.8), (self.line, 0.8, 1.0));
            } else {
                self.pen.dashed(&[from, to], self.line, 0.5, 2.0);
            }
        }
        self.handles();
    }

    fn turn_z(&mut self) {
        let Found { place, origin, turn, scale, .. } = *self.found;
        let away = place - origin;
        let radius = away.length().max(self.px(50.0));
        let turned = Turned { inner: scale / 100.0, ..Turned::new(origin, [turn[0], turn[1], 0.0]) };
        let show = |places: Vec<Place>| places.into_iter().map(|place| turned.flat(place)).collect::<Vec<_>>();
        let middle = Place::default();
        // The ring, and six marks around it.
        let (outer, inner) = (show(circle(middle, radius + self.px(4.0))), show(circle(middle, radius - self.px(4.0))));
        self.pen.with(Painter::begin_path);
        self.pen.path(&outer, true);
        self.pen.path(&inner, true);
        for mark in 0..6 {
            let from = mark as f32 * 60.0 - 15.0;
            let mut places: Vec<_> = arc(middle, radius + self.px(30.0), from, from + 30.0).collect();
            places.extend(arc(middle, radius + self.px(12.0), from + 30.0, from));
            self.pen.path(&show(places), true);
        }
        self.pen.fill(self.handle, 0.3, FillRule::EvenOdd);
        self.pen.stroke(self.guide, 1.0, 1.0);
        // Where the line is turned to, and under its text.
        let way = Place::towards(turn[2] * DEGREES);
        let mut bars = vec![[way * -radius, way * radius]];
        if away.square() > 0.0 {
            let there = Place::towards(turn[2] * DEGREES - away.angle()) * away.length();
            bars.push([middle, there]);
            bars.push([there - way * self.px(20.0), there + way * self.px(20.0)]);
        }
        for bar in bars {
            self.pen.line(&bar.map(|place| turned.flat(place)), self.line, 1.0, 2.0);
        }
        for end in [way * radius, way * -radius] {
            let places = show(circle(end, self.px(4.0)));
            self.pen.shape(&places, (self.handle, 0.45), (self.guide, 1.0, 1.0));
        }
        if let Some(pointer) = self.tool.pointer.filter(|p| (*p - origin).length() > self.px(10.0)) {
            self.pen.line(&[origin, pointer], self.guide, 1.0, 1.0);
        }
        self.handles();
    }

    fn turn_xy(&mut self) {
        let Found { origin, turn, scale, shear, .. } = *self.found;
        let turned = Turned {
            inner: scale / 100.0,
            outer: self.frame.size / self.frame.script,
            shear,
            ..Turned::new(origin, turn)
        };
        // The plane of the line, fading away from the middle.
        const EACH: f32 = 20.0;
        const SIDE: i32 = 15;
        const PARTS: i32 = 4;
        const SHADES: usize = 6;
        let length = EACH * (SIDE + 1) as f32;
        let mut shades = vec![Vec::new(); SHADES];
        for index in -SIDE..=SIDE {
            for part in -PARTS..PARTS {
                let middle = (part as f32 + 0.5).abs() / PARTS as f32;
                let alpha = (1.0 - index.abs() as f32 * 0.9 / SIDE as f32) * (1.0 - middle);
                let (from, to) = (part as f32 / PARTS as f32 * length, (part + 1) as f32 / PARTS as f32 * length);
                let across = index as f32 * EACH;
                let shade = &mut shades[((alpha * SHADES as f32) as usize).min(SHADES - 1)];
                shade.push([at(across, from), at(across, to)].map(|place| turned.flat(place)));
                shade.push([at(from, across), at(to, across)].map(|place| turned.flat(place)));
            }
        }
        for (shade, pieces) in shades.iter().enumerate() {
            self.pen.with(Painter::begin_path);
            for piece in pieces {
                self.pen.path(piece, false);
            }
            self.pen.stroke(self.guide, (shade as f32 + 0.5) / SHADES as f32, 1.5);
        }
        // The three axes with arrows.
        for axis in 0..3 {
            let place = |along: f32, a: f32, b: f32| {
                let mut place = [0.0; 3];
                (place[axis], place[(axis + 1) % 3], place[(axis + 2) % 3]) = (along, a, b);
                turned.place(place)
            };
            self.pen.line(&[place(0.0, 0.0, 0.0), place(50.0, 0.0, 0.0)], self.line, 1.0, 2.0);
            let foot = [(-3.0, -3.0), (3.0, -3.0), (3.0, 3.0), (-3.0, 3.0)].map(|(a, b)| place(50.0, a, b));
            let top = place(60.0, 0.0, 0.0);
            for side in 0..4 {
                self.pen.shape(&[top, foot[side], foot[(side + 1) % 4]], (self.line, 0.6), (self.line, 1.0, 1.0));
            }
        }
        self.handles();
    }

    fn scale(&mut self) {
        const LENGTH: f32 = 160.0;
        const GUIDE: f32 = 10.0;
        const HALF: f32 = LENGTH / 2.0;
        let Found { place, turn, scale, .. } = *self.found;
        let least = self.px(HALF + GUIDE);
        let most = self.frame.panel - self.px(HALF + GUIDE * 3.0);
        let base = place.max(at(least, least)).min(most);
        let (turned, unit) = (Turned::new(base, turn), self.px(1.0));
        let show = |x: f32, y: f32| turned.flat(at(x, y) * unit);
        for (from, to) in [((HALF, -HALF), (HALF + GUIDE, HALF)), ((-HALF, HALF), (HALF, HALF + GUIDE))] {
            let places = corners(at(from.0, from.1), at(to.0, to.1)).map(|place| show(place.x, place.y));
            self.pen.shape(&places, (self.handle, 0.3), (self.guide, 1.0, 1.0));
        }
        // How long 100 % is.
        for end in [-HALF, HALF] {
            let (from, to) = (HALF + GUIDE, HALF + GUIDE * 1.5);
            self.pen.line(&[show(from, end), show(to, end)], self.guide, 1.0, 2.0);
            self.pen.line(&[show(end, from), show(end, to)], self.guide, 1.0, 2.0);
        }
        let (half, beside) = (scale * LENGTH / 200.0, HALF + GUIDE * 1.5);
        let ends = [[show(beside, -half.y), show(beside, half.y)], [show(-half.x, beside), show(half.x, beside)]];
        for ends in ends {
            self.pen.line(&ends, self.line, 1.0, 2.0);
            for end in ends {
                self.pen.shape(&circle(end, self.px(4.0)), (self.handle, 0.45), (self.guide, 1.0, 1.0));
            }
        }
    }

    /// Dark where the clip hides the subtitles: outside of the path that is
    /// drawn by `path`, or inside of it.
    fn shade(&mut self, path: impl FnOnce(&mut Pen)) {
        let picture = corners(self.frame.start, self.frame.start + self.frame.size);
        self.pen.with(|p| p.save().begin_path());
        if self.found.is_inverse {
            path(&mut self.pen);
            self.pen.fill(BLACK, self.shade, FillRule::NonZero);
        } else {
            self.pen.path(&picture, true);
            self.pen.fill(BLACK, self.shade, FillRule::NonZero);
            self.pen.with(|p| p.begin_path().composite(Composite::DestinationOut));
            path(&mut self.pen);
            self.pen.fill(BLACK, 1.0, FillRule::NonZero);
        }
        self.pen.with(Painter::restore);
    }

    fn clip(&mut self) {
        let (from, to) = self.found.corners;
        let places = corners(from, to);
        self.shade(|pen| pen.path(&places, true));
        self.pen.with(Painter::begin_path);
        self.pen.path(&places, true);
        self.pen.stroke(self.line, 1.0, 2.0);
        self.handles();
    }

    fn vector_clip(&mut self) {
        let (tool, outline) = (self.tool, &self.found.outline);
        if !outline.0.is_empty() {
            self.shade(|pen| trace(pen, outline));
            self.pen.with(Painter::begin_path);
            trace(&mut self.pen, outline);
            self.pen.stroke(self.line, 0.8, 2.0);
        }
        if let (Some(from), Some(to)) = (tool.box_from(), tool.pointer) {
            let mut places = corners(from, to).to_vec();
            places.push(from);
            self.pen.dashed(&places, self.line, 0.8, 1.0);
        }
        let nearest = tool.pointer.filter(|_| tool.over.is_none()).and_then(|pointer| outline.nearest(pointer));
        if let (Mode::Convert | Mode::Insert, Some((index, _, place))) = (tool.mode, nearest) {
            if let Some(curve) = outline.0.get(index) {
                self.pen.with(Painter::begin_path);
                add(&mut self.pen, &Curve::Start(curve.start()));
                add(&mut self.pen, curve);
                self.pen.stroke(self.over, 1.0, 2.0);
            }
            if tool.mode == Mode::Insert {
                self.pen.shape(&circle(place, self.px(4.0)), (self.over, 0.6), (self.line, 0.9, 1.0));
            }
        }
        for curve in &outline.0 {
            if let Curve::Bent(from, a, b, to) = *curve {
                self.pen.dashed(&[from, a], self.line, 0.9, 1.0);
                self.pen.dashed(&[b, to], self.line, 0.9, 1.0);
            }
        }
        for (index, one) in tool.handles.iter().enumerate() {
            let colour = match one.is_chosen {
                _ if tool.over == Some(index) => self.handle,
                true => self.over,
                false => self.line,
            };
            let places = match one.mark {
                Mark::SmallSquare => around(one.at, self.px(3.0)).to_vec(),
                _ => circle(one.at, self.px(3.0)),
            };
            self.pen.shape(&places, (colour, 0.9), (colour, 0.9, 1.0));
        }
        if let (Mode::Line | Mode::Bicubic, Some(pointer), false) = (tool.mode, tool.pointer, tool.is_held()) {
            let start = outline.0.iter().rev().find(|curve| matches!(curve, Curve::Start(_)));
            for end in [start.map(Curve::end), outline.0.last().map(Curve::end)].into_iter().flatten() {
                self.pen.dashed(&[pointer, end], self.line, 0.9, 1.0);
            }
        }
    }
}

fn add(pen: &mut Pen, curve: &Curve) {
    match *curve {
        Curve::Start(place) => {
            let (x, y) = pen.points(place);
            pen.with(|p| p.move_to(x, y));
        }
        Curve::Line(_, to) => {
            let (x, y) = pen.points(to);
            pen.with(|p| p.line_to(x, y));
        }
        Curve::Bent(_, a, b, to) => {
            let [a, b, to] = [a, b, to].map(|place| {
                let (x, y) = pen.points(place);
                Point::new(x, y)
            });
            pen.with(|p| p.bezier_curve_to(a, b, to));
        }
    }
}

/// Each part of an outline is closed, as when it clips.
fn trace(pen: &mut Pen, outline: &Outline) {
    for (index, curve) in outline.0.iter().enumerate() {
        if index > 0 && matches!(curve, Curve::Start(_)) {
            pen.with(Painter::close_path);
        }
        add(pen, curve);
    }
    pen.with(Painter::close_path);
}

/// Everything over the picture. It is drawn again when the tool, what it is
/// at or a colour changes.
pub fn overlay(editor: Editor) -> impl IntoElement {
    let visual = editor.video.visual;
    canvas(move || draw(editor, visual)).absolute().inset_0().pointer_events(PointerEvents::None)
}

fn draw(editor: Editor, visual: Visual) -> Painter {
    let frame = editor.video.frame(editor);
    let colours = visual.colours;
    let (hides, has_shift) = (visual.hides.get(), visual.has_shift.get());
    let is_hands = editor.keyboard.get() == Some(crate::editor::Place::Picture);
    visual.tool.with(|tool| {
        if hides && tool.pointer.is_none() && !tool.is_held() && !is_hands {
            return Painter::new();
        }
        let mut sketch = Sketch {
            pen: Pen { painter: Painter::new(), density: frame.density },
            tool,
            found: &tool.found,
            frame,
            handle: colours.handle.get(),
            over: colours.over.get(),
            line: colours.line.get(),
            guide: colours.guide.get(),
            shade: colours.shade.get() as f32 / 100.0,
        };
        match tool.kind {
            Kind::Standard => sketch.cross(has_shift),
            Kind::Drag => sketch.drag(),
            _ if tool.active.is_none() => {}
            Kind::RotateZ => sketch.turn_z(),
            Kind::RotateXy => sketch.turn_xy(),
            Kind::Scale => sketch.scale(),
            Kind::Clip => sketch.clip(),
            Kind::VectorClip => sketch.vector_clip(),
        }
        sketch.pen.painter
    })
}
