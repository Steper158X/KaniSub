//! Hearing of a new version: when GitHub is asked, by itself once a day after
//! the user said yes or whenever they want to know, and what is made of the
//! answer. KaniSub downloads and installs nothing: docs/decisions/updates.md.

mod view;

#[cfg(not(target_arch = "wasm32"))]
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
#[cfg(not(target_arch = "wasm32"))]
use std::time::Duration;

use kanisub_core::releases::Release;
#[cfg(not(target_arch = "wasm32"))]
use kanisub_core::releases::news;
use nsh_core::prelude::*;

pub use view::{dialog, question, sign};

use crate::settings::Value;
#[cfg(not(target_arch = "wasm32"))]
use crate::{
    editor::{Editor, Modal},
    platform::{
        updates::{self as platform, Folder, Known, Outcome},
        work,
    },
};

pub const MINE: &str = env!("CARGO_PKG_VERSION");

/// After the window is there: what the user said, and all else.
#[cfg(not(target_arch = "wasm32"))]
const SOON: Duration = Duration::from_secs(2);
#[cfg(not(target_arch = "wasm32"))]
const LATER: Duration = Duration::from_secs(20);
/// How often a window looks at what the others know, and whether a day is
/// over.
#[cfg(not(target_arch = "wasm32"))]
const AGAIN: Duration = Duration::from_secs(10 * 60);

/// What the dialog shows.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(target_arch = "wasm32", allow(dead_code, reason = "nobody asks there"))]
pub enum Shown {
    /// The answer is on its way.
    Looking,
    /// There is none.
    Newest,
    New(Release),
    Failed(Why),
}

/// Why nobody knows.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(target_arch = "wasm32", allow(dead_code, reason = "nobody asks there"))]
pub enum Why {
    NoWay,
    NotSecure,
    NoAnswer,
    Limit(u64),
    /// The page could not be opened.
    NoBrowser(String),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Updates {
    /// What the user said, once that was read.
    may: Signal<Option<bool>>,
    /// The question whether KaniSub may look is in the window.
    asks: Signal<bool>,
    /// The new version the sign tells of.
    found: Signal<Option<Release>>,
    /// This window asked by itself then. Unlike the time in the file, no
    /// change of the clock moves it.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code, reason = "nobody asks there"))]
    own: Signal<Option<nsh_core::time::Instant>>,
    /// Grows with every look by hand: only the last one has a dialog.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code, reason = "nobody asks there"))]
    looks: Signal<u32>,
}

impl Updates {
    pub fn new() -> Self {
        Updates { may: signal(None), asks: signal(false), found: signal(None), own: signal(None), looks: signal(0) }
    }
}

#[cfg(target_arch = "wasm32")]
impl Updates {
    pub fn follow(self, _: bool) {}

    pub fn look(self, _: crate::editor::Editor) {}

    fn answer(self, _: bool) {}

    fn skip(self, _: &Release) {}
}

#[cfg(not(target_arch = "wasm32"))]
fn now() -> u64 {
    (nsh_core::time::unix_ms().max(0.0) / 1000.0) as u64
}

/// Asks GitHub on a thread of its own: one that waits for an answer must not
/// hold up the end of the program.
#[cfg(not(target_arch = "wasm32"))]
async fn ask(etag: String) -> Result<platform::Answer, platform::Trouble> {
    let lost = |why: &str| platform::Trouble::Lost(why.to_owned());
    let Some(host) = platform::host() else { return Err(lost("nobody can ask")) };
    let (send, mut answers) = work::mail();
    let run = move || send.send((host.ask)(Some(&*etag).filter(|etag| !etag.is_empty())));
    if let Err(error) = std::thread::Builder::new().name("updates".into()).spawn(run) {
        return Err(lost(&error.to_string()));
    }
    answers.next().await.unwrap_or_else(|| Err(lost("the question broke off")))
}

/// Takes the answer over for all windows, and says what is known then.
#[cfg(not(target_arch = "wasm32"))]
async fn settle(
    folder: Folder,
    mut known: Known,
    answer: Result<platform::Answer, platform::Trouble>,
) -> Option<(Outcome, Known)> {
    let now = now();
    work::run(move || {
        // Where nothing can be kept it still counts for now.
        let outcome = known.take(answer.clone(), now);
        let kept = folder.change(|kept| {
            kept.take(answer, now);
            Some(kept.clone())
        });
        if let Err(error) = &kept {
            log::warn!("what GitHub said could not be kept: {error}");
        }
        (outcome, kept.ok().flatten().unwrap_or(known))
    })
    .await
}

#[cfg(not(target_arch = "wasm32"))]
impl Updates {
    /// Begins to look, long after the window is there. At the very first start
    /// the user has other things to look at than a question.
    pub fn follow(self, is_first_start: bool) {
        let Some(folder) = platform::folder() else { return };
        work::start(async move {
            timer(SOON).await;
            self.show(folder.clone()).await;
            timer(LATER).await;
            if !is_first_start && self.may.get_untracked().is_none() {
                self.asks.set(true);
            }
            loop {
                self.look_by_itself(folder.clone()).await;
                timer(AGAIN).await;
            }
        });
    }

    /// Shows what all windows know.
    async fn show(self, folder: Folder) {
        if let Some(known) = work::run(move || folder.read()).await {
            self.take(&known);
        }
    }

