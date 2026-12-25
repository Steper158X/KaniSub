// Copyright 2026 KaniSub contributors
// SPDX-License-Identifier: Apache-2.0 AND ISC
//
// Ported from Aegisub src/visual_tool*.cpp (commit b8896988).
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

//! The tools themselves: a press, a drag and a release on the picture, or a
//! key, and what becomes of the lines.
//!
//! A tool never changes the script. While a button is held it says what the
//! lines would be, worked out from the script as it was; whoever asks shows
//! that, and keeps it once the button is released.

use std::{collections::BTreeMap, ops::Range, sync::Arc};

use super::{
    outline::{Curve, Outline, Place},
    point::{Frame, Point, at, four_digits, rounded_to},
    tags::{Clip, Tags, set},
};
use crate::{
    Document, Line, Selection, Style,
    timecodes::{Framerate, Rounding},
};

const DEGREES: f32 = 180.0 / std::f32::consts::PI;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Standard,
    Drag,
    RotateZ,
    RotateXy,
    Scale,
    Clip,
    VectorClip,
}

/// What the vector clip does with a press.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Drag,
    Line,
    Bicubic,
    Convert,
    Insert,
    Remove,
    Freehand,
    Smooth,
}

/// The keys held with the pointer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Held {
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
}

/// What the tools work on.
#[derive(Clone, Copy)]
pub struct Scene<'a> {
    pub document: &'a Document,
    pub selection: &'a Selection,
    pub rate: &'a Framerate,
    /// The one that is shown.
    pub number: i32,
    pub frame: Frame,
}

impl Scene<'_> {
    fn is_shown(&self, row: usize) -> bool {
        let (Some(span), Some(line)) = (self.document.span(row), self.document.line(row)) else { return false };
        !line.comment
            && self.rate.frame_at(span.start, Rounding::Start) <= self.number
            && self.rate.frame_at(span.end, Rounding::End) >= self.number
    }

    /// The active line, if it is on the picture.
    pub fn active(&self) -> Option<usize> {
        Some(self.selection.active()).filter(|row| self.is_shown(*row))
    }

    fn shown(&self) -> Vec<usize> {
        // A line can end a frame after its time, and start one before.
        let near = |by: i32| self.rate.time_at(self.number + by, Rounding::Exact);
        let mut rows = self.document.rows_within(near(-1), near(2));
        rows.retain(|row| self.is_shown(*row));
        rows
    }

    fn chosen(&self) -> impl Iterator<Item = usize> {
        self.selection.ranges().iter().cloned().flat_map(Range::into_iter)
    }

    fn text(&self, row: usize) -> &str {
        self.document.line(row).map_or("", |line| &*line.text)
    }
}

/// All of a line that says where it is and how it is turned.
fn said(line: &Line, style: Option<&Style>, text: &str) -> String {
    format!("{:?} {style:?} {text}", line.margins)
}

/// The styles of a script, by the names lines have for them.
struct Styles(Vec<Style>);

impl Styles {
    fn of(document: &Document) -> Self {
        Styles(document.styles())
    }

    fn get(&self, name: &str) -> Option<&Style> {
        self.0.iter().find(|style| style.name.eq_ignore_ascii_case(name))
    }
}

/// How a handle looks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    Square,
    Circle,
    Triangle,
    SmallSquare,
    SmallCircle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Part {
    /// Where a line is, or starts to move from.
    Position,
    End,
    Origin,
    /// Of a rectangle: the left ones and the upper ones are even.
    Corner(usize),
    Point(Place),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Handle {
    /// On the panel.
    pub at: Point,
    pub mark: Mark,
    pub is_chosen: bool,
    pub row: usize,
    part: Part,
    /// When the line is there, after its start.
    time: i32,
    /// Both as they were when the button was pressed.
    from: Point,
    time_before: i32,
}

impl Handle {
    fn new(at: Point, row: usize, part: Part) -> Self {
        let mark = match part {
            Part::Position | Part::Corner(_) => Mark::Square,
            Part::End => Mark::Circle,
            Part::Origin => Mark::Triangle,
            Part::Point(_) => Mark::SmallCircle,
        };
        Handle { at, mark, is_chosen: false, row, part, time: 0, from: at, time_before: 0 }
    }

    fn layer(&self) -> i32 {
        match self.part {
            Part::End => 1,
            Part::Origin => -1,
            _ => 0,
        }
    }

    /// Whether a press there is on it.
    fn is_under(&self, place: Point, density: f32) -> bool {
        let by = (place - self.at) / density;
        match self.mark {
            Mark::Square => by.x.abs() < 6.0 && by.y.abs() < 6.0,
            Mark::Circle => by.square() < 36.0,
            // Where it is drawn. Aegisub takes presses some points above that.
            Mark::Triangle => (-6.0..10.0).contains(&by.y) && 16.0 * by.x.abs() < 9.0 * (10.0 - by.y),
            // Three around is what Aegisub gives them, which is hard to hit.
            Mark::SmallSquare | Mark::SmallCircle => by.square() < 25.0,
        }
    }

    /// Two are the same when they are of the same part of the same line.
    fn is(&self, other: &Handle) -> bool {
        self.row == other.row && self.part == other.part
    }
}

/// What a tool found out about the active line. All places are on the panel.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Found {
    pub place: Point,
    pub origin: Point,
    /// Around x, y and z, in degrees.
    pub turn: [f32; 3],
    pub shear: Point,
    /// In percent.
    pub scale: Point,
    /// Two corners of the rectangle that shows, in any order.
    pub corners: (Point, Point),
    pub is_inverse: bool,
    pub outline: Outline,
    drawing_scale: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Grab {
    None,
    Handles,
    /// The picture itself.
    Picture,
}

/// What becomes of the script by a step.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Change {
    /// Lines with their new texts. While a button is held each step says all
    /// of them again.
    pub texts: Vec<(usize, Arc<str>)>,
    pub selection: Option<Selection>,
    /// The texts are to be kept, as one step.
    pub is_done: bool,
}

/// A key instead of the pointer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Step {
    /// Right and down, by so many pixels of the script, degrees or percent.
    By(f32, f32),
    /// The next handle, or the one before.
    Next,
    Previous,
    /// What a press would do: put the line there, or a point.
    Do,
    /// Take the chosen points away.
    Remove,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Tool {
    pub kind: Kind,
    pub mode: Mode,
    pub handles: Vec<Handle>,
    /// The active line, if it is on the picture.
    pub active: Option<usize>,
    pub found: Found,
    /// Where the pointer is on the panel, while it is there.
    pub pointer: Option<Point>,
    /// The handle under it.
    pub over: Option<usize>,
    frame: Frame,
    grab: Grab,
    /// Where the button was pressed.
    from: Point,
    /// What was found then.
    before: Found,
    /// The angle of the line and the pointer together then.
    first_angle: f32,
    was_chosen_now: bool,
    /// The lines as they are while the button is held.
    texts: Vec<(usize, Arc<str>)>,
    /// The lines that were selected, for the handles that follow them.
    selected: Vec<usize>,
    /// What was read or written last. What is found stays as exact as it was
    /// drawn while the line still says that.
    written: Option<(usize, String, Frame)>,
    has_moved: bool,
}

