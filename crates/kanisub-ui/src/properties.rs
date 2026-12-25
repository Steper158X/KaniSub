//! What the script says of itself, as Aegisub's Script Properties. All of it
//! is one step to undo, and only what was changed is written.

use kanisub_core::properties::{COLLISIONS, MATRICES, Properties, Property, side};
use kanisub_media::video::{Info, convert::Matrix};
use nsh_core::prelude::*;

use crate::{
    dialogs::{button, cancel, frame, label},
    editor::Editor,
    theme::*,
    widgets::{choice, field, named_button, text_field, tick},
};

/// The first column, wide enough for longer languages than these.
const NAMES: Points = px(150.0);

const DETAILS: [(Property, fn() -> String); 8] = [
    (Property::Title, || t!("properties.title")),
    (Property::Script, || t!("properties.script")),
    (Property::Translation, || t!("properties.translation")),
    (Property::Editing, || t!("properties.editing")),
    (Property::Timing, || t!("properties.timing")),
    (Property::SynchPoint, || t!("properties.synch_point")),
    (Property::UpdatedBy, || t!("properties.updated_by")),
    (Property::UpdateDetails, || t!("properties.update_details")),
];

fn wraps() -> Vec<(String, String)> {
    let each = [t!("properties.wrap_0"), t!("properties.wrap_1"), t!("properties.wrap_2"), t!("properties.wrap_3")];
    each.into_iter().enumerate().map(|(n, what)| (n.to_string(), what)).collect()
}

fn collisions() -> Vec<(String, String)> {
    let each = [t!("properties.collisions_normal"), t!("properties.collisions_reverse")];
    COLLISIONS.map(str::to_owned).into_iter().zip(each).collect()
}

/// The size a video is shown in: as in Aegisub, one side grows where its
/// pixels are not square.
fn size_of(info: &Info) -> [String; 2] {
    let grown = |side: u32, by: f64| (f64::from(side) * by.max(1.0)).round().to_string();
    [grown(info.width as u32, info.shape), grown(info.height as u32, 1.0 / info.shape)]
}

/// What libass advises to write for a video's colours: only these two are
/// understood alike everywhere.
fn matrix_of(info: &Info, is_blank: bool) -> &'static str {
    let colours = info.colours();
    match (colours.matrix, colours.full) {
        _ if is_blank => "None",
        (Matrix::Bt601, false) => "TV.601",
        (Matrix::Bt601, true) => "PC.601",
        (Matrix::Bt709, false) => "TV.709",
        (Matrix::Bt709, true) => "PC.709",
        _ => "None",
    }
}

fn row(name: fn() -> String, control: impl IntoElement) -> View {
    view()
        .flex_row()
        .items_center()
        .gap(px(10.0))
        .child(label(name).w(NAMES).flex_none())
        .child(view().flex_1().min_w(px(0.0)).flex_row().items_center().gap(px(6.0)).child(control))
}

fn part(name: fn() -> String) -> View {
    let title = label(name).font_weight(FontWeight::BOLD).pb(px(4.0)).border_b_1().border_color(LINE);
    view().gap(px(6.0)).child(title)
}

/// A word on a control, under it.
fn note(says: fn() -> String) -> impl IntoElement {
    label(says).text_size(SMALL).text_color(FAINT).ml(NAMES + px(10.0))
}

