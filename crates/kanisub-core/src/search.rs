//! Finding, replacing, and choosing lines by what is in them.
//!
//! What is found is the same as in Aegisub; where it is not, on purpose, is in
//! `docs/decisions/find-and-replace.md`.

use std::{borrow::Cow, ops::Range};

use fancy_regex::{Captures, Regex, RegexBuilder};
use icu_normalizer::ComposingNormalizerBorrowed;

use crate::{
    document::{Document, Line},
    selection::Selection,
};

/// Where in a line to look, in the order of Aegisub's dialogs.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Part {
    #[default]
    Text,
    Style,
    Actor,
    Effect,
}

impl Part {
    pub const EACH: [Part; 4] = [Part::Text, Part::Style, Part::Actor, Part::Effect];

    pub fn of(self, line: &Line) -> &str {
        match self {
            Part::Text => &line.text,
            Part::Style => &line.style,
            Part::Actor => &line.actor,
            Part::Effect => &line.effect,
        }
    }

    fn set(self, line: &mut Line, text: String) {
        let place = match self {
            Part::Text => &mut line.text,
            Part::Style => &mut line.style,
            Part::Actor => &mut line.actor,
            Part::Effect => &mut line.effect,
        };
        *place = text.into();
    }
}

/// How a text is compared with what is looked for.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Way {
    /// It is the whole text.
    Exact,
    #[default]
    Contains,
    Regex,
}

/// What to look for.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Query {
    pub find: String,
    pub part: Part,
    pub way: Way,
    pub match_case: bool,
    pub skip_comments: bool,
    /// Finds words that tags are in the middle of, and nothing in the tags.
    pub skip_tags: bool,
}

/// Why nothing could be looked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Wrong {
    /// It is no regular expression, and what is wrong with it.
    Pattern(String),
    /// A regular expression that takes too long.
    Slow,
}

/// Steps a regular expression may take in one text. A thousand times as many
/// as one needs that works.
const STEPS: usize = 200_000;

enum How {
    /// Without its letter case, unless that matters.
    Words(Vec<char>),
    Regex(Box<Regex>),
}

/// Looks for one [`Query`].
pub struct Finder {
    query: Query,
    how: How,
}

/// Letters without their case, as Unicode folds them: `ß` is `ss`, and all
/// forms of one Greek letter are one.
fn fold(c: char, mut take: impl FnMut(char)) {
    match c {
        '\0'..='\u{7F}' => take(c.to_ascii_lowercase()),
        // Thai has no case; and a Turkish i without its dot stays another one.
        '\u{E00}'..='\u{E7F}' | 'ı' => take(c),
        _ => c.to_lowercase().flat_map(char::to_uppercase).flat_map(char::to_lowercase).for_each(take),
    }
}

fn composed(text: &str) -> Cow<'_, str> {
    if text.is_ascii() {
        return Cow::Borrowed(text);
    }
    ComposingNormalizerBorrowed::new_nfc().normalize(text)
}

/// Where `raw` is as far along as `at` bytes of its composed form; the place
/// before when that is inside of a letter with its marks.
fn uncomposed(raw: &str, at: usize) -> usize {
    let places = raw.char_indices().map(|(place, _)| place).chain([raw.len()]);
    // The marks of a letter can come in any order: the longest that is not
    // more than was asked for.
    places.take_while(|place| composed(&raw[..*place]).len() <= at).last().unwrap_or(0)
}

/// A text without its blocks of tags, and where its pieces were.
struct Bare {
    text: String,
    /// Where each piece starts, in the bare text and in the whole one.
    pieces: Vec<(usize, usize)>,
}

impl Bare {
    fn new(text: &str) -> Self {
        let mut bare = Bare { text: String::with_capacity(text.len()), pieces: Vec::new() };
        let mut from = 0;
        let mut take = |piece: Range<usize>| {
            if !piece.is_empty() {
                bare.pieces.push((bare.text.len(), piece.start));
                bare.text.push_str(&text[piece]);
            }
        };
        while let Some(open) = text[from..].find('{').map(|at| from + at) {
            // One that never ends is text.
            let Some(end) = text[open..].find('}').map(|at| open + at + 1) else { break };
            take(from..open);
            from = end;
        }
        take(from..text.len());
        bare
    }

    /// Where a place in the whole text is in the bare one.
    fn place(&self, at: usize) -> usize {
        let after = self.pieces.partition_point(|piece| piece.1 <= at);
        let Some((bare, whole)) = after.checked_sub(1).map(|n| self.pieces[n]) else { return 0 };
        let end = self.pieces.get(after).map_or(self.text.len(), |piece| piece.0);
        (bare + at - whole).min(end)
    }

