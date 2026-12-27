//! The settings: one table of all there are, and the dialog that shows it.
//!
//! A new setting is a value in [`Settings`] or in the options of a panel, one
//! entry in [`table`] and its texts. The dialog, its search, going back to
//! the first values and the tests follow from the table.

use std::rc::Rc;

use nsh_base::{tab, tabs};
use nsh_core::{geometry::Axis, i18n::available_locales, prelude::*};

use crate::{
    colours::colour_button,
    command::Command,
    dialogs::{button, label, shell},
    editor::Editor,
    hotkey_list::{self, hotkey_list},
    icons::Icon,
    platform::{self, fonts},
    programs::setup,
    settings::{LinkedFiles, OpenIn, Tags, Value, by_name, languages, limits},
    theme::*,
    widgets::{choice, field, icon_button, one_line, text_field, tick, title},
};

/// The pages, in the order of the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    General,
    Audio,
    Video,
    Interface,
    Colours,
    Keys,
    Programs,
}

impl Page {
    pub const ALL: [(Page, &str); 7] = [
        (Page::General, "general"),
        (Page::Audio, "audio"),
        (Page::Video, "video"),
        (Page::Interface, "interface"),
        (Page::Colours, "colours"),
        (Page::Keys, "keys"),
        (Page::Programs, "programs"),
    ];

    /// The key of its name.
    fn name(self) -> &'static str {
        match self {
            Page::General => "preferences.general",
            Page::Audio => "preferences.audio",
            Page::Video => "preferences.video",
            Page::Interface => "preferences.interface",
            Page::Colours => "preferences.colours",
            Page::Keys => "preferences.keys",
            Page::Programs => "preferences.programs",
        }
    }
}

by_name!(Page);

/// What a value is chosen with.
#[derive(Clone, Copy)]
enum Control {
    Tick,
    Number,
    /// One of these: what is kept, and what it is called.
    Choice(fn() -> Vec<(String, String)>),
    Font,
    Colour,
}

#[derive(Clone)]
pub struct Setting {
    page: Page,
    /// The key of the name it stands under.
    section: &'static str,
    /// The key of its own name.
    name: &'static str,
    /// The key of what else there is to say.
    more: Option<&'static str>,
    control: Control,
    pub value: Rc<dyn Value>,
}

impl Setting {
    fn more(mut self, key: &'static str) -> Self {
        self.more = Some(key);
        self
    }

    /// Whether all of `words` are in what is said about it, in any language.
    fn is_about(&self, words: &[String]) -> bool {
        let keys = [Some(self.name), Some(self.section), Some(self.page.name()), self.more];
        let said: Vec<_> = available_locales()
            .iter()
            .flat_map(|tag| keys.iter().flatten().map(move |key| t!(key, locale = tag).to_lowercase()))
            .collect();
        words.iter().all(|word| said.iter().any(|said| said.contains(word)))
    }
}

fn themes() -> Vec<(String, String)> {
    let name = |theme| match theme {
        Theme::System => t!("theme.system"),
        Theme::Light => t!("theme.light"),
        Theme::Dark => t!("theme.dark"),
    };
    Theme::ALL.map(|(theme, kept)| (kept.to_owned(), name(theme))).into()
}

fn schemes() -> Vec<(String, String)> {
    let name = |scheme| match scheme {
        Scheme::Green => t!("scheme.green"),
        Scheme::Blue => t!("scheme.blue"),
    };
    Scheme::ALL.map(|(scheme, kept)| (kept.to_owned(), name(scheme))).into()
}

fn links() -> Vec<(String, String)> {
    let name = |what| match what {
        LinkedFiles::Ask => t!("linked.ask"),
        LinkedFiles::Always => t!("linked.always"),
        LinkedFiles::Never => t!("linked.never"),
    };
    LinkedFiles::ALL.map(|(what, kept)| (kept.to_owned(), name(what))).into()
}

