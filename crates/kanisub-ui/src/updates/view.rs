//! What the window shows of new versions: the question whether KaniSub may
//! look for them, the sign that there is one, and the dialog about it.

use kanisub_core::releases::{Reader, Release, Row, what_is_new};
use nsh_base::button;
use nsh_core::prelude::*;

use super::{MINE, Shown, Why};
use crate::{
    dialogs::{frame, label},
    editor::{Editor, Modal},
    icons::{Icon, icon},
    platform::updates::{Package, host},
    settings::languages,
    theme::*,
    widgets::{hint, small_button},
};

/// The question, in a line that is in nobody's way.
pub fn question(editor: Editor) -> impl IntoElement {
    let updates = editor.updates;
    when(
        move || updates.asks.get(),
        move || {
            let say = move |may: bool| move || updates.answer(may);
            view()
                .flex_none()
                .flex_row()
                .items_center()
                .gap(px(8.0))
                .px(px(8.0))
                .py(px(4.0))
                .bg(WINDOW)
                .border_t_1()
                .border_color(LINE)
                .text_color(ACCENT)
                .child(view().flex_none().child(icon(Icon::Update)))
                .child(label(|| t!("updates.ask")).flex_1().min_w(px(0.0)))
                .child(small_button(|| t!("updates.yes"), || true, say(true)))
                .child(small_button(|| t!("updates.no"), || true, say(false)))
        },
    )
}

/// That there is a new version, for as long as it is not skipped.
pub fn sign(editor: Editor) -> impl IntoElement {
    let found = editor.updates.found;
    let says = move || found.with(|one| t!("updates.sign", version = one.as_ref().map_or("", |one| &*one.name)));
    let open = move || {
        if let Some(release) = found.get_untracked() {
            editor.modal.set(Some(Modal::Update(Shown::New(release))));
        }
    };
    when(
        move || found.with(Option::is_some),
        move || {
            button()
                .accessibility_label(move || Some(SharedString::from(says())))
                .tooltip(hint(|| t!("updates.news")))
                .on_press(open)
                .h(px(19.0))
                .flex_none()
                .flex_row()
                .items_center()
                .gap(px(4.0))
                .mx(px(8.0))
                .px(px(6.0))
                .rounded(px(3.0))
                .border_1()
                .border_color(ACCENT)
                .hover(|s| s.bg(HOVER))
                .active(|s| s.bg(PRESSED))
                .focus_visible(|s| s.border_color(TEXT))
                .text_color(ACCENT)
                .child(icon(Icon::Update))
                .child(text(says).text_size(SMALL).text_color(ACCENT).whitespace_nowrap())
        },
    )
}

/// How this copy gets to be the new version.
fn how(package: Package) -> String {
    match package {
        Package::Installer => t!("updates.installer"),
        Package::Portable => t!("updates.portable"),
        Package::Deb => t!("updates.package", kind = "deb"),
        Package::Rpm => t!("updates.package", kind = "rpm"),
        Package::AppImage => t!("updates.appimage"),
    }
}

/// What the release says is new, in the language the interface has.
fn news_of(release: &Release) -> Vec<Row> {
    let (tags, languages): (Vec<_>, Vec<_>) = languages().into_iter().unzip();
    let news: Vec<_> = tags.into_iter().map(|tag| t!("updates.news", locale = tag)).collect();
    what_is_new(&release.text, Reader { language: &t!("language.name"), languages: &languages, news: &news })
}

fn row(row: &Row) -> impl IntoElement + use<> {
    let said = label(row.text().to_owned()).line_height(px(18.0));
    match row {
        Row::Heading(_) => view().mt(px(4.0)).child(said.font_weight(FontWeight::BOLD)),
        Row::Point(_) => view()
            .flex_row()
            .gap(px(7.0))
            .pl(px(4.0))
            .child(label("•").line_height(px(18.0)).flex_none())
            .child(said.flex_1().min_w(px(0.0))),
        Row::Plain(_) => view().child(said),
    }
}

