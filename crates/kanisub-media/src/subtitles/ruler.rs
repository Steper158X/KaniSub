//! How far lines reach on the picture, also where they leave it.

use std::collections::HashMap;
use std::sync::Arc;

use kanisub_core::attachment::Font;
use kanisub_core::document::{Document, Line};
use kanisub_core::spelling::Speller;
use kanisub_core::style::Style;
use kanisub_core::width;

use super::libass::Ink;
use super::stage::{carried, fonts_of, header};
use super::{Libass, SubtitleRenderer, families};
use crate::missing::Missing;

/// libass draws nothing outside its frame. So the picture gets this many times
/// its width more at each side, and the margins of every line the same: the
/// text is as it was, with nothing cut off.
const BESIDE: i32 = 8;

/// From where to where the letters of a line are, in parts of the picture's
/// width from its left side.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reach {
    pub left: f64,
    pub right: f64,
}

impl Reach {
    /// Whether letters are cut off at a side of the picture.
    pub fn is_outside(self) -> bool {
        self.left < -width::TOLERANCE || self.right > 1.0 + width::TOLERANCE
    }
}

/// What came of breaking a line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fitted {
    /// It is inside the picture, or nobody can tell.
    AsItWas,
    /// Its text, and how many rows that has.
    Broken(String, usize),
    /// A word of it alone is too wide.
    Impossible,
}

/// Measures the lines of a script, each as if it was alone.
pub struct Ruler {
    libass: Libass,
    script: Document,
    styles: Vec<Style>,
    attached: Arc<Vec<Font>>,
    /// Of the picture.
    size: (usize, usize),
    /// The width the margins are in.
    across: i32,
    /// Whether fonts are there, by their names.
    found: HashMap<String, bool>,
}

impl Ruler {
    pub fn new() -> Result<Self, Missing> {
        Ok(Ruler {
            libass: Libass::new()?,
            script: Document::default(),
            styles: Vec::new(),
            attached: Arc::default(),
            size: (0, 0),
            across: 0,
            found: HashMap::new(),
        })
    }

    /// Goes on with the styles and fonts of `script`, those that came with it,
    /// and a picture of this size. False when nothing of it is new: every
    /// answer stays right.
    pub fn set(&mut self, script: &Document, attached: &Arc<Vec<Font>>, size: (usize, usize)) -> bool {
        let same = script.same_script(&self.script);
        let same_attached = Arc::ptr_eq(attached, &self.attached) || *attached == self.attached;
        if same && same_attached && size == self.size {
            return false;
        }
        if !same_attached || !fonts_of(script).eq(fonts_of(&self.script)) {
            self.libass.set_fonts(&carried(script), attached);
            self.found.clear();
        }
        self.script = script.without_lines();
        self.attached = attached.clone();
        self.size = size;
        self.styles = script.styles();
        // What libass takes when the script does not say.
        let (width, height) = width::resolution(script).unwrap_or((384, 288));
        self.across = width;
        let mut wide = self.script.clone();
        let mut set = |key, value: i32| wide.set_value("Script Info", key, Some(&value.to_string()));
        let times = 1 + 2 * BESIDE;
        set("PlayResX", width.saturating_mul(times));
        set("PlayResY", height);
        let layout = script.value("Script Info", "LayoutResX").and_then(|value| value.parse::<i32>().ok());
        if let Some(layout) = layout {
            set("LayoutResX", layout.saturating_mul(times));
        }
        self.libass.start(&header(&wide));
        true
    }

    /// Where the letters of a line are. None for one that cannot be judged:
    /// a sign, a drawing, or one with a font that is not here.
    pub fn reach(&mut self, line: &Line) -> Option<Reach> {
        if !width::is_judged(line, &self.styles) || !self.has_fonts(line) {
            return None;
        }
        let ink = self.ink(line)?;
        let left = ink.iter().map(|ink| ink.left).min()?;
        let right = ink.iter().map(|ink| ink.right).max()?;
        let part = |pixels: i32| f64::from(pixels) / self.size.0 as f64;
        Some(Reach { left: part(left), right: part(right) })
    }

    /// The letters of a line, in pixels from the left of the picture.
    fn ink(&mut self, line: &Line) -> Option<Vec<Ink>> {
        let style = width::style_of(&self.styles, &line.style)?;
        let beside = self.across.saturating_mul(BESIDE);
        let [left, right] = width::margins(line, style).map(|margin| margin.saturating_add(beside));
        let line = Line { margins: [left, right, line.margins[2]], ..line.clone() };
        let (width, height) = self.size;
        let mut ink = self.libass.ink(&line, (width * (1 + 2 * BESIDE as usize), height));
        for ink in &mut ink {
            ink.left -= width as i32 * BESIDE;
            ink.right -= width as i32 * BESIDE;
        }
        Some(ink)
    }

    /// Breaks a line that is outside of the picture with `\\N` at the edges of
    /// words, so that it fits between its margins.
    pub fn fit(&mut self, line: &Line, speller: &Speller) -> Fitted {
        if !self.reach(line).is_some_and(Reach::is_outside) {
            return Fitted::AsItWas;
        }
        let breaks = speller.breaks(&line.text);
        let marked = Line { text: breaks.marked().into(), ..line.clone() };
        let Some(ink) = self.ink(&marked) else { return Fitted::Impossible };
        let Some(style) = width::style_of(&self.styles, &line.style) else {
            return Fitted::Impossible;
        };
        let [left, right] = width::margins(line, style).map(f64::from);
        let mut pieces = vec![None; breaks.count()];
        for ink in ink {
            // libass has the red first.
            let [_, red, green, blue] = ink.colour.to_be_bytes();
            let piece = (u32::from_be_bytes([0, blue, green, red]) as usize).wrapping_sub(1);
            if piece < pieces.len() {
                let (from, to) = pieces[piece].unwrap_or((f64::MAX, f64::MIN));
                pieces[piece] = Some((from.min(ink.left.into()), to.max(ink.right.into())));
            }
        }
        let across = f64::from(self.across);
        let room = (across - left - right) / across * self.size.0 as f64;
        // What is asked of libass is where letters are seen. The room a row
        // takes is a little more.
        for part in [0.985, 0.95] {
            let Some(broken) = breaks.fit(&pieces, room * part) else { continue };
            let line = Line { text: broken.text.as_str().into(), ..line.clone() };
            if self.reach(&line).is_some_and(|reach| !reach.is_outside()) {
                return Fitted::Broken(broken.text, broken.rows);
            }
        }
        Fitted::Impossible
    }

    fn has_fonts(&mut self, line: &Line) -> bool {
        let named = |name: &str| width::style_of(&self.styles, name).map(|style| style.font.trim().to_owned());
        let of_styles = std::iter::once(&*line.style).chain(width::resets(&line.text)).filter_map(named);
        let fonts: Vec<String> = of_styles.chain(families(&line.text).map(str::to_owned)).collect();
        fonts.into_iter().all(|font| {
            let libass = &mut self.libass;
            *self.found.entry(font).or_insert_with_key(|font| libass.has(font))
        })
    }
}
