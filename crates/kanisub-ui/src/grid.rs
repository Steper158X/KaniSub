//! The list of lines. Only the rows in view exist, however long the script.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    sync::Arc,
};

use kanisub_core::{
    Document, Line, Proposals, Selection, Span, Style,
    check::Spot,
    edit::TimePart,
    original::{Progress, Source, progress},
    proposals::Pace,
    tags, time,
    timecodes::Framerate,
    widest::{Measure, Widest},
};
use nsh_core::{
    AccessibilityRole, AccessibilityState, AccessibilityValue, TouchEvent, TouchPhase,
    keymap::{Keystroke, Modifiers},
    prelude::*,
};

use crate::{
    editor::{Editor, Place},
    fields::frames,
    menu::{with_column_menu, with_line_menu},
    settings::{Settings, Tags},
    theme::*,
    wide::badge,
};

/// The columns, in their order. The text is not one of them: it is always there
/// and takes the rest of the width.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Column {
    Number,
    Layer,
    Start,
    End,
    Cps,
    Style,
    Actor,
    Effect,
    Left,
    Right,
    Vertical,
}

impl Column {
    pub const ALL: [Column; 11] = [
        Column::Number,
        Column::Layer,
        Column::Start,
        Column::End,
        Column::Cps,
        Column::Style,
        Column::Actor,
        Column::Effect,
        Column::Left,
        Column::Right,
        Column::Vertical,
    ];

    /// Its place in [`Settings::hidden_columns`].
    pub fn bit(self) -> u32 {
        1 << self as u32
    }

    fn title(self) -> String {
        match self {
            Column::Number => "#".to_owned(),
            Column::Layer => t!("grid.layer"),
            Column::Start => t!("grid.start"),
            Column::End => t!("grid.end"),
            Column::Cps => t!("grid.cps"),
            Column::Style => t!("grid.style"),
            Column::Actor => t!("grid.actor"),
            Column::Effect => t!("grid.effect"),
            Column::Left => t!("grid.left"),
            Column::Right => t!("grid.right"),
            Column::Vertical => t!("grid.vertical"),
        }
    }

    /// What the menu of the columns calls it.
    pub fn name(self) -> String {
        match self {
            Column::Number => t!("column.number"),
            Column::Layer => t!("column.layer"),
            Column::Start => t!("column.start"),
            Column::End => t!("column.end"),
            Column::Cps => t!("column.cps"),
            Column::Left => t!("column.left"),
            Column::Right => t!("column.right"),
            Column::Vertical => t!("column.vertical"),
            other => other.title(),
        }
    }

    fn is_number(self) -> bool {
        !matches!(self, Column::Style | Column::Actor | Column::Effect)
    }
}

/// What a row shows, made in one go: cells change only when their part does.
#[derive(Clone, PartialEq, Default)]
struct Row {
    /// By [`Column`]; the ones not shown stay empty.
    cells: [SharedString; 11],
    cps: Option<u32>,
    text: String,
}

/// How a row stands out.
#[derive(Clone, Copy, PartialEq, Default)]
struct State {
    selected: bool,
    active: bool,
    comment: bool,
    in_frame: bool,
    /// Shows at the same time as the active line.
    overlaps: bool,
}

impl State {
    fn background(self) -> AdaptiveColor {
        match self {
            State { selected: true, comment: true, .. } => ROW_SELECTED_COMMENT,
            State { selected: true, .. } => ROW_SELECTED,
            State { in_frame: true, .. } => ROW_IN_FRAME,
            State { comment: true, .. } => ROW_COMMENT,
            _ => PAPER,
        }
    }
}

/// Widths of the columns by [`Column`]. Zero for those that are hidden, or
/// where no line has anything.
#[derive(Clone, Copy, PartialEq)]
struct Columns([Points; 11]);