    /// Where a part of the bare text is in the whole one: with the tags in its
    /// middle and without those around it.
    fn whole(&self, part: Range<usize>, length: usize) -> Range<usize> {
        let of = |after: usize, at: usize| {
            let piece = after.checked_sub(1).map(|n| self.pieces[n]);
            piece.map_or(length, |(bare, whole)| whole + at - bare)
        };
        let start = if part.start == self.text.len() {
            length
        } else {
            of(self.pieces.partition_point(|piece| piece.0 <= part.start), part.start)
        };
        if part.is_empty() {
            return start..start;
        }
        start..of(self.pieces.partition_point(|piece| piece.0 < part.end), part.end)
    }
}

/// What was found: where, and what goes there instead when that was asked.
struct Hit {
    range: Range<usize>,
    with: Option<String>,
}

impl Finder {
    pub fn new(query: Query) -> Result<Self, Wrong> {
        let how = if query.way == Way::Regex {
            let mut builder = RegexBuilder::new(&query.find);
            let built = builder.case_insensitive(!query.match_case).backtrack_limit(STEPS).build();
            How::Regex(Box::new(built.map_err(|error| Wrong::Pattern(error.to_string()))?))
        } else {
            let mut wanted = Vec::new();
            for c in composed(&query.find).chars() {
                if query.match_case { wanted.push(c) } else { fold(c, |c| wanted.push(c)) }
            }
            How::Words(wanted)
        };
        Ok(Finder { query, how })
    }

    pub fn query(&self) -> &Query {
        &self.query
    }

    /// The first place in `text` from `start` on that has it, in bytes.
    pub fn find(&self, text: &str, start: usize) -> Result<Option<Range<usize>>, Wrong> {
        Ok(self.hit(text, start, start, None)?.map(|hit| hit.range))
    }

    /// `last` is where the text before the match begins for a replacement.
    fn hit(&self, text: &str, start: usize, last: usize, with: Option<&Template>) -> Result<Option<Hit>, Wrong> {
        let whole = composed(text);
        if let Cow::Owned(whole) = &whole {
            // Letters and marks that are not as they are looked for.
            let before = |at: usize| composed(&text[..at]).len().min(whole.len());
            // From inside of a letter with its marks it goes on after it.
            let on = |mut at: usize| {
                while !whole.is_char_boundary(at) {
                    at += 1;
                }
                at
            };
            let hit = self.hit_in(whole, on(before(start)), on(before(last)), with)?;
            return Ok(hit.map(|hit| {
                let start = uncomposed(text, hit.range.start);
                Hit { range: start..uncomposed(text, hit.range.end).max(start), with: hit.with }
            }));
        }
        self.hit_in(text, start, last, with)
    }

    fn hit_in(&self, text: &str, start: usize, last: usize, with: Option<&Template>) -> Result<Option<Hit>, Wrong> {
        if !self.query.skip_tags || !text.contains('{') {
            return self.hit_bare(text, start, last, with);
        }
        let bare = Bare::new(text);
        let hit = self.hit_bare(&bare.text, bare.place(start), bare.place(last), with)?;
        Ok(hit.map(|hit| Hit { range: bare.whole(hit.range, text.len()), with: hit.with }))
    }

    fn hit_bare(&self, text: &str, start: usize, last: usize, with: Option<&Template>) -> Result<Option<Hit>, Wrong> {
        match &self.how {
            How::Words(wanted) => {
                let range = self.words(text, start, wanted);
                Ok(range.map(|range| Hit { range, with: with.map(|with| with.plain.clone()) }))
            }
            How::Regex(regex) => {
                let slow = |_| Wrong::Slow;
                let Some(with) = with else {
                    let found = regex.find_from_pos(text, start).map_err(slow)?;
                    return Ok(found.map(|found| Hit { range: found.start()..found.end(), with: None }));
                };
                let found = regex.captures_from_pos(text, start).map_err(slow)?;
                Ok(found.and_then(|found| {
                    let range = found.get(0).map(|all| all.start()..all.end())?;
                    let with = with.fill(&found, &text[last.min(range.start)..range.start], &text[range.end..]);
                    Some(Hit { range, with: Some(with) })
                }))
            }
        }
    }