fn places_to_open() -> Vec<(String, String)> {
    let name = |what| match what {
        OpenIn::Tabs => t!("open_in.tabs"),
        OpenIn::Windows => t!("open_in.windows"),
    };
    OpenIn::ALL.map(|(what, kept)| (kept.to_owned(), name(what))).into()
}

fn ways_of_tags() -> Vec<(String, String)> {
    Tags::ALL.map(|(tags, kept)| (kept.to_owned(), Command::Show(tags).label())).into()
}

fn other_lines() -> Vec<(String, String)> {
    let names =
        [t!("audio.others_none"), t!("audio.others_previous"), t!("audio.others_neighbours"), t!("audio.others_all")];
    names.into_iter().enumerate().map(|(place, name)| (place.to_string(), name)).collect()
}

fn tongues() -> Vec<(String, String)> {
    std::iter::once((String::new(), t!("language.system"))).chain(languages()).collect()
}

/// Every setting that does something here, in the order it is shown.
pub fn table(editor: Editor) -> Vec<Setting> {
    use Control::{Choice, Colour, Font, Number, Tick};
    let (settings, audio, video) = (editor.settings, editor.audio.options, editor.video);
    let mut table = Vec::new();
    macro_rules! add {
        ($page:ident, $section:literal: $($name:literal, $control:expr, $value:expr $(, more $more:literal)?;)*) => {
            $({
                let (page, section) = (Page::$page, $section);
                let one = Setting { page, section, name: $name, more: None, control: $control, value: Rc::new($value) };
                table.push(one$(.more($more))?);
            })*
        };
    }
    let has_files = !cfg!(target_arch = "wasm32");
    add! { General, "preferences.program":
        "menu.language", Choice(tongues), settings.language;
        "preferences.toolbar", Tick, settings.toolbar;
        "preferences.recent_texts", Number, settings.recent_texts;
    }
    if has_files {
        add! { General, "preferences.files":
            "preferences.open_in", Choice(places_to_open), settings.open_in;
            "preferences.linked", Choice(links), settings.linked_files;
            "preferences.recent_files", Number, settings.recent_files;
        }
    }
    if platform::updates::are_possible() {
        add! { General, "preferences.updates":
            "updates.may", Tick, editor.updates, more "updates.may_more";
        }
    }
    add! { Audio, "preferences.timing":
        "audio.auto_commit", Tick, audio.commit;
        "audio.auto_next", Tick, audio.next;
        "preferences.line_length", Number, settings.line_length;
        "preferences.lead_in", Number, audio.lead_in;
        "preferences.lead_out", Number, audio.lead_out;
    }
    add! { Audio, "preferences.marks":
        "audio.snap", Tick, audio.snap, more "preferences.snap_more";
        "preferences.near", Number, audio.near;
        "audio.others", Choice(other_lines), audio.others;
        "audio.keyframes", Tick, audio.keyframes;
        "audio.karaoke_keyframes", Tick, audio.karaoke_keyframes;
    }
    add! { Audio, "preferences.display":
        "audio.spectrum", Tick, audio.spectrum;
        "audio.auto_scroll", Tick, audio.scroll;
        "audio.wheel_zooms", Tick, audio.wheel_zooms, more "preferences.wheel_more";
        "audio.hover_focus", Tick, audio.focus;
    }
    add! { Video, "preferences.opening":
        "preferences.video_sound", Tick, video.with_sound, more "preferences.next_video";
    }
    add! { Video, "preferences.moving":
        "video.auto_scroll", Tick, video.scroll;
        "preferences.slider_keyframes", Tick, video.slider_keyframes;
        "preferences.video_step", Number, video.step;
    }
    add! { Video, "menu.visual":
        "visual.bar", Tick, video.visual.is_shown;
        "preferences.visual_hides", Tick, video.visual.hides;
    }
    add! { Interface, "preferences.editing":
        "preferences.next_on_commit", Tick, settings.next_on_commit;
        "preferences.soft_break", Tick, settings.soft_break;
        "edit.show_original", Tick, settings.show_original;
        "preferences.font", Font, settings.edit_font;
        "preferences.text_size", Number, settings.edit_text;
        "preferences.row_limit", Number, settings.row_limit;
        "preferences.count_spaces", Tick, settings.count_spaces, more "preferences.count_more";
        "preferences.count_punctuation", Tick, settings.count_punctuation, more "preferences.count_more";
    }
    add! { Interface, "preferences.spelling":
        "preferences.spell_check", Tick, editor.spelling.marks, more "preferences.spell_more";
        "spelling.skip_uppercase", Tick, editor.spelling.skip_uppercase;
    }
    add! { Interface, "preferences.grid":
        "preferences.font", Font, settings.grid_font;
        "preferences.text_size", Number, settings.grid_text;
        "preferences.tags", Choice(ways_of_tags), settings.tags;
        "preferences.cps_warning", Number, settings.cps_warning;
        "preferences.cps_error", Number, settings.cps_error;
        "preferences.warn_wide", Tick, editor.wide.warns, more "preferences.wide_more";
        "preferences.mark_in_frame", Tick, settings.mark_in_frame;
        "preferences.grid_takes_keyboard", Tick, settings.grid_takes_keyboard;
        "preferences.detailed_grid", Tick, settings.detailed_grid, more "preferences.detailed_more";
    }
    add! { Interface, "preferences.translating":
        "translate.see", Tick, settings.see_line;
        "translate.hear", Tick, settings.hear_line;
        "preferences.glossary", Tick, editor.glossary.is_on, more "preferences.glossary_more";
    }
    add! { Colours, "preferences.program":
        "menu.theme", Choice(themes), settings.theme;
    }
    add! { Colours, "preferences.editing":
        "preferences.colour_tags", Tick, settings.colour_tags;
    }
    add! { Colours, "preferences.audio":
        "preferences.spectrum_colours", Choice(schemes), audio.spectrum_colours;
        "preferences.waveform_colours", Choice(schemes), audio.waveform_colours;
    }
    let colours = video.visual.colours;
    add! { Colours, "menu.visual":
        "preferences.visual_handle", Colour, colours.handle;
        "preferences.visual_over", Colour, colours.over;
        "preferences.visual_line", Colour, colours.line;
        "preferences.visual_guide", Colour, colours.guide;
        "preferences.visual_shade", Number, colours.shade;
    }
    if has_files && nsh_core::element::is_desktop() {
        add! { Keys, "preferences.everywhere":
            "preferences.global_play_key", Tick, settings.global_play_key;
        }
    }
    if platform::programs::are_possible() {
        add! { Programs, "preferences.programs":
            "programs.may", Tick, editor.connection.may, more "programs.may_more";
        }
    }
    table
}