    fn take(self, known: &Known) {
        batch(|| {
            if known.may.is_some() {
                self.may.set(known.may);
                self.asks.set(false);
            }
            let found = news(&known.releases, MINE).filter(|one| known.may == Some(true) && one.name != known.skipped);
            if self.found.with_untracked(|shown| shown.as_ref() != found) {
                self.found.set(found.cloned());
            }
        });
    }

    /// Asks GitHub if the user said yes and nobody did today.
    async fn look_by_itself(self, folder: Folder) {
        // As long as after the last time by this window, whatever the clock
        // says.
        let since = self.own.get_untracked().map(|at| nsh_core::time::now().saturating_duration_since(at).as_secs());
        let (now, place) = (now(), folder.clone());
        let claim = move || {
            // Most of the time there is nothing to do, and then no window
            // keeps another one waiting.
            let known = place.read();
            let is_due = |known: &Known| {
                known.may == Some(true)
                    && known.is_due(now)
                    && since.is_none_or(|since| known.is_due(known.asked + since))
            };
            if !is_due(&known) {
                return None;
            }
            // Said before asking, so that no other window does. Where that
            // cannot be kept nobody asks: it would be over and over.
            let claimed = place.change(|known| {
                is_due(known).then(|| {
                    (known.asked, known.is_unheard) = (now, false);
                    known.clone()
                })
            });
            claimed.inspect_err(|error| log::warn!("nobody looks for new versions: {error}")).ok().flatten()
        };
        if let Some(Some(known)) = work::run(claim).await {
            self.own.set(Some(nsh_core::time::now()));
            let answer = ask(known.etag.clone()).await;
            settle(folder.clone(), known, answer).await;
        }
        self.show(folder).await;
    }

    /// Asks GitHub now, because the user wants to know, and tells them.
    pub fn look(self, editor: Editor) {
        let Some(folder) = platform::folder() else { return };
        let look = self.looks.get_untracked() + 1;
        self.looks.set(look);
        editor.modal.set(Some(Modal::Update(Shown::Looking)));
        work::start(async move {
            let shown = self.answer_now(folder).await;
            // The user may have closed the dialog, and even opened it again.
            let waits = editor.modal.with_untracked(|modal| *modal == Some(Modal::Update(Shown::Looking)));
            if waits && self.looks.get_untracked() == look {
                editor.modal.set(Some(Modal::Update(shown)));
            }
        });
    }

    async fn answer_now(self, folder: Folder) -> Shown {
        let (now, place) = (now(), folder.clone());
        let claim = move || {
            let claimed = place.change(|known| {
                if known.minutes_to_wait(now).is_none() {
                    (known.asked, known.is_unheard) = (now, false);
                }
                Some(known.clone())
            });
            claimed.ok().flatten().unwrap_or_else(|| place.read())
        };
        let Some(known) = work::run(claim).await else { return Shown::Failed(Why::NoAnswer) };
        if let Some(minutes) = known.minutes_to_wait(now) {
            return Shown::Failed(Why::Limit(minutes));
        }
        let answer = ask(known.etag.clone()).await;
        let Some((outcome, known)) = settle(folder, known, answer).await else { return Shown::Failed(Why::NoAnswer) };
        self.take(&known);
        match outcome {
            // One that was skipped too: now they ask.
            Outcome::Answered => news(&known.releases, MINE).map_or(Shown::Newest, |one| Shown::New(one.clone())),
            Outcome::NoWay => Shown::Failed(Why::NoWay),
            Outcome::NotSecure => Shown::Failed(Why::NotSecure),
            Outcome::NoAnswer => Shown::Failed(Why::NoAnswer),
            Outcome::Limit(minutes) => Shown::Failed(Why::Limit(minutes)),
        }
    }

    /// What the user says to the question, or with the switch.
    fn answer(self, may: bool) {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let number = NEXT.fetch_add(1, Relaxed);
        batch(|| {
            self.may.set(Some(may));
            self.asks.set(false);
            if !may {
                self.found.set(None);
            }
        });
        let Some(folder) = platform::folder() else { return };
        work::start(async move {
            let place = folder.clone();
            match work::run(move || place.answer(number, may)).await {
                Some(Ok(())) if may => self.look_by_itself(folder).await,
                Some(Err(error)) => log::warn!("the answer about new versions could not be kept: {error}"),
                _ => {}
            }
        });
    }

    /// The user does not want to hear of this one again.
    fn skip(self, release: &Release) {
        self.found.set(None);
        let (Some(folder), name) = (platform::folder(), release.name.clone()) else { return };
        work::start(async move {
            let skip = move || {
                folder.change(|known| {
                    known.skipped = name;
                    Some(())
                })
            };
            if let Some(Err(error)) = work::run(skip).await {
                log::warn!("the version to skip could not be kept: {error}");
            }
        });
    }
}

/// The switch in the preferences. It is not among the settings: those are of
/// the window closed last, and a no has to count for all of them at once.
impl Value for Updates {
    fn key(&self) -> &'static str {
        "updates"
    }

    fn text(&self) -> String {
        (self.may.get() == Some(true)).to_string()
    }

    fn put(&self, text: &str) -> bool {
        text.parse().map(|may| self.answer(may)).is_ok()
    }

    fn is_first(&self) -> bool {
        self.may.get() != Some(true)
    }

    fn reset(&self) {
        // Who was not asked yet has said nothing by this.
        if self.may.get_untracked() == Some(true) {
            self.answer(false);
        }
    }
}
