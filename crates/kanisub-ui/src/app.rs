//! The main window.

use kanisub_core::search::Choose;
use nsh_core::{
    desktop::{QuitRequestOptions, WindowAttributes},
    element::desktop::{self, window as app_window},
    prelude::*,
};

use crate::{
    bench,
    dialogs::dialogs,
    editor::{Editor, Modal, Status},
    hotkeys,
    layout::panels,
    menu::{menu_bar, toolbar},
    platform::{self, files, sound, work},
    settings::{Settings, look_after},
    theme::*,
    tool::{Dock, tools},
    video::{Size, TableKind},
};

fn status_line(editor: Editor) -> impl IntoElement {
    let message = move || match editor.status.get() {
        Status::Ready => String::new(),
        Status::Loading(name) => t!("status.loading", name = name),
        Status::New => t!("status.new", lines = editor.count()),
        Status::Opened(name, lines) => t!("status.opened", name = name, lines = lines),
        Status::OpenedIn(name, lines, charset) => {
            t!("status.opened_in", name = name, lines = lines, charset = charset)
        }
        Status::Restored(name, lines) => t!("status.restored", name = name, lines = lines),
        Status::Damaged(name, places) => t!("status.damaged", name = name, places = places),
        Status::Saved(name) => t!("status.saved", name = name),
        Status::Failed(why) => t!("status.failed", error = why.text()),
        Status::Replaced(lines) => t!("status.replaced", lines = lines),
        Status::MatchesReplaced(count) => t!("status.matches_replaced", count = count),
        Status::Chosen(Choose::Set, lines) => t!("status.chosen_set", lines = lines),
        Status::Chosen(Choose::Add, lines) => t!("status.chosen_added", lines = lines),
        Status::Chosen(_, lines) => t!("status.chosen_removed", lines = lines),
        Status::BadPattern(error) => t!("find.bad_pattern", error = error.replace('\n', " ")),
        Status::TooSlow => t!("status.too_slow"),
        Status::Backwards(row) => t!("post.backwards", row = row),
        Status::NotFound => t!("status.not_found"),
        Status::KeyTaken(stroke) => t!("status.key_taken", key = stroke.label()),
        Status::NotText(name) => t!("status.not_text", name = name),
        Status::Unreadable(name) => t!("status.unreadable", name = name),
        Status::NoCopies => t!("status.no_copies"),
        Status::NoCopy => t!("status.no_copy"),
        Status::Sound(stage) => stage.text(),
        Status::Video(stage) => stage.text(),
        Status::Timecodes(name, rate) => t!("status.timecodes", name = name, rate = rate),
        Status::Keyframes(name, count) => t!("status.keyframes", name = name, count = count),
        Status::NoTable(TableKind::Timecodes, name) => t!("status.no_timecodes", name = name),
        Status::NoTable(TableKind::Keyframes, name) => t!("status.no_keyframes", name = name),
        Status::LinksMissing(names) => t!("status.links_missing", names = names),
        Status::OriginalDamaged(name) => t!("status.original_damaged", name = name),
        Status::OriginalMatched(name, lines) => t!("status.original_matched", name = name, lines = lines),
        Status::OriginalNotKept(error) => t!("status.original_not_kept", error = error),
        Status::OriginalTaken(found, lines) => t!("status.original_taken", found = found, lines = lines),
        Status::NotMatroska(name) => t!("tracks.not_matroska", name = name),
        Status::TrackPacked(name) => t!("tracks.packed", name = name),
        Status::NoTracks(name) => t!("tracks.none", name = name),
        Status::Carried { name, used, left_out: 0 } => t!("fonts.used", name = name, count = used),
        Status::Carried { name, used, left_out } => {
            t!("fonts.used_in_part", name = name, count = used, left = left_out)
        }
        Status::Exported(folder, written) => crate::carried::told(&folder, &written),
        Status::Fitted(tally) => tally.text(),
        Status::Measuring => t!("wide.looking"),
        Status::TracksNotHere => t!("tracks.not_here"),
        Status::TakenInPart(name, lines) => t!("tracks.in_part", name = name, lines = lines),
        Status::AllTranslated => t!("status.all_translated"),
        Status::ProgramsEnded => t!("status.programs_ended"),
        Status::ProgramsFailed(error) => t!("status.programs_failed", error = error),
        Status::ProposalsCame(name, count) => t!("status.proposals_came", name = name, count = count),
        Status::ProposalsTaken(count, 0) => t!("status.proposals_taken", count = count),
        Status::ProposalsTaken(count, old) => t!("status.proposals_taken_but_old", count = count, old = old),
        Status::ProposalsThrownAway(count) => t!("status.proposals_thrown_away", count = count),
        Status::NoProposals => t!("status.no_proposals"),
        Status::GlossaryDamaged(name, count) => t!("status.glossary_damaged", name = name, count = count),
        Status::NoGlossary(name) => t!("status.no_glossary", name = name),
        Status::GlossaryMoved(place) => t!("status.glossary_moved", place = place),
        Status::GlossaryNotKept(error) => t!("status.glossary_not_kept", error = error),
        Status::GlossaryAdded(name) => t!("status.glossary_added", name = name),
        Status::EntriesCame(name, count) => t!("status.entries_came", name = name, count = count),
        Status::NothingToInsert => t!("status.nothing_to_insert"),
        Status::MarksLeft(count) => t!("status.marks_left", count = count),
        Status::NothingToLeave => t!("status.nothing_to_leave"),
        Status::SettingsUnread => t!("status.settings_unread"),
        Status::NoStyles => t!("status.no_styles"),
        Status::StylesRead(count) => t!("status.styles_read", count = count),
        Status::Finished => t!("status.finished"),
    };
    let selected = move || {
        let (selected, active) = editor.selection.with(|s| (s.len(), s.active() + 1));
        t!("status.selection", line = active, lines = editor.count(), selected = selected)
    };
    let part = |content: Text| content.text_size(SMALL).text_color(TEXT);
    view()
        .h(px(23.0))
        .flex_none()
        .flex_row()
        .items_center()
        .justify_between()
        .px(px(6.0))
        .bg(WINDOW)
        .border_t_1()
        .border_color(LINE)
        .child(part(text(message)).flex_1().truncate())
        .child(crate::updates::sign(editor))
        .child(crate::programs::sign(editor))
        .child(part(text(selected)))
}

