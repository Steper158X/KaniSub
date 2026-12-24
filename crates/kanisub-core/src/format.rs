// Copyright 2026 KaniSub contributors
// SPDX-License-Identifier: Apache-2.0

//! The kinds of files KaniSub reads and writes, and what each cannot hold.

use std::fmt;

use crate::{
    ass::{self, Loaded},
    document::Document,
    plain, srt,
    tags::{Block, blocks},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Ass,
    Ssa,
    Srt,
    Text,
}

/// The text is not of this format at all.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Unreadable(pub Format);

impl fmt::Display for Unreadable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "this is not a file of subtitles in {} format", self.0.extension().to_uppercase())
    }
}

impl std::error::Error for Unreadable {}

/// Something a format has no place for, and in how many lines.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Loss {
    pub kind: LossKind,
    /// 0 when it is not about lines.
    pub lines: usize,
    /// The first of the lines.
    pub first: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LossKind {
    Times,
    /// Whole lines that are comments, or notes in braces.
    Comments,
    EmptyLines,
    /// Tags other than those the format has.
    Tags,
    Drawings,
    /// Styles other than the default one.
    Styles,
    Actors,
    Layers,
    Margins,
    Effects,
    /// Fonts and pictures in the file.
    Attachments,
    /// Data that Aegisub's scripts keep in the file.
    Extradata,
    /// The styles' looks and the script info.
    Script,
}

impl Format {
    /// The format of a file by its name.
    pub fn of(name: &str) -> Option<Self> {
        let extension = name.rsplit_once('.')?.1;
        [Format::Ass, Format::Ssa, Format::Srt, Format::Text]
            .into_iter()
            .find(|format| extension.eq_ignore_ascii_case(format.extension()))
    }

    pub fn extension(self) -> &'static str {
        match self {
            Format::Ass => "ass",
            Format::Ssa => "ssa",
            Format::Srt => "srt",
            Format::Text => "txt",
        }
    }

    /// Reads a file's text. A script is one whatever its name says.
    pub fn read(self, text: &str) -> Result<Loaded, Unreadable> {
        let start = text.trim_start_matches('\u{feff}').trim_start();
        let is_script = start.get(..13).is_some_and(|start| start.eq_ignore_ascii_case("[Script Info]"));
        match self {
            Format::Srt if !is_script => srt::read(text).ok_or(Unreadable(self)),
            // Timecodes have the same extension.
            Format::Text if start.starts_with("# timecode") => Err(Unreadable(self)),
            Format::Text if !is_script => Ok(plain::read(text, &plain::Import::default())),
            _ => ass::read(text).map_err(|_| Unreadable(self)),
        }
    }

    /// The text of the file. What is in [`losses`](Self::losses) is not.
    pub fn write(self, document: &Document) -> String {
        match self {
            Format::Ass if document.is_ssa() => ass::write(&document.to_ass()),
            Format::Ass | Format::Ssa => ass::write(document),
            Format::Srt => srt::write(document),
            Format::Text => plain::write(document),
        }
    }

    /// What writing the document in this format would lose, to ask about
    /// before it is done. SSA is only for files that were SSA.
    pub fn losses(self, document: &Document) -> Vec<Loss> {
        let mut losses: Vec<Loss> = Vec::new();
        let mut lose = |kind, row: usize, lines| match losses.iter_mut().find(|loss| loss.kind == kind) {
            Some(loss) => loss.lines += lines,
            None => losses.push(Loss { kind, lines, first: row }),
        };
        if matches!(self, Format::Ass | Format::Ssa) {
            if self == Format::Ssa {
                let layered = document.iter().enumerate().filter(|(_, (_, line))| line.layer != 0);
                layered.for_each(|(row, _)| lose(LossKind::Layers, row, 1));
            }
            return losses;
        }
        let actors = self == Format::Text && plain::writes_actors(document);
        for (row, (span, line)) in document.iter().enumerate() {
            let mut line_loses = |kind, lost: bool| {
                if lost {
                    lose(kind, row, 1);
                }
            };
            // Nothing is there to miss the rest of the line.
            if line.text.is_empty() {
                line_loses(LossKind::EmptyLines, true);
                continue;
            }
            let blocks = blocks(&line.text);
            let kept_tag = |name: &str, value: &str| {
                self == Format::Srt && (srt::TAGS.contains(&name) || name == "r" && value.is_empty())
            };
            let has = |wanted: fn(&Block<'_>) -> bool| blocks.iter().any(wanted);
            let comment = self == Format::Srt && line.comment;
            line_loses(LossKind::Comments, comment || has(|block| matches!(block, Block::Comment(_))));
            if comment {
                continue;
            }
            line_loses(LossKind::EmptyLines, self == Format::Srt && srt::to_srt(&line.text).is_empty());
            let other = |block: &Block<'_>| matches!(block, Block::Tags(tags) if tags.iter().any(|tag| !kept_tag(tag.name, tag.value)));
            line_loses(LossKind::Tags, blocks.iter().any(other));
            line_loses(LossKind::Drawings, has(|block| matches!(block, Block::Drawing(_))));
            line_loses(LossKind::Times, self == Format::Text && (span.start, span.end) != (0, 0));
            line_loses(LossKind::Styles, &*line.style != "Default");
            line_loses(LossKind::Actors, !actors && !line.actor.is_empty());
            line_loses(LossKind::Layers, line.layer != 0);
            line_loses(LossKind::Margins, line.margins != [0; 3]);
            line_loses(LossKind::Effects, !line.effect.is_empty());
        }
        for section in document.sections() {
            if section.text.trim().is_empty() {
                continue;
            }
            if section.is("Fonts") || section.is("Graphics") {
                lose(LossKind::Attachments, 0, 0);
            } else if section.is("Aegisub Extradata") {
                lose(LossKind::Extradata, 0, 0);
            }
        }
        // An imported file has only what KaniSub put around it.
        if !document.same_script(&ass::template()) {
            lose(LossKind::Script, 0, 0);
        }
        losses
    }
}