impl Tool {
    pub fn new(kind: Kind) -> Self {
        Tool {
            kind,
            mode: Mode::Drag,
            handles: Vec::new(),
            active: None,
            found: Found::default(),
            pointer: None,
            over: None,
            frame: Frame::default(),
            grab: Grab::None,
            from: Point::default(),
            before: Found::default(),
            first_angle: 0.0,
            was_chosen_now: false,
            texts: Vec::new(),
            selected: Vec::new(),
            written: None,
            has_moved: false,
        }
    }

    pub fn is_held(&self) -> bool {
        self.grab != Grab::None
    }

    /// Whether the button is held on the picture, and where it was pressed.
    pub fn box_from(&self) -> Option<Point> {
        let is_box = self.kind == Kind::VectorClip && self.mode == Mode::Drag && self.grab == Grab::Picture;
        is_box.then_some(self.from)
    }

    /// Each line that moves or turns around a point: where it is, and that
    /// other handle.
    pub fn starts(&self) -> impl Iterator<Item = (&Handle, &Handle)> {
        self.handles.iter().filter(|handle| matches!(handle.part, Part::End | Part::Origin)).filter_map(|end| {
            let start = self.handles.iter().find(|start| start.row == end.row && start.part == Part::Position)?;
            Some((start, end))
        })
    }

    // --- Reading ---

    /// Reads the lines again, after the script, the selection, the picture or
    /// its place changed. A drag goes on as it was.
    pub fn refresh(&mut self, scene: &Scene) {
        if self.is_held() {
            return;
        }
        self.frame = scene.frame;
        self.active = scene.active();
        self.texts.clear();
        match self.kind {
            Kind::Standard => {}
            Kind::Drag => self.find_places(scene),
            Kind::VectorClip => self.find_outline(scene),
            _ => self.find_line(scene),
        }
        self.over = self.pointer.and_then(|pointer| self.handle_at(pointer));
    }

    fn find_places(&mut self, scene: &Scene) {
        let styles = Styles::of(scene.document);
        let mut handles = Vec::new();
        for row in scene.shown() {
            let Some(line) = scene.document.line(row) else { continue };
            let tags = Tags::of(&line.text);
            let place = tags.position(line, styles.get(&line.style), scene.frame.script);
            let mut start = Handle::new(scene.frame.to_panel(place), row, Part::Position);
            let mut end = None;
            // Aegisub starts a move at its first place even where a `\pos`
            // says otherwise, and writes that.
            if let Some(moves) = tags.movement() {
                start.time = moves.times.0;
                end =
                    Some(Handle { time: moves.times.1, ..Handle::new(scene.frame.to_panel(moves.to), row, Part::End) });
            }
            let origin = tags.origin().map(|origin| Handle::new(scene.frame.to_panel(origin), row, Part::Origin));
            handles.push(start);
            handles.extend(end);
            handles.extend(origin);
        }
        let selected: Vec<usize> = scene.chosen().collect();
        for handle in &mut handles {
            let was = self.handles.iter().any(|old| old.is_chosen && old.is(handle));
            handle.is_chosen = was && selected.binary_search(&handle.row).is_ok();
        }
        for index in 0..handles.len() {
            let Handle { row, part, .. } = handles[index];
            let is_new = selected.binary_search(&row).is_ok() && self.selected.binary_search(&row).is_err();
            if is_new && part == Part::Position && !handles.iter().any(|other| other.row == row && other.is_chosen) {
                handles[index].is_chosen = true;
            }
        }
        (self.handles, self.selected) = (handles, selected);
    }

    fn find_line(&mut self, scene: &Scene) {
        let Some((row, line)) = self.active.and_then(|row| Some((row, scene.document.line(row)?))) else {
            self.handles.clear();
            self.written = None;
            return;
        };
        let styles = Styles::of(scene.document);
        let style = styles.get(&line.style);
        let now = (row, said(line, style, &line.text), scene.frame);
        if self.written.as_ref() == Some(&now) {
            return;
        }
        self.written = Some(now);
        let was_chosen: Vec<Handle> = self.handles.drain(..).filter(|handle| handle.is_chosen).collect();
        let (tags, frame) = (Tags::of(&line.text), scene.frame);
        let place = frame.to_panel(tags.position(line, style, frame.script));
        let origin = tags.origin().map_or(place, |origin| frame.to_panel(origin));
        let (clip, is_inverse) = tags.clip();
        let corners = match clip {
            Clip::Rectangle(from, to) => (from, to),
            _ => (Point::default(), frame.script - 1.0),
        };
        self.found = Found {
            place,
            origin,
            turn: tags.rotation(style),
            shear: tags.shear(),
            scale: tags.scale(style),
            corners: (frame.to_panel(corners.0), frame.to_panel(corners.1)),
            is_inverse,
            ..Found::default()
        };
        match self.kind {
            Kind::RotateZ | Kind::RotateXy => self.handles.push(Handle::new(origin, row, Part::Origin)),
            Kind::Clip => {
                self.handles.extend((0..4).map(|corner| Handle::new(place, row, Part::Corner(corner))));
                self.put_corners();
            }
            _ => {}
        }
        for handle in &mut self.handles {
            handle.is_chosen = was_chosen.iter().any(|old| old.is(handle));
        }
    }

    /// The handles of the rectangle where its corners are.
    fn put_corners(&mut self) {
        let (from, to) = self.found.corners;
        for handle in &mut self.handles {
            if let Part::Corner(corner) = handle.part {
                handle.at = at(if corner % 2 == 0 { from.x } else { to.x }, if corner < 2 { from.y } else { to.y });
            }
        }
    }

    fn find_outline(&mut self, scene: &Scene) {
        let Some(row) = self.active else {
            self.found = Found::default();
            self.handles.clear();
            self.written = None;
            return;
        };
        let text = scene.text(row);
        if self.written.as_ref().is_some_and(|(at, old, frame)| (*at, &**old, *frame) == (row, text, scene.frame)) {
            return;
        }
        let was_for = self.written.replace((row, text.to_owned(), scene.frame)).map(|written| written.0);
        let (clip, is_inverse) = Tags::of(text).clip();
        let (scale, drawing) = match clip {
            Clip::None => (1, String::new()),
            Clip::Drawing(scale, drawing) => (scale, drawing),
            Clip::Rectangle(a, b) => {
                let [a, b, c, d] = [a, at(b.x, a.y), b, at(a.x, b.y)].map(|p| format!("{:.2} {:.2}", p.x, p.y));
                (1, format!("m {a} l {b} {c} {d}"))
            }
        };
        let outline = Outline::read(&drawing, scale, &scene.frame);
        self.found = Found { outline, is_inverse, drawing_scale: scale, ..Found::default() };
        if was_for != Some(row) {
            self.handles.clear();
        }
        self.make_points(row);
    }

    /// A handle for each point of the outline. Those that were chosen stay so
    /// while there are as many.
    fn make_points(&mut self, row: usize) {
        let mut handles = Vec::new();
        for (curve, one) in self.found.outline.0.iter().enumerate() {
            let mut add = |at, point, mark| {
                handles.push(Handle { mark, ..Handle::new(at, row, Part::Point(Place { curve, point })) });
            };
            match *one {
                Curve::Start(at) => add(at, 0, Mark::SmallCircle),
                Curve::Line(_, at) => add(at, 1, Mark::SmallCircle),
                Curve::Bent(_, a, b, at) => {
                    add(a, 1, Mark::SmallSquare);
                    add(b, 2, Mark::SmallSquare);
                    add(at, 3, Mark::SmallCircle);
                }
            }
        }
        if handles.len() == self.handles.len() {
            for (new, old) in handles.iter_mut().zip(&self.handles) {
                (new.is_chosen, new.from) = (old.is_chosen, old.from);
            }
        }
        self.handles = handles;
        self.over = None;
    }

