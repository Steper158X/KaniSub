//! Undo and redo. A step is a copy of the document, which shares all the
//! chunks the edit left alone.

use crate::document::Document;

/// What an edit was, for the menu's "Undo ..." and for joining keystrokes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edit {
    /// Typing in this line's text. Further typing in the same line joins it.
    Typing(usize),
    /// Dragging this line's start or end. Joins like typing.
    Dragging(usize),
    Times,
    Lines,
}

#[derive(Debug, Default, Clone)]
pub struct History {
    now: Document,
    undo: Vec<(Edit, Document)>,
    redo: Vec<(Edit, Document)>,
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

    pub fn edit(&mut self, kind: Edit, change: impl FnOnce(&mut Document)) {
        let joins = !self.sealed
            && matches!(kind, Edit::Typing(_) | Edit::Dragging(_))
            && self.undo.last().is_some_and(|(last, _)| *last == kind);
        if !joins {
            self.undo.push((kind, self.now.clone()));
        }
        self.sealed = false;
        self.redo.clear();
        change(&mut self.now);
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
        let (kind, before) = self.undo.pop()?;
        self.redo.push((kind, std::mem::replace(&mut self.now, before)));
        self.sealed = true;
        Some(kind)
    }

    pub fn redo(&mut self) -> Option<Edit> {
        let (kind, after) = self.redo.pop()?;
        self.undo.push((kind, std::mem::replace(&mut self.now, after)));
        self.sealed = true;
        Some(kind)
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
        type_in(&mut history, 0, "ac");
        assert!(!history.can_redo());
        history.undo();
        assert_eq!(text(&history, 0), "a");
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