    fn words(&self, text: &str, start: usize, wanted: &[char]) -> Option<Range<usize>> {
        let same = |from: usize| -> Option<usize> {
            let mut left = wanted;
            let mut chars = text[from..].char_indices();
            while !left.is_empty() {
                let (at, c) = chars.next()?;
                let mut fits = true;
                let mut take = |c| match left.split_first() {
                    Some((first, rest)) if *first == c => left = rest,
                    _ => fits = false,
                };
                if self.query.match_case {
                    take(c)
                } else {
                    fold(c, take)
                }
                if !fits {
                    return None;
                }
                if left.is_empty() {
                    return Some(from + at + c.len_utf8());
                }
            }
            Some(from)
        };
        if self.query.way == Way::Exact {
            return same(start).filter(|end| *end == text.len()).map(|end| start..end);
        }
        if self.query.match_case {
            // The library looks for all of it at once.
            let wanted = &*composed(&self.query.find);
            return text[start..].find(wanted).map(|at| start + at..start + at + wanted.len());
        }
        let places = text[start..].char_indices().map(|(at, _)| start + at).chain([text.len()]);
        places.into_iter().find_map(|from| same(from).map(|end| from..end))
    }

    /// `text` with everything found replaced, and how often that was.
    fn replaced(&self, text: &str, with: &Template) -> Result<Option<(String, usize)>, Wrong> {
        // Going on is counted in the text that is searched: in the text as it
        // is, a step into a letter with its marks or into a tag is no step.
        let whole = composed(text);
        let bare = (self.query.skip_tags && whole.contains('{')).then(|| Bare::new(&whole));
        let inner = bare.as_ref().map_or(&*whole, |bare| &bare.text);
        let place = |range: Range<usize>| {
            let range = bare.as_ref().map_or(range.clone(), |bare| bare.whole(range, whole.len()));
            match &whole {
                Cow::Borrowed(_) => range,
                Cow::Owned(_) => uncomposed(text, range.start)..uncomposed(text, range.end),
            }
        };
        let (mut out, mut count, mut taken) = (String::new(), 0, 0);
        let (mut last, mut from) = (0, 0);
        while let Some(hit) = self.hit_bare(inner, from, last, Some(with))? {
            let range = place(hit.range.clone());
            count += 1;
            out.push_str(&text[taken..range.start.max(taken)]);
            out.push_str(&hit.with.unwrap_or_default());
            taken = range.end.max(taken);
            (last, from) = (hit.range.end, hit.range.end);
            if hit.range.is_empty() {
                // Where nothing was found, the same nothing is not found again.
                let Some(c) = inner[from..].chars().next() else { break };
                from += c.len_utf8();
            }
        }
        Ok((count > 0).then(|| (out + &text[taken..], count)))
    }

    fn takes(&self, line: &Line) -> bool {
        !(self.query.skip_comments && line.comment)
    }
}

/// What to put in the place of what was found. In a regular expression `$1`
/// and `\1` stand for the first group and `$&` for all of it, as in Aegisub.
pub struct Template {
    plain: String,
    parts: Vec<Fill>,
}

#[derive(Debug, Clone, PartialEq)]
enum Fill {
    Text(String),
    Group(usize),
    Named(String),
    LastGroup,
    Before,
    After,
    /// Of the next letter, or of all until [`Fill::AsIs`].
    Case {
        upper: bool,
        all: bool,
    },
    AsIs,
}

impl Template {
    /// In the text of a line `\n` gives a new row, `\N`.
    pub fn new(with: &str, query: &Query) -> Self {
        let is_text = query.part == Part::Text;
        let parts = if query.way == Way::Regex { Template::read(with, is_text) } else { Vec::new() };
        Template { plain: with.to_owned(), parts }
    }