impl Columns {
    fn of(widest: &Widest, count: usize, hidden: u32, by_frame: Option<&Framerate>, (font, size): (&str, u32)) -> Self {
        // In quotes, the one of the desktop would be a font of that name.
        let font = if font == FONT { format!("{size}px {font}") } else { format!("{size}px \"{font}\"") };
        let bold = format!("bold {font}");
        let width = |font: &str, text: &str| measure_text(font, text) + px(11.0);
        let number = |n: i32| (n != 0).then(|| "0".repeat(n.to_string().len()));
        let name = |name: &str| (!name.is_empty()).then(|| name.to_owned());
        let time = |ms: i32, part| {
            let span = Span { start: ms, end: ms };
            Some(match by_frame {
                Some(rate) => "0".repeat(frames(rate, span, part).to_string().len()),
                None => "0:00:00.00".to_owned(),
            })
        };
        Columns(Column::ALL.map(|column| {
            let content = match column {
                _ if hidden & column.bit() != 0 => None,
                Column::Number => Some("0".repeat(count.to_string().len().max(2) + 1)),
                Column::Layer => number(widest.layer),
                Column::Start => time(widest.start, TimePart::Start),
                Column::End => time(widest.end, TimePart::End),
                Column::Cps => Some("999".to_owned()),
                Column::Style => name(&widest.style),
                Column::Actor => name(&widest.actor),
                Column::Effect => name(&widest.effect),
                Column::Left => number(widest.margins[0]),
                Column::Right => number(widest.margins[1]),
                Column::Vertical => number(widest.margins[2]),
            };
            // A line that is too fast says so in bold.
            let content = content.map(|content| {
                let font = if column == Column::Cps { &bold } else { &font };
                width(font, &content).max(width(font, &column.title())).min(px(220.0))
            });
            content.unwrap_or(px(0.0))
        }))
    }

    fn width(&self, column: Column) -> Points {
        self.0[column as usize]
    }

    /// A bit for each column that is shown.
    fn shown(&self) -> u32 {
        Column::ALL.iter().filter(|column| self.width(**column) > px(0.0)).map(|column| column.bit()).sum()
    }
}

/// `text` as the grid shows it. What is longer than any row is left out.
fn shown_text(text: &str, tags: Tags) -> String {
    const MOST: usize = 512;
    let mut shown = match tags {
        Tags::Show => text.to_owned(),
        Tags::Sign => without_tags(text, "◦"),
        Tags::Hide => without_tags(text, ""),
    };
    if let Some((end, _)) = shown.char_indices().nth(MOST) {
        shown.truncate(end);
        shown.push('…');
    }
    shown
}

/// `text` with `sign` for each `{...}` of override tags.
pub fn without_tags(text: &str, sign: &str) -> String {
    let mut shown = String::with_capacity(text.len());
    let mut rest = text;
    while let Some((before, tags)) = rest.split_once('{') {
        let Some((_, after)) = tags.split_once('}') else { break };
        shown.push_str(before);
        shown.push_str(sign);
        rest = after;
    }
    shown.push_str(rest);
    shown
}

/// How far a reading speed is from the one to warn from to the one that is
/// wrong.
fn too_fast(cps: Option<u32>, pace: Pace) -> f32 {
    let Pace { warning, error, .. } = pace;
    match cps {
        Some(cps) if pace.is_fast(cps) => {
            ((cps - warning + 1) as f32 / (error.max(warning) - warning + 1) as f32).min(1.0)
        }
        _ => 0.0,
    }
}

/// `whitespace_nowrap` says more than `truncate` here: nsh measures a text that
/// may wrap a second time, to see how many of its lines fit.
fn cell(content: impl IntoReactive<SharedString>, width: impl IntoReactive<Length>, height: Memo<Points>) -> Text {
    text(content).w(width).flex_none().h(move || height.get()).px(px(5.0)).truncate().whitespace_nowrap()
}

