//! The main window.

use nsh_core::{
    desktop::{QuitRequestOptions, WindowAttributes},
    element::desktop::{self, window as app_window},
    prelude::*,
};

use crate::{
    audio::audio,
    bench, command,
    dialogs::dialogs,
    edit_box::edit_box,
    editor::{Dock, Editor, Status},
    find::find_panel,
    grid::grid,
    menu::{menu_bar, toolbar},
    platform::{files, sound, work},
    settings::{Layout, Settings},
    theme::*,
    translation::translation,
    video::video,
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
        Status::Failed(error) => t!("status.failed", error = error),
        Status::Replaced(lines) => t!("status.replaced", lines = lines),
        Status::NotFound => t!("status.not_found"),
        Status::KeyTaken => t!("status.key_taken"),
        Status::NotText(name) => t!("status.not_text", name = name),
        Status::Unreadable(name) => t!("status.unreadable", name = name),
        Status::NoCopies => t!("status.no_copies"),
        Status::NoCopy => t!("status.no_copy"),
        Status::Sound(stage) => stage.text(),
        Status::OriginalDamaged(name) => t!("status.original_damaged", name = name),
        Status::OriginalMatched(name, lines) => t!("status.original_matched", name = name, lines = lines),
        Status::OriginalNotKept(error) => t!("status.original_not_kept", error = error),
        Status::OriginalTaken(found, lines) => t!("status.original_taken", found = found, lines = lines),
        Status::AllTranslated => t!("status.all_translated"),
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
        .child(part(text(selected)))
}

fn title(editor: Editor) -> String {
    let name = editor.file_name();
    let name = if name.is_empty() { t!("file.untitled") } else { name };
    format!("{}{name} – {}", if editor.dirty.get() { "* " } else { "" }, crate::NAME)
}

/// The picture and what is about the active line, over the lines.
fn panels(editor: Editor, settings: Settings, is_translating: bool) -> impl IntoElement {
    let line = view().flex_1().min_w(px(0.0));
    let line = if is_translating {
        line.child(translation(editor, settings))
    } else {
        line.child(audio(editor)).child(edit_box(editor, settings))
    };
    // Half of a usual window's height, as wide as the picture needs on the
    // left. The original text takes its room from the grid.
    let least = move || if !is_translating && settings.show_original.get() { 450.0 } else { 340.0 };
    view()
        .flex_1()
        .min_w(px(0.0))
        .child(
            view()
                .h(relative(if is_translating { 0.4 } else { 0.5 }))
                .min_h(move || px(if is_translating { 230.0 } else { least() }))
                .flex_none()
                .flex_row()
                .child(
                    view()
                        .w(relative(if is_translating { 0.35 } else { 0.42 }))
                        .flex_none()
                        .border_r_1()
                        .border_color(LINE)
                        .child(video(editor)),
                )
                .child(line),
        )
        .child(grid(editor, settings, is_translating))
}

fn main_view(editor: Editor, settings: Settings) -> impl IntoElement {
    command::bind(editor);
    let docked = move |dock: Dock| when(move || editor.find.get() == Some(dock), move || find_panel(editor, dock));
    let is_translating = computed(move || settings.layout.get() == Layout::Translation);
    view()
        .flex_1()
        .bg(WINDOW)
        .on_file_drop(move |files: &FileDropEvent| editor.open_dropped(files))
        .child(menu_bar(editor, settings))
        .child(toolbar(editor))
        .child(
            view()
                .flex_1()
                .min_h(px(0.0))
                .flex_row()
                .child(dynamic(move || panels(editor, settings, is_translating.get())))
                .child(docked(Dock::Right)),
        )
        .child(docked(Dock::Bottom))
        .child(status_line(editor))
        .child(dialogs(editor, settings))
        .child(bench::probe())
}

#[component]
pub fn App() -> impl IntoElement {
    set_tokens(crate::theme::tokens());
    crate::edit_box::teach_words();
    let settings = Settings::load();
    let editor = Editor::new(settings);
    editor.run_clock();
    editor.follow_line();
    command::bind_everywhere(editor, settings);
    desktop::on_quit_request(move || editor.quit());
    // Logging out and shutting down ask first too.
    desktop::set_quit_request_options(QuitRequestOptions::default().system(true));
    if let Some(place) = files::place_at_start(&sound::EXTENSIONS) {
        editor.audio.open(editor, place, None);
    }
    spawn(async move {
        if let Some(opened) = files::at_start(&sound::EXTENSIONS).await {
            editor.load(opened).await;
        }
        editor.focus(crate::editor::Place::Text);
        work::start(async move {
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
