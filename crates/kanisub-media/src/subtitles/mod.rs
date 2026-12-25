//! Subtitles as they look on the picture.
//!
//! A [`Stage`] stands between the script and whoever draws it: it hands over
//! only the lines that are on the picture, and keeps count of the fonts the
//! whole script asks for.

mod fonts;
#[cfg(not(target_arch = "wasm32"))]
pub mod libass;
#[cfg(not(target_arch = "wasm32"))]
mod ruler;
mod stage;
#[cfg(not(target_arch = "wasm32"))]
pub mod widths;

use std::sync::Arc;

use kanisub_core::attachment::Font;
use kanisub_core::document::{Line, Span};

pub use fonts::families;
#[cfg(not(target_arch = "wasm32"))]
pub use libass::Libass;
#[cfg(not(target_arch = "wasm32"))]
pub use ruler::{Reach, Ruler};
pub use stage::Stage;

/// Draws subtitles.
pub trait SubtitleRenderer {
    /// Takes the fonts a script carries, which is the text of its section of
    /// fonts, and those that came with it in a video.
    fn set_fonts(&mut self, fonts: &str, attached: &[Font]);
    /// Starts again with this script and no lines. It has every section but
    /// those of the lines and the fonts, as ASS.
    fn start(&mut self, script: &str);
    /// Adds a line. `row` is its place in the file, which decides who is above
    /// whom.
    fn add(&mut self, row: usize, span: Span, line: &Line);
    /// Draws the lines that were added, as they are at this time on a picture
    /// of this size. The same layer again means that nothing changed.
    fn draw(&mut self, milliseconds: i32, size: (usize, usize)) -> Arc<Layer>;
    /// Whether there is a font of this name.
    fn has(&mut self, family: &str) -> bool;
    /// The characters that were to be drawn so far and that no font here has.
    fn without_glyph(&self) -> Vec<char>;
}

/// What a script asks for and this computer does not have.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Lacking {
    /// Fonts, by their names. Another one is taken for each.
    pub fonts: Vec<String>,
    /// Characters that no font has, of those that were on a picture.
    pub characters: Vec<char>,
}

/// What came of breaking a line that is wider than the picture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fitted {
    /// It is inside, or nobody can tell.
    AsItWas,
    /// Its text, and how many rows that has.
    Broken(String, usize),
    /// A word of it alone is too wide.
    Impossible,
}

/// Subtitles to put over a picture.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Layer {
    /// Where it goes, from the left and the top of the picture.
    pub x: usize,
    pub y: usize,
    /// Nothing is drawn when these are zero.
    pub width: usize,
    pub height: usize,
    /// Red, green, blue and alpha, the colours multiplied by the alpha.
    pub pixels: Vec<u8>,
}

impl Layer {
    pub fn is_empty(&self) -> bool {
        self.pixels.is_empty()
    }

    /// Puts it over a picture as wide as `width`.
    pub fn over(&self, picture: &mut [u8], width: usize) {
        if self.is_empty() {
            return;
        }
        let rows = picture.chunks_exact_mut(width * 4).skip(self.y);
        for (row, layer) in rows.zip(self.pixels.chunks_exact(self.width * 4)) {
            for (under, over) in row[self.x * 4..].as_chunks_mut::<4>().0.iter_mut().zip(layer.as_chunks::<4>().0) {
                let through = 255 - u32::from(over[3]);
                for (under, over) in under.iter_mut().zip(over).take(3) {
                    *under = (u32::from(*over) + part(u32::from(*under), through)).min(255) as u8;
                }
            }
        }
    }
}

/// `value * of / 255`, rounded.
fn part(value: u32, of: u32) -> u32 {
    let product = value * of + 128;
    (product + (product >> 8)) >> 8
}
