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
    platform::{self, files, work},
    settings::{Settings, look_after},
    tabs::{self, Window},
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
        Status::SavedOver(name) => t!("status.saved_over", name = name),
        Status::ChangedOutside(name) => t!("status.changed_outside", name = name),
        Status::AllSaved(count) => t!("status.all_saved", count = count),
        Status::OpenAlready(name) => t!("status.open_already", name = name),
        Status::OpenInTab(name) => t!("status.open_in_tab", name = name),
        Status::LeftOut(names) => t!("status.left_out", names = names),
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
        Status::Finding(at, of, what) => t!("check.at", at = at, of = of, what = crate::check::full(&what)),
        Status::NoFindings => t!("check.nothing"),
        Status::Fine(what, true) => t!("check.marked", what = crate::check::full(&what)),
        Status::Fine(what, false) => t!("check.unmarked", what = crate::check::full(&what)),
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

/// The parts of the window that are about a file are made anew for the tab that
/// comes into view. What must not end with that, as the row of tabs that is
/// dragged in, stands between them.
fn main_view(window: Window) -> impl IntoElement {
    #[cfg(not(target_arch = "wasm32"))]
    tabs::take_files(window);
    let settings = window.settings;
    // Made anew only when it is another tab.
    let now = computed(move || window.editor());
    let of_tab = move |part: fn(Editor, Settings) -> AnyElement| {
        dynamic(move || {
            let editor = now.get();
            provide_context(editor);
            untracked(|| part(editor, settings))
        })
    };
    let is_whole = move || now.get().video.size.get() == Size::Whole;
    view()
        .flex_1()
        .bg(WINDOW)
        .on_file_drop(move |files: &FileDropEvent| window.editor_now().open_dropped(files))
        .child(of_tab(|editor, settings| {
            hotkeys::bind(editor);
            #[cfg(test)]
            {
                crate::language::probe(editor);
                crate::preferences::probe(editor);
            }
            bar(editor)
                .child(menu_bar(editor, settings))
                .child(when(move || settings.toolbar.get(), move || toolbar(editor)))
                .into_element()
        }))
        .child(when(move || window.has_tabs() && !is_whole(), move || tabs::row(window)))
        .child(of_tab(|editor, settings| {
            view()
                .flex_1()
                .min_h(px(0.0))
                .child(
                    view()
                        .flex_1()
                        .min_h(px(0.0))
                        .flex_row()
                        .child(dynamic(move || panels(editor, settings, editor.panels.layout.get())))
                        .child(tools(editor, settings, Dock::Right)),
                )
                .child(tools(editor, settings, Dock::Bottom))
                .child(bar(editor).child(crate::updates::question(editor)).child(status_line(editor)))
                .into_element()
        }))
        .child(of_tab(|editor, settings| dialogs(editor, settings).into_element()))
        .child(when(platform::keys::are_here, || native(platform::keys::LISTENER).absolute().size(px(1.0))))
        .child(bench::probe())
}

/// A part that is gone while the picture has the whole window.
fn bar(editor: Editor) -> View {
    view().flex_none().style_when(move || editor.video.size.get() == Size::Whole, |s| s.hidden())
}

#[component]
pub fn App() -> impl IntoElement {
    // The thread of the interface: it has less to do than those of the media,
    // which go before ordinary work, and it answers keys.
    #[cfg(not(target_arch = "wasm32"))]
    work::step_up();
    set_tokens(crate::theme::tokens());
    crate::edit_box::teach_words();
    let window = Window::open();
    let editor = window.editor_now();
    if look_after() {
        editor.status.set(Status::SettingsUnread);
    }
    hotkeys::bind_everywhere(window);
    desktop::on_quit_request(move || window.quit());
    // Logging out and shutting down ask first too.
    desktop::set_quit_request_options(QuitRequestOptions::default().system(true));
    spawn(async move {
        let (mut files, mut failed) = (Vec::new(), None);
        for file in files::at_start().await {
            match file {
                Ok(file) => files.push(file),
                Err(error) => failed = Some(error),
            }
        }
        window.open_together(editor, files).await;
        if let Some(error) = failed {
            editor.status.set(Status::Failed(error.into()));
        }
        let editor = window.editor_now();
        editor.focus(crate::editor::Place::Text);
        work::start(async move {
            if let Some((folder, instead)) = platform::home::missed() {
                editor.ask(|answer| Modal::Missed { folder, instead, answer }).await;
            }
            window.keep().await;
            window.editor_now().offer_crashed().await;
        });
        bench::start(editor).await;
    });
    platform::page::title(move || title(window.editor()));
    // Only `quit` closes the window: there may be changes to save.
    let mut attributes = WindowAttributes::default();
    attributes.close_on_press = Some(false);
    app_window()
        .id("main")
        .title(move || title(window.editor()))
        .attributes(attributes)
        .content(move || main_view(window))
        .on_close_press(move |_| window.quit())
}
