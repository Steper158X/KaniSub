//! The panel of the timing post-processor. It says how many lines would change
//! while its options are set.

use std::{collections::BTreeSet, sync::Arc, time::Duration};

use kanisub_core::{
    Document, Edit, Line, Selection, Span,
    post::{self, Adjacent, Backwards, Post, Scenes, Snap},
};
use nsh_core::prelude::*;

use crate::{
    editor::{Editor, Status},
    fields::number,
    platform::work,
    settings::kept,
    theme::*,
    tool::{Action, Dock, Panel, group, switch},
    widgets::{field, live_field, small_button, tick},
};

/// The options, kept while the panel is closed.
#[derive(Clone, Copy, PartialEq)]
pub struct Posting {
    leads_in: Signal<bool>,
    lead_in: Signal<i32>,
    leads_out: Signal<bool>,
    lead_out: Signal<i32>,
    joins: Signal<bool>,
    gap: Signal<i32>,
    overlap: Signal<i32>,
    /// In percent.
    bias: Signal<i32>,
    snaps: Signal<bool>,
    start_before: Signal<i32>,
    start_after: Signal<i32>,
    end_before: Signal<i32>,
    end_after: Signal<i32>,
    only_selected: Signal<bool>,
}

impl Posting {
    pub fn load() -> Self {
        let Post { lead_in, lead_out, adjacent, snap } = Post::default();
        let (adjacent, snap) = (adjacent.expect("on at first"), snap.expect("on at first"));
        Posting {
            leads_in: *kept("post_lead_in_on", true),
            lead_in: *kept("post_lead_in", lead_in.unwrap_or_default()),
            leads_out: *kept("post_lead_out_on", true),
            lead_out: *kept("post_lead_out", lead_out.unwrap_or_default()),
            joins: *kept("post_adjacent_on", true),
            gap: *kept("post_gap", adjacent.gap),
            overlap: *kept("post_overlap", adjacent.overlap),
            bias: *kept("post_bias", (adjacent.bias * 100.0).round() as i32),
            snaps: *kept("post_snap_on", true),
            start_before: *kept("post_start_before", snap.start_before),
            start_after: *kept("post_start_after", snap.start_after),
            end_before: *kept("post_end_before", snap.end_before),
            end_after: *kept("post_end_after", snap.end_after),
            only_selected: *kept("post_only_selected", false),
        }
    }

    fn wanted(&self) -> Post {
        Post {
            lead_in: self.leads_in.get().then(|| self.lead_in.get()),
            lead_out: self.leads_out.get().then(|| self.lead_out.get()),
            adjacent: self.joins.get().then(|| Adjacent {
                gap: self.gap.get(),
                overlap: self.overlap.get(),
                bias: f64::from(self.bias.get()) / 100.0,
            }),
            snap: self.snaps.get().then(|| Snap {
                start_before: self.start_before.get(),
                start_after: self.start_after.get(),
                end_before: self.end_before.get(),
                end_after: self.end_after.get(),
            }),
        }
    }
}

type Changes = Result<Vec<(usize, Span)>, Backwards>;

/// Frames and scenes to work with; both have to be known.
fn has_scenes(editor: Editor) -> bool {
    editor.video.has_rate() && !editor.video.keyframes().is_empty()
}

/// What the options would do to a document, for another thread.
fn job(editor: Editor, without: &BTreeSet<Arc<str>>) -> impl FnOnce(&Document, &Selection) -> Changes + Send + use<> {
    let posting = editor.posting;
    let wanted = posting.wanted();
    let only_selected = posting.only_selected.get();
    let styles: BTreeSet<Arc<str>> =
        editor.styles.with(|styles| styles.iter().filter(|name| !without.contains(*name)).cloned().collect());
    let scenes = has_scenes(editor).then(|| {
        let video = editor.video;
        (video.keyframes(), video.rate(), video.is_open().then(|| video.last_frame()))
    });
    move |document, selection| {
        let takes =
            |row: usize, line: &Line| styles.contains(&line.style) && (!only_selected || selection.contains(row));
        let scenes = scenes.as_ref().map(|(keys, rate, last)| Scenes { keys, rate, last: *last });
        post::process(document, &wanted, scenes, takes)
    }
}

pub(crate) fn process(editor: Editor, without: BTreeSet<Arc<str>>) {
    let make = move |editor: Editor| {
        let job = untracked(|| job(editor, &without));
        move |document: &Document, selection: &Selection, _: &dyn Fn() -> bool| Ok(job(document, selection))
    };
    editor.look(make, |editor, changes: Changes| match changes {
        Err(Backwards(row)) => {
            editor.go_to(row);
            editor.status.set(Status::Backwards(row + 1));
        }
        Ok(changes) => {
            editor.seal();
            if !changes.is_empty() {
                editor.edit(Edit::Times, |document| post::apply(document, &changes));
            }
            editor.status.set(Status::Replaced(changes.len()));
            editor.close_tool();
        }
    });
}

/// A number of milliseconds, or of percents.
fn amount(name: fn() -> String, value: Signal<i32>, most: i32) -> impl IntoElement {
    let take = move |text: &str| {
        if let Some(new) = number(text) {
            value.set(new.clamp(0, most));
        }
    };
    let input = live_field(move || value.get().to_string(), name, take, || {}, || {});
    view()
        .flex_row()
        .items_center()
        .justify_between()
        .gap(px(8.0))
        .child(text(name).flex_1().text_size(SMALL).text_color(TEXT))
        .child(field().w(px(62.0)).child(input))
}

