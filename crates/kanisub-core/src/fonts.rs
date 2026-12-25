// Copyright 2026 KaniSub contributors
// SPDX-License-Identifier: Apache-2.0

//! Which fonts a script draws with: every face its styles and tags ask for,
//! the characters drawn with it, and where.

use std::collections::{BTreeMap, HashMap};

use crate::{
    document::Document,
    style::Style,
    tags::{Block, Tag, blocks},
};

/// A face as a script asks for one.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Face {
    pub family: String,
    /// 400 is regular and 700 is bold.
    pub weight: i32,
    pub italic: bool,
}

impl Face {
    fn of(style: &Style) -> Self {
        Face { family: plain(&style.font), weight: if style.bold { 700 } else { 400 }, italic: style.italic }
    }

    /// Capitals make no other font.
    fn key(&self) -> Face {
        Face { family: self.family.to_lowercase(), ..self.clone() }
    }
}

/// A font's name without the mark for writing from top to bottom.
fn plain(family: &str) -> String {
    let family = family.trim();
    family.strip_prefix('@').unwrap_or(family).to_owned()
}

/// What is drawn with a face.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Usage {
    pub face: Face,
    /// Those that show, in their order.
    pub characters: Vec<char>,
    /// The rows of the lines, from 0.
    pub lines: Vec<usize>,
    /// The styles that name it.
    pub styles: Vec<String>,
    /// A drawing stands in it. That needs no font.
    pub has_drawing: bool,
}

/// The fonts of a script.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Used {
    /// By their names.
    pub faces: Vec<Usage>,
    /// Styles that lines name and the script does not have, and the rows of
    /// those lines. They are drawn with the style that players take instead.
    pub no_style: Vec<(String, Vec<usize>)>,
}

/// Characters, 256 together: a script has few of all there are.
#[derive(Default)]
struct Characters(BTreeMap<u32, [u64; 4]>);

impl Characters {
    fn add(&mut self, text: &str) {
        let (mut page, mut bits) = (u32::MAX, [0; 4]);
        for character in text.chars().map(u32::from) {
            if character >> 8 != page {
                self.join(page, bits);
                (page, bits) = (character >> 8, [0; 4]);
            }
            bits[(character >> 6 & 3) as usize] |= 1 << (character & 63);
        }
        self.join(page, bits);
    }

    fn join(&mut self, page: u32, bits: [u64; 4]) {
        if bits != [0; 4] {
            let all = self.0.entry(page).or_default();
            all.iter_mut().zip(bits).for_each(|(all, bits)| *all |= bits);
        }
    }

    fn all(&self) -> impl Iterator<Item = char> {
        self.0.iter().flat_map(|(page, bits)| {
            (0..256)
                .filter(|n| bits[n / 64] >> (n % 64) & 1 != 0)
                .filter_map(move |n| char::from_u32(page << 8 | n as u32))
        })
    }
}

/// Whether a character shows as something, or as nothing whatever the font
/// is: one that joins or parts others, or says which way they go.
fn shows(character: char) -> bool {
    !character.is_control()
        && !matches!(
            u32::from(character),
            0xAD | 0x34F | 0x61C | 0x115F..=0x1160 | 0x17B4..=0x17B5 | 0x180B..=0x180F | 0x200B..=0x200F
                | 0x2028..=0x202E | 0x2060..=0x206F | 0x3164 | 0xFE00..=0xFE0F | 0xFEFF | 0xFFA0
                | 0xE0000..=0xE0FFF
        )
}

#[derive(Default)]
struct Gathered {
    characters: Characters,
    lines: Vec<usize>,
    has_drawing: bool,
}

/// The faces so far. Each has a number, as lines name the same few.
#[derive(Default)]
struct Faces {
    numbers: HashMap<Face, usize>,
    all: Vec<(Face, Gathered)>,
}

impl Faces {
    fn number(&mut self, face: &Face) -> usize {
        *self.numbers.entry(face.key()).or_insert_with(|| {
            self.all.push((face.clone(), Gathered::default()));
            self.all.len() - 1
        })
    }

    /// Says that a line draws with a face.
    fn at(&mut self, number: usize, row: usize) -> &mut Gathered {
        let gathered = &mut self.all[number].1;
        if gathered.lines.last() != Some(&row) {
            gathered.lines.push(row);
        }
        gathered
    }
}

/// The number of a line's style, as players find it: the last of the name,
/// else the one called Default, else the first.
struct Styles<'a> {
    all: &'a [Style],
    by_name: HashMap<&'a str, usize>,
}

