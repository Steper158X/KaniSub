//! What the window shows of AI programs: the proposal for the line being
//! translated, the sign that one is connected, and what to enter in it.

use std::time::Duration;

use kanisub_core::{
    Line, Proposals,
    proposals::{Fault, faults, original},
};
use nsh_base::button;
use nsh_core::prelude::*;

use super::{Review, mcp_word};
use crate::{
    command::{Command, with_keys},
    dialogs::label,
    edit_box::{coloured, script_text},
    editor::Editor,
    icons::{Icon, icon},
    platform::{self, clipboard},
    theme::*,
    wide,
    widgets::{hint, named_button, small_button},
};

/// The word at a proposal in the grid. One for another original says so.
pub fn badge(is_old: impl Fn() -> bool + 'static) -> impl IntoElement {
    let is_old = computed(is_old);
    let colour = move || if is_old.get() { ERROR } else { ACCENT };
    view().flex_none().mx(px(3.0)).px(px(4.0)).rounded(px(3.0)).border_1().border_color(colour).child(
        text(move || if is_old.get() { t!("proposal.badge_old") } else { t!("proposal.badge") })
            .text_size(px(10.0))
            .line_height(px(13.0))
            .text_color(colour)
            .whitespace_nowrap(),
    )
}

/// What the box shows of the proposal for the active line.
#[derive(Clone, PartialEq)]
struct Shown {
    text: String,
    by: String,
    wrong: Vec<String>,
    /// The line as it would be.
    line: (usize, Line),
}

fn wrong(fault: Fault) -> String {
    match fault {
        Fault::TagsLost(tags) => t!("proposal.tags_lost", tags = tags.join(" ")),
        Fault::TagsAdded(tags) => t!("proposal.tags_added", tags = tags.join(" ")),
        Fault::TooFast { cps, .. } => t!("proposal.too_fast", cps = cps),
    }
}

fn shown(editor: Editor) -> Option<Shown> {
    let row = editor.active();
    editor.programs.proposals.with(|all| {
        if all.is_none() {
            return None;
        }
        editor.with_document(|d| {
            let (proposal, line, span) = (all.at(d, row)?, d.line(row)?, d.span(row)?);
            let mut said = Vec::new();
            if Proposals::is_old(proposal, d, row) {
                said.push(t!("proposal.old"));
            }
            said.extend(faults(&original(d, line), &proposal.text, span, editor.pace()).into_iter().map(wrong));
            let line = Line { text: proposal.text.clone(), ..line.clone() };
            Some(Shown { text: proposal.text.to_string(), by: proposal.by.to_string(), wrong: said, line: (row, line) })
        })
    })
}

/// The proposal for the line being translated, between its original and its
/// translation.
pub fn proposal_box(editor: Editor) -> impl IntoElement {
    let one = computed(move || shown(editor));
    let is_wide = editor.wide.watch(move || one.with(|one| one.as_ref().map(|one| one.line.clone())));
    let text_of = move || one.with(|one| one.as_ref().map_or_else(String::new, |one| one.text.clone()));
    let by = move || one.with(|one| t!("proposal.by", name = one.as_ref().map_or("", |one| &*one.by)));
    let wrong = move || one.with(|one| one.as_ref().map_or_else(String::new, |one| one.wrong.join(" · ")));
    let press = move |review: Review| {
        let command = Command::Review(review);
        move || {
            command.run(editor);
            editor.focus(crate::editor::Place::Text);
        }
    };
    let named = move |review: Review| {
        let command = Command::Review(review);
        move || with_keys(command.label(), command.keys_in_translation(editor))
    };
    let small = move |review: Review, word: fn() -> String| {
        let tip = named(review);
        named_button(word, tip, || true, press(review))
    };
    when(
        move || one.with(Option::is_some),
        move || {
            view()
                .flex_none()
                .mx(px(3.0))
                .mt(px(3.0))
                .border_1()
                .border_color(ACCENT)
                .rounded(px(3.0))
                .bg(WINDOW)
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap(px(6.0))
                        .px(px(6.0))
                        .pt(px(3.0))
                        .child(text(by).text_size(SMALL).text_color(ACCENT).font_weight(FontWeight::BOLD).flex_none())
                        .child(
                            text(wrong)
                                .text_size(SMALL)
                                .text_color(ERROR)
                                .flex_1()
                                .min_w(px(0.0))
                                .truncate()
                                .whitespace_nowrap(),
                        )
                        .child(when(move || is_wide.get(), wide::badge))
                        .child(small(Review::TakeNext, || t!("proposal.short_take_next")))
                        .child(small(Review::Take, || t!("proposal.short_take")))
                        .child(small(Review::Change, || t!("proposal.short_change")))
                        .child(small(Review::ThrowAway, || t!("proposal.short_throw_away"))),
                )
                .child(
                    view().h(px(44.0)).child(
                        script_text(editor.settings)
                            .value(move || Some(SharedString::from(text_of())))
                            .decorations(move || coloured(editor.settings, &text_of(), false))
                            .read_only(true)
                            .accessibility_label(|| Some(SharedString::from(t!("proposal.field"))))
                            .flex_1(),
                    ),
                )
        },
    )
}