    fn read(with: &str, is_text: bool) -> Vec<Fill> {
        let mut parts: Vec<Fill> = Vec::new();
        fn text(parts: &mut Vec<Fill>, c: char) {
            if let Some(Fill::Text(last)) = parts.last_mut() {
                last.push(c);
            } else {
                parts.push(Fill::Text(c.into()));
            }
        }
        let digits = |text: &str| text.bytes().take_while(u8::is_ascii_digit).count();
        let mut rest = with;
        while let Some(c) = rest.chars().next() {
            rest = &rest[c.len_utf8()..];
            let next = rest.chars().next();
            match (c, next) {
                ('$', Some('&')) => parts.push(Fill::Group(0)),
                ('$', Some('`')) => parts.push(Fill::Before),
                ('$', Some('\'')) => parts.push(Fill::After),
                ('$', Some('$')) => text(&mut parts, '$'),
                ('$', Some('+')) if !rest.starts_with("+{") => parts.push(Fill::LastGroup),
                ('$', Some('0'..='9')) => {
                    let end = digits(rest);
                    parts.push(Fill::Group(rest[..end].parse().unwrap_or(usize::MAX)));
                    rest = &rest[end..];
                    continue;
                }
                ('$', Some('{' | '+')) => {
                    let name = rest.trim_start_matches('+').strip_prefix('{').and_then(|name| name.split_once('}'));
                    match name {
                        Some((name, after)) if !name.is_empty() => {
                            parts.push(name.parse().map_or_else(|_| Fill::Named(name.to_owned()), Fill::Group));
                            rest = after;
                        }
                        _ => text(&mut parts, '$'),
                    }
                    continue;
                }
                ('\\', Some(next)) => match next {
                    '1'..='9' => parts.push(Fill::Group(next as usize - '0' as usize)),
                    // A line of the script stays one line of the file.
                    'n' if is_text => "\\N".chars().for_each(|c| text(&mut parts, c)),
                    'n' | 'r' | 'f' | 'v' | 'a' | 'e' => {}
                    't' => text(&mut parts, '\t'),
                    'l' | 'u' | 'L' | 'U' => {
                        parts.push(Fill::Case { upper: next.eq_ignore_ascii_case(&'u'), all: next.is_uppercase() });
                    }
                    'E' => parts.push(Fill::AsIs),
                    'x' => {
                        let code = &rest[1..];
                        let (code, after) = match code.strip_prefix('{').and_then(|code| code.split_once('}')) {
                            Some(both) => both,
                            None => code.split_at(code.bytes().take(2).take_while(u8::is_ascii_hexdigit).count()),
                        };
                        if let Some(c) = u32::from_str_radix(code, 16).ok().and_then(char::from_u32) {
                            text(&mut parts, c);
                            rest = after;
                            continue;
                        }
                        text(&mut parts, 'x');
                    }
                    other => text(&mut parts, other),
                },
                _ => {
                    text(&mut parts, c);
                    continue;
                }
            }
            rest = &rest[next.map_or(0, char::len_utf8)..];
        }
        parts
    }

    fn fill(&self, found: &Captures<str>, before: &str, after: &str) -> String {
        let mut out = String::new();
        let (mut one, mut all) = (None, None);
        let group = |n: usize| found.get(n).map_or("", |group| group.as_str());
        for part in &self.parts {
            let text = match part {
                Fill::Text(text) => text,
                Fill::Group(n) => group(*n),
                Fill::Named(name) => found.name(name).map_or("", |group| group.as_str()),
                Fill::LastGroup => (1..found.len()).rev().map(group).find(|text| !text.is_empty()).unwrap_or(""),
                Fill::Before => before,
                Fill::After => after,
                Fill::Case { upper, all: false } => {
                    one = Some(*upper);
                    continue;
                }
                Fill::Case { upper, .. } => {
                    all = Some(*upper);
                    continue;
                }
                Fill::AsIs => {
                    (one, all) = (None, None);
                    continue;
                }
            };
            if one.is_none() && all.is_none() {
                out.push_str(text);
                continue;
            }
            for c in text.chars() {
                match one.take().or(all) {
                    Some(true) => out.extend(c.to_uppercase()),
                    Some(false) => out.extend(c.to_lowercase()),
                    None => out.push(c),
                }
            }
        }
        out
    }
}

/// How many lines are looked at between two questions whether to go on.
pub(crate) const TURN: usize = 256;

/// The next place after `from`, a row and a place in its text, going round
/// the end. Only in the selected lines when `within` has more than one. What
/// comes before `from` in its own line comes last.
///
/// Of a style or a name there is one in a line: the next one is in another
/// line. `goes_on` is asked now and then.
pub fn next(
    document: &Document,
    finder: &Finder,
    from: (usize, usize),
    within: Option<&Selection>,
    goes_on: impl Fn() -> bool,
) -> Result<Option<(usize, Range<usize>)>, Wrong> {
    let count = document.len();
    let within = within.filter(|selection| selection.len() > 1);
    let is_text = finder.query.part == Part::Text;
    for step in usize::from(!is_text)..=count {
        if step % TURN == TURN - 1 && !goes_on() {
            return Err(Wrong::Slow);
        }
        let row = (from.0 + step) % count.max(1);
        let Some(line) = document.line(row).filter(|line| finder.takes(line)) else { continue };
        if within.is_some_and(|selection| !selection.contains(row)) {
            continue;
        }
        let text = finder.query.part.of(line);
        let mut start = if step == 0 && is_text { from.1.min(text.len()) } else { 0 };
        while let Some(found) = finder.find(text, start)? {
            if step == 0 && found.is_empty() && found.start == from.1 {
                // An empty one where the caret is was found the last time.
                let Some(c) = text[start..].chars().next() else { break };
                start += c.len_utf8();
                continue;
            }
            if step == count && is_text && found.end > from.1 {
                break;
            }
            return Ok(Some((row, found)));
        }
    }
    Ok(None)
}