#[allow(clippy::too_many_arguments, reason = "they are what all rows share")]
fn row(
    editor: Editor,
    columns: Memo<Columns>,
    height: Memo<Points>,
    shown: Memo<u32>,
    styles: Memo<Vec<Style>>,
    active_spot: Memo<Spot>,
    frame: Memo<Option<(Arc<Framerate>, i32)>>,
    source: Option<Memo<Origins>>,
    at: Position,
) -> impl IntoElement {
    let settings = editor.settings;
    // An edit asks every row whether it is the one: comparing the line is
    // cheaper than making what the row shows.
    let own = computed(move || {
        let index = at.index();
        editor.with_document(|d| d.span(index).zip(d.line(index).cloned()))
    });
    let data = computed(move || {
        let (shown, tags, ignored) = (shown.get(), settings.tags.get(), settings.ignored());
        let by_frame = editor.by_frame.get().then(|| editor.video.rate());
        own.with(|own| {
            let Some((span, line)) = own else { return Row::default() };
            let span = *span;
            let cps = tags::cps(&line.text, span.duration(), ignored);
            // Nothing instead of 0.
            let number = |n: i32| if n == 0 { String::new() } else { n.to_string() };
            let time = |ms: i32, part| match &by_frame {
                Some(rate) => frames(rate, span, part).to_string(),
                None => time::format(ms),
            };
            let cells = Column::ALL.map(|column| match column {
                _ if shown & column.bit() == 0 => SharedString::default(),
                Column::Number => (at.index() + 1).to_string().into(),
                Column::Layer => number(line.layer).into(),
                Column::Start => time(span.start, TimePart::Start).into(),
                Column::End => time(span.end, TimePart::End).into(),
                Column::Cps => cps.map(|cps| cps.to_string()).unwrap_or_default().into(),
                Column::Style => line.style.to_string().into(),
                Column::Actor => line.actor.to_string().into(),
                Column::Effect => line.effect.to_string().into(),
                Column::Left => number(line.margins[0]).into(),
                Column::Right => number(line.margins[1]).into(),
                Column::Vertical => number(line.margins[2]).into(),
            });
            Row { cells, cps, text: shown_text(&line.text, tags) }
        })
    });
    let state = computed(move || {
        let index = at.index();
        let (selected, active) = editor.selection.with(|s| (s.contains(index), s.active()));
        let (now, other, marks) = (frame.get(), active_spot.get(), settings.mark_in_frame.get());
        own.with(|own| {
            let Some((span, line)) = own else { return State::default() };
            State {
                selected,
                active: index == active,
                comment: line.comment,
                in_frame: !line.comment
                    && marks
                    && now.as_ref().is_some_and(|(rate, now)| {
                        frames(rate, *span, TimePart::Start) <= *now && *now <= frames(rate, *span, TimePart::End)
                    }),
                overlaps: index != active
                    && styles
                        .with(|styles| other.overlap(styles, (*span, line)))
                        .is_some_and(|by| by > editor.check.may_overlap()),
            }
        })
    });
    let one = move |column: Column| {
        let cell = cell(
            move || data.with(|row| row.cells[column as usize].clone()),
            move || columns.with(|c| c.width(column)),
            height,
        );
        let cell = if column.is_number() { cell.text_right() } else { cell };
        match column {
            Column::Number => cell
                .bg(GRID_NUMBERS)
                .border_r_1()
                .border_color(LINE)
                .text_color(move || if state.with(|s| s.selected) { TEXT } else { FAINT })
                .style_when(move || state.with(|s| s.selected), |s| s.font_weight(FontWeight::BOLD)),
            Column::Start | Column::End => cell
                .text_color(move || if state.with(|s| s.overlaps) { ERROR } else { TEXT })
                .style_when(move || state.with(|s| s.overlaps), |s| s.underline()),
            Column::Cps => {
                let fast = computed(move || {
                    // Nobody reads a comment.
                    let cps = data.with(|row| row.cps).filter(|_| !state.with(|s| s.comment));
                    too_fast(cps, editor.pace())
                });
                cell.bg(move || CPS_FAST.opacity(fast.get()))
                    .style_when(move || fast.get() >= 1.0, |s| s.font_weight(FontWeight::BOLD))
            }
            _ => cell,
        }
    };
    let row = view()
        .h(move || height.get())
        .flex_row()
        .bg(move || state.get().background())
        .text_color(TEXT)
        .text_size(move || px(settings.grid_text.get() as f32))
        .line_height(move || height.get())
        .style_when(move || state.with(|s| s.comment), |s| s.italic())
        .border_b_1()
        .border_color(LINE)
        // A mark while the line is in the picture.
        .child(
            view()
                .w(MARK)
                .flex_none()
                .h_full()
                .bg(move || if state.with(|s| s.in_frame) { ACCENT } else { GRID_NUMBERS }),
        )
        // Which columns there are changes for all rows at once, and seldom:
        // asking for each whether to show it would take longer than the page.
        .child(dynamic(move || {
            let shown = shown.get();
            let mut cells = view().flex_row().flex_none();
            for column in Column::ALL.into_iter().filter(|column| shown & column.bit() != 0) {
                cells = cells.child(one(column));
            }
            cells
        }));
    // What a program proposes for the line, and whether that is for another
    // original. Only while translating.
    // The first is all that is looked up for each key that is pressed.
    let known = computed(move || {
        source?;
        let index = at.index();
        let proposals = editor.programs.proposals;
        proposals.with(|all| if all.is_none() { None } else { editor.with_document(|d| all.at(d, index).cloned()) })
    });
    let proposal = computed(move || {
        let one = known.get()?;
        own.with(|_| ());
        source?.with(|_| ());
        let is_old = editor.with_document_now(|d| Proposals::is_old(&one, d, at.index()));
        Some((one.text, is_old))
    });
    // The same where the line has no translation yet: it is shown instead.
    let instead = computed(move || {
        let (text, _) = proposal.get()?;
        let source = source?.with(|source| source.0.clone())?;
        own.with(|own| own.as_ref().is_some_and(|(_, line)| progress(line, &source) == Progress::Waiting))
            .then_some(text)
    });
    let shown_text = move || match instead.with(Clone::clone) {
        Some(text) => shown_text(&text, settings.tags.get()),
        None => data.with(|row| row.text.clone()),
    };
    let text =
        text(shown_text).flex_1().min_w(px(0.0)).h(move || height.get()).px(px(5.0)).truncate().whitespace_nowrap();
    let is_wide = editor.wide.watch(move || {
        let index = at.index();
        let line = own.with(|own| own.as_ref().map(|(_, line)| line.clone()))?;
        Some((index, instead.with(|instead| instead.clone()).map_or(line.clone(), |text| Line { text, ..line })))
    });
    let sign = when(move || is_wide.get(), badge);
    // Asked once for all rows: in other layouts they have nothing of this.
    let row = if let Some(source) = source {
        let beside = beside(source, own, settings);
        let waits = computed(move || beside.with(|beside| beside.1 == Some(false)));
        // What still says the same as the original is no translation. A
        // proposal stands there instead, and beside what is one already.
        let is_proposal = computed(move || proposal.with(Option::is_some) && waits.get());
        let text = text
            .text_color(move || match (is_proposal.get(), waits.get()) {
                (true, _) => ACCENT,
                (_, true) => FAINT,
                _ => TEXT,
            })
            .style_when(move || is_proposal.get(), |s| s.italic());
        let is_old = move || proposal.with(|one| one.as_ref().is_some_and(|(_, is_old)| *is_old));
        let half = view().flex_1().min_w(px(0.0)).flex_row().items_center();
        let mark = when(move || proposal.with(Option::is_some), move || crate::programs::badge(is_old));
        // Whether the glossary would have it otherwise. A line that did not
        // change is not looked at again.
        let is_off = computed(move || {
            editor.glossary.checker.with(|checker| {
                let Some(checker) = checker else { return false };
                source.with(|_| ());
                own.with(|own| {
                    let is_off = |line| editor.with_document_now(|d| !checker.line_misses(d, line).is_empty());
                    own.as_ref().is_some_and(|(_, line)| is_off(line))
                })
            })
        });
        row.child(original(beside, is_off, height)).child(half.child(mark).child(text).child(sign))
    } else {
        row.child(text).child(sign)
    };
    row.child(when(
        move || state.with(|s| s.active),
        || view().absolute().inset_0().border_1().border_color(ACCENT).pointer_events(PointerEvents::None),
    ))
}

