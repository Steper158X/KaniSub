//! Undo and redo. A step is a copy of the document, which shares all the
//! chunks the edit left alone.

use std::collections::VecDeque;

use crate::{document::Document, edit::Field};

/// Steps go when all of them together hold more than this, the oldest first.
/// Moving every line of 100,000 is 0.8 MB, so this is some 300 of those and
/// thousands of anything smaller.
const MOST_BYTES: usize = 256 << 20;

/// What an edit was, for the menu's "Undo ..." and for joining keystrokes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edit {
    /// Typing in this line's text. Further typing in the same line joins it.
    Typing(usize),
    /// Dragging this line's start or end. Joins like typing.
    Dragging(usize),
    /// Typing in the field for this part of the lines. Joins like typing.
    Filling(Field),
    Times,
    Lines,
    /// Script info, styles or other sections.
    Script,
}

#[derive(Debug, Clone)]
struct Step {
    edit: Edit,
    /// The document before an undo step, or after a redo step.
    document: Document,
    revision: u64,
    /// Bytes that only this step holds.
    weight: usize,
}

#[derive(Debug, Default, Clone)]
pub struct History {
    now: Document,
    /// Tells this state of the document from every other in the history.
    revision: u64,
    newest: u64,
    undo: VecDeque<Step>,
    redo: Vec<Step>,
    /// The next edit starts a step of its own even if it could join.
    sealed: bool,
}

impl History {
    pub fn new(document: Document) -> Self {
        History { now: document, ..History::default() }
    }

    pub fn document(&self) -> &Document {
        &self.now
    }

    /// Which state of the document this is. Undoing back to a saved state
    /// gives the number it was saved with.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Whether that changed anything: if not, there is no step to undo.
    pub fn edit(&mut self, edit: Edit, change: impl FnOnce(&mut Document)) -> bool {
        let joins = !self.sealed
            && matches!(edit, Edit::Typing(_) | Edit::Dragging(_) | Edit::Filling(_))
            && self.undo.back().is_some_and(|last| last.edit == edit);
        if !joins {
            self.undo.push_back(Step { edit, document: self.now.clone(), revision: self.revision, weight: 0 });
        }
        change(&mut self.now);
        if !joins && self.undo.back().is_some_and(|step| self.now.same(&step.document)) {
            self.undo.pop_back();
            return false;
        }
        self.sealed = false;
        self.redo.clear();
        self.newest += 1;
        self.revision = self.newest;
        if let Some(step) = self.undo.back_mut() {
            step.weight = step.document.weight(&self.now);
        }
        let mut weight: usize = self.undo.iter().map(|step| step.weight).sum();
        while weight > MOST_BYTES && self.undo.len() > 1 {
            weight -= self.undo.pop_front().map_or(0, |step| step.weight);
        }
        true
    }

    /// Ends the step being typed (the caret left the line, the mouse let go).
    pub fn seal(&mut self) {
        self.sealed = true;
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn undo(&mut self) -> Option<Edit> {
        let step = self.undo.pop_back()?;
        let edit = step.edit;
        let undone = self.go(step);
        self.redo.push(undone);
        Some(edit)
    }

    pub fn redo(&mut self) -> Option<Edit> {
        let step = self.redo.pop()?;
        let edit = step.edit;
        let redone = self.go(step);
        self.undo.push_back(redone);
        Some(edit)
    }

    /// Makes the step's document the present one; the step back is returned.
    fn go(&mut self, step: Step) -> Step {
        self.sealed = true;
        let document = std::mem::replace(&mut self.now, step.document);
        let revision = std::mem::replace(&mut self.revision, step.revision);
        Step { document, revision, ..step }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::{Line, Span};

    fn history() -> History {
        History::new((0..3).map(|_| (Span::default(), Line::default())).collect())
    }

    fn type_in(history: &mut History, line: usize, text: &str) {
        history.edit(Edit::Typing(line), |d| d.update(line, |l| l.text = text.into()));
    }

    fn text(history: &History, line: usize) -> &str {
        &history.document().line(line).unwrap().text
    }

    #[test]
    fn typing_in_one_line_is_one_step() {
        let mut history = history();
        type_in(&mut history, 0, "ก");
        type_in(&mut history, 0, "กา");
        type_in(&mut history, 1, "b");
        assert_eq!(history.undo(), Some(Edit::Typing(1)));
        assert_eq!((text(&history, 0), text(&history, 1)), ("กา", ""));
        assert_eq!(history.undo(), Some(Edit::Typing(0)));
        assert_eq!(text(&history, 0), "");
        assert_eq!(history.undo(), None);
        history.redo();
        history.redo();
        assert_eq!((text(&history, 0), text(&history, 1)), ("กา", "b"));
        assert_eq!(history.redo(), None);
    }

    #[test]
    fn a_seal_and_an_undo_end_a_step() {
        let mut history = history();
        type_in(&mut history, 0, "a");
        history.seal();
        type_in(&mut history, 0, "ab");
        history.undo();
        assert_eq!(text(&history, 0), "a");
        let saved = history.revision();
        history.undo();
        assert_ne!(history.revision(), saved);
        history.redo();
        assert_eq!(history.revision(), saved);
        type_in(&mut history, 0, "ac");
        assert_ne!(history.revision(), saved);
        assert!(!history.can_redo());
        history.undo();
        assert_eq!(text(&history, 0), "a");
    }

    #[test]
    fn the_oldest_steps_go_first() {
        let mut history = History::new((0..100_000).map(|_| (Span::default(), Line::default())).collect());
        for step in 1..=400 {
            history.edit(Edit::Times, |d| d.shift(&[0..100_000], step));
        }
        assert!((250..400).contains(&history.undo.len()), "{}", history.undo.len());
    }

    #[test]
    fn a_shift_undoes_exactly() {
        let mut history = history();
        // Clamped at zero, so shifting back would not restore it.
        history.edit(Edit::Times, |d| d.set_span(0, Span { start: 10, end: 20 }));
        history.edit(Edit::Times, |d| d.shift(&[0..3], -1000));
        history.undo();
        assert_eq!(history.document().span(0), Some(Span { start: 10, end: 20 }));
    }
}