impl<'a> Styles<'a> {
    fn new(all: &'a [Style]) -> Self {
        Styles { all, by_name: all.iter().enumerate().map(|(at, style)| (style.name.as_str(), at)).collect() }
    }

    fn find(&self, name: &str) -> Option<&'a Style> {
        let name = name.trim().trim_start_matches('*');
        self.by_name.get(name).map(|at| &self.all[*at])
    }

    fn instead(&self) -> Option<&'a Style> {
        self.find("Default").or(self.all.first())
    }
}

/// What the tags of a block make of a face.
fn follow(tags: &[Tag<'_>], face: &mut Face, style: &mut Face, own: &Face, styles: &Styles<'_>) {
    for tag in tags {
        let value = tag.value.trim();
        match tag.name {
            "r" => {
                *style = if value.is_empty() { own.clone() } else { styles.find(value).map_or(own.clone(), Face::of) };
                face.clone_from(style);
            }
            "fn" => face.family = if matches!(value, "" | "0") { style.family.clone() } else { plain(value) },
            "b" => {
                face.weight = match value.parse::<i32>() {
                    Ok(0) => 400,
                    Ok(1) => 700,
                    Ok(weight @ 100..) => weight,
                    _ => style.weight,
                }
            }
            "i" => {
                face.italic = match value.parse::<i32>() {
                    Ok(0) => false,
                    Ok(1) => true,
                    _ => style.italic,
                }
            }
            // These change at once there too.
            "t" => {
                let inside = value.trim_start_matches('(').trim_end_matches(')');
                if let Some(from) = inside.find('\\') {
                    for block in blocks(&format!("{{{}}}", &inside[from..])) {
                        if let Block::Tags(tags) = block {
                            follow(&tags, face, style, own, styles);
                        }
                    }
                }
            }
            _ => {}
        }
    }
}

fn add_text(characters: &mut Characters, text: &str) {
    let mut rest = text;
    while let Some(at) = rest.find('\\') {
        characters.add(&rest[..at]);
        rest = &rest[at + 1..];
        match rest.as_bytes().first() {
            Some(b'N' | b'n') => rest = &rest[1..],
            Some(b'h') => {
                characters.add("\u{a0}");
                rest = &rest[1..];
            }
            _ => characters.add("\\"),
        }
    }
    characters.add(rest);
}

/// The fonts a script draws with. Reads every line: not for the interface's
/// thread. `go_on` hears how much is done, from 0 to 1, and stops it.
pub fn used(document: &Document, mut go_on: impl FnMut(f64) -> bool) -> Option<Used> {
    let all_styles = document.styles();
    let styles = Styles::new(&all_styles);
    let mut faces = Faces::default();
    // The number of the face of each style, for lines without tags.
    let mut of_styles: HashMap<String, usize> = HashMap::new();
    let mut no_style: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    let count = document.len().max(1);
    for (row, (_, line)) in document.iter().enumerate() {
        #[allow(clippy::cast_precision_loss, reason = "a share needs no more")]
        if row % 512 == 0 && !go_on(row as f64 / count as f64) {
            return None;
        }
        if line.comment {
            continue;
        }
        let style = styles.find(&line.style);
        if style.is_none() {
            no_style.entry(line.style.trim().to_owned()).or_default().push(row);
        }
        let own = || style.or(styles.instead()).map_or_else(|| Face::of(&Style::default()), Face::of);
        if !line.text.contains('{') {
            if !line.text.is_empty() {
                let number = match of_styles.get(&*line.style) {
                    Some(number) => *number,
                    None => {
                        let number = faces.number(&own());
                        of_styles.insert(line.style.to_string(), number);
                        number
                    }
                };
                add_text(&mut faces.at(number, row).characters, &line.text);
            }
            continue;
        }
        let own = own();
        let (mut face, mut style) = (own.clone(), own.clone());
        for block in blocks(&line.text) {
            match block {
                Block::Text(text) => {
                    let number = faces.number(&face);
                    add_text(&mut faces.at(number, row).characters, text);
                }
                Block::Drawing(_) => {
                    let number = faces.number(&face);
                    faces.at(number, row).has_drawing = true;
                }
                Block::Tags(tags) => follow(&tags, &mut face, &mut style, &own, &styles),
                Block::Comment(_) => {}
            }
        }
    }
    let mut named: HashMap<Face, Vec<String>> = HashMap::new();
    for style in &all_styles {
        named.entry(Face::of(style).key()).or_default().push(style.name.clone());
    }
    let mut found: Vec<Usage> = faces
        .all
        .into_iter()
        .map(|(face, Gathered { characters, lines, has_drawing })| Usage {
            characters: characters.all().filter(|character| shows(*character)).collect(),
            styles: named.remove(&face.key()).unwrap_or_default(),
            face,
            lines,
            has_drawing,
        })
        .collect();
    found.retain(|usage| !usage.characters.is_empty() || usage.has_drawing);
    found.sort_by_cached_key(|usage| usage.face.key());
    Some(Used { faces: found, no_style: no_style.into_iter().collect() })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        ass,
        document::{Line, Span},
    };

    fn script(lines: &[(&str, &str)]) -> Document {
        let mut document = ass::template();
        document.remove(0..document.len());
        let style = |name: &str, font: &str, bold, italic| Style {
            name: name.into(),
            font: font.into(),
            bold,
            italic,
            ..Style::default()
        };
        document.set_style(0, &style("Default", "Arial", false, false));
        document.set_style(1, &style("Bold", "@Sarabun", true, false));
        document.set_style(2, &style("Unused", "Nobody", false, true));
        let line = |(style, text): &(&str, &str)| {
            (Span::default(), Line { style: (*style).into(), text: (*text).into(), ..Line::default() })
        };
        document.insert(0, lines.iter().map(line));
        document
    }

    fn told(lines: &[(&str, &str)]) -> Vec<String> {
        let used = used(&script(lines), |_| true).unwrap();
        let each = used.faces.iter().map(|usage| {
            let Usage { face, characters, lines, .. } = usage;
            let slant = if face.italic { " italic" } else { "" };
            let characters: String = characters.iter().collect();
            format!("{} {}{slant} {characters:?} {lines:?}", face.family, face.weight)
        });
        each.collect()
    }

    #[test]
    fn faces_of_styles_and_tags() {
        assert_eq!(
            told(&[
                ("Default", "ab\\Nc"),
                ("Bold", "กข{\\b0}ค{\\r}ง{\\rDefault}e{\\i1}f{\\b}g"),
                ("Default", "{\\fnTH Sarabun\\b500}x{\\fn0}y{\\fn}z{\\bord3\\fnarial}w"),
                ("Default", "{\\t(0,100,\\i1\\fs30)}t"),
                ("Default", "{\\b1}{only this}"),
            ]),
            [
                "Arial 400 \"abce\" [0, 1]",
                "Arial 400 italic \"fgt\" [1, 3]",
                "Arial 500 \"wyz\" [2]",
                "Sarabun 400 \"ค\" [1]",
                "Sarabun 700 \"กขง\" [1]",
                "TH Sarabun 500 \"x\" [2]",
            ]
        );
    }

    #[test]
    fn what_shows() {
        assert_eq!(told(&[("Default", "a\\hb\\x\u{200b}\u{feff}\t")]), ["Arial 400 \"\\\\abx\\u{a0}\" [0]"]);
        // One that is a comment, one that is empty, and one drawing.
        let mut document = script(&[("Bold", "x"), ("Default", ""), ("Default", "{\\p1}m 0 0{\\p0}")]);
        document.update(0, |line| line.comment = true);
        let used = used(&document, |_| true).unwrap();
        assert_eq!(used.faces.len(), 1);
        assert!(used.faces[0].has_drawing && used.faces[0].characters.is_empty());
        assert_eq!(used.faces[0].styles, ["Default"]);
    }

    #[test]
    fn styles_that_are_not_there() {
        let document = script(&[("Gone", "a"), ("*Bold", "b"), ("Bold", "{\\rGone}c"), ("Gone", "{\\i1}d")]);
        let used = used(&document, |_| true).unwrap();
        assert_eq!(used.no_style, [("Gone".to_owned(), vec![0, 3])]);
        let faces: Vec<_> = used.faces.iter().map(|usage| (usage.face.family.as_str(), &usage.lines[..])).collect();
        assert_eq!(faces, [("Arial", &[0][..]), ("Arial", &[3]), ("Sarabun", &[1, 2])]);
    }

    #[test]
    fn it_stops() {
        let document = script(&vec![("Default", "a"); 5000]);
        let mut last = -1.0;
        let stopped = used(&document, |share| {
            assert!(share > last);
            last = share;
            share < 0.5
        });
        assert!(stopped.is_none());
        assert_eq!(used(&Document::default(), |_| true).unwrap(), Used::default());
    }
}