/// What a line is a translation of, as the grid shows it, and whether it is
/// one already.
type Beside = (String, Option<bool>);

/// The original of the whole script. There is one for all rows: an edit asks
/// it once, and tells the rows only when it is another.
#[derive(Clone, Default)]
struct Origins(Option<Arc<Source>>);

impl PartialEq for Origins {
    fn eq(&self, other: &Self) -> bool {
        self.0.as_ref().map(Arc::as_ptr) == other.0.as_ref().map(Arc::as_ptr)
    }
}

fn beside(source: Memo<Origins>, own: Memo<Option<(Span, Line)>>, settings: Settings) -> Memo<Beside> {
    computed(move || {
        let tags = settings.tags.get();
        source.with(|source| {
            own.with(|own| {
                let Some(((_, line), source)) = own.as_ref().zip(source.0.as_ref()) else { return Beside::default() };
                let done = match progress(line, source) {
                    Progress::Nothing => None,
                    Progress::Waiting => Some(false),
                    Progress::Done => Some(true),
                };
                (shown_text(&source.text(&line.origin), tags), done)
            })
        })
    })
}

/// `is_off`: the translation is not as the glossary has it. That is told in the
/// text that is there for every line: a sign of its own, coming and going with
/// the rows, made turning the wheel slower.
fn original(shown: Memo<Beside>, is_off: Memo<bool>, height: Memo<Points>) -> impl IntoElement {
    view()
        .flex_1()
        .min_w(px(0.0))
        .flex_row()
        .child(
            text(move || match shown.with(|shown| shown.1) {
                Some(true) if is_off.get() => "≠",
                Some(true) => "✓",
                Some(false) => "•",
                None => "",
            })
            .w(DONE)
            .flex_none()
            .h(move || height.get())
            .text_center()
            .text_color(move || if shown.with(|shown| shown.1 == Some(true)) && !is_off.get() { ACCENT } else { ERROR })
            .whitespace_nowrap(),
        )
        .child(
            text(move || shown.with(|shown| shown.0.clone()))
                .flex_1()
                .min_w(px(0.0))
                .h(move || height.get())
                .px(px(5.0))
                .border_r_1()
                .border_color(LINE)
                .truncate()
                .whitespace_nowrap(),
        )
}