    fn handle_at(&self, place: Point) -> Option<usize> {
        let density = self.frame.density;
        let distance = |index: usize| (self.handles[index].at - place).square();
        let under = (0..self.handles.len()).filter(|index| self.handles[*index].is_under(place, density));
        under.max_by(|a, b| {
            let layers = self.handles[*a].layer().cmp(&self.handles[*b].layer());
            // Of small ones that touch, the nearer.
            let is_small = matches!(self.handles[*a].part, Part::Point(_));
            layers.then_with(|| if is_small { distance(*b).total_cmp(&distance(*a)) } else { a.cmp(b) })
        })
    }

    // --- The pointer ---

    /// The button goes down, `again` if it did so there just before.
    pub fn press(&mut self, scene: &Scene, place: Point, held: Held, again: bool) -> Change {
        self.pointer = Some(place);
        self.over = self.handle_at(place);
        if again && matches!(self.kind, Kind::Standard | Kind::Drag) {
            return self.place_there(scene, place);
        }
        (self.from, self.before, self.was_chosen_now) = (place, self.found.clone(), false);
        self.has_moved = false;
        for handle in &mut self.handles {
            (handle.from, handle.time_before) = (handle.at, handle.time);
        }
        if let Some(index) = self.over { self.take_handle(scene, index, held) } else { self.take_picture(scene, held) }
    }

    fn take_handle(&mut self, scene: &Scene, index: usize, held: Held) -> Change {
        let mut selection = scene.selection.clone();
        if !self.handles[index].is_chosen {
            self.was_chosen_now = true;
            selection = self.choose(scene, index, !held.ctrl);
        }
        let Handle { row, part, .. } = self.handles[index];
        if self.kind == Kind::Drag {
            selection.activate(row);
        }
        let mut change =
            Change { selection: Some(selection).filter(|new| new != scene.selection), ..Change::default() };
        if let (Kind::VectorClip, Mode::Remove, Part::Point(place)) = (self.kind, self.mode, part) {
            self.found.outline.remove(place);
            self.make_points(row);
            change.texts = self.outline_texts(scene);
            change.is_done = true;
            return change;
        }
        self.take_time(scene, index);
        self.grab = Grab::Handles;
        change
    }

    /// The line is at this handle at the time that is shown; the others that
    /// are chosen move in time as much.
    fn take_time(&mut self, scene: &Scene, index: usize) {
        let Handle { row, part, time, .. } = self.handles[index];
        if self.kind == Kind::Drag && part != Part::Origin {
            let start = scene.document.span(row).map_or(0, |span| span.start);
            let by = scene.rate.time_at(scene.number, Rounding::Exact) - start - time;
            for handle in self.handles.iter_mut().filter(|handle| handle.is_chosen) {
                handle.time += by;
            }
        }
    }

    fn take_picture(&mut self, scene: &Scene, held: Held) -> Change {
        let mut change = Change::default();
        if !held.alt && self.handles.len() > 1 {
            for handle in &mut self.handles {
                handle.is_chosen = false;
            }
            let only = Selection::at(scene.selection.active());
            change.selection = Some(only).filter(|only| only != scene.selection);
        }
        let Some(row) = self.active.filter(|_| !matches!(self.kind, Kind::Standard | Kind::Drag)) else {
            return change;
        };
        let selection = change.selection.clone().unwrap_or_else(|| scene.selection.clone());
        let scene = &Scene { selection: &selection, ..*scene };
        self.grab = Grab::Picture;
        let place = self.from;
        match self.kind {
            Kind::RotateZ => {
                self.first_angle = self.found.turn[2] + (self.found.origin - place).angle() * DEGREES;
            }
            Kind::VectorClip => match self.mode {
                Mode::Drag => {
                    // What a box adds to.
                    self.selected = (0..self.handles.len()).filter(|index| self.handles[*index].is_chosen).collect();
                }
                Mode::Line | Mode::Bicubic => {
                    let curves = &mut self.found.outline.0;
                    curves.push(match curves.last().map(Curve::end) {
                        None => Curve::Start(place),
                        Some(from) if self.mode == Mode::Line => Curve::Line(from, place),
                        Some(from) => Curve::bend(from, place),
                    });
                    self.make_points(row);
                    change.texts = self.pull(scene, held);
                }
                Mode::Convert | Mode::Insert => {
                    self.grab = Grab::None;
                    let Some((index, part, _)) = self.found.outline.nearest(place) else { return change };
                    self.change_curve(index, part);
                    self.make_points(row);
                    change.texts = self.outline_texts(scene);
                    change.is_done = true;
                }
                Mode::Freehand | Mode::Smooth => {
                    self.found.outline.0 = vec![Curve::Start(place)];
                    self.handles.clear();
                }
                Mode::Remove => self.grab = Grab::None,
            },
            _ => {}
        }
        change
    }

    fn change_curve(&mut self, index: usize, part: f32) {
        if self.mode == Mode::Convert {
            self.found.outline.convert(index);
        } else {
            self.found.outline.insert(index, part);
        }
    }

    /// The pointer moves, with the button held or not.
    pub fn moved(&mut self, scene: &Scene, place: Point, held: Held) -> Change {
        self.pointer = Some(place);
        let texts = match self.grab {
            Grab::None => {
                self.over = self.handle_at(place);
                return Change::default();
            }
            Grab::Handles => self.drag(scene, place - self.from, held),
            Grab::Picture => self.pull(scene, held),
        };
        self.texts.clone_from(&texts);
        Change { texts, ..Change::default() }
    }

    /// The next drag goes on from what this one found, not from what is
    /// left of it in the tags, as in Aegisub.
    fn keep(&mut self, scene: &Scene, change: &Change) {
        if matches!(self.kind, Kind::Standard | Kind::Drag | Kind::VectorClip) {
            return;
        }
        let own = change.texts.iter().find(|(row, _)| Some(*row) == self.active);
        if let Some((row, line, text)) = own.and_then(|(row, text)| Some((*row, scene.document.line(*row)?, text))) {
            let styles = Styles::of(scene.document);
            self.written = Some((row, said(line, styles.get(&line.style), text), scene.frame));
        }
    }