pub fn properties(editor: Editor) -> impl IntoElement {
    let before = editor.with_document_now(Properties::of);
    let now = signal(before.clone());
    let text = move |one: Property| now.with(|now| now.text(one).to_owned());
    let meant = move |one: Property| now.with(|now| now.meant(one).to_owned());
    let set = move |one: Property, text: &str| now.update(|now| now.set(one, text));

    let mut details = part(|| t!("properties.details"));
    for (one, name) in DETAILS {
        let input = text_field(move || text(one), name, move |typed| set(one, typed));
        let input = input.auto_focus(one == Property::Title);
        details = details.child(row(name, field().flex_1().min_w(px(0.0)).child(input)));
    }

    let video = editor.video.loaded;
    let has_video = move || video.with(Option::is_some);
    let from_video = move |name: fn() -> String, take: fn(&mut Properties, &Info, bool)| {
        let take = move || {
            video.with_untracked(|video| {
                if let Some(video) = video {
                    now.update(|now| take(now, &video.info, video.place.is_none()));
                }
            });
        };
        button(editor, named_button(|| t!("properties.from_video"), name, has_video, take))
    };
    let number = move |one: Property, name: fn() -> String| {
        let take = move |typed: &str| {
            if let Some(side) = side(typed) {
                set(one, &side);
            }
        };
        field().w(px(76.0)).child(text_field(move || text(one), name, take))
    };
    let size = move |width, height, wide: fn() -> String, high: fn() -> String| {
        let by = label("×").flex_none();
        view().flex_row().items_center().gap(px(6.0)).child(number(width, wide)).child(by).child(number(height, high))
    };
    let matrices = move || {
        let named = |name: &str| match name {
            "None" => t!("properties.matrix_none"),
            name => name.to_owned(),
        };
        let mut each = vec![(String::new(), t!("properties.not_set"))];
        each.extend(MATRICES.map(|name| (name.to_owned(), named(name))));
        let own = meant(Property::Matrix);
        if !each.iter().any(|(name, _)| *name == own) {
            each.push((own.clone(), own));
        }
        each
    };
    let picture = part(|| t!("properties.resolution"))
        .child(
            row(
                || t!("properties.size"),
                size(Property::Width, Property::Height, || t!("properties.width"), || t!("properties.height")),
            )
            .child(from_video(
                || t!("properties.size_from_video"),
                |now, info, _| {
                    let [width, height] = size_of(info);
                    now.set(Property::Width, &width);
                    now.set(Property::Height, &height);
                },
            )),
        )
        .child(
            row(
                || t!("properties.layout"),
                size(
                    Property::LayoutWidth,
                    Property::LayoutHeight,
                    || t!("properties.layout_width"),
                    || t!("properties.layout_height"),
                ),
            )
            .child(from_video(
                || t!("properties.layout_from_video"),
                |now, info, _| {
                    let [width, height] = size_of(info);
                    now.set(Property::LayoutWidth, &width);
                    now.set(Property::LayoutHeight, &height);
                },
            )),
        )
        .child(
            row(
                || t!("properties.matrix"),
                choice(
                    matrices,
                    move || meant(Property::Matrix),
                    || t!("properties.matrix"),
                    px(172.0),
                    move |name| set(Property::Matrix, name),
                ),
            )
            .child(from_video(
                || t!("properties.matrix_from_video"),
                |now, info, is_blank| now.set(Property::Matrix, matrix_of(info, is_blank)),
            )),
        )
        .child(note(|| t!("properties.matrix_note")));

    let wide = px(330.0);
    let drawing = part(|| t!("properties.options"))
        .child(row(
            || t!("properties.wrap"),
            choice(
                wraps,
                move || meant(Property::Wrap),
                || t!("properties.wrap"),
                wide,
                move |name| set(Property::Wrap, name),
            ),
        ))
        .child(row(
            || t!("properties.collisions"),
            choice(
                collisions,
                move || meant(Property::Collisions),
                || t!("properties.collisions"),
                wide,
                move |name| set(Property::Collisions, name),
            ),
        ))
        .child(note(|| t!("properties.collisions_note")))
        .child(view().ml(NAMES + px(10.0)).child(tick(
            || t!("properties.scaled_border"),
            move || now.with(|now| now.meant(Property::ScaledBorder) == "yes"),
            move |on| set(Property::ScaledBorder, if on { "yes" } else { "no" }),
        )));

    let ok = move || {
        editor.describe(|document| now.with_untracked(|now| now.write(&before, document)));
        editor.modal.set(None);
    };
    let contents = view().gap(px(12.0)).child(details).child(picture).child(drawing);
    frame(editor, || t!("properties.what"), 540.0, contents, (|| t!("dialog.ok"), ok), vec![cancel(editor)])
}