/// The width of the sign that a line is translated.
const DONE: Points = px(20.0);

/// The width of the mark at the start of a row.
const MARK: Points = px(4.0);

fn header(
    columns: Memo<Columns>,
    shown: Memo<u32>,
    height: Memo<Points>,
    settings: Settings,
    is_translating: bool,
) -> impl IntoElement {
    let header = view()
        .h(move || height.get())
        .flex_none()
        .flex_row()
        .bg(GRID_HEADER)
        .text_color(TEXT)
        .text_size(move || px(settings.grid_text.get() as f32))
        .line_height(move || height.get())
        .border_t_1()
        .border_b_1()
        .border_color(LINE)
        .child(view().w(MARK).flex_none())
        .child(dynamic(move || {
            let shown = shown.get();
            let mut titles = view().flex_row().flex_none();
            for column in Column::ALL.into_iter().filter(|column| shown & column.bit() != 0) {
                let title = cell(move || column.title(), move || columns.with(|c| c.width(column)), height);
                titles = titles.child(if column.is_number() { title.text_right() } else { title });
            }
            titles
        }));
    if !is_translating {
        return header.child(cell(|| t!("grid.text"), px(200.0), height));
    }
    let half = |title: fn() -> String| cell(title, px(0.0), height).flex_1().min_w(px(0.0));
    let of_original = view().flex_1().min_w(px(0.0)).flex_row().child(view().w(DONE).flex_none());
    header.child(of_original.child(half(|| t!("translate.original")))).child(half(|| t!("translate.translation")))
}