    /// The button goes up.
    pub fn release(&mut self, scene: &Scene, place: Point, held: Held) -> Change {
        let grab = self.grab;
        match grab {
            Grab::None => return Change::default(),
            Grab::Picture => {
                self.pointer = Some(place);
                let mut texts = self.pull(scene, held);
                if self.kind == Kind::VectorClip && matches!(self.mode, Mode::Freehand | Mode::Smooth) {
                    if self.mode == Mode::Smooth {
                        self.found.outline.smooth();
                    }
                    self.mode = Mode::Drag;
                    self.make_points(self.active.unwrap_or(0));
                    texts = self.outline_texts(scene);
                }
                self.grab = Grab::None;
                let change = Change { is_done: !texts.is_empty(), texts, selection: None };
                self.keep(scene, &change);
                return change;
            }
            Grab::Handles => {}
        }
        if self.has_moved || place != self.from {
            let change = Change { is_done: true, ..self.moved(scene, place, held) };
            self.grab = Grab::None;
            self.keep(scene, &change);
            return change;
        }
        self.grab = Grab::None;
        for handle in &mut self.handles {
            handle.time = handle.time_before;
        }
        // A press that went nowhere is about which handles are chosen.
        let selection = match self.over {
            Some(index) if !self.was_chosen_now => Some(match held.ctrl {
                true => self.leave(scene, index),
                false => self.choose(scene, index, true),
            }),
            _ => None,
        };
        self.selected = selection.as_ref().unwrap_or(scene.selection).ranges().iter().cloned().flatten().collect();
        let selection = selection.filter(|new| new != scene.selection);
        Change { selection, ..Change::default() }
    }

    /// Everything as it was before the button was pressed.
    pub fn cancel(&mut self, scene: &Scene) {
        self.grab = Grab::None;
        self.written = None;
        self.found = std::mem::take(&mut self.before);
        self.refresh(scene);
    }

    pub fn leaves(&mut self) {
        if !self.is_held() {
            (self.pointer, self.over) = (None, None);
        }
    }

    /// Chooses a handle, alone or besides others, and its line. The lines
    /// that are selected then.
    fn choose(&mut self, scene: &Scene, index: usize, alone: bool) -> Selection {
        let was_chosen = self.handles[index].is_chosen;
        if alone {
            for handle in &mut self.handles {
                handle.is_chosen = false;
            }
        }
        self.handles[index].is_chosen = true;
        let row = self.handles[index].row;
        let selection = scene.selection;
        if self.kind != Kind::Drag || (was_chosen && !alone) {
            return selection.clone();
        }
        let others = selection.ranges().iter().filter(|_| !alone).cloned();
        Selection::of(others.chain([row..row + 1]), selection.active())
    }

    fn leave(&mut self, scene: &Scene, index: usize) -> Selection {
        self.handles[index].is_chosen = false;
        let (row, mut selection) = (self.handles[index].row, scene.selection.clone());
        let has_more = self.handles.iter().any(|handle| handle.is_chosen && handle.row == row);
        if self.kind == Kind::Drag && !has_more && selection.contains(row) && selection.len() > 1 {
            let active = selection.active();
            selection.toggle(row);
            let first = selection.ranges().first().map_or(0, |range| range.start);
            selection.activate(if active == row { first } else { active });
        }
        selection
    }

    // --- Writing ---

    fn drag(&mut self, scene: &Scene, by: Point, held: Held) -> Vec<(usize, Arc<str>)> {
        self.has_moved = true;
        let by = if held.shift { by.along_an_axis() } else { by };
        for handle in self.handles.iter_mut().filter(|handle| handle.is_chosen) {
            handle.at = handle.from + by;
        }
        self.write_handles(scene)
    }

    /// The lines with their chosen handles where they are now.
    fn write_handles(&mut self, scene: &Scene) -> Vec<(usize, Arc<str>)> {
        let chosen: Vec<Handle> = self.handles.iter().copied().filter(|handle| handle.is_chosen).collect();
        let frame = scene.frame;
        match self.kind {
            Kind::Drag => {
                let mut texts = BTreeMap::new();
                for handle in chosen {
                    let text = texts.entry(handle.row).or_insert_with(|| scene.text(handle.row).to_owned());
                    let of_line = |part| self.handles.iter().find(|one| one.row == handle.row && one.part == part);
                    let written = |handle: &Handle| frame.to_script(handle.at).written();
                    *text = match (handle.part, of_line(Part::Position), of_line(Part::End)) {
                        (Part::Origin, ..) => set(text, "org", &format!("({})", written(&handle))),
                        (_, Some(start), Some(end)) => {
                            let (from, to) = (written(start), written(end));
                            set(text, "move", &format!("({from},{to},{},{})", start.time, end.time))
                        }
                        _ => set(text, "pos", &format!("({})", written(&handle))),
                    };
                }
                texts.into_iter().map(|(row, text)| (row, text.into())).collect()
            }
            Kind::RotateZ | Kind::RotateXy => {
                let (Some(handle), Some(row)) = (chosen.first(), self.active) else { return Vec::new() };
                self.found.origin = handle.at;
                let origins = origins(scene);
                let by = frame.to_script(handle.at) - origins(row);
                texts(scene, |row, text| set(text, "org", &format!("({})", (by + origins(row)).written())))
            }
            Kind::Clip => {
                for handle in chosen {
                    let Part::Corner(corner) = handle.part else { continue };
                    let (from, to) = &mut self.found.corners;
                    *(if corner % 2 == 0 { &mut from.x } else { &mut to.x }) = handle.at.x;
                    *(if corner < 2 { &mut from.y } else { &mut to.y }) = handle.at.y;
                }
                self.put_corners();
                self.rectangle_texts(scene)
            }
            Kind::VectorClip => {
                for handle in chosen {
                    if let Part::Point(place) = handle.part {
                        self.found.outline.move_point(place, handle.at);
                    }
                }
                self.outline_texts(scene)
            }
            Kind::Standard | Kind::Scale => Vec::new(),
        }
    }

    /// What the button held on the picture does.
    fn pull(&mut self, scene: &Scene, held: Held) -> Vec<(usize, Arc<str>)> {
        let place = self.pointer.unwrap_or(self.from);
        match self.kind {
            Kind::RotateZ => {
                let mut angle = self.first_angle - (self.found.origin - place).angle() * DEGREES;
                if held.ctrl {
                    angle = rounded_to(angle, 30.0);
                }
                self.turn_z(scene, angle)
            }
            Kind::RotateXy => {
                let mut by = (place - self.from) * 2.0;
                if held.shift {
                    by = by.along_an_axis();
                }
                let [x, y, _] = self.before.turn;
                let (mut x, mut y) = (x - by.y, y + by.x);
                if held.ctrl {
                    (x, y) = (rounded_to(x, 30.0), rounded_to(y, 30.0));
                }
                self.turn_xy(scene, x, y)
            }
            Kind::Scale => {
                let first = self.before.scale;
                let mut by = (place - self.from) * at(1.0, -1.0);
                if held.shift {
                    by = by.along_an_axis();
                }
                if held.alt {
                    by = match by.x.abs() > by.y.abs() {
                        true => at(by.x, by.x * (first.y / first.x)),
                        false => at(by.y * (first.x / first.y), by.y),
                    };
                }
                let mut scale = Point::default().max(by * 1.25 + first);
                if held.ctrl {
                    scale = scale.rounded_to(25.0);
                }
                self.size(scene, scale)
            }
            Kind::Clip => {
                self.found.corners = (self.frame.inside(self.from), self.frame.inside(place));
                self.put_corners();
                self.rectangle_texts(scene)
            }
            Kind::VectorClip => self.draw(scene, place),
            Kind::Standard | Kind::Drag => Vec::new(),
        }
    }

    fn turn_z(&mut self, scene: &Scene, angle: f32) -> Vec<(usize, Arc<str>)> {
        let angle = (angle + 360.0) % 360.0;
        self.found.turn[2] = angle;
        texts(scene, |_, text| set(text, "frz", &four_digits(angle)))
    }