/// A setting with its control, and a way back once it was changed.
fn row(editor: Editor, setting: &Setting, fonts: Signal<Vec<String>>) -> impl IntoElement {
    let Setting { name, more, control, .. } = *setting;
    let value = stored(setting.value.clone());
    let text = move || value.with(|value| value.text());
    let put = move |text: &str| {
        value.with(|value| value.put(text));
    };
    let says = move || t!(name);
    let wide = px(190.0);
    let control = match control {
        Control::Tick => tick(says, move || text() == "true", move |on| put(&on.to_string())).into_element(),
        Control::Number => {
            let (least, most) = limits(value.with(|value| value.key())).unwrap_or((0, i64::from(i32::MAX)));
            let take = move |text: &str| {
                if let Ok(number) = text.trim().parse::<i64>() {
                    put(&number.clamp(least, most).to_string());
                }
            };
            field().w(px(70.0)).child(text_field(text, says, take)).into_element()
        }
        Control::Choice(items) => choice(items, text, says, wide, put).into_element(),
        Control::Colour => {
            let colour = move || text().parse().unwrap_or_default();
            colour_button(editor, says, false, colour, move |colour| put(&colour.to_string())).into_element()
        }
        Control::Font => dynamic(move || {
            if fonts.with(Vec::is_empty) {
                let take = move |name: &str| put(if name.trim().is_empty() { FONT } else { name.trim() });
                return field().w(wide).child(text_field(text, says, take)).into_element();
            }
            let items = move || {
                let mut names = fonts.get();
                let now = text();
                if !names.contains(&now) {
                    names.insert(0, now);
                }
                names.into_iter().map(|name| (name.clone(), name)).collect()
            };
            choice(items, text, says, wide, put).into_element()
        })
        .into_element(),
    };
    let is_tick = matches!(setting.control, Control::Tick);
    let mut line = view().flex_1().min_w(px(0.0)).gap(px(2.0));
    let mut first = view().flex_row().items_center().gap(px(12.0));
    if !is_tick {
        first = first.child(label(says).flex_1().min_w(px(0.0)));
    }
    first = first.child(control);
    line = line.child(first);
    if let Some(more) = more {
        let note = label(move || t!(more)).text_size(SMALL).text_color(FAINT);
        line = line.child(if is_tick { note.ml(px(19.0)) } else { note });
    }
    let is_first = computed(move || value.with(|value| value.is_first()));
    let back =
        move || icon_button(|| Icon::Undo, || t!("preferences.reset"), || true, move || value.with(|v| v.reset()));
    view()
        .flex_row()
        .items_center()
        .gap(px(6.0))
        .min_h(px(25.0))
        .child(line)
        .child(view().size(FIELD).flex_none().child(when(move || !is_first.get(), move || button(editor, back()))))
}

