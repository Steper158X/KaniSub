// Copyright 2026 KaniSub contributors
// SPDX-License-Identifier: Apache-2.0 AND ISC
//
// Ported from Aegisub libaegisub/ass/karaoke.cpp, src/ass_karaoke.cpp and
// src/audio_timing_karaoke.cpp (commit b8896988).
// Copyright (c) 2011, 2022, Thomas Goyne <plorkyeran@aegisub.org>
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

//! The syllables of a line and their times, read from its `\k` tags and
//! written back.
//!
//! Only where each syllable starts is kept. A syllable lasts until the next
//! one or the end of the line, so the times always add up to the line's.

use std::{ops::Range, sync::Arc};

use crate::{
    document::{Document, Span},
    syllables,
    tags::{Block, blocks},
};

/// How a syllable changes colour.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Kind {
    /// All at once.
    #[default]
    K,
    /// From left to right, also written `\K`.
    Kf,
    /// Its outline shows at once.
    Ko,
}

impl Kind {
    pub const EACH: [Kind; 3] = [Kind::K, Kind::Kf, Kind::Ko];

    pub fn tag(self) -> &'static str {
        match self {
            Kind::K => "\\k",
            Kind::Kf => "\\kf",
            Kind::Ko => "\\ko",
        }
    }

    fn of(name: &str) -> Self {
        match name {
            "kf" | "K" => Kind::Kf,
            "ko" => Kind::Ko,
            _ => Kind::K,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Syllable {
    /// In milliseconds of the script. While it is dragged this is where the
    /// pointer is; the script gets hundredths of a second.
    pub start: i32,
    /// Without tags, comments and drawings.
    pub text: String,
    pub kind: Kind,
    /// Those, each with its place in `text`, in order.
    pub tags: Vec<(usize, String)>,
}

impl Syllable {
    fn add_tag(&mut self, at: usize, tag: &str) {
        match self.tags.last_mut().filter(|last| last.0 == at) {
            Some(last) => last.1 += tag,
            None => self.tags.push((at, tag.to_owned())),
        }
    }

    /// The text with its tags, but the one of its time.
    fn write(&self, out: &mut String) {
        let mut from = 0;
        for (at, tag) in &self.tags {
            *out += &self.text[from..*at];
            *out += tag;
            from = *at;
        }
        *out += &self.text[from..];
    }

    pub fn tagged(&self) -> String {
        let mut out = String::new();
        self.write(&mut out);
        out
    }
}

/// The syllables of a line, at least one, in the time it has.
pub fn parse(line: Span, text: &str) -> Vec<Syllable> {
    let mut done = Vec::new();
    let mut now = Syllable { start: line.start, ..Syllable::default() };
    let mut end = line.start;
    let mut at = 0;
    for block in blocks(text) {
        match block {
            Block::Text(plain) => {
                now.text += plain;
                at += plain.len();
            }
            Block::Comment(other) | Block::Drawing(other) => {
                now.add_tag(now.text.len(), other);
                at += other.len();
            }
            Block::Tags(tags) => {
                let mut open = String::new();
                let first = tags.first().map_or(at, |tag| tag.raw.as_ptr() as usize - text.as_ptr() as usize);
                // What is written before the first tag.
                open += &text[at + 1..first];
                at = first + 1;
                for tag in tags {
                    at += tag.raw.len();
                    if !tag.name.starts_with(['k', 'K']) {
                        open += tag.raw;
                        continue;
                    }
                    if !open.is_empty() {
                        now.add_tag(now.text.len(), &format!("{{{}}}", std::mem::take(&mut open)));
                    }
                    // Nothing that lasts no time and shows nothing is a
                    // syllable; its tags are of the next one.
                    if end > now.start || !now.text.is_empty() {
                        done.push(std::mem::take(&mut now));
                    }
                    let time = if tag.name == "kt" { 0 } else { tag.number().max(0) };
                    now.kind = Kind::of(tag.name);
                    now.start = end;
                    end = end.saturating_add(time.saturating_mul(10));
                }
                if !open.is_empty() {
                    now.add_tag(now.text.len(), &format!("{{{open}}}"));
                }
            }
        }
    }
    done.push(now);
    for syllable in &mut done {
        syllable.start = syllable.start.clamp(line.start, line.end.max(line.start));
    }
    done
}

/// What the pointer moves.
#[derive(Debug, Clone, PartialEq)]
struct Held {
    /// The syllable that starts there.
    at: usize,
    /// Those after it go along.
    along: bool,
    /// Where all of them were.
    from: Vec<i32>,
    waited: bool,
}

/// The active line while its syllables are timed.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Karaoke {
    row: usize,
    /// The line as the script has it.
    base: Span,
    text: Arc<str>,
    span: Span,
    syllables: Vec<Syllable>,
    current: usize,
    held: Option<Held>,
    /// Times or tags changed and are not in the script.
    waits: bool,
    /// Syllables were split or joined by hand and are not in the script.
    is_split: bool,
}

impl Karaoke {
    /// Follows what became active or changed. What waits is kept while the
    /// script says the same about the line as before.
    pub fn follow(&mut self, document: &Document, row: usize) {
        let Some((base, line)) = document.span(row).zip(document.line(row)) else {
            *self = Karaoke::default();
            return;
        };
        if !self.syllables.is_empty() && row == self.row && base == self.base && line.text == self.text {
            return;
        }
        let current = if row == self.row { self.current } else { 0 };
        *self = Karaoke { row, base, text: line.text.clone(), current, ..Karaoke::default() };
        self.revert();
    }

    /// Back to what the script says.
    pub fn revert(&mut self) {
        let end = self.base.end.max(self.base.start);
        self.span = Span { end, ..self.base };
        self.syllables = parse(self.span, &self.text);
        if self.syllables.len() == 1 {
            self.split_at_spaces();
        }
        self.current = self.current.min(self.syllables.len() - 1);
        self.held = None;
        self.waits = false;
        self.is_split = false;
    }

    fn split_at_spaces(&mut self) {
        while let Some(last) = self.syllables.len().checked_sub(1)
            && let Some(at) = self.syllables[last].text.find(' ')
        {
            self.divide(last, at + 1);
        }
    }

    pub fn is_empty(&self) -> bool {
        self.syllables.is_empty()
    }

    pub fn row(&self) -> usize {
        self.row
    }

    pub fn syllables(&self) -> &[Syllable] {
        &self.syllables
    }

    pub fn current(&self) -> usize {
        self.current
    }

    /// The line as it would be put in the script.
    pub fn line(&self) -> Span {
        self.span
    }

    fn end(&self, at: usize) -> i32 {
        self.syllables.get(at + 1).map_or(self.span.end, |next| next.start)
    }

    /// When a syllable is sung.
    pub fn span(&self, at: usize) -> Span {
        let start = self.syllables.get(at).map_or(self.span.end, |syllable| syllable.start);
        Span { start, end: self.end(at) }
    }

    /// The tag of the first syllable, which stands for all.
    pub fn kind(&self) -> Kind {
        self.syllables.first().map_or(Kind::K, |first| first.kind)
    }

    /// Whether times or tags wait to be put in the script.
    pub fn waits(&self) -> bool {
        self.waits
    }

    /// Whether syllables split or joined by hand wait to be.
    pub fn is_split(&self) -> bool {
        self.is_split
    }

    /// Whether the script does not have what shows.
    pub fn differs(&self) -> bool {
        !self.syllables.is_empty() && (self.span != self.base || self.text() != *self.text)
    }

    /// How many hundredths of a second after the line a syllable starts.
    fn hundredths(&self, at: usize) -> i32 {
        let whole = (self.span.end / 10 - self.span.start / 10).max(0);
        match self.syllables.get(at) {
            Some(_) if at == 0 => 0,
            Some(syllable) => ((syllable.start - self.span.start + 5) / 10).clamp(0, whole),
            None => whole,
        }
    }

    /// The text for the script.
    pub fn text(&self) -> String {
        let mut out = String::with_capacity(self.text.len() + 8 * self.syllables.len());
        for (at, syllable) in self.syllables.iter().enumerate() {
            let time = self.hundredths(at + 1) - self.hundredths(at);
            out += &format!("{{{}{time}}}", syllable.kind.tag());
            syllable.write(&mut out);
        }
        out
    }

    /// Puts what shows in the script, by way of the caller.
    pub fn commit(&mut self) -> Option<(usize, Span, Arc<str>)> {
        let is_new = self.differs();
        self.settle();
        self.held = None;
        self.waits = false;
        self.is_split = false;
        if !is_new {
            return None;
        }
        self.text = self.text().into();
        self.base = self.span;
        Some((self.row, self.base, self.text.clone()))
    }

    /// Puts the starts where the script would have them.
    fn settle(&mut self) {
        for at in 1..self.syllables.len() {
            self.syllables[at].start = (self.span.start + self.hundredths(at) * 10).min(self.span.end);
        }
    }

    // --- Going through them ---

    /// The syllable sung at `ms`: on a border, the one that ends there.
    pub fn at(&self, ms: i32) -> usize {
        self.syllables.iter().skip(1).take_while(|syllable| syllable.start < ms).count()
    }

    pub fn choose(&mut self, at: usize) {
        self.current = at.min(self.syllables.len().saturating_sub(1));
    }

    /// Goes on to the next syllable; `false` at the last one.
    pub fn go_on(&mut self) -> bool {
        let is_more = self.current + 1 < self.syllables.len();
        self.current += usize::from(is_more);
        is_more
    }

    /// Goes back to the previous syllable; `false` at the first one.
    pub fn go_back(&mut self) -> bool {
        let is_more = self.current > 0;
        self.current -= usize::from(is_more);
        is_more
    }

    // --- Times ---

    /// The border the pointer takes at `ms`: which syllable starts there.
    pub fn near(&self, ms: i32, grip: i32) -> Option<usize> {
        let is_near = |at: &usize| {
            let start = self.syllables[*at].start;
            start >= ms.saturating_sub(grip) && start < ms.saturating_add(grip)
        };
        let after = 1 + self.syllables.iter().skip(1).take_while(|syllable| syllable.start < ms).count();
        let before = (after > 1).then(|| after - 1);
        [Some(after).filter(|at| *at < self.syllables.len()), before].into_iter().flatten().find(is_near)
    }

    /// The left button: takes the border there, with `along` all after it
    /// too, or chooses the syllable. Whether a border was taken.
    pub fn press(&mut self, ms: i32, along: bool, grip: i32) -> bool {
        self.held = None;
        let Some(at) = self.near(ms, grip) else {
            self.choose(self.at(ms));
            return false;
        };
        self.hold(at, along);
        true
    }

    /// Takes the border before a syllable.
    pub fn hold(&mut self, at: usize, along: bool) {
        let from = self.syllables.iter().map(|syllable| syllable.start).collect();
        self.held = Some(Held { at, along, from, waited: self.waits });
    }

    /// The syllable whose start is dragged.
    pub fn held(&self) -> Option<usize> {
        self.held.as_ref().map(|held| held.at)
    }

    /// Moves what was taken to `ms`, not past another border. Those that go
    /// along keep their distances until they reach the end of the line.
    pub fn drag(&mut self, ms: i32) {
        let Some(Held { at, along, from, .. }) = &self.held else { return };
        let (at, along) = (*at, *along);
        let until = if along { self.span.end } else { self.end(at) };
        let to = ms.min(until).max(self.syllables[at - 1].start);
        let moved = to != self.syllables[at].start;
        let by = to - from[at];
        let followers: Vec<i32> =
            if along { from[at + 1..].iter().map(|start| (start + by).min(until)).collect() } else { Vec::new() };
        self.syllables[at].start = to;
        for (syllable, start) in self.syllables[at + 1..].iter_mut().zip(followers) {
            syllable.start = start;
        }
        self.waits |= moved;
    }

    pub fn release(&mut self) {
        self.held = None;
    }

    /// Puts everything back where it was before the drag.
    pub fn cancel_drag(&mut self) {
        if let Some(held) = self.held.take() {
            for (syllable, start) in self.syllables.iter_mut().zip(held.from) {
                syllable.start = start;
            }
            self.waits = held.waited;
        }
    }

    /// Moves the border before a syllable, no further than to those beside.
    fn put(&mut self, at: usize, to: i32) {
        self.syllables[at].start = to.min(self.end(at)).max(self.syllables[at - 1].start);
    }

    /// Makes the current syllable longer, or shorter. With `along` those
    /// after it move too. The last one ends with the line.
    pub fn lengthen(&mut self, by: i32, along: bool) {
        self.held = None;
        let (first, last) = (self.current + 1, self.syllables.len().saturating_sub(1));
        if first > last {
            return;
        }
        let mut borders: Vec<usize> = if along { (first..=last).collect() } else { vec![first] };
        if by > 0 {
            borders.reverse();
        }
        for at in borders {
            self.put(at, self.syllables[at].start + by);
        }
        // As in Aegisub also where nothing could move: the tags are written.
        self.waits = true;
    }

    /// Moves the start of the current syllable. The first one starts with the
    /// line.
    pub fn move_start(&mut self, by: i32) {
        self.held = None;
        if self.current > 0 && self.current < self.syllables.len() {
            self.put(self.current, self.syllables[self.current].start + by);
            self.waits = true;
        }
    }

    /// Gives the line other times. The first and the last syllable take what
    /// it gained or lost.
    pub fn set_line(&mut self, span: Span) {
        self.held = None;
        let Some(first) = self.syllables.first_mut() else { return };
        let start = span.start.max(0);
        self.span = Span { start, end: span.end.max(start) };
        first.start = start;
        for syllable in &mut self.syllables {
            syllable.start = syllable.start.clamp(self.span.start, self.span.end);
        }
        self.waits |= self.span != self.base;
    }

    // --- Syllables ---

    /// Makes two of a syllable, the second from `at` in its text on. Each
    /// gets time for as many letters as it has.
    pub fn split(&mut self, syllable: usize, at: usize) {
        if self.syllables.get(syllable).is_some_and(|s| s.text.is_char_boundary(at)) {
            self.settle();
            self.divide(syllable, at);
            self.touch();
        }
    }

    fn touch(&mut self) {
        self.current = 0;
        self.held = None;
        self.is_split = true;
    }

    fn divide(&mut self, at: usize, cut: usize) {
        let Span { start, end } = self.span(at);
        let first = &mut self.syllables[at];
        let whole = first.text.len() as i64;
        let text = first.text.split_off(cut);
        let length = i64::from(end - start);
        let time = if text.is_empty() {
            0
        } else if first.text.is_empty() {
            length
        } else {
            ((length * text.len() as i64 / whole + 5) / 10 * 10).min(length)
        };
        let moved = first.tags.partition_point(|(place, _)| *place < cut);
        let tags = first.tags.split_off(moved).into_iter().map(|(place, tag)| (place - cut, tag)).collect();
        let second = Syllable { start: end - time as i32, text, kind: first.kind, tags };
        self.syllables.insert(at + 1, second);
    }

    /// Joins a syllable to the one before it.
    pub fn join(&mut self, syllable: usize) {
        if syllable == 0 || syllable >= self.syllables.len() {
            return;
        }
        self.settle();
        let gone = self.syllables.remove(syllable);
        let before = &mut self.syllables[syllable - 1];
        let length = before.text.len();
        for (at, tag) in gone.tags {
            before.add_tag(length + at, &tag);
        }
        before.text += &gone.text;
        self.touch();
    }

    /// Splits each syllable further where the language does: at Thai
    /// syllables and at kana. Whether there was anything to split.
    pub fn split_by_sound(&mut self) -> bool {
        self.settle();
        let before = self.syllables.len();
        for at in (0..before).rev() {
            let mut cuts = syllables::cuts(&self.syllables[at].text);
            // From the last, so that each split leaves the places before it,
            // and the time is shared as if all were made at once.
            while let Some(cut) = cuts.pop() {
                self.divide(at, cut);
            }
        }
        let is_more = self.syllables.len() > before;
        if is_more {
            self.touch();
        }
        is_more
    }

    /// Whether [`Karaoke::split_by_sound`] would do anything.
    pub fn can_split_by_sound(&self) -> bool {
        self.syllables.iter().any(|syllable| !syllables::cuts(&syllable.text).is_empty())
    }

    /// The parts of a syllable's text that a split leaves whole.
    pub fn cells(&self, syllable: usize) -> Vec<Range<usize>> {
        self.syllables.get(syllable).map(|syllable| syllables::cells(&syllable.text)).unwrap_or_default()
    }

    /// Gives all syllables this tag.
    pub fn set_kind(&mut self, kind: Kind) {
        for syllable in &mut self.syllables {
            self.waits |= syllable.kind != kind;
            syllable.kind = kind;
        }
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;
    use crate::Line;

    fn line(start: i32, end: i32, text: &str) -> Document {
        [(Span { start, end }, Line { text: text.into(), ..Line::default() })].into_iter().collect()
    }

    fn karaoke(start: i32, end: i32, text: &str) -> Karaoke {
        let mut karaoke = Karaoke::default();
        karaoke.follow(&line(start, end, text), 0);
        karaoke
    }

    fn sum(text: &str) -> i32 {
        let k = |tag: crate::tags::Tag| if tag.name.starts_with('k') { tag.number() } else { 0 };
        let of = |block| if let Block::Tags(tags) = block { tags.into_iter().map(k).sum() } else { 0 };
        blocks(text).into_iter().map(of).sum::<i32>()
    }

    #[test]
    fn tags_and_comments_keep_their_places() {
        for (text, want) in [
            // Reads and writes the same.
            ("{\\k20}ka{\\kf30}{\\i1}ra{\\i0}{\\ko50}o", "{\\k20}ka{\\kf30}{\\i1}ra{\\i0}{\\ko50}o"),
            ("{\\K100}a", "{\\kf100}a"),
            ("{\\pos(1,2)\\k40}a{\\t(0,1,\\fs2)\\k60\\i1}b", "{\\k40}{\\pos(1,2)}a{\\t(0,1,\\fs2)}{\\k60}{\\i1}b"),
            ("pre{\\k20}a{note}b", "{\\k0}pre{\\k100}a{note}b"),
            ("{\\k40}{\\k60}a", "{\\k40}{\\k60}a"),
            // The rest of the line is the last one's.
            ("{\\k10}a{\\k10}b", "{\\k10}a{\\k90}b"),
            ("{\\k70}a{\\k70}b{\\k10}c", "{\\k70}a{\\k30}b{\\k0}c"),
            ("{\\k-5}a{\\kt50}b", "{\\k0}a{\\k100}b"),
            ("{note \\k20}a{\\k}b", "{\\k20}{note }a{\\k80}b"),
            ("{\\k100}{\\p1}m 0 0{\\p0}x\\Ny", "{\\k100}{\\p1}m 0 0{\\p0}x\\Ny"),
            ("", "{\\k100}"),
        ] {
            assert_eq!(karaoke(1000, 2000, text).text(), want, "{text}");
        }
    }

    #[test]
    fn a_line_without_tags_is_split_at_spaces() {
        let karaoke = karaoke(0, 1000, "one two  end ");
        assert_eq!(karaoke.text(), "{\\k31}one {\\k31}two {\\k8} {\\k30}end {\\k0}");
        assert!(karaoke.differs() && !karaoke.waits() && !karaoke.is_split());
    }

    #[test]
    fn splitting_shares_the_time_and_joining_gives_it_back() {
        let source = "{\\k100\\i1}abcd{\\b1}ef{\\kf20}g";
        let mut karaoke = karaoke(0, 1200, source);
        karaoke.split(0, 4);
        assert_eq!(karaoke.text(), "{\\k67}{\\i1}abcd{\\k33}{\\b1}ef{\\kf20}g");
        karaoke.split(1, 0);
        assert_eq!(karaoke.text(), "{\\k67}{\\i1}abcd{\\k0}{\\k33}{\\b1}ef{\\kf20}g");
        karaoke.join(1);
        karaoke.join(1);
        assert_eq!(karaoke.text(), "{\\k100}{\\i1}abcd{\\b1}ef{\\kf20}g");
        // Aegisub loses the first of two tags at the same place.
        karaoke.join(0);
        karaoke.split(0, 6);
        karaoke.revert();
        assert_eq!(karaoke.text(), "{\\k100}{\\i1}abcd{\\b1}ef{\\kf20}g");
        assert!(!karaoke.is_split());
    }

    #[test]
    fn a_border_goes_with_the_pointer_and_back() {
        let mut karaoke = karaoke(0, 1000, "{\\k20}a{\\k30}b{\\k20}c{\\k30}d");
        let was = karaoke.clone();
        assert!(karaoke.press(210, false, 20));
        karaoke.drag(333);
        assert_eq!(karaoke.span(0), Span { start: 0, end: 333 });
        assert_eq!(karaoke.text(), "{\\k33}a{\\k17}b{\\k20}c{\\k30}d");
        karaoke.drag(900);
        assert_eq!(karaoke.text(), "{\\k50}a{\\k0}b{\\k20}c{\\k30}d");
        karaoke.cancel_drag();
        assert_eq!(karaoke, was);
        // All after it go along, and come back as they were.
        assert!(karaoke.press(195, true, 20));
        karaoke.drag(400);
        assert_eq!(karaoke.text(), "{\\k40}a{\\k30}b{\\k20}c{\\k10}d");
        karaoke.drag(950);
        assert_eq!(karaoke.text(), "{\\k95}a{\\k5}b{\\k0}c{\\k0}d");
        karaoke.drag(100);
        assert_eq!(karaoke.text(), "{\\k10}a{\\k30}b{\\k20}c{\\k40}d");
        karaoke.release();
        let (row, span, text) = karaoke.commit().unwrap();
        assert_eq!((row, span, &*text), (0, Span { start: 0, end: 1000 }, "{\\k10}a{\\k30}b{\\k20}c{\\k40}d"));
        assert!(!karaoke.waits() && karaoke.commit().is_none());
        // Elsewhere it chooses the syllable.
        assert!(!karaoke.press(300, false, 20));
        assert_eq!(karaoke.current(), 1);
        assert_eq!((karaoke.near(380, 20), karaoke.near(379, 20)), (None, None));
        assert_eq!((karaoke.near(420, 20), karaoke.near(381, 20)), (Some(2), Some(2)));
    }

    #[test]
    fn keys_move_the_current_syllable() {
        let mut karaoke = karaoke(0, 1000, "{\\k20}a{\\k30}b{\\k20}c{\\k30}d");
        karaoke.choose(1);
        karaoke.lengthen(10, false);
        assert_eq!(karaoke.text(), "{\\k20}a{\\k31}b{\\k19}c{\\k30}d");
        karaoke.lengthen(-10, true);
        assert_eq!(karaoke.text(), "{\\k20}a{\\k30}b{\\k19}c{\\k31}d");
        karaoke.move_start(-30);
        assert_eq!(karaoke.text(), "{\\k17}a{\\k33}b{\\k19}c{\\k31}d");
        karaoke.set_line(Span { start: -50, end: 1200 });
        assert_eq!(karaoke.text(), "{\\k17}a{\\k33}b{\\k19}c{\\k51}d");
        assert!(karaoke.go_on() && karaoke.go_on() && !karaoke.go_on());
        karaoke.lengthen(10, true);
        assert_eq!(karaoke.text(), "{\\k17}a{\\k33}b{\\k19}c{\\k51}d");
        karaoke.set_kind(Kind::Kf);
        assert_eq!(karaoke.text(), "{\\kf17}a{\\kf33}b{\\kf19}c{\\kf51}d");
    }

    #[test]
    fn what_waits_goes_when_the_line_changes() {
        let mut document = line(0, 1000, "{\\k20}a{\\k80}b");
        let mut karaoke = Karaoke::default();
        karaoke.follow(&document, 0);
        karaoke.lengthen(100, false);
        document.update(0, |line| line.actor = "x".into());
        karaoke.follow(&document, 0);
        assert!(karaoke.waits());
        document.set_span(0, Span { start: 0, end: 500 });
        karaoke.follow(&document, 0);
        assert!(!karaoke.waits());
        assert_eq!(karaoke.text(), "{\\k20}a{\\k30}b");
    }

    #[test]
    fn lyrics_without_spaces_split_by_sound() {
        let mut thai = karaoke(0, 1000, "{\\k100\\i1}สวัสดี{\\b1}เธอ");
        assert_eq!(thai.syllables().len(), 1);
        assert!(thai.can_split_by_sound() && thai.split_by_sound());
        let texts: Vec<_> = thai.syllables().iter().map(Syllable::tagged).collect();
        assert_eq!(texts, ["{\\i1}ส", "วัส", "ดี", "{\\b1}เธอ"]);
        assert_eq!(sum(&thai.text()), 100);
        assert!(!thai.split_by_sound());
    }

    /// The line as it is read from the script after a commit, which has to be
    /// what showed.
    fn read_again(shown: &Karaoke, document: &Document) -> Karaoke {
        // Empty syllables without a time are none when they are read.
        let sung = |line: Span, syllables: &[Syllable]| {
            let ends = syllables.iter().skip(1).map(|next| next.start).chain([line.end]);
            let all = syllables.iter().zip(ends).map(|(s, end)| (s.start, end, s.text.clone()));
            all.filter(|(start, end, text)| start < end || !text.is_empty()).collect::<Vec<_>>()
        };
        let (line, text) = (document.span(0).unwrap(), &document.line(0).unwrap().text);
        let written = parse(line, text);
        let want = sung(shown.line(), shown.syllables());
        assert_eq!(sung(line, &written), want, "{text}");
        let mut again = Karaoke::default();
        again.follow(document, 0);
        if let [only] = &written[..] {
            // As in Aegisub one syllable alone is split at its spaces, also
            // when it has a tag.
            let texts: Vec<_> = again.syllables().iter().map(|s| &*s.text).filter(|text| !text.is_empty()).collect();
            assert_eq!(texts, only.text.split_inclusive(' ').collect::<Vec<_>>(), "{text}");
        } else {
            assert_eq!(sung(line, again.syllables()), want, "{text}");
        }
        again
    }

    #[test]
    fn one_syllable_alone_is_split_at_spaces_when_it_is_read_again() {
        for (end, text, written, again) in [
            // No time, nothing in the first syllable, a space at the start.
            (0, " ที่", "{\\k0}{\\k0} ที่", "{\\k0} {\\k0}ที่"),
            (1000, " ที่", "{\\k0}{\\k100} ที่", "{\\k10} {\\k90}ที่"),
            (1000, "{\\k100}one two", "{\\k0}{\\k100}one two", "{\\k57}one {\\k43}two"),
        ] {
            let mut document = line(0, end, text);
            let mut karaoke = karaoke(0, end, text);
            while karaoke.syllables().len() > 1 {
                karaoke.join(1);
            }
            karaoke.split(0, 0);
            let (_, _, text) = karaoke.commit().unwrap();
            assert_eq!(&*text, written);
            document.update(0, |line| line.text = text);
            // It stays as it shows until the line is read again.
            karaoke.follow(&document, 0);
            assert_eq!(karaoke.text(), written);
            assert_eq!(read_again(&karaoke, &document).text(), again);
        }
    }

    #[derive(Debug, Clone)]
    enum Do {
        Split(usize, usize),
        Join(usize),
        Drag(i32, i32, bool),
        Lengthen(i32, bool),
        Start(i32),
        Line(i32, i32),
        Choose(usize),
        Sound,
        Commit,
        Revert,
    }

    fn doing() -> impl Strategy<Value = Do> {
        prop_oneof![
            (0..9usize, 0..12usize).prop_map(|(s, at)| Do::Split(s, at)),
            (0..9usize).prop_map(Do::Join),
            (0..6000, -100..7000, any::<bool>()).prop_map(|(a, b, c)| Do::Drag(a, b, c)),
            (-200..200, any::<bool>()).prop_map(|(a, b)| Do::Lengthen(a, b)),
            (-200..200).prop_map(Do::Start),
            (-100..500, 0..7000).prop_map(|(a, b)| Do::Line(a * 10, b * 10)),
            (0..9usize).prop_map(Do::Choose),
            Just(Do::Sound),
            Just(Do::Commit),
            Just(Do::Revert),
        ]
    }

    proptest! {
        #[test]
        fn the_times_are_always_those_of_the_line(
            text in "(\\{\\\\(k|kf|ko|K)[0-9]{0,3}\\}|\\{\\\\pos\\(1,2\\)\\\\t\\(0,9,\\\\k5\\)\\}|\\{x\\}|[a ]|ที่|เปลี่ยน|僕|は|\\\\N){0,12}",
            start in 0..400, length in 0..500, all in prop::collection::vec(doing(), 0..12)
        ) {
            let start = start * 10;
            let mut document = line(start, start + length * 10, &text);
            let mut karaoke = Karaoke::default();
            karaoke.follow(&document, 0);
            let plain = |karaoke: &Karaoke| karaoke.syllables().iter().map(|s| s.text.clone()).collect::<String>();
            let was = plain(&karaoke);
            for one in all {
                match one {
                    Do::Split(s, at) => {
                        if let Some(cell) = karaoke.cells(s).get(at).cloned() {
                            karaoke.split(s, cell.start);
                        }
                    }
                    Do::Join(at) => karaoke.join(at),
                    Do::Drag(from, to, along) => {
                        if karaoke.press(from, along, 400) {
                            karaoke.drag(to);
                            karaoke.release();
                        }
                    }
                    Do::Lengthen(by, along) => karaoke.lengthen(by, along),
                    Do::Start(by) => karaoke.move_start(by),
                    Do::Line(a, b) => karaoke.set_line(Span { start: a, end: b }),
                    Do::Choose(at) => karaoke.choose(at),
                    Do::Sound => { karaoke.split_by_sound(); }
                    Do::Commit => {
                        if let Some((row, span, text)) = karaoke.commit() {
                            document.set_span(row, span);
                            document.update(row, |line| line.text = text);
                        }
                        karaoke = read_again(&karaoke, &document);
                    }
                    Do::Revert => karaoke.revert(),
                }
                let line = karaoke.line();
                prop_assert_eq!(sum(&karaoke.text()), (line.end - line.start) / 10);
                prop_assert_eq!(plain(&karaoke), was.clone());
                prop_assert!(karaoke.syllables().windows(2).all(|two| two[0].start <= two[1].start));
            }
        }
    }
}