    fn turn_xy(&mut self, scene: &Scene, x: f32, y: f32) -> Vec<(usize, Arc<str>)> {
        let (x, y) = ((x + 360.0) % 360.0, (y + 360.0) % 360.0);
        (self.found.turn[0], self.found.turn[1]) = (x, y);
        texts(scene, |_, text| set(&set(text, "frx", &four_digits(x)), "fry", &four_digits(y)))
    }

    fn size(&mut self, scene: &Scene, scale: Point) -> Vec<(usize, Arc<str>)> {
        self.found.scale = scale;
        let (x, y) = ((scale.x as i32).to_string(), (scale.y as i32).to_string());
        texts(scene, |_, text| set(&set(text, "fscx", &x), "fscy", &y))
    }

    fn draw(&mut self, scene: &Scene, place: Point) -> Vec<(usize, Arc<str>)> {
        let Some(row) = self.active else { return Vec::new() };
        let mode = self.mode;
        match mode {
            Mode::Drag => {
                let (from, to) = (self.from.min(place), self.from.max(place));
                for (index, handle) in self.handles.iter_mut().enumerate() {
                    let is_in = (from.x..=to.x).contains(&handle.at.x) && (from.y..=to.y).contains(&handle.at.y);
                    handle.is_chosen = is_in || self.selected.contains(&index);
                }
                return Vec::new();
            }
            Mode::Line | Mode::Bicubic => {
                if let Some(last) = self.found.outline.0.last_mut() {
                    match last {
                        Curve::Bent(from, ..) => *last = Curve::bend(*from, place),
                        _ => *last.end_mut() = place,
                    }
                }
                self.make_points(row);
            }
            Mode::Freehand | Mode::Smooth => {
                let least = if mode == Mode::Freehand { 30.0 } else { 60.0 };
                let last = self.found.outline.0.last().map_or(place, Curve::end);
                if (last - place).square() >= least * least {
                    self.found.outline.0.push(Curve::Line(last, place));
                    self.make_points(row);
                }
            }
            Mode::Convert | Mode::Insert | Mode::Remove => return Vec::new(),
        }
        self.outline_texts(scene)
    }

    fn rectangle_texts(&self, scene: &Scene) -> Vec<(usize, Arc<str>)> {
        let (a, b) = self.found.corners;
        let written = |corner| scene.frame.to_script(corner).written();
        clipped(scene, &format!("({},{})", written(a.min(b)), written(a.max(b))))
    }

    fn outline_texts(&mut self, scene: &Scene) -> Vec<(usize, Arc<str>)> {
        let scale = self.found.drawing_scale.max(1);
        let drawing = self.found.outline.written(scale, &scene.frame);
        let texts = clipped(scene, &if scale == 1 { format!("({drawing})") } else { format!("({scale},{drawing})") });
        // What is drawn is more exact than what is written of it.
        let own = texts.iter().find(|(row, _)| Some(*row) == self.active);
        self.written = own.map(|(row, text)| (*row, text.to_string(), scene.frame));
        texts
    }

    /// Puts the lines where the pointer is, by as much as the active one, or
    /// the handle taken last, moves.
    fn place_there(&mut self, scene: &Scene, place: Point) -> Change {
        let Some(active) = self.active else { return Change::default() };
        let styles = Styles::of(scene.document);
        let position = |row: usize| {
            let line = scene.document.line(row);
            line.map_or(Point::default(), |line| {
                Tags::of(&line.text).position(line, styles.get(&line.style), scene.frame.script)
            })
        };
        let taken = self.handles.iter().find(|handle| handle.is_chosen).filter(|_| self.kind == Kind::Drag);
        let from = taken.map_or_else(|| position(active), |handle| scene.frame.to_script(handle.at));
        let by = scene.frame.to_script(place) - from;
        let said = |place: Point| match self.kind {
            Kind::Standard => scene.frame.said(place),
            _ => place.written(),
        };
        let texts = texts(scene, |row, text| {
            let tags = Tags::of(text);
            let text = match tags.movement() {
                Some(moves) => {
                    let (from, to) = (said(moves.from + by), said(moves.to + by));
                    let times = match moves.times {
                        (from, to) if from > 0 || to > 0 => format!(",{from},{to}"),
                        _ => String::new(),
                    };
                    set(text, "move", &format!("({from},{to}{times})"))
                }
                None => set(text, "pos", &format!("({})", said(position(row) + by))),
            };
            match tags.origin() {
                Some(origin) => set(&text, "org", &format!("({})", said(origin + by))),
                None => text,
            }
        });
        Change { texts, is_done: true, ..Change::default() }
    }

    /// Makes the selected lines move that stand still, or stand still if the
    /// active one moves.
    pub fn toggle_move(&self, scene: &Scene) -> Change {
        let styles = Styles::of(scene.document);
        let texts = texts(scene, |row, text| {
            let tags = Tags::of(text);
            if let Some(moves) = tags.movement() {
                return set(text, "pos", &format!("({})", moves.from.written()));
            }
            let (Some(line), Some(span)) = (scene.document.line(row), scene.document.span(row)) else {
                return text.to_owned();
            };
            let place = tags.position(line, styles.get(&line.style), scene.frame.script).written();
            // The whole line, from frame to frame.
            let time =
                |ms, rounding| scene.rate.time_at(scene.rate.frame_at(ms, rounding), Rounding::Exact) - span.start;
            let (from, to) = (time(span.start, Rounding::Start), time(span.end, Rounding::End));
            set(text, "move", &format!("({place},{place},{from},{to})"))
        });
        Change { texts, is_done: true, ..Change::default() }
    }

    // --- Keys ---

    pub fn step(&mut self, scene: &Scene, step: Step) -> Change {
        if self.is_held() {
            return Change::default();
        }
        let done = |texts: Vec<_>| Change { is_done: !texts.is_empty(), texts, ..Change::default() };
        match step {
            Step::Next | Step::Previous => {
                let count = self.handles.len();
                if count == 0 {
                    return Change::default();
                }
                let now = self.handles.iter().position(|handle| handle.is_chosen);
                let to = match (now, step) {
                    (None, Step::Next) => 0,
                    (None, _) => count - 1,
                    (Some(now), Step::Next) => (now + 1) % count,
                    (Some(now), _) => (now + count - 1) % count,
                };
                let mut selection = self.choose(scene, to, true);
                if self.kind == Kind::Drag {
                    selection.activate(self.handles[to].row);
                }
                self.selected = selection.ranges().iter().cloned().flatten().collect();
                let selection = Some(selection).filter(|new| new != scene.selection);
                Change { selection, ..Change::default() }
            }
            Step::By(x, y) => done(self.step_by(scene, at(x, y))),
            Step::Do => match self.kind {
                Kind::Standard => match self.pointer {
                    Some(pointer) => self.place_there(scene, pointer),
                    None => Change::default(),
                },
                Kind::VectorClip => done(self.act_on_outline(scene)),
                _ => Change::default(),
            },
            Step::Remove => {
                let Some(row) = self.active.filter(|_| self.kind == Kind::VectorClip) else {
                    return Change::default();
                };
                let chosen: Vec<Part> = self.handles.iter().filter(|h| h.is_chosen).map(|h| h.part).collect();
                // From the last, so that the others keep their numbers.
                for part in chosen.iter().rev() {
                    if let Part::Point(place) = part {
                        self.found.outline.remove(*place);
                    }
                }
                self.handles.clear();
                self.make_points(row);
                done(if chosen.is_empty() { Vec::new() } else { self.outline_texts(scene) })
            }
        }
    }