/// A press on row `row` with these keys held.
pub fn press(selection: &mut Selection, row: usize, keys: Modifiers) {
    match (keys.ctrl, keys.shift, keys.alt) {
        (false, false, false) => *selection = Selection::at(row),
        (true, false, false) => selection.toggle(row),
        (false, false, true) => selection.activate(row),
        _ => drag_to(selection, row, keys),
    }
}

/// The pointer came to `row` with the button down.
fn drag_to(selection: &mut Selection, row: usize, keys: Modifiers) {
    if keys.ctrl { selection.extend_adding(row) } else { selection.extend_to(row) }
}

/// A key that goes to `row`.
pub fn go(selection: &mut Selection, row: usize, keys: Modifiers) {
    match (keys.ctrl, keys.shift, keys.alt) {
        (false, false, false) => *selection = Selection::at(row),
        (false, true, false) => selection.extend_to(row),
        _ => selection.activate(row),
    }
}

/// The active line as a screen reader says it.
fn spoken(editor: Editor, is_wide: bool) -> String {
    let Some((span, line)) = editor.active_line() else { return String::new() };
    let row = editor.active() + 1;
    let mut said = format!("{row}, {} – {}, ", time::format(span.start), time::format(span.end));
    if is_wide {
        said.push_str(&t!("wide.name"));
        said.push_str(", ");
    }
    if editor.glossary.here.with(|here| here.words.iter().any(|word| word.is_missed)) {
        said.push_str(&t!("glossary.off_name"));
        said.push_str(", ");
    }
    said + &without_tags(&line.text, " ")
}