/// What to do about the text of a line that is to be replaced.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Replaced {
    /// The selection was not what is looked for: it is here, to be seen first.
    Show(Range<usize>),
    /// The new text, and where in it the replacement is.
    Done(String, Range<usize>),
}

/// Replaces what is selected in the line, when that is what is looked for.
pub fn replace(
    line: &Line,
    selected: Range<usize>,
    finder: &Finder,
    with: &Template,
) -> Result<Option<Replaced>, Wrong> {
    if !finder.takes(line) {
        return Ok(None);
    }
    let part = finder.query.part;
    let text = part.of(line);
    let is_text = part == Part::Text;
    let start = if is_text { selected.start.min(text.len()) } else { 0 };
    let Some(hit) = finder.hit(text, start, start, Some(with))? else { return Ok(None) };
    if is_text && hit.range != selected {
        return Ok(Some(Replaced::Show(hit.range)));
    }
    let new = hit.with.unwrap_or_default();
    let end = hit.range.start + new.len();
    let text = [&text[..hit.range.start], &new, &text[hit.range.end..]].concat();
    Ok(Some(Replaced::Done(text, hit.range.start..end)))
}

/// Puts what [`replace`] gave in its line.
pub fn put(line: &mut Line, part: Part, text: String) {
    part.set(line, text);
}

/// Replaces everything found, in all lines or in those `within`; how many
/// there were. After an error the document is as it was.
pub fn replace_all(
    document: &mut Document,
    finder: &Finder,
    with: &Template,
    within: Option<&Selection>,
    goes_on: impl Fn() -> bool,
) -> Result<usize, Wrong> {
    let part = finder.query.part;
    let (mut total, mut changes) = (0, Vec::new());
    for (row, (_, line)) in document.iter().enumerate() {
        if row % TURN == TURN - 1 && !goes_on() {
            return Err(Wrong::Slow);
        }
        if !finder.takes(line) || within.is_some_and(|selection| !selection.contains(row)) {
            continue;
        }
        if let Some((text, count)) = finder.replaced(part.of(line), with)? {
            total += count;
            changes.push((row, text));
        }
    }
    for (row, text) in changes {
        document.update(row, |line| part.set(line, text));
    }
    Ok(total)
}

/// Which lines there are to choose from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Kinds {
    pub dialogues: bool,
    pub comments: bool,
}

/// The rows that have it, or those that do not.
pub fn rows(
    document: &Document,
    finder: &Finder,
    kinds: Kinds,
    has: bool,
    goes_on: impl Fn() -> bool,
) -> Result<Vec<Range<usize>>, Wrong> {
    let mut rows: Vec<Range<usize>> = Vec::new();
    for (row, (_, line)) in document.iter().enumerate() {
        if row % TURN == TURN - 1 && !goes_on() {
            return Err(Wrong::Slow);
        }
        let is_kind = if line.comment { kinds.comments } else { kinds.dialogues };
        if is_kind && finder.find(finder.query.part.of(line), 0)?.is_some() == has {
            match rows.last_mut() {
                Some(last) if last.end == row => last.end += 1,
                _ => rows.push(row..row + 1),
            }
        }
    }
    Ok(rows)
}

/// What to do with the selection there is.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Choose {
    #[default]
    Set,
    Add,
    Remove,
    Keep,
}

impl Choose {
    pub const EACH: [Choose; 4] = [Choose::Set, Choose::Add, Choose::Remove, Choose::Keep];

    /// The selection it makes with these rows, and how many lines that sets,
    /// adds or takes away. The active line stays when it is still selected;
    /// else it is the first one that is.
    pub fn apply(self, selection: &Selection, rows: Vec<Range<usize>>) -> (Selection, usize) {
        let new = Selection::of(rows, selection.active());
        let before = selection.len();
        let (new, count) = match self {
            Choose::Set => (new.ranges().to_vec(), new.len()),
            Choose::Add => {
                let both = Selection::of([selection.ranges(), new.ranges()].concat(), 0);
                (both.ranges().to_vec(), both.len() - before)
            }
            Choose::Remove | Choose::Keep => {
                let left = selection.parted(&new, self == Choose::Keep);
                let count = before - left.iter().map(ExactSizeIterator::len).sum::<usize>();
                (left, count)
            }
        };
        let active = selection.active();
        let is_in = new.iter().any(|rows| rows.contains(&active));
        let active = if is_in { active } else { new.first().map_or(active, |rows| rows.start) };
        (Selection::of(new, active), count)
    }
}