/// While an AI program is connected: that it is, and a press that ends it.
pub fn sign(editor: Editor) -> impl IntoElement {
    let programs = editor.connection;
    let names = move || {
        let mut names = programs.here.with(|here| here.iter().map(|(_, name)| name.clone()).collect::<Vec<_>>());
        names.dedup();
        names.join(", ")
    };
    let says = move || t!("programs.end", name = names());
    when(
        move || programs.here.with(|here| !here.is_empty()),
        move || {
            button()
                .accessibility_label(move || Some(SharedString::from(says())))
                .tooltip(hint(says))
                .on_press(move || programs.end(editor))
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
                .child(icon(Icon::Program))
                .child(text(|| t!("programs.connected")).text_size(SMALL).text_color(ACCENT).whitespace_nowrap())
        },
    )
}

/// The line for a command window that tells Claude Code of this KaniSub. Without a
/// word that begins with a dash: PowerShell would keep some for itself.
fn for_claude_code(program: &str) -> String {
    // No path on Windows has a quote in it.
    let program =
        if cfg!(windows) { format!("\"{program}\"") } else { format!("'{}'", program.replace('\'', r"'\''")) };
    format!("claude mcp add --scope user kanisub {program} {}", mcp_word())
}

/// The same for the file of settings of Claude Desktop.
fn for_claude_desktop(program: &str) -> String {
    let server = serde_json::json!({ "command": program, "args": [mcp_word()] });
    format!(
        "{{\n  \"mcpServers\": {{\n    \"kanisub\": {{\n      \"command\": {},\n      \"args\": {}\n    }}\n  }}\n}}",
        server["command"], server["args"]
    )
}

/// What has to be entered in an AI program, ready to be copied.
pub fn setup() -> impl IntoElement {
    let Some(program) = platform::programs::program() else { return view() };
    let one =
        |name: fn() -> String, how: fn() -> String, what: String| {
            let is_copied = signal(false);
            let copied = what.clone();
            let copy = move || {
                clipboard::write(copied.clone());
                is_copied.set(true);
                spawn(async move {
                    timer(Duration::from_secs(2)).await;
                    is_copied.set(false);
                });
            };
            let word = move || if is_copied.get() { t!("programs.copied") } else { t!("programs.copy") };
            view()
                .gap(px(5.0))
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap(px(8.0))
                        .child(label(name).font_weight(FontWeight::BOLD).flex_1().min_w(px(0.0)))
                        .child(small_button(word, || true, copy)),
                )
                .child(label(how).text_size(SMALL).text_color(FAINT))
                .child(view().p(px(7.0)).border_1().border_color(LINE).rounded(px(2.0)).bg(PAPER).child(
                    text(move || what.clone()).text_size(SMALL).text_color(TEXT).font_family("Consolas, monospace"),
                ))
        };
    view()
        .gap(px(14.0))
        .mt(px(12.0))
        .child(one(|| t!("programs.claude_code"), || t!("programs.claude_code_how"), for_claude_code(&program)))
        .child(one(
            || t!("programs.claude_desktop"),
            || t!("programs.claude_desktop_how"),
            for_claude_desktop(&program),
        ))
        .child(label(|| t!("programs.where_proposals")).text_size(SMALL).text_color(FAINT))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_to_enter_names_this_program() {
        let path = r"D:\My Files\KaniSub\KaniSub.exe";
        let line = for_claude_code(path);
        assert!(line.starts_with("claude mcp add --scope user kanisub ") && line.ends_with(" mcp"), "{line}");
        assert!(line.contains(path));
        let settings: serde_json::Value = serde_json::from_str(&for_claude_desktop(path)).unwrap();
        assert_eq!(settings["mcpServers"]["kanisub"], serde_json::json!({ "command": path, "args": ["mcp"] }));
    }
}
