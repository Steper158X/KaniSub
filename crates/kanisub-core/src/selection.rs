//! Which rows of the grid are selected, and which one is being edited.
//! Selections are ranges: all of a 100,000 line file is one.

use std::ops::Range;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Selection {
    /// Sorted, apart from each other, none empty.
    ranges: Vec<Range<usize>>,
    /// The row in the edit box.
    active: usize,
    /// Where a Shift selection starts.
    anchor: usize,
}

impl Selection {
    /// Only `row`.
    pub fn at(row: usize) -> Self {
        Selection { ranges: vec![row..row + 1], active: row, anchor: row }
    }

    /// These rows, in any order.
    pub fn of(rows: impl IntoIterator<Item = Range<usize>>, active: usize) -> Self {
        let mut selection = Selection { ranges: rows.into_iter().collect(), active, anchor: active };
        selection.tidy();
        selection
    }

    pub fn active(&self) -> usize {
        self.active
    }

    pub fn ranges(&self) -> &[Range<usize>] {
        &self.ranges
    }

    pub fn len(&self) -> usize {
        self.ranges.iter().map(ExactSizeIterator::len).sum()
    }

    pub fn is_empty(&self) -> bool {
        self.ranges.is_empty()
    }

    pub fn contains(&self, row: usize) -> bool {
        let after = self.ranges.partition_point(|r| r.start <= row);
        after > 0 && self.ranges[after - 1].contains(&row)
    }

    /// Ctrl and a click: `row` in or out. The last row left stays in.
    pub fn toggle(&mut self, row: usize) {
        if self.contains(row) {
            if self.len() > 1 {
                self.cut(row);
            }
        } else {
            self.add(row..row + 1);
        }
        self.active = row;
        self.anchor = row;
    }

    /// Shift and a click or an arrow: from the anchor to `row`.
    pub fn extend_to(&mut self, row: usize) {
        self.ranges = vec![self.anchor.min(row)..self.anchor.max(row) + 1];
        self.active = row;
    }

    /// Ctrl, Shift and a click: from the anchor to `row` as well as what was
    /// selected.
    pub fn extend_adding(&mut self, row: usize) {
        self.add(self.anchor.min(row)..self.anchor.max(row) + 1);
        self.active = row;
    }

    /// Alt and a click, or Ctrl and an arrow: another line in the edit box,
    /// the same ones selected.
    pub fn activate(&mut self, row: usize) {
        self.active = row;
        self.anchor = row;
    }

    /// Every one of `count` rows; the active one stays.
    pub fn select_all(&mut self, count: usize) {
        self.ranges = if count == 0 { Vec::new() } else { vec![0..count] };
    }

    /// Back inside `count` rows, after lines were removed or undone.
    pub fn clamp(&mut self, count: usize) {
        for range in &mut self.ranges {
            range.end = range.end.min(count);
        }
        self.ranges.retain(|r| !r.is_empty());
        self.active = self.active.min(count.saturating_sub(1));
        self.anchor = self.anchor.min(count.saturating_sub(1));
        if self.ranges.is_empty() && count > 0 {
            self.ranges.push(self.active..self.active + 1);
        }
    }

    /// The selected rows that `other` has too, or those it has not.
    pub(crate) fn parted(&self, other: &Selection, both: bool) -> Vec<Range<usize>> {
        let mut parts = Vec::new();
        for mine in &self.ranges {
            let near = other.ranges.partition_point(|r| r.end <= mine.start);
            let mut from = mine.start;
            for theirs in other.ranges[near..].iter().take_while(|r| r.start < mine.end) {
                let (start, end) = (theirs.start.max(mine.start), theirs.end.min(mine.end));
                parts.push(if both { start..end } else { from..start });
                from = end;
            }
            if !both {
                parts.push(from..mine.end);
            }
        }
        parts.retain(|part| !part.is_empty());
        parts
    }

    fn add(&mut self, new: Range<usize>) {
        self.ranges.push(new);
        self.tidy();
    }

    fn tidy(&mut self) {
        self.ranges.retain(|r| !r.is_empty());
        self.ranges.sort_by_key(|r| r.start);
        self.ranges.dedup_by(|next, kept| {
            let joins = next.start <= kept.end;
            if joins {
                kept.end = kept.end.max(next.end);
            }
            joins
        });
    }

    fn cut(&mut self, row: usize) {
        self.ranges = self
            .ranges
            .iter()
            .flat_map(|r| if r.contains(&row) { [r.start..row, row + 1..r.end] } else { [r.clone(), 0..0] })
            .filter(|r| !r.is_empty())
            .collect();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toggling_joins_and_splits_ranges() {
        let mut selection = Selection::at(3);
        selection.toggle(5);
        selection.toggle(4);
        assert_eq!(selection.ranges(), [3..6]);
        selection.toggle(4);
        assert_eq!(selection.ranges(), [3..4, 5..6]);
        assert!(selection.contains(5) && !selection.contains(4) && !selection.contains(2));
        assert_eq!((selection.len(), selection.active()), (2, 4));
    }

    #[test]
    fn the_last_row_stays_selected() {
        let mut selection = Selection::at(2);
        selection.toggle(2);
        assert_eq!(selection, Selection::at(2));
    }

    #[test]
    fn shift_goes_both_ways_from_the_anchor() {
        let mut selection = Selection::at(5);
        selection.extend_to(8);
        assert_eq!(selection.ranges(), [5..9]);
        selection.extend_to(2);
        assert_eq!((selection.ranges(), selection.active()), (&[2..6][..], 2));
    }

    #[test]
    fn the_active_row_moves_alone() {
        let mut selection = Selection::at(5);
        selection.extend_to(8);
        selection.activate(12);
        assert_eq!((selection.ranges(), selection.active()), (&[5..9][..], 12));
        selection.extend_adding(14);
        assert_eq!((selection.ranges(), selection.active()), (&[5..9, 12..15][..], 14));
        selection.extend_to(10);
        assert_eq!(selection.ranges(), [10..13]);
    }

    #[test]
    fn it_stays_inside_the_file() {
        let mut selection = Selection::at(90);
        selection.extend_to(99);
        selection.clamp(50);
        assert_eq!(selection.ranges(), [49..50]);
        selection.select_all(50);
        assert_eq!(selection.len(), 50);
        selection.clamp(0);
        assert!(selection.is_empty());
    }
}