/// `found` under the names of their sections, and of their pages if those are
/// not in view already.
fn rows(editor: Editor, found: &[Setting], fonts: Signal<Vec<String>>, with_pages: bool) -> View {
    let mut rows = view().gap(px(7.0));
    let mut last = None;
    for setting in found {
        let Setting { page, section, .. } = *setting;
        if last.replace((page, section)) != Some((page, section)) {
            let title = move || {
                if with_pages && page.name() != section {
                    format!("{} – {}", t!(page.name()), t!(section))
                } else {
                    t!(section)
                }
            };
            rows = rows.child(
                label(title).font_weight(FontWeight::BOLD).mt(px(6.0)).pb(px(4.0)).border_b_1().border_color(LINE),
            );
            if page == Page::Programs {
                rows = rows.child(label(|| t!("programs.what")));
            }
        }
        rows = rows.child(row(editor, setting, fonts));
    }
    rows
}

pub fn preferences(editor: Editor) -> impl IntoElement {
    let page = editor.settings.page;
    let wanted = signal(String::new());
    let is_asking = signal(false);
    let fonts = signal(Vec::new());
    spawn(async move { fonts.set(fonts::installed().await) });

    let mut pages = tabs()
        .orientation(Axis::Vertical)
        .accessibility_label(|| Some(SharedString::from(title(t!("command.preferences")))))
        .w(px(168.0))
        .flex_none()
        .p(px(6.0))
        .gap(px(2.0));
    let is_there = |page: Page| page != Page::Programs || platform::programs::are_possible();
    for (one, _) in Page::ALL.into_iter().filter(|(page, _)| is_there(*page)) {
        let is_on = move || page.get() == one && wanted.with(String::is_empty);
        pages = pages.child(
            tab()
                .selected(is_on)
                .on_press(move || {
                    wanted.set(String::new());
                    page.set(one);
                })
                .px(px(10.0))
                .py(px(6.0))
                .rounded(px(3.0))
                .border_1()
                .border_color(WINDOW)
                .bg(move || if is_on() { ROW_SELECTED } else { WINDOW })
                .hover(|s| s.border_color(FIELD_LINE))
                .focus_visible(|s| s.border_color(ACCENT))
                .child(label(move || t!(one.name()))),
        );
    }

    let words = computed(move || {
        wanted.with(|text| text.to_lowercase().split_whitespace().map(str::to_owned).collect::<Vec<_>>())
    });
    let shown = dynamic(move || {
        let (page, words) = (page.get(), words.get());
        let is_page = words.is_empty();
        let mut found = untracked(|| table(editor));
        untracked(|| found.retain(|one| if is_page { one.page == page } else { one.is_about(&words) }));
        let has_keys = if is_page { page == Page::Keys } else { untracked(|| hotkey_list::knows(editor, &words)) };
        let has_settings = !found.is_empty();
        let found = match (has_settings, has_keys) {
            (false, false) => view().child(label(|| t!("preferences.nothing")).text_color(FAINT)),
            _ => rows(editor, &found, fonts, !is_page),
        };
        let found = if is_page && page == Page::Programs { found.child(setup(editor)) } else { found };
        let mut both = view().flex_1().min_h(px(0.0));
        if has_settings || !has_keys {
            let place = scroll().child(view().px(px(14.0)).pb(px(14.0)).child(found));
            // The list below has a part of its own that scrolls.
            both = both.child(if has_keys {
                place.flex_grow(0.0).flex_shrink(1.0).max_h(relative(0.4))
            } else {
                place.flex_1().min_h(px(0.0))
            });
        }
        if !has_keys {
            return both;
        }
        // The list keeps some rows in a low window, and all of it scrolls.
        let both = both.h_full().min_h(px(330.0)).child(hotkey_list(editor, words));
        view().flex_1().min_h(px(0.0)).child(scroll().flex_1().min_h(px(0.0)).child(both))
    });
    let search = field().mx(px(14.0)).mt(px(12.0)).child(
        one_line(|| t!("preferences.search"))
            .value(move || wanted.get())
            .placeholder(|| t!("preferences.search"))
            .on_change(move |text: &str| wanted.set(text.to_owned()))
            .auto_focus(true),
    );
    let contents = view()
        .h(px(500.0))
        .flex_shrink(1.0)
        .min_h(px(0.0))
        .flex_row()
        .child(view().flex_none().border_r_1().border_color(LINE).child(scroll().flex_1().child(pages)))
        .child(view().flex_1().min_w(px(0.0)).child(search).child(shown));

    // Asks first: what is lost cannot be brought back.
    let text_button = move |name: Rc<dyn Fn() -> String>, run: Rc<dyn Fn()>| {
        let press = move || {
            run();
            is_asking.update(|asks| *asks = !*asks);
        };
        button(editor, crate::widgets::text_button(move || name(), false, press))
    };
    let on_keys = move || page.get() == Page::Keys && words.with(Vec::is_empty);
    let all_back = move || {
        if untracked(on_keys) {
            return editor.keys.reset_all();
        }
        table(editor).iter().for_each(|setting| setting.value.reset());
    };
    let reset_all = move || if on_keys() { t!("keys.reset_all") } else { t!("preferences.reset_all") };
    let reset_ask = move || if on_keys() { t!("keys.reset_ask") } else { t!("preferences.reset_ask") };
    let aside = view().flex_1().min_w(px(0.0)).flex_row().items_center().gap(px(8.0)).child(dynamic(move || {
        if !is_asking.get() {
            return text_button(Rc::new(reset_all), Rc::new(|| ())).into_element();
        }
        view()
            .flex_1()
            .min_w(px(0.0))
            .flex_row()
            .items_center()
            .gap(px(8.0))
            .child(label(reset_ask).flex_1().min_w(px(0.0)))
            .child(text_button(Rc::new(|| t!("preferences.reset_yes")), Rc::new(all_back)))
            .child(text_button(Rc::new(|| t!("dialog.cancel")), Rc::new(|| ())))
            .into_element()
    }));
    let close = move || editor.modal.set(None);
    shell(editor, || t!("command.preferences"), 780.0, contents, aside, (|| t!("dialog.close"), close), Vec::new())
}