/// Longer than any line should become.
const MOST: i32 = 60_000;

pub fn panel(editor: Editor) -> AnyElement {
    let posting = editor.posting;
    let without = signal(BTreeSet::<Arc<str>>::new());
    // How many lines would change, or the line that ends before it starts.
    let outcome = signal(None::<Result<usize, usize>>);
    let turn = std::rc::Rc::new(std::cell::Cell::new(0_u32));
    effect(move || {
        editor.history.with(|_| ());
        let selection = if posting.only_selected.get() { editor.selection.get() } else { Selection::at(0) };
        let job = without.with(|without| job(editor, without));
        turn.set(turn.get() + 1);
        let (now, turn) = (turn.get(), turn.clone());
        spawn(async move {
            // Not at every key while a number is typed.
            timer(Duration::from_millis(120)).await;
            if turn.get() != now {
                return;
            }
            let document = editor.document();
            let done = work::run(move || job(&document, &selection)).await;
            if turn.get() == now {
                outcome.set(done.map(|done| match done {
                    Ok(changes) => Ok(changes.len()),
                    Err(Backwards(row)) => Err(row + 1),
                }));
            }
        });
    });

    let part = |is_on: Signal<bool>, title: fn() -> String, inside: View| {
        view()
            .gap(px(5.0))
            .child(switch(title, is_on))
            .child(inside.pl(px(19.0)).gap(px(4.0)).style_when(move || !is_on.get(), |s| s.hidden()))
    };
    let styles = dynamic(move || {
        let mut all = view().p(px(4.0)).gap(px(4.0));
        for name in editor.styles.get() {
            let (shown, of) = (name.to_string(), name.clone());
            let is_on = computed(move || without.with(|without| !without.contains(&of)));
            let set = move |on: bool| {
                without.update(|without| {
                    if on {
                        without.remove(&name)
                    } else {
                        without.insert(name.clone())
                    };
                });
            };
            all = all.child(tick(move || shown.clone(), move || is_on.get(), set));
        }
        all
    });
    let every = move |on: bool| {
        let all = editor.styles.get_untracked();
        without.set(if on { BTreeSet::new() } else { all.into_iter().collect() });
    };
    let styles = view()
        .gap(px(5.0))
        .child(
            view().max_h(px(90.0)).border_1().border_color(FIELD_LINE).rounded(px(2.0)).child(scroll().child(styles)),
        )
        .child(
            view()
                .flex_row()
                .gap(px(6.0))
                .child(small_button(|| t!("paste_over.all"), || true, move || every(true)))
                .child(small_button(|| t!("paste_over.none"), || true, move || every(false))),
        );
    let has_scenes = computed(move || has_scenes(editor));
    let snap = view()
        .child(amount(|| t!("post.start_before"), posting.start_before, MOST))
        .child(amount(|| t!("post.start_after"), posting.start_after, MOST))
        .child(amount(|| t!("post.end_before"), posting.end_before, MOST))
        .child(amount(|| t!("post.end_after"), posting.end_after, MOST));
    let snap = view()
        .child(part(posting.snaps, || t!("post.snap"), snap).style_when(move || !has_scenes.get(), |s| s.hidden()))
        .child(when(move || !has_scenes.get(), || text(|| t!("post.no_scenes")).text_size(SMALL).text_color(FAINT)));
    let said = move || match outcome.get() {
        None => t!("post.counting"),
        Some(Ok(lines)) => t!("shift.count", lines = lines),
        Some(Err(row)) => t!("post.backwards", row = row),
    };
    let contents = view()
        .gap(px(10.0))
        .child(part(
            posting.leads_in,
            || t!("post.lead_in"),
            view().child(amount(|| t!("post.add_in"), posting.lead_in, MOST)),
        ))
        .child(part(
            posting.leads_out,
            || t!("post.lead_out"),
            view().child(amount(|| t!("post.add_out"), posting.lead_out, MOST)),
        ))
        .child(part(
            posting.joins,
            || t!("post.adjacent"),
            view()
                .child(amount(|| t!("post.gap"), posting.gap, MOST))
                .child(amount(|| t!("post.overlap"), posting.overlap, MOST))
                .child(amount(|| t!("post.bias"), posting.bias, 100)),
        ))
        .child(snap)
        .child(group(|| t!("post.styles"), styles))
        .child(switch(|| t!("post.only_selected"), posting.only_selected))
        .child(text(said).text_size(SMALL).text_color(move || match outcome.get() {
            Some(Err(_)) => ERROR,
            _ => TEXT,
        }));
    let ok = move || process(editor, without.get_untracked());
    Panel {
        title: Box::new(|| t!("command.post")),
        dock: Dock::Right,
        width: 280.0,
        more: None,
        contents: contents.into_element(),
        fills: false,
        first: None,
        enter: Some(Box::new(ok)),
        actions: vec![
            Action::new(|| t!("dialog.ok"), ok).when(move || outcome.get() != Some(Ok(0))),
            Action::new(|| t!("dialog.cancel"), move || editor.close_tool()),
        ],
    }
    .show(editor)
}