    fn step_by(&mut self, scene: &Scene, by: Point) -> Vec<(usize, Arc<str>)> {
        let on_panel = by * self.frame.size / self.frame.script;
        if self.kind == Kind::Standard {
            let from = self.pointer.or_else(|| {
                let row = self.active?;
                let line = scene.document.line(row)?;
                let styles = Styles::of(scene.document);
                let place = Tags::of(&line.text).position(line, styles.get(&line.style), self.frame.script);
                Some(self.frame.to_panel(place))
            });
            self.pointer = from.map(|from| self.frame.inside(from + on_panel));
            return Vec::new();
        }
        if self.active.is_none() && self.kind != Kind::Drag {
            return Vec::new();
        }
        let has_chosen = self.handles.iter().any(|handle| handle.is_chosen);
        let found = self.found.clone();
        match self.kind {
            Kind::RotateZ if !has_chosen => return self.turn_z(scene, found.turn[2] - by.x - by.y),
            Kind::RotateXy if !has_chosen => {
                return self.turn_xy(scene, found.turn[0] - by.y, found.turn[1] + by.x);
            }
            Kind::Scale => return self.size(scene, Point::default().max(found.scale + by * at(1.0, -1.0))),
            Kind::Clip | Kind::VectorClip if !has_chosen => {
                if let Some(last) = self.handles.last_mut() {
                    last.is_chosen = true;
                }
            }
            _ => {}
        }
        let Some(first) = self.handles.iter().position(|handle| handle.is_chosen) else { return Vec::new() };
        self.take_time(scene, first);
        for handle in self.handles.iter_mut().filter(|handle| handle.is_chosen) {
            handle.at = handle.at + on_panel;
        }
        self.write_handles(scene)
    }

    /// What a press does to the outline, at the chosen point.
    fn act_on_outline(&mut self, scene: &Scene) -> Vec<(usize, Arc<str>)> {
        let Some(row) = self.active else { return Vec::new() };
        let chosen = self.handles.iter().find(|handle| handle.is_chosen).map(|handle| handle.part);
        let count = self.found.outline.0.len();
        match self.mode {
            Mode::Line | Mode::Bicubic => {
                let middle = self.frame.start + self.frame.size / 2.0;
                let next = match self.found.outline.0.last().map(Curve::end) {
                    None => Curve::Start(middle),
                    Some(from) => {
                        // Beside the last one, towards the middle.
                        let to = from + at(if from.x < middle.x { 40.0 } else { -40.0 }, 0.0) * self.frame.density;
                        if self.mode == Mode::Line { Curve::Line(from, to) } else { Curve::bend(from, to) }
                    }
                };
                self.found.outline.0.push(next);
            }
            Mode::Convert | Mode::Insert if count > 1 => {
                let index = match chosen {
                    Some(Part::Point(place)) => place.curve.max(1),
                    _ => count - 1,
                };
                self.change_curve(index, 0.5);
            }
            Mode::Remove => return self.step(scene, Step::Remove).texts,
            _ => return Vec::new(),
        }
        self.handles.clear();
        self.make_points(row);
        if let Some(last) = self.handles.last_mut() {
            last.is_chosen = true;
        }
        self.outline_texts(scene)
    }

    pub fn set_mode(&mut self, mode: Mode) {
        if !self.is_held() {
            self.mode = mode;
        }
    }

    /// What the vector clip starts with: drawing, unless there is a clip.
    pub fn first_mode(&mut self) {
        self.mode = if self.handles.is_empty() { Mode::Line } else { Mode::Drag };
    }
}

/// Every selected line, changed.
fn texts(scene: &Scene, change: impl Fn(usize, &str) -> String) -> Vec<(usize, Arc<str>)> {
    scene.chosen().map(|row| (row, change(row, scene.text(row)).into())).collect()
}

/// Every selected line with this clip, which hides what the old one hid.
fn clipped(scene: &Scene, value: &str) -> Vec<(usize, Arc<str>)> {
    texts(scene, |_, text| set(text, if text.contains("\\iclip") { "iclip" } else { "clip" }, value))
}