/// In tests, F21 gives every setting another value and F22 puts all back.
/// Each tells what they are then.
#[cfg(test)]
pub fn probe(editor: Editor) {
    let tell = move || {
        let each = table(editor).into_iter().map(|one| (one.value.key(), one.value.text(), one.value.is_first()));
        crate::platform::settings::write("told", serde_json::json!(each.collect::<Vec<_>>()).to_string());
    };
    on_key("f20", move |_| tell());
    on_key("f21", move |_| {
        for one in table(editor) {
            let (now, key) = (one.value.text(), one.value.key());
            let next = match one.control {
                Control::Tick => (now != "true").to_string(),
                Control::Number => limits(key).unwrap().1.to_string(),
                Control::Choice(items) => items().into_iter().map(|(kept, _)| kept).rfind(|kept| *kept != now).unwrap(),
                Control::Font => "Arial".to_owned(),
                Control::Colour => "&H00123456".to_owned(),
            };
            assert!(one.value.put(&next) && one.value.text() == next, "{key}");
            assert!(!one.value.put("?") || matches!(one.control, Control::Font) || key == "language", "{key}");
            one.value.put(&next);
        }
        tell();
    });
    on_key("f22", move |_| {
        table(editor).iter().for_each(|one| one.value.reset());
        tell();
    });
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use nsh_testing::{Headless, MemoryStorage};

    use super::*;

    type Told = Vec<(String, String, bool)>;

    fn start(storage: &Arc<MemoryStorage>) -> Headless {
        let root = nsh_engine::Root::of::<crate::App>().translations(crate::translations());
        let mut config = nsh_engine::EngineConfig::new(root);
        config.ui_sets = vec![nsh_base::registry()];
        config.environment.os = nsh_core::platform::Os::Windows;
        config.storage = Some(storage.clone());
        let mut app = Headless::start(config).unwrap();
        app.first_render().unwrap();
        app.settle();
        app
    }

    fn told(app: &mut Headless, storage: &Arc<MemoryStorage>, key: &str) -> Told {
        app.press_key(key).unwrap();
        app.settle();
        serde_json::from_str(&storage.entries()["told"]).unwrap()
    }

    #[test]
    fn every_setting_is_kept_and_goes_back() {
        let storage = MemoryStorage::new([]);
        let mut app = start(&storage);
        let changed = told(&mut app, &storage, "f21");
        assert!(changed.len() > 40 && changed.iter().all(|(.., is_first)| !is_first), "{changed:?}");
        drop(app);
        let mut app = start(&storage);
        assert_eq!(told(&mut app, &storage, "f20"), changed);
        assert!(app.shows("แก้ไข"), "{:?}", app.screen().texts());
        assert!(told(&mut app, &storage, "f22").iter().all(|(.., is_first)| *is_first));
        drop(app);
        assert!(told(&mut start(&storage), &storage, "f20").iter().all(|(.., is_first)| *is_first));
    }

    /// What is written in the file by hand or by an accident.
    #[test]
    fn a_damaged_value_is_the_first_one_again() {
        let storage = MemoryStorage::new([]);
        let keys: Vec<_> = told(&mut start(&storage), &storage, "f20").into_iter().map(|(key, ..)| key).collect();
        assert!(keys.len() > 40);
        let is_text = |key: &String| ["language", "edit_font", "grid_font"].contains(&key.as_str());
        let broken = keys.iter().filter(|key| !is_text(key)).map(|key| (key.clone(), "-7e".to_owned()));
        let storage = MemoryStorage::new(broken);
        assert!(told(&mut start(&storage), &storage, "f20").iter().all(|(.., is_first)| *is_first));
    }

    /// They go into the settings file and into the texts.
    #[test]
    fn each_name_is_one_pages() {
        let mut names: Vec<_> = Page::ALL.iter().map(|(page, name)| (page.name(), *name)).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), Page::ALL.len());
    }
}