fn new(editor: Editor, release: Release) -> impl IntoElement {
    let name = release.name.clone();
    let is_out = move || t!("updates.is_out", version = name, mine = MINE);
    let mut contents = view().gap(px(8.0)).child(label(is_out).font_weight(FontWeight::BOLD));
    if release.is_test {
        contents = contents.child(label(|| t!("updates.is_test")));
    }
    if let Some(package) = host().and_then(|host| host.package) {
        contents = contents.child(label(move || how(package)));
    }
    let text = release.clone();
    let news = dynamic(move || {
        let mut all = view().gap(px(5.0));
        let rows = news_of(&text);
        if rows.is_empty() {
            return all;
        }
        all = all.child(label(|| t!("updates.news")).font_weight(FontWeight::BOLD).mt(px(4.0)));
        let mut list = view().gap(px(5.0)).p(px(10.0)).border_1().border_color(LINE).rounded(px(2.0)).bg(PAPER);
        for one in &rows {
            list = list.child(row(one));
        }
        all.child(list)
    });
    let page = release.page();
    let open = move || {
        let page = page.clone();
        crate::platform::work::start(async move {
            editor.modal.set(match open_url(page.clone()).await {
                true => None,
                false => Some(Modal::Update(Shown::Failed(Why::NoBrowser(page)))),
            });
        });
    };
    let later = move || editor.modal.set(None);
    let skip = move || {
        editor.updates.skip(&release);
        editor.modal.set(None);
    };
    frame(
        editor,
        || t!("updates.title"),
        560.0,
        contents.child(news),
        (|| t!("updates.open"), open),
        vec![(|| t!("updates.later"), Box::new(later)), (|| t!("updates.skip"), Box::new(skip))],
    )
}

pub fn dialog(editor: Editor, shown: Shown) -> AnyElement {
    let told = |what: Reactive<SharedString>| {
        let close = move || editor.modal.set(None);
        let title = || crate::widgets::title(t!("command.check_updates"));
        frame(editor, title, 420.0, label(what), (|| t!("dialog.close"), close), Vec::new()).into_element()
    };
    match shown {
        Shown::New(release) => new(editor, release).into_element(),
        Shown::Looking => told((|| t!("updates.looking")).into_reactive()),
        Shown::Newest => told((|| t!("updates.newest", version = MINE)).into_reactive()),
        Shown::Failed(why) => told(
            (move || match &why {
                Why::NoWay => t!("updates.no_way"),
                Why::NotSecure => t!("updates.not_secure"),
                Why::NoAnswer => t!("updates.no_answer"),
                Why::Limit(minutes) => t!("updates.limit", minutes = minutes),
                Why::NoBrowser(page) => t!("updates.no_browser", page = page),
            })
            .into_reactive(),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::language::texts;

    /// What readers of both languages get of a file in docs/release.
    fn read(text: &str) -> [Vec<Row>; 2] {
        let of = |key: &str| ["en", "th"].map(|tag| texts(tag)[key].clone());
        let (languages, news) = (of("language.name"), of("updates.news"));
        [0, 1].map(|at| what_is_new(text, Reader { language: &languages[at], languages: &languages, news: &news }))
    }

    /// The dialog shows only that part of a text: docs/releasing.md.
    #[test]
    fn the_text_of_every_release_says_what_is_new() {
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/release");
        for file in std::fs::read_dir(folder).unwrap() {
            let file = file.unwrap();
            let name = file.file_name().to_string_lossy().into_owned();
            let text = std::fs::read_to_string(file.path()).unwrap();
            let [english, thai] = read(&text);
            let is_thai = |row: &Row| row.text().contains(|c| ('\u{e00}'..'\u{e80}').contains(&c));
            assert!(!english.iter().any(is_thai), "{name}");
            for part in [&english, &thai] {
                for sign in ["**", "](", "<!--", "|", "`"] {
                    assert!(!part.iter().any(|row| row.text().contains(sign)), "{name} has {sign}");
                }
            }
            // The first one came before there was a dialog to show it.
            if name == "0.1.0.md" {
                assert_eq!(english[0].text().split(' ').next(), Some("KaniSub"));
                assert!(is_thai(&thai[0]));
                continue;
            }
            let has = |heading: &str| text.lines().any(|line| line.trim_start_matches('#').trim() == heading);
            for (tag, part) in [("en", &english), ("th", &thai)] {
                let heading = &texts(tag)["updates.news"];
                assert!(has(heading) && !part.is_empty(), "{name} has no part “{heading}”");
            }
        }
    }
}
