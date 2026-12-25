use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use kanisub_core::attachment::Font;
use kanisub_core::document::{Document, Line, Span};
use kanisub_core::script::Text;

use super::{Layer, SubtitleRenderer, fonts::Families};

/// Sections that have nothing to do with how a line looks. Fonts go to the
/// renderer on their own.
const NOT_DRAWN: [&str; 4] = ["Fonts", "Graphics", "Aegisub Project Garbage", "Aegisub Extradata"];

/// Draws a script that changes all the time, giving the renderer only what is
/// on the picture.
pub struct Stage {
    renderer: Box<dyn SubtitleRenderer + Send>,
    script: Document,
    /// The script changed, or something other than its lines did, since the
    /// renderer started with it.
    edited: bool,
    restyled: bool,
    /// The rows the renderer has. They stay when they are over: where a line
    /// goes depends on those that were there before it.
    given: HashSet<usize>,
    /// What was drawn last: when, how large, and which lines.
    drawn: Option<(i32, (usize, usize))>,
    lines: Vec<(Span, Line)>,
    layer: Arc<Layer>,
    families: Families,
    /// Fonts that are not in the script.
    attached: Arc<Vec<Font>>,
    /// Whether fonts are there, by their names.
    found: HashMap<String, bool>,
}

impl Stage {
    pub fn new(renderer: Box<dyn SubtitleRenderer + Send>) -> Self {
        Stage {
            renderer,
            script: Document::default(),
            edited: true,
            restyled: true,
            given: HashSet::new(),
            drawn: None,
            lines: Vec::new(),
            layer: Arc::default(),
            families: Families::default(),
            attached: Arc::default(),
            found: HashMap::new(),
        }
    }

    /// Goes on with another version of the script.
    pub fn set_script(&mut self, script: Document) {
        if !script.same_script(&self.script) {
            self.restyled = true;
            // Those that did not change share their text: nothing is compared.
            if !fonts_of(&script).eq(fonts_of(&self.script)) {
                self.renderer.set_fonts(&carried(&script), &self.attached);
                self.found.clear();
            }
        }
        self.edited = true;
        self.script = script;
    }

    /// Draws with these fonts too, which came with the script in a video.
    pub fn set_fonts(&mut self, attached: Arc<Vec<Font>>) {
        if self.attached == attached {
            return;
        }
        self.attached = attached;
        self.renderer.set_fonts(&carried(&self.script), &self.attached);
        self.found.clear();
        (self.edited, self.restyled) = (true, true);
    }

    /// The subtitles at a time on a picture of this size. The same layer
    /// again means that nothing changed.
    pub fn draw(&mut self, milliseconds: i32, size: (usize, usize)) -> Arc<Layer> {
        let mut rows = self.script.rows_within(milliseconds, milliseconds);
        rows.retain(|&row| {
            let over = self.script.span(row).is_none_or(|span| span.end <= milliseconds);
            !over && self.script.line(row).is_some_and(|line| !line.comment)
        });
        if self.edited {
            let lines = || rows.iter().filter_map(|&row| Some((self.script.span(row)?, self.script.line(row)?)));
            let same = lines().eq(self.lines.iter().map(|(span, line)| (*span, line)));
            if same && !self.restyled && self.drawn == Some((milliseconds, size)) {
                // The edit was somewhere else.
                return self.layer.clone();
            }
            self.renderer.start(&header(&self.script));
            self.given.clear();
            (self.edited, self.restyled) = (false, false);
        }
        self.lines.clear();
        for row in rows {
            let (Some(span), Some(line)) = (self.script.span(row), self.script.line(row)) else { continue };
            if self.given.insert(row) {
                self.renderer.add(row, span, line);
            }
            self.lines.push((span, line.clone()));
        }
        self.drawn = Some((milliseconds, size));
        self.layer = self.renderer.draw(milliseconds, size);
        self.layer.clone()
    }

    /// The fonts the whole script asks for that are not there. Quick after an
    /// edit; the first time it reads every line and looks for every font.
    /// None when `go_on` stopped it, to be asked again.
    pub fn missing_fonts(&mut self, mut go_on: impl FnMut() -> bool) -> Option<Vec<String>> {
        self.families.follow(&self.script);
        let mut missing = Vec::new();
        for family in self.families.names() {
            let found = match self.found.get(family) {
                Some(&found) => found,
                None => {
                    if !go_on() {
                        return None;
                    }
                    let found = self.renderer.has(family);
                    self.found.insert(family.to_owned(), found);
                    found
                }
            };
            if !found {
                missing.push(family.to_owned());
            }
        }
        Some(missing)
    }

    /// The characters drawn so far that no font has.
    pub fn without_glyph(&self) -> Vec<char> {
        self.renderer.without_glyph()
    }
}

pub(super) fn fonts_of(script: &Document) -> impl Iterator<Item = &Text> {
    script.sections().filter(|section| section.is("Fonts")).map(|section| &section.text)
}

/// The fonts in a script, as it has them.
pub(super) fn carried(script: &Document) -> String {
    fonts_of(script).map(|text| text.as_str()).collect()
}

/// The script without its lines, and as ASS.
pub(super) fn header(script: &Document) -> String {
    let script = script.without_lines();
    let script = if script.is_ssa() { script.to_ass() } else { script };
    let mut text = String::new();
    for section in script.sections().filter(|section| !NOT_DRAWN.iter().any(|name| section.is(name))) {
        for part in [&section.heading, "\n", &section.text, "\n"] {
            text.push_str(part);
        }
    }
    text
}