fn title(editor: Editor) -> String {
    let name = editor.file_name();
    let name = if name.is_empty() { t!("file.untitled") } else { name };
    format!("{}{name} – {}", if editor.dirty.get() { "* " } else { "" }, crate::NAME)
}

fn main_view(editor: Editor, settings: Settings) -> impl IntoElement {
    hotkeys::bind(editor);
    #[cfg(test)]
    {
        crate::language::probe(editor);
        crate::preferences::probe(editor);
    }
    let size = editor.video.size;
    let bars = move || view().flex_none().style_when(move || size.get() == Size::Whole, |s| s.hidden());
    view()
        .flex_1()
        .bg(WINDOW)
        .on_file_drop(move |files: &FileDropEvent| editor.open_dropped(files))
        .child(
            bars()
                .child(menu_bar(editor, settings))
                .child(when(move || settings.toolbar.get(), move || toolbar(editor))),
        )
        .child(
            view()
                .flex_1()
                .min_h(px(0.0))
                .flex_row()
                .child(dynamic(move || panels(editor, settings, settings.panels.layout.get())))
                .child(tools(editor, settings, Dock::Right)),
        )
        .child(tools(editor, settings, Dock::Bottom))
        .child(bars().child(crate::updates::question(editor)).child(status_line(editor)))
        .child(dialogs(editor, settings))
        .child(when(platform::keys::are_here, || native(platform::keys::LISTENER).absolute().size(px(1.0))))
        .child(bench::probe())
}

#[component]
pub fn App() -> impl IntoElement {
    // The thread of the interface: it has less to do than those of the media,
    // which go before ordinary work, and it answers keys.
    #[cfg(not(target_arch = "wasm32"))]
    work::step_up();
    set_tokens(crate::theme::tokens());
    crate::edit_box::teach_words();
    // Written at every start.
    let is_first_start = platform::settings::read("settings_version").is_none();
    let settings = Settings::load();
    let editor = Editor::new(settings);
    provide_context(editor);
    if look_after() {
        editor.status.set(Status::SettingsUnread);
    }
    editor.run_clock();
    editor.follow_line();
    editor.wide.follow(editor);
    editor.follow_styles();
    editor.programs.follow(editor);
    editor.follow_glossary();
    editor.updates.follow(is_first_start);
    hotkeys::bind_everywhere(editor, settings);
    desktop::on_quit_request(move || editor.quit());
    // Logging out and shutting down ask first too.
    desktop::set_quit_request_options(QuitRequestOptions::default().system(true));
    let video = files::place_at_start(&platform::video::EXTENSIONS);
    let sound = files::place_at_start(&sound::EXTENSIONS).filter(|_| video.is_none());
    let has_media = video.is_some() || sound.is_some();
    if let Some(place) = video {
        editor.video.open(editor, place);
    }
    if let Some(place) = sound {
        editor.audio.open(editor, place, None);
    }
    spawn(async move {
        if let Some(opened) = files::at_start(&platform::media_extensions()).await {
            editor.load_beside(opened, has_media).await;
        }
        editor.focus(crate::editor::Place::Text);
        work::start(async move {
            if let Some((folder, instead)) = platform::home::missed() {
                editor.ask(|answer| Modal::Missed { folder, instead, answer }).await;
            }
            editor.keeper.start(editor).await;
            editor.offer_crashed().await;
        });
        bench::start(editor).await;
    });
    // Only `leave` closes the window: there may be changes to save.
    let mut attributes = WindowAttributes::default();
    attributes.close_on_press = Some(false);
    app_window()
        .id("main")
        .title(move || title(editor))
        .attributes(attributes)
        .content(move || main_view(editor, settings))
        .on_close_press(move |_| editor.quit())
}