pub fn grid(editor: Editor, settings: Settings, is_translating: bool) -> impl IntoElement {
    let hidden = if is_translating { settings.hidden_in_translation } else { settings.hidden_columns };
    let measure = RefCell::new(Measure::default());
    let widest = computed(move || {
        let document = editor.history.with(|h| h.document().clone());
        (measure.borrow_mut().of(&document), document.len())
    });
    let columns = computed(move || {
        let _ = locale();
        let (size, hidden) = (settings.grid_text.get(), hidden.get());
        let font = settings.grid_font.get();
        let by_frame = editor.by_frame.get().then(|| editor.video.rate());
        widest.with(|(widest, count)| Columns::of(widest, *count, hidden, by_frame.as_deref(), (&font, size)))
    });
    let shown = computed(move || columns.with(Columns::shown));
    let frame = computed(move || {
        let video = editor.video;
        video.is_open().then(|| (video.rate(), video.frame_at(editor.time.get())))
    });
    let height = computed(move || px((settings.grid_text.get() as f32 * 1.7).round()));
    let styles = computed(move || editor.with_document(Document::styles));
    let active_spot = computed(move || {
        let row = editor.active();
        let of = |document: &Document| {
            let line = (document.span(row)?, document.line(row)?);
            Some(styles.with(|styles| Spot::of(styles, line)))
        };
        editor.with_document(of).unwrap_or_default()
    });
    let source = is_translating.then(|| computed(move || Origins(editor.with_document(|d| d.source().cloned()))));
    let list_ref = editor.rows_view;

    // Where the lines were when the user left the tab, if they are the same.
    let (of, top) = editor.aside.with_untracked(|aside| aside.top);
    let top = if of == editor.opened.get_untracked() { top } else { px(0.0) };
    // Keeps the active line in view.
    let seen = Rc::new(Cell::new((top, px(0.0))));
    let view_of = seen.clone();
    effect(move || {
        let (row, height) = (editor.active() as f32, height.get());
        let _ = editor.opened.get();
        let (offset, size) = view_of.get();
        let top = height * row;
        if top < offset {
            list_ref.scroll_to_offset(top, false);
        } else if size > px(0.0) && top + height > offset + size {
            list_ref.scroll_to_offset(top + height - size, false);
        }
    });

    // Dragging over rows selects them. The rows are all as high, so the way
    // the pointer went over them, scrolled or not, says which one it is on.
    let drag = Rc::new(Cell::new(None::<(usize, Points)>));
    let last_press = Rc::new(Cell::new(None::<(usize, std::time::Duration)>));
    let (page, laid_out, scrolled) = (seen.clone(), seen.clone(), seen.clone());
    let count = computed(move || editor.count());

    let rows = list(count, move |at| {
        let (drag, last_press, scrolled) = (drag.clone(), last_press.clone(), scrolled.clone());
        view()
            .on_touch(move |touch: &TouchEvent| {
                let Some(point) = touch.points.iter().find(|p| p.changed) else { return };
                let index = at.index();
                match touch.phase {
                    TouchPhase::Start => {
                        if settings.grid_takes_keyboard.get_untracked() {
                            editor.grid.focus();
                        }
                        drag.set(Some((index, point.page.y - point.location.y + scrolled.get().0)));
                        editor.select(|s| press(s, index, touch.modifiers));
                        let now = std::time::Duration::from_secs_f64(touch.timestamp.max(0.0) / 1000.0);
                        let twice = last_press
                            .replace(Some((index, now)))
                            .is_some_and(|(row, before)| row == index && now.saturating_sub(before).as_millis() < 400);
                        if twice
                            && touch.modifiers == Modifiers::default()
                            && let Some((span, _)) = untracked(|| editor.active_line())
                        {
                            editor.seek(span.start);
                        }
                    }
                    TouchPhase::Move => {
                        let Some((from, top)) = drag.get() else { return };
                        let rows = ((point.page.y + scrolled.get().0 - top) / height.get_untracked()).floor() as isize;
                        let to = from.saturating_add_signed(rows).min(count.get_untracked().saturating_sub(1));
                        if editor.selection.with_untracked(|s| s.active()) != to {
                            editor.select(|s| drag_to(s, to, touch.modifiers));
                        }
                    }
                    _ => drag.set(None),
                }
            })
            // The menu that opens is about the row under the pointer.
            .on_mouse_up(move |mouse: &MouseEvent| {
                let index = at.index();
                if mouse.button == Some(MouseButton::Right) && !editor.selection.with_untracked(|s| s.contains(index)) {
                    editor.select(|s| *s = Selection::at(index));
                }
            })
            // For screen readers, if they are to have the rows.
            .role(move || if settings.detailed_grid.get() { AccessibilityRole::Row } else { AccessibilityRole::None })
            .accessibility_state(move || AccessibilityState {
                selected: settings.detailed_grid.get() && editor.selection.with(|s| s.contains(at.index())),
                ..AccessibilityState::default()
            })
            .child(row(editor, columns, height, shown, styles, active_spot, frame, source, at))
    })
    .element_ref(&list_ref)
    .estimated_item_size(height.get_untracked())
    .initial_scroll_index((top / height.get_untracked()) as usize)
    // A browser tells of no scrolling before the first.
    .on_layout(move |bounds: &Bounds<Points>| {
        let (offset, before) = laid_out.replace((laid_out.get().0, bounds.size.height));
        if before == px(0.0) && offset > px(0.0) {
            list_ref.scroll_to_offset(offset, false);
        }
    })
    .on_scroll(move |event: &ScrollEvent| {
        seen.set((event.offset.y, event.size.height));
        editor.aside.update(|aside| aside.top = (editor.opened.get_untracked(), event.offset.y));
    })
    .flex_1();

    let active_is_wide = editor.wide.watch(move || Some((editor.active(), editor.active_line()?.1)));
    let moves = ["up", "down", "pageup", "pagedown", "home", "end"];
    let keys =
        moves.iter().flat_map(|k| ["", "shift+", "ctrl+", "alt+", "ctrl+shift+"].map(|held| format!("{held}{k}")));
    let keys = keys.filter_map(|k| Keystroke::parse(&k, os()).ok());
    view()
        .element_ref(&editor.grid)
        .focusable(true)
        .capture_keys(KeyCapture::keys(keys))
        .on_focus(move || editor.has_keyboard(Place::Grid, true))
        .on_blur(move || editor.has_keyboard(Place::Grid, false))
        .on_key_down(move |event: &KeyEvent| {
            let count = count.get_untracked();
            let row = editor.selection.with_untracked(|s| s.active());
            // One less than there are, so that a line stays to go on from.
            let rows = (page.get().1 / height.get_untracked()).floor().max(2.0) as usize - 1;
            let to = match event.key.as_str() {
                "ArrowUp" => row.saturating_sub(1),
                "ArrowDown" => row + 1,
                "PageUp" => row.saturating_sub(rows),
                "PageDown" => row + rows,
                "Home" => 0,
                "End" => count,
                "Enter" => return editor.focus(Place::Text),
                _ => return,
            };
            let to = to.min(count.saturating_sub(1));
            editor.select(|s| go(s, to, event.modifiers));
        })
        .label(|| t!("grid.name"))
        // One control that says the active line. As views of their own the
        // cells would each tell every listening program that they changed, which
        // took longer than drawing them: 7 of 12 ms for a page.
        .accessibility_value(move || AccessibilityValue {
            text: Some(spoken(editor, active_is_wide.get()).into()),
            ..AccessibilityValue::default()
        })
        .flex_1()
        .min_h(px(60.0))
        .bg(PAPER)
        .font_family(move || SharedString::from(settings.grid_font.get()))
        .child(with_column_menu(editor, *hidden, header(columns, shown, height, settings, is_translating)))
        .child(with_line_menu(editor, rows.accessibility_elements_hidden(move || !settings.detailed_grid.get())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags_show_in_three_ways() {
        let text = r"{\i1}ที่นี่{\i0} ok";
        assert_eq!(shown_text(text, Tags::Sign), "◦ที่นี่◦ ok");
        assert_eq!(shown_text(text, Tags::Hide), "ที่นี่ ok");
        assert_eq!(shown_text(text, Tags::Show), text);
        assert_eq!(shown_text("open { brace", Tags::Hide), "open { brace");
        assert_eq!(shown_text(&"ก".repeat(600), Tags::Show).chars().count(), 513);
    }

    #[test]
    fn a_speed_grows_from_the_warning_to_the_error() {
        let pace = |warning, error| Pace { warning, error, ignored: tags::Ignore::NOTHING };
        let shown = [None, Some(15), Some(30), Some(99)].map(|cps| too_fast(cps, pace(15, 30)));
        assert_eq!(shown, [0.0, 0.0, 1.0, 1.0]);
        assert_eq!(too_fast(Some(23), pace(15, 30)), 9.0 / 16.0);
        // The user may have set them the wrong way round.
        assert_eq!(too_fast(Some(16), pace(15, 3)), 1.0);
    }

    #[test]
    fn keys_held_choose_what_a_press_does() {
        let after = |keys: Modifiers| {
            let mut selection = Selection::at(2);
            press(&mut selection, 4, keys);
            (selection.ranges().to_vec(), selection.active())
        };
        let held = |ctrl, shift, alt| Modifiers { ctrl, shift, alt, ..Modifiers::default() };
        assert_eq!(after(held(false, false, false)), (vec![4..5], 4));
        assert_eq!(after(held(true, false, false)), (vec![2..3, 4..5], 4));
        assert_eq!(after(held(false, true, false)), (vec![2..5], 4));
        assert_eq!(after(held(false, false, true)), (vec![2..3], 4));
        assert_eq!(after(held(true, true, false)), (vec![2..5], 4));
    }
}