/// What a line turns around, in the script.
fn origins<'a>(scene: &'a Scene) -> impl Fn(usize) -> Point + 'a {
    let styles = Styles::of(scene.document);
    move |row| {
        let Some(line) = scene.document.line(row) else { return Point::default() };
        let tags = Tags::of(&line.text);
        tags.origin().unwrap_or_else(|| tags.position(line, styles.get(&line.style), scene.frame.script))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Line, Span};

    /// Lines of one second on a picture of the script's size, at 25 frames a
    /// second.
    struct Desk {
        document: Document,
        selection: Selection,
        rate: Framerate,
        number: i32,
        frame: Frame,
        tool: Tool,
    }

    const NONE: Held = Held { shift: false, ctrl: false, alt: false };
    const SHIFT: Held = Held { shift: true, ..NONE };
    const CTRL: Held = Held { ctrl: true, ..NONE };
    const ALT: Held = Held { alt: true, ..NONE };

    impl Desk {
        fn new(kind: Kind, texts: &[&str]) -> Self {
            let line =
                |text: &&str| (Span { start: 1000, end: 2000 }, Line { text: (*text).into(), ..Line::default() });
            let size = at(1280.0, 720.0);
            let mut desk = Desk {
                document: texts.iter().map(line).collect(),
                selection: Selection::of([0..texts.len()], 0),
                rate: Framerate::constant(25.0).unwrap(),
                number: 30,
                frame: Frame { size, script: size, panel: size, ..Frame::default() },
                tool: Tool::new(kind),
            };
            desk.refresh();
            if kind == Kind::VectorClip {
                desk.tool.first_mode();
            }
            desk
        }

        fn does<T>(&mut self, act: impl FnOnce(&mut Tool, &Scene) -> T) -> T {
            let Desk { document, selection, rate, number, frame, tool } = self;
            act(tool, &Scene { document, selection, rate, number: *number, frame: *frame })
        }

        fn refresh(&mut self) {
            self.does(|tool, scene| tool.refresh(scene));
        }

        /// As the interface does it.
        fn take(&mut self, change: Change) -> bool {
            if let Some(selection) = change.selection {
                self.selection = selection;
            }
            if change.is_done {
                for (row, text) in change.texts {
                    self.document.update(row, |line| line.text = text);
                }
            }
            self.refresh();
            change.is_done
        }

        fn press(&mut self, x: f32, y: f32, held: Held) -> bool {
            let change = self.does(|tool, scene| tool.press(scene, at(x, y), held, false));
            self.take(change)
        }

        fn drag(&mut self, from: (f32, f32), to: (f32, f32), held: Held) -> &str {
            self.press(from.0, from.1, held);
            for part in [0.5, 1.0] {
                let place = at(from.0, from.1) * (1.0 - part) + at(to.0, to.1) * part;
                let change = self.does(|tool, scene| tool.moved(scene, place, held));
                assert!(!change.is_done);
                self.take(change);
            }
            let change = self.does(|tool, scene| tool.release(scene, at(to.0, to.1), held));
            self.take(change);
            self.text(0)
        }

        fn click(&mut self, x: f32, y: f32, held: Held) {
            self.press(x, y, held);
            let change = self.does(|tool, scene| tool.release(scene, at(x, y), held));
            self.take(change);
        }

        fn step(&mut self, step: Step) -> &str {
            let change = self.does(|tool, scene| tool.step(scene, step));
            self.take(change);
            self.text(0)
        }

        fn double(&mut self, x: f32, y: f32) -> &str {
            let change = self.does(|tool, scene| tool.press(scene, at(x, y), NONE, true));
            self.take(change);
            self.text(0)
        }

        fn text(&self, row: usize) -> &str {
            &self.document.line(row).unwrap().text
        }
    }

    #[test]
    fn a_double_click_puts_the_lines_there() {
        let mut desk = Desk::new(
            Kind::Standard,
            &["a", "{\\move(1,2,3,4)\\org(5,6)}b", "{\\move(1,2,3,4,5,6)}c", "{\\pos(9,9)}d"],
        );
        // The first stands at 640, 720.
        assert_eq!(desk.double(650.0, 700.0), "{\\pos(650,700)}a");
        assert_eq!(desk.text(1), "{\\move(11,-18,13,-16)\\org(15,-14)}b");
        assert_eq!(desk.text(2), "{\\move(11,-18,13,-16,5,6)}c");
        assert_eq!(desk.text(3), "{\\pos(19,-11)}d");
        // Larger than the script, places have decimals.
        desk.frame.size = at(1920.0, 1080.0);
        desk.selection = Selection::at(0);
        assert_eq!(desk.double(1000.0, 500.0), "{\\pos(666.667,333.333)}a");
        // Not a line that is not there.
        desk.number = 99;
        desk.refresh();
        assert_eq!(desk.double(1.0, 1.0), "{\\pos(666.667,333.333)}a");
    }

    #[test]
    fn dragged_lines_get_a_place() {
        let mut desk = Desk::new(Kind::Drag, &["{\\an5}a", "{\\pos(100,100)}b", "{\\pos(200,100)}c"]);
        desk.selection = Selection::of([0..2], 0);
        desk.tool = Tool::new(Kind::Drag);
        desk.refresh();
        // Both that are selected, taken by one of them.
        assert_eq!(desk.drag((643.0, 358.0), (653.0, 338.0), NONE), "{\\an5\\pos(650,340)}a");
        assert_eq!([desk.text(1), desk.text(2)], ["{\\pos(110,80)}b", "{\\pos(200,100)}c"]);
        assert_eq!(desk.drag((650.0, 340.0), (700.0, 330.0), SHIFT), "{\\an5\\pos(700,340)}a");
        // One that is not selected is taken alone.
        desk.drag((200.0, 100.0), (210.0, 100.0), NONE);
        assert_eq!([desk.text(1), desk.text(2)], ["{\\pos(160,80)}b", "{\\pos(210,100)}c"]);
        assert_eq!((desk.selection.active(), desk.selection.len()), (2, 1));
        // With Ctrl it joins, and leaves again.
        desk.click(160.0, 80.0, CTRL);
        assert_eq!((desk.selection.active(), desk.selection.ranges()), (1, &[1..3][..]));
        desk.click(160.0, 80.0, CTRL);
        assert_eq!((desk.selection.active(), desk.selection.ranges()), (2, &[2..3][..]));
        // A press beside all of them leaves none chosen.
        desk.click(5.0, 5.0, NONE);
        assert!(desk.tool.handles.iter().all(|handle| !handle.is_chosen));
    }

    #[test]
    fn a_line_that_moves_has_two_ends_and_times() {
        let mut desk = Desk::new(Kind::Drag, &["{\\move(100,100,200,200)\\org(300,300)}a"]);
        // Frame 30 is 200 ms after the start.
        assert_eq!(desk.drag((200.0, 200.0), (210.0, 220.0), NONE), "{\\org(300,300)\\move(100,100,210,220,0,200)}a");
        assert_eq!(desk.drag((300.0, 300.0), (310.0, 300.0), NONE), "{\\move(100,100,210,220,0,200)\\org(310,300)}a");
        desk.number = 40;
        desk.refresh();
        desk.click(5.0, 5.0, NONE);
        desk.click(100.0, 100.0, CTRL);
        desk.click(210.0, 220.0, CTRL);
        // Both ends, as far apart in time as they were.
        assert_eq!(desk.drag((210.0, 220.0), (220.0, 220.0), NONE), "{\\org(310,300)\\move(110,100,220,220,400,600)}a");
        let change = desk.does(|tool, scene| tool.toggle_move(scene));
        desk.take(change);
        assert_eq!(desk.text(0), "{\\org(310,300)\\pos(110,100)}a");
        let change = desk.does(|tool, scene| tool.toggle_move(scene));
        desk.take(change);
        assert_eq!(desk.text(0), "{\\org(310,300)\\move(110,100,110,100,0,960)}a");
    }

    #[test]
    fn turning_and_sizes_follow_the_pointer() {
        let mut desk = Desk::new(Kind::RotateZ, &["{\\pos(600,400)}a", "b"]);
        assert_eq!(desk.drag((700.0, 400.0), (600.0, 300.0), NONE), "{\\pos(600,400)\\frz90}a");
        assert_eq!(desk.text(1), "{\\frz90}b");
        assert_eq!(desk.drag((700.0, 400.0), (700.0, 380.0), NONE), "{\\pos(600,400)\\frz101.3}a");
        assert_eq!(desk.drag((700.0, 400.0), (700.0, 380.0), CTRL), "{\\pos(600,400)\\frz120}a");
        // The point it turns around, for both lines as much.
        assert_eq!(desk.drag((600.0, 400.0), (610.0, 395.0), NONE), "{\\pos(600,400)\\frz120\\org(610,395)}a");
        assert_eq!(desk.text(1), "{\\frz120\\org(650,715)}b");

        let mut desk = Desk::new(Kind::RotateXy, &["{\\frx10}a"]);
        assert_eq!(desk.drag((100.0, 100.0), (103.0, 110.0), NONE), "{\\frx350\\fry6}a");
        assert_eq!(desk.drag((100.0, 100.0), (103.0, 110.0), SHIFT), "{\\frx330\\fry6}a");
        assert_eq!(desk.drag((100.0, 100.0), (114.0, 100.0), CTRL), "{\\frx330\\fry30}a");

        let mut desk = Desk::new(Kind::Scale, &["{\\fscy50}a"]);
        assert_eq!(desk.drag((100.0, 100.0), (110.0, 90.0), NONE), "{\\fscx112\\fscy62}a");
        assert_eq!(desk.drag((100.0, 100.0), (110.0, 90.0), CTRL), "{\\fscx125\\fscy75}a");
        assert_eq!(desk.drag((100.0, 100.0), (120.0, 100.0), ALT), "{\\fscx150\\fscy90}a");
        assert_eq!(desk.drag((100.0, 100.0), (0.0, 900.0), NONE), "{\\fscx25\\fscy0}a");
    }

    #[test]
    fn a_rectangle_is_drawn_and_changed_by_its_corners() {
        let mut desk = Desk::new(Kind::Clip, &["a", "b"]);
        // In any direction, no further than the picture; for the active line
        // unless Alt is held.
        assert_eq!(desk.drag((300.0, 200.0), (100.0, 900.0), NONE), "{\\clip(100,200,300,720)}a");
        assert_eq!(desk.text(1), "b");
        assert_eq!(desk.drag((300.0, 200.0), (310.0, 210.0), NONE), "{\\clip(100,210,310,720)}a");
        desk.selection = Selection::of([0..2], 0);
        desk.document.update(1, |line| line.text = "{\\iclip(1,2,3,4)}b".into());
        desk.refresh();
        desk.drag((10.0, 10.0), (20.0, 20.0), ALT);
        assert_eq!([desk.text(0), desk.text(1)], ["{\\clip(10,10,20,20)}a", "{\\iclip(10,10,20,20)}b"]);
    }

    #[test]
    fn a_shape_is_drawn_point_by_point() {
        let mut desk = Desk::new(Kind::VectorClip, &["a"]);
        assert_eq!(desk.tool.mode, Mode::Line);
        for (x, y) in [(100.0, 100.0), (200.0, 100.0), (200.0, 200.0)] {
            desk.click(x, y, NONE);
        }
        assert_eq!(desk.text(0), "{\\clip(m 100 100 l 200 100 200 200)}a");
        desk.tool.set_mode(Mode::Convert);
        assert!(desk.press(150.0, 90.0, NONE));
        assert_eq!(desk.text(0), "{\\clip(m 100 100 b 125 100 175 100 200 100 l 200 200)}a");
        desk.tool.set_mode(Mode::Insert);
        assert!(desk.press(210.0, 150.0, NONE));
        assert_eq!(desk.text(0), "{\\clip(m 100 100 b 125 100 175 100 200 100 l 200 150 200 200)}a");
        desk.tool.set_mode(Mode::Remove);
        assert!(desk.press(200.0, 200.0, NONE));
        assert!(!desk.press(500.0, 500.0, NONE));
        desk.tool.set_mode(Mode::Drag);
        // All that a box holds, and then one of them.
        desk.drag((190.0, 90.0), (210.0, 210.0), NONE);
        assert_eq!(desk.tool.handles.iter().filter(|handle| handle.is_chosen).count(), 2);
        assert_eq!(
            desk.drag((200.0, 100.0), (210.0, 100.0), NONE),
            "{\\clip(m 100 100 b 125 100 175 100 210 100 l 210 150)}a"
        );
        desk.tool.set_mode(Mode::Bicubic);
        assert_eq!(
            desk.drag((300.0, 300.0), (210.0, 250.0), NONE),
            "{\\clip(m 100 100 b 125 100 175 100 210 100 l 210 150 b 210 175 210 225 210 250)}a"
        );
    }

    #[test]
    fn freehand_drops_a_point_now_and_then() {
        let mut desk = Desk::new(Kind::VectorClip, &["{\\iclip(2,m 0 0 l 1 1)}a"]);
        assert_eq!(desk.tool.mode, Mode::Drag);
        desk.tool.set_mode(Mode::Freehand);
        desk.press(100.0, 100.0, NONE);
        for x in 101..200 {
            let change = desk.does(|tool, scene| tool.moved(scene, at(x as f32, 100.0), NONE));
            desk.take(change);
        }
        let change = desk.does(|tool, scene| tool.release(scene, at(199.0, 100.0), NONE));
        desk.take(change);
        // Every thirty pixels; the drawing keeps its scale.
        assert_eq!(desk.text(0), "{\\iclip(2,m 200 200 l 260 200 320 200 380 200)}a");
        assert_eq!(desk.tool.mode, Mode::Drag);
    }

    #[test]
    fn a_drag_that_is_given_up_leaves_nothing() {
        for kind in [Kind::Drag, Kind::RotateZ, Kind::RotateXy, Kind::Scale, Kind::Clip, Kind::VectorClip] {
            let text = "{\\pos(600,400)\\clip(m 10 10 l 600 400 20 10)}a";
            let mut desk = Desk::new(kind, &[text]);
            let before = (desk.tool.handles.clone(), desk.tool.found.clone());
            desk.press(600.0, 400.0, NONE);
            let change = desk.does(|tool, scene| tool.moved(scene, at(620.0, 410.0), NONE));
            assert!(!change.texts.is_empty() && &*change.texts[0].1 != text, "{kind:?}");
            desk.does(|tool, scene| tool.cancel(scene));
            let places = |handles: &[Handle]| handles.iter().map(|handle| handle.at).collect::<Vec<_>>();
            assert_eq!(places(&desk.tool.handles), places(&before.0), "{kind:?}");
            assert_eq!((desk.text(0), &desk.tool.found), (text, &before.1), "{kind:?}");
            assert!(!desk.tool.is_held());
        }
    }

    #[test]
    fn keys_do_what_the_pointer_does() {
        let mut desk = Desk::new(Kind::Standard, &["{\\pos(600,400)}a"]);
        desk.step(Step::By(10.0, -1.0));
        assert_eq!(desk.step(Step::Do), "{\\pos(610,399)}a");

        let mut desk = Desk::new(Kind::Drag, &["{\\pos(600,400)\\org(1,2)}a"]);
        assert_eq!(desk.step(Step::By(1.0, 0.0)), "{\\org(1,2)\\pos(601,400)}a");
        desk.step(Step::Next);
        assert_eq!(desk.step(Step::By(0.0, 10.0)), "{\\pos(601,400)\\org(1,12)}a");

        assert_eq!(Desk::new(Kind::RotateZ, &["a"]).step(Step::By(-1.0, 0.0)), "{\\frz1}a");
        assert_eq!(Desk::new(Kind::RotateXy, &["a"]).step(Step::By(10.0, -1.0)), "{\\frx1\\fry10}a");
        assert_eq!(Desk::new(Kind::Scale, &["a"]).step(Step::By(10.0, 1.0)), "{\\fscx110\\fscy99}a");
        // The last corner, unless another is chosen.
        assert_eq!(Desk::new(Kind::Clip, &["a"]).step(Step::By(-10.0, 0.0)), "{\\clip(0,0,1269,719)}a");

        let mut desk = Desk::new(Kind::VectorClip, &["a"]);
        assert_eq!(desk.step(Step::Do), "{\\clip(m 640 360)}a");
        assert_eq!(desk.step(Step::Do), "{\\clip(m 640 360 l 600 360)}a");
        assert_eq!(desk.step(Step::By(0.0, 10.0)), "{\\clip(m 640 360 l 600 370)}a");
        assert_eq!(desk.step(Step::Remove), "{\\clip(m 640 360)}a");
    }

    /// On a denser display a handle takes as much more of the pixels.
    #[test]
    fn handles_are_hit_as_large_as_they_are_drawn() {
        let handle = Handle::new(at(100.0, 100.0), 0, Part::Position);
        let reach = |density: f32| {
            (0..100).take_while(|by| handle.is_under(at(100.0 + *by as f32, 100.0), density)).count() as f32
        };
        let one = reach(1.0);
        assert!(one >= 5.0);
        for density in [1.25, 1.5, 2.0] {
            assert!((reach(density) - one * density).abs() <= density, "{density}");
        }
    }
}
