//! What the columns of the grid have to hold, kept up to date with little
//! work: only the parts of a script that changed are looked through again.

use std::{collections::HashMap, sync::Arc};

use crate::document::{Document, Line, Span, Times};

/// The widest of every column. Zero and empty when no line has anything.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Widest {
    pub layer: i32,
    pub start: i32,
    pub end: i32,
    pub style: Arc<str>,
    pub actor: Arc<str>,
    pub effect: Arc<str>,
    pub margins: [i32; 3],
}

/// Of two numbers the one that takes more room.
fn longer(one: i32, other: i32) -> i32 {
    let length = |n: i32| n.unsigned_abs().checked_ilog10().map_or(0, |digits| digits + 1) + u32::from(n < 0);
    if (length(other), other) > (length(one), one) { other } else { one }
}

/// About how wide a name is, in letters: Thai marks take no room, and Chinese
/// and Japanese characters that of two.
fn breadth(name: &str) -> usize {
    let one = |c| match c {
        '\u{E31}' | '\u{E34}'..='\u{E3A}' | '\u{E47}'..='\u{E4E}' | '\u{300}'..='\u{36F}' => 0,
        '\u{1100}'.. => 2,
        _ => 1,
    };
    name.chars().map(one).sum()
}

fn keep_wider(widest: &mut Arc<str>, name: &Arc<str>) {
    if !Arc::ptr_eq(widest, name) && breadth(name) > breadth(widest) {
        *widest = name.clone();
    }
}

impl Widest {
    fn of(spans: &[Span], lines: &[Line]) -> Self {
        let mut widest = Widest::default();
        for span in spans {
            widest.start = widest.start.max(span.start);
            widest.end = widest.end.max(span.end);
        }
        for line in lines {
            widest.layer = longer(widest.layer, line.layer);
            for (widest, margin) in widest.margins.iter_mut().zip(line.margins) {
                *widest = longer(*widest, margin);
            }
            keep_wider(&mut widest.style, &line.style);
            keep_wider(&mut widest.actor, &line.actor);
            keep_wider(&mut widest.effect, &line.effect);
        }
        widest
    }

    fn join(&mut self, other: &Widest) {
        self.layer = longer(self.layer, other.layer);
        self.start = self.start.max(other.start);
        self.end = self.end.max(other.end);
        for (widest, margin) in self.margins.iter_mut().zip(other.margins) {
            *widest = longer(*widest, margin);
        }
        keep_wider(&mut self.style, &other.style);
        keep_wider(&mut self.actor, &other.actor);
        keep_wider(&mut self.effect, &other.effect);
    }
}

type Part = (Arc<Times>, Arc<Vec<Line>>);

#[derive(Debug)]
struct Known {
    /// Of this part of a script. It stays where it is as long as this has it,
    /// so that no other one can be taken for it.
    part: Part,
    widest: Widest,
}

/// Finds the [`Widest`] of one version of a script after another.
#[derive(Debug, Default)]
pub struct Measure {
    /// In the order of the script.
    known: Vec<Known>,
}

impl Measure {
    pub fn of(&mut self, document: &Document) -> Widest {
        let is = |known: &Known, (spans, lines): (&Arc<Times>, &Arc<Vec<Line>>)| {
            Arc::ptr_eq(&known.part.0, spans) && Arc::ptr_eq(&known.part.1, lines)
        };
        let key =
            |(spans, lines): (&Arc<Times>, &Arc<Vec<Line>>)| (Arc::as_ptr(spans) as usize, Arc::as_ptr(lines) as usize);
        let find = |part: (&Arc<Times>, &Arc<Vec<Line>>)| Known {
            part: (part.0.clone(), part.1.clone()),
            widest: Widest::of(part.0, part.1),
        };
        let mut widest = Widest::default();
        if document.parts().count() == self.known.len() {
            // Most often one part became another one where it was.
            for (known, part) in self.known.iter_mut().zip(document.parts()) {
                if !is(known, part) {
                    *known = find(part);
                }
                widest.join(&known.widest);
            }
            return widest;
        }
        let mut old: HashMap<_, _> =
            self.known.drain(..).map(|known| (key((&known.part.0, &known.part.1)), known)).collect();
        for part in document.parts() {
            let known = old.remove(&key(part)).unwrap_or_else(|| find(part));
            widest.join(&known.widest);
            self.known.push(known);
        }
        widest
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follows_every_change() {
        let line = |actor: &str| (Span { start: 0, end: 1000 }, Line { actor: actor.into(), ..Line::default() });
        let mut document: Document = (0..1000).map(|n| line(if n == 700 { "Ann" } else { "" })).collect();
        let mut measure = Measure::default();
        assert_eq!(&*measure.of(&document).actor, "Ann");
        document.update(3, |line| {
            line.actor = "ที่นี่".into();
            line.margins[1] = -10;
        });
        document.set_span(999, Span { start: 5, end: 7000 });
        let widest = measure.of(&document);
        // Marks above and below take no room.
        assert_eq!((&*widest.actor, widest.margins, widest.end), ("Ann", [0, -10, 0], 7000));
        document.remove(700..701);
        document.update(3, |line| line.margins[1] = 0);
        let widest = measure.of(&document);
        assert_eq!((&*widest.actor, widest.margins), ("ที่นี่", [0; 3]));
        assert_eq!(measure.of(&Document::default()), Widest::default());
    }
}
