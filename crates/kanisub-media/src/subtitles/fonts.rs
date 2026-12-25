//! The fonts a script asks for.

use std::collections::BTreeMap;

use kanisub_core::document::Document;

/// How many styles and lines ask for each font.
#[derive(Debug, Default)]
pub struct Families {
    counts: BTreeMap<String, usize>,
    /// What the script was when they were counted.
    of: Document,
    of_styles: Vec<String>,
}

impl Families {
    /// Counts again after a change, which takes as long as the change is
    /// large.
    pub fn follow(&mut self, script: &Document) {
        let changes = script.changes(&self.of);
        let of = std::mem::replace(&mut self.of, script.clone());
        let row = changes.row;
        for (_, line) in of.rows(row..row + changes.removed).filter(|(_, line)| !line.comment) {
            families(&line.text).for_each(|family| self.count(family, false));
        }
        for (_, line) in script.rows(row..row + changes.added).filter(|(_, line)| !line.comment) {
            families(&line.text).for_each(|family| self.count(family, true));
        }
        if changes.script {
            let styles = script.styles().into_iter().map(|style| plain(&style.font).to_owned()).collect();
            for family in std::mem::replace(&mut self.of_styles, styles) {
                self.count(&family, false);
            }
            for family in self.of_styles.clone() {
                self.count(&family, true);
            }
        }
    }

    fn count(&mut self, family: &str, more: bool) {
        if family.is_empty() {
            return;
        }
        if more {
            *self.counts.entry(family.to_owned()).or_default() += 1;
        } else if let Some(count) = self.counts.get_mut(family) {
            *count -= 1;
            if *count == 0 {
                self.counts.remove(family);
            }
        }
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.counts.keys().map(String::as_str)
    }
}

/// A font's name without the mark for writing from top to bottom.
fn plain(family: &str) -> &str {
    let family = family.trim();
    family.strip_prefix('@').unwrap_or(family)
}

/// The fonts that the tags of a line ask for.
pub fn families(text: &str) -> impl Iterator<Item = &str> {
    let blocks = text.split('{').skip(1).filter_map(|block| Some(block.split_once('}')?.0));
    let tags = blocks.flat_map(|block| block.split('\\').skip(1));
    let names = tags.filter_map(|tag| tag.trim_start().strip_prefix("fn")).map(|name| {
        // A bracket without its other half ends the \t that the tag is in.
        let of = |bracket| name.matches(bracket).count();
        plain(if of(')') > of('(') { &name[..name.rfind(')').unwrap_or(name.len())] } else { name })
    });
    // These two go back to the font of the style.
    names.filter(|name| !(name.is_empty() || *name == "0"))
}

#[cfg(test)]
mod tests {
    use kanisub_core::document::{Line, Span};

    use super::*;

    #[test]
    fn names_in_tags() {
        let of = |text| families(text).collect::<Vec<_>>();
        assert_eq!(of("plain \\fnNot a tag"), Vec::<&str>::new());
        assert_eq!(of("{\\b1\\fnTH Sarabun New\\i1}a{\\fn@Tahoma}b{\\fn}c{\\fn0}"), ["TH Sarabun New", "Tahoma"]);
        assert_eq!(of("{\\t(0,100,\\fnArial)\\fnCordia (New)}"), ["Arial", "Cordia (New)"]);
        assert_eq!(of("{\\fnnever closed"), Vec::<&str>::new());
    }

    #[test]
    fn counts_follow_a_change() {
        let line = |text: &str| (Span::default(), Line { text: text.into(), ..Line::default() });
        let mut script = Document::default();
        script.insert(0, [line("{\\fnA}"), line("{\\fnB}"), line("{\\fnA}")]);
        let mut fonts = Families::default();
        let names = |fonts: &Families| fonts.names().map(str::to_owned).collect::<Vec<_>>();
        fonts.follow(&script);
        assert_eq!(names(&fonts), ["A", "B"]);
        script.update(1, |line| line.text = "{\\fnC}".into());
        fonts.follow(&script);
        assert_eq!(names(&fonts), ["A", "C"]);
        script.remove(0..1);
        fonts.follow(&script);
        assert_eq!(names(&fonts), ["A", "C"]);
        script.update(1, |line| line.comment = true);
        fonts.follow(&script);
        assert_eq!(names(&fonts), ["C"]);
    }
}
