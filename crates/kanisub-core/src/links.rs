//! The files a script belongs with, kept in the section Aegisub has for them,
//! so that either program opens them.

use crate::Document;

/// What a script says it was last worked on with. Paths are as they are
/// written: from the script's folder, whole, or for a blank one
/// what it is made of (`?dummy:...`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Links {
    pub audio: Option<String>,
    pub video: Option<String>,
    pub timecodes: Option<String>,
    pub keyframes: Option<String>,
    /// The frame that was shown.
    pub frame: Option<i32>,
    /// What KaniSub knows the rest of a path by where only the name of the file
    /// is written here. Says nothing by itself.
    pub kept_as: Option<String>,
}

const SECTION: &str = "Aegisub Project Garbage";
const INFO: &str = "Script Info";

/// The first name is the one written; the others are those of old versions.
const AUDIO: &[&str] = &["Audio File", "Audio URI"];
const VIDEO: &[&str] = &["Video File"];
const TIMECODES: &[&str] = &["Timecodes File"];
const KEYFRAMES: &[&str] = &["Keyframes File"];
const FRAME: &[&str] = &["Video Position", "Aegisub Video Position"];
const KEPT_AS: &[&str] = &["KaniSub Files"];

fn read(document: &Document, names: &[&str]) -> Option<String> {
    // Aegisub 2 and 3.0 wrote them among the script's own values.
    let places = [SECTION, INFO].into_iter().flat_map(|section| names.iter().map(move |name| (section, *name)));
    let mut values = places.filter_map(|(section, name)| document.value(section, name));
    values.find(|value| !value.trim().is_empty()).map(|value| value.trim().to_owned())
}

fn write(document: &mut Document, names: &[&str], value: Option<&str>) {
    if value == read(document, names).as_deref() {
        return;
    }
    for section in [SECTION, INFO] {
        for name in names {
            let is_ours = section == SECTION && *name == names[0];
            document.set_value(section, name, value.filter(|_| is_ours));
        }
    }
}

impl Links {
    pub fn of(document: &Document) -> Self {
        Links {
            audio: read(document, AUDIO),
            video: read(document, VIDEO),
            timecodes: read(document, TIMECODES),
            keyframes: read(document, KEYFRAMES),
            frame: read(document, FRAME).and_then(|frame| frame.parse().ok()),
            kept_as: read(document, KEPT_AS),
        }
    }

    pub fn write(&self, document: &mut Document) {
        write(document, AUDIO, self.audio.as_deref());
        write(document, VIDEO, self.video.as_deref());
        write(document, TIMECODES, self.timecodes.as_deref());
        write(document, KEYFRAMES, self.keyframes.as_deref());
        write(document, FRAME, self.frame.map(|frame| frame.to_string()).as_deref());
        write(document, KEPT_AS, self.kept_as.as_deref());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Format;

    fn script(text: &str) -> Document {
        Format::Ass.read(text).unwrap().document
    }

    const NEW: &str = "[Script Info]\nScriptType: v4.00+\n\n[Aegisub Project Garbage]\nAudio File: ep 1.mkv\nVideo File: ../ep 1.mkv\nVideo Position: 42\nScroll Position: 7\n\n[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\n";

    #[test]
    fn they_are_read_from_new_and_old_scripts() {
        let links = Links::of(&script(NEW));
        assert_eq!((links.audio.as_deref(), links.video.as_deref()), (Some("ep 1.mkv"), Some("../ep 1.mkv")));
        assert_eq!((links.frame, links.keyframes), (Some(42), None));
        let old = script("[Script Info]\nVideo File: a.avi\nAudio URI: b.wav\nAegisub Video Position: 3\n\n[Events]\n");
        let links = Links::of(&old);
        assert_eq!((links.audio.as_deref(), links.video.as_deref()), (Some("b.wav"), Some("a.avi")));
        assert_eq!(links.frame, Some(3));
        assert_eq!(Links::of(&Document::default()), Links::default());
    }

    #[test]
    fn writing_changes_only_them() {
        let mut document = script(NEW);
        let mut links = Links::of(&document);
        links.write(&mut document);
        assert_eq!(Format::Ass.write(&document), Format::Ass.write(&script(NEW)));
        (links.audio, links.keyframes) = (None, Some("keys.txt".into()));
        links.write(&mut document);
        assert_eq!(Links::of(&document), links);
        assert_eq!(document.value(SECTION, "Scroll Position"), Some("7"));
        // Those among the script's own values go to where they belong.
        let mut old = script("[Script Info]\nTitle: x\nVideo File: a.avi\n\n[Events]\n");
        let links = Links { video: Some("b.avi".into()), ..Links::default() };
        links.write(&mut old);
        assert_eq!((old.value(INFO, "Video File"), old.value(SECTION, "Video File")), (None, Some("b.avi")));
        // A script that belongs with nothing gets no section for it.
        let mut none = script("[Script Info]\nTitle: x\n\n[Events]\n");
        Links::default().write(&mut none);
        assert!(none.sections().all(|section| !section.is(SECTION)));
    }
}
