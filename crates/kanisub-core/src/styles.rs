// Copyright 2026 KaniSub contributors
// SPDX-License-Identifier: Apache-2.0

//! Styles as a list: the order they are in, those stored in a `.sty` file of
//! Aegisub's, and a new name for one in all that names it.

use std::ops::Range;

use crate::{
    document::Document,
    style::{Layout, Style},
    tags::{TokenKind, mark_drawings, tokenize},
};

/// The styles of a `.sty` file, which holds rows of an ASS file's section of
/// styles and nothing else. Other rows are passed over.
pub fn read(text: &str) -> Vec<Style> {
    text.trim_start_matches('\u{FEFF}').lines().filter_map(Style::parse).collect()
}

/// The `.sty` file of these styles, as Aegisub writes it.
pub fn write(styles: &[Style]) -> String {
    let mut text = String::from('\u{FEFF}');
    for style in styles {
        text.push_str(&style.row());
        text.push('\n');
    }
    text
}

/// Where the style of this name is. Capitals make no other name.
pub fn find(styles: &[Style], name: &str) -> Option<usize> {
    styles.iter().position(|style| is_same(&style.name, name))
}

/// Whether two names cannot be told apart in one list.
pub fn is_same(one: &str, other: &str) -> bool {
    one.eq_ignore_ascii_case(other)
}

impl Style {
    /// Reads a whole `Style:` row of an ASS file.
    pub fn parse(row: &str) -> Option<Style> {
        let (row, layout) = (row.trim(), Layout::new(None, false));
        layout.fits(row).then(|| layout.read(row)).flatten()
    }

    /// The row of an ASS file.
    pub fn row(&self) -> String {
        Layout::new(None, false).write(self, "")
    }
}

/// How styles move in their list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Move {
    Up,
    Down,
    Top,
    Bottom,
}

impl Move {
    pub const EACH: [Move; 4] = [Move::Up, Move::Down, Move::Top, Move::Bottom];

    /// Which style comes where when those in `rows` move, and where they are
    /// then; `None` when they cannot go there.
    pub fn order(self, count: usize, rows: &Range<usize>) -> Option<(Vec<usize>, Range<usize>)> {
        let to = match self {
            _ if rows.is_empty() || rows.end > count => return None,
            Move::Up => rows.start.checked_sub(1)?,
            Move::Top if rows.start > 0 => 0,
            Move::Down if rows.end < count => rows.start + 1,
            Move::Bottom if rows.end < count => count - rows.len(),
            _ => return None,
        };
        let mut order: Vec<_> = (0..count).filter(|row| !rows.contains(row)).collect();
        order.splice(to..to, rows.clone());
        Some((order, to..to + rows.len()))
    }
}

/// Which style comes where when they are sorted by their names; `None` when
/// they are already.
pub fn sorted(styles: &[Style]) -> Option<Vec<usize>> {
    let mut order: Vec<_> = (0..styles.len()).collect();
    order.sort_by(|&a, &b| styles[a].name.cmp(&styles[b].name));
    (!order.is_sorted()).then_some(order)
}

/// Where the names are that `\r` tags go back to, also in a `\t`.
fn resets(text: &str) -> Vec<Range<usize>> {
    if !text.contains("\\r") {
        return Vec::new();
    }
    let mut tokens = tokenize(text, false);
    mark_drawings(text, &mut tokens);
    let mut found = Vec::new();
    for (at, token) in tokens.iter().enumerate() {
        if token.kind != TokenKind::TagName || token.text(text) != "r" {
            continue;
        }
        let ends = |kind| matches!(kind, TokenKind::TagStart | TokenKind::BlockEnd);
        let end = tokens[at + 1..].iter().find(|token| ends(token.kind)).map_or(text.len(), |token| token.start);
        // A name may have brackets of its own; one too many is that of a `\t`.
        let mut depth = 0;
        let value = &text[token.end..end];
        let value = &value[..value
            .find(|c| {
                depth += i32::from(c == '(') - i32::from(c == ')');
                depth < 0
            })
            .unwrap_or(value.len())];
        let start = token.end + (value.len() - value.trim_start().len());
        found.push(start..start + value.trim().len());
    }
    found
}

/// The text with another style in its `\r` tags; `None` when none is `old`.
fn with_resets(text: &str, old: &str, new: &str) -> Option<String> {
    let mut found = resets(text);
    found.retain(|name| text[name.clone()] == *old);
    let mut text = (!found.is_empty()).then(|| text.to_owned())?;
    found.into_iter().rev().for_each(|name| text.replace_range(name, new));
    Some(text)
}

impl Document {
    /// How many lines have this style or go back to it with a `\r`.
    pub fn lines_with_style(&self, name: &str) -> usize {
        let has = |text: &str| resets(text).into_iter().any(|reset| text[reset] == *name);
        self.iter().filter(|(_, line)| *line.style == *name || has(&line.text)).count()
    }

    /// Gives the lines of the style `old`, and the `\r` tags that go back to
    /// it, the name `new`. The style itself stays.
    pub fn rename_style(&mut self, old: &str, new: &str) {
        let changes: Vec<_> = self
            .iter()
            .enumerate()
            .filter_map(|(row, (_, line))| {
                let (is_of, text) = (*line.style == *old, with_resets(&line.text, old, new));
                (is_of || text.is_some()).then_some((row, is_of, text))
            })
            .collect();
        let name: std::sync::Arc<str> = new.into();
        for (row, is_of, text) in changes {
            self.update(row, |line| {
                if is_of {
                    line.style = name.clone();
                }
                if let Some(text) = text {
                    line.text = text.into();
                }
            });
        }
    }

    /// Puts in style number `order[n]` as number `n`, with its row as it was
    /// written.
    pub fn arrange_styles(&mut self, order: &[usize]) {
        let styles = self.styles();
        let is_whole = order.len() == styles.len() && {
            let mut each = order.to_vec();
            each.sort_unstable();
            each.into_iter().eq(0..styles.len())
        };
        if is_whole && !order.is_sorted() {
            self.reorder_styles(order, &styles);
        }
    }
}
