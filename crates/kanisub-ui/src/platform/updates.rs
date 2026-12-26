//! How KaniSub hears of new versions: the question to GitHub, which the host
//! asks with what its system has, and what all windows know together of the
//! answer. Where the host tells of no way, as a browser and a Flatpak do, there
//! is nothing of this in the interface: docs/decisions/updates.md.

use std::sync::OnceLock;

/// How this KaniSub came to the computer, and so how it is updated.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Package {
    Installer,
    Portable,
    Deb,
    Rpm,
    AppImage,
}

/// What came back, as it came.
#[derive(Debug, Clone, Default)]
pub struct Answer {
    pub status: u16,
    pub etag: Option<String>,
    /// Seconds to wait before the next question, and when, since 1970, more
    /// are taken.
    pub retry_after: Option<String>,
    pub reset: Option<String>,
    /// No longer than [`MOST`].
    pub body: Vec<u8>,
}

/// Why there is none, with the words of the system for the log.
#[derive(Debug, Clone)]
pub enum Trouble {
    /// The question never got there.
    NoWay(String),
    /// Whoever is there could not prove to be GitHub.
    NotSecure(String),
    /// It broke off, took too long or was too much.
    Lost(String),
}

/// The bytes of an answer that are read at most.
pub const MOST: usize = 4 << 20;

#[derive(Debug, Clone, Copy)]
pub struct Host {
    /// Asks for the list of versions, and says which one is known already.
    /// Called on a thread of its own; it takes a minute at the most.
    pub ask: fn(Option<&str>) -> Result<Answer, Trouble>,
    pub package: Option<Package>,
}

static HOST: OnceLock<Host> = OnceLock::new();

/// Said once, before the app starts.
pub fn host_with(host: Host) {
    let _ = HOST.set(host);
}

pub(crate) fn host() -> Option<Host> {
    HOST.get().copied()
}

#[cfg(not(target_arch = "wasm32"))]
mod here {
    use std::{
        fs, io,
        path::PathBuf,
        sync::atomic::{AtomicU64, Ordering::Relaxed},
    };

    use kanisub_core::releases::{Release, read};
    use serde_json::{Value, json};

    use super::{super::files::write_whole, Answer, MOST, Trouble};

    const HOUR: u64 = 60 * 60;
    const DAY: u64 = 24 * HOUR;

    /// What all windows know, in one file beside the settings. Not in those:
    /// each window writes all of them when it closes.
    #[derive(Debug, Clone, Default, PartialEq)]
    pub struct Known {
        /// What the user said. Nobody asked them yet when it is `None`.
        pub may: Option<bool>,
        /// The version they do not want to hear of.
        pub skipped: String,
        /// When GitHub was asked last, in seconds since 1970, and whether the
        /// question got there.
        pub asked: u64,
        pub is_unheard: bool,
        /// Until then GitHub takes no more.
        pub wait: u64,
        pub etag: String,
        pub releases: Vec<Release>,
    }

    /// What came of a question.
    #[derive(Debug, Clone, Copy, PartialEq)]
    pub enum Outcome {
        Answered,
        NoWay,
        NotSecure,
        NoAnswer,
        /// GitHub takes no more for so many minutes.
        Limit(u64),
    }

    /// Whether it can go with the next question without adding to it.
    fn is_plain(etag: &str) -> bool {
        etag.len() <= 200 && etag.bytes().all(|byte| (0x21..0x7f).contains(&byte))
    }

    impl Known {
        /// How long no window asks by itself.
        fn pause(&self) -> u64 {
            if self.is_unheard { 4 * HOUR } else { DAY }
        }

        /// Whether it is time to ask. A clock that was wrong for a while and
        /// is right again may have put the last time far into the future.
        pub fn is_due(&self, now: u64) -> bool {
            self.asked == 0 || now.abs_diff(self.asked) >= self.pause()
        }

        /// How many minutes GitHub still wants none. It is never more than an
        /// hour: beyond that the clock was wrong.
        pub fn minutes_to_wait(&self, now: u64) -> Option<u64> {
            let left = self.wait.checked_sub(now).filter(|left| (1..=HOUR).contains(left))?;
            Some(left.div_ceil(60))
        }

        /// Takes over what came of the question.
        pub fn take(&mut self, answer: Result<Answer, Trouble>, now: u64) -> Outcome {
            (self.is_unheard, self.wait) = (false, 0);
            let answer = match answer {
                Ok(answer) => answer,
                Err(trouble) => {
                    log::info!("no list of versions: {trouble:?}");
                    self.is_unheard = !matches!(trouble, Trouble::Lost(_));
                    return match trouble {
                        Trouble::NoWay(_) => Outcome::NoWay,
                        Trouble::NotSecure(_) => Outcome::NotSecure,
                        Trouble::Lost(_) => Outcome::NoAnswer,
                    };
                }
            };
            match answer.status {
                // Only what was asked about can be the same.
                304 if !self.etag.is_empty() => Outcome::Answered,
                200 => match Some(&answer.body).filter(|body| body.len() <= MOST).and_then(|body| read(body)) {
                    Some(releases) => {
                        self.etag = answer.etag.filter(|etag| is_plain(etag)).unwrap_or_default();
                        self.releases = releases;
                        Outcome::Answered
                    }
                    None => Outcome::NoAnswer,
                },
                403 | 429 => {
                    let number = |text: Option<String>| text?.trim().parse::<u64>().ok();
                    let wait = number(answer.retry_after).or_else(|| number(answer.reset)?.checked_sub(now));
                    self.wait = now + wait.unwrap_or(HOUR).clamp(60, HOUR);
                    Outcome::Limit(self.minutes_to_wait(now).unwrap_or(1))
                }
                status => {
                    log::info!("no list of versions: GitHub answered with {status}");
                    Outcome::NoAnswer
                }
            }
        }

        fn from_text(text: &str) -> Self {
            let file: Value = serde_json::from_str(text).unwrap_or_default();
            let text = |of: &Value| of.as_str().unwrap_or_default().to_owned();
            let one = |one: &Value| {
                Release::new(one["version"].as_str()?, one["test"] != Value::Bool(false), one["text"].as_str()?)
            };
            let releases: Vec<Release> = file["releases"].as_array().into_iter().flatten().filter_map(one).collect();
            Known {
                may: file["may"].as_bool(),
                skipped: text(&file["skipped"]),
                asked: file["asked"].as_u64().unwrap_or_default(),
                is_unheard: file["unheard"] == Value::Bool(true),
                wait: file["wait"].as_u64().unwrap_or_default(),
                // Without a list the same as before would be none.
                etag: Some(text(&file["etag"]))
                    .filter(|etag| !releases.is_empty() && is_plain(etag))
                    .unwrap_or_default(),
                releases,
            }
        }

        fn to_text(&self) -> String {
            let one = |one: &Release| json!({ "version": one.name, "test": one.is_test, "text": one.text });
            json!({
                "may": self.may, "skipped": self.skipped, "asked": self.asked, "unheard": self.is_unheard,
                "wait": self.wait, "etag": self.etag, "releases": self.releases.iter().map(one).collect::<Vec<_>>(),
            })
            .to_string()
        }
    }

    #[derive(Debug, Clone)]
    pub struct Folder(PathBuf);

    /// The one of the open app: only its own thread knows where it is.
    pub fn folder() -> Option<Folder> {
        super::host()?;
        Some(Folder(nsh_core::prelude::data_dir()?))
    }

    impl Folder {
        fn file(&self) -> PathBuf {
            self.0.join("updates.json")
        }

        pub fn read(&self) -> Known {
            let is_sound = |text: &String| text.len() <= 2 * MOST;
            Known::from_text(&fs::read_to_string(self.file()).ok().filter(is_sound).unwrap_or_default())
        }

        /// Changes it, one window at a time, unless `change` gives `None`.
        pub fn change<T>(&self, change: impl FnOnce(&mut Known) -> Option<T>) -> io::Result<Option<T>> {
            fs::create_dir_all(&self.0)?;
            let lock = fs::File::create(self.0.join("updates.lock"))?;
            lock.lock()?;
            let mut known = self.read();
            let before = known.clone();
            let done = change(&mut known);
            if done.is_some() && known != before {
                write_whole(&self.file(), known.to_text().as_bytes())?;
            }
            Ok(done)
        }

        /// Keeps what the user said. One who changes their mind quickly is
        /// taken at their last word: `number` grows.
        pub fn answer(&self, number: u64, may: bool) -> io::Result<()> {
            static LAST: AtomicU64 = AtomicU64::new(0);
            self.change(|known| {
                (LAST.fetch_max(number, Relaxed) <= number).then(|| known.may = Some(may));
                Some(())
            })
            .map(|_| ())
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        fn answer(status: u16, body: &str) -> Answer {
            Answer { status, body: body.into(), etag: Some("W/\"1\"".to_owned()), ..Answer::default() }
        }

        const LIST: &str = r#"[{"tag_name": "v0.3.0", "draft": false, "prerelease": false, "body": "ก"}]"#;

        #[test]
        fn a_day_is_a_day_however_the_clock_jumps() {
            let now = 1_800_000_000;
            let mut known = Known { asked: now, ..Known::default() };
            for (at, is_due) in [
                (now, false),
                (now + DAY - 1, false),
                (now + DAY, true),
                // Set right by a little, and by years.
                (now - 90, false),
                (now - 3 * DAY, true),
                (now + 9000 * DAY, true),
                (0, true),
            ] {
                assert_eq!(known.is_due(at), is_due, "{at}");
            }
            known.is_unheard = true;
            assert!(!known.is_due(now + 4 * HOUR - 1) && known.is_due(now + 4 * HOUR));
            assert!(Known::default().is_due(5));
        }

        #[test]
        fn a_list_stays_until_there_is_another() {
            let mut known = Known::default();
            assert_eq!(known.take(Ok(answer(304, "")), 5), Outcome::NoAnswer);
            assert_eq!(known.take(Ok(answer(200, LIST)), 5), Outcome::Answered);
            let good = known.clone();
            assert_eq!((good.releases.len(), &*good.etag), (1, "W/\"1\""));
            assert_eq!(known.take(Ok(answer(304, "")), 6), Outcome::Answered);
            for bad in [answer(200, "{"), answer(500, LIST), answer(301, ""), answer(404, "{}"), answer(0, "")] {
                assert_eq!(known.take(Ok(bad), 6), Outcome::NoAnswer);
            }
            assert_eq!(known.take(Ok(Answer { body: vec![b' '; MOST + 1], ..answer(200, "") }), 6), Outcome::NoAnswer);
            assert_eq!(known.take(Err(Trouble::Lost(String::new())), 6), Outcome::NoAnswer);
            assert_eq!(known, good);
            assert_eq!(known.take(Err(Trouble::NoWay(String::new())), 6), Outcome::NoWay);
            assert!(known.is_unheard && known.releases == good.releases);
            // One that would add a line to the next question.
            let odd = Answer { etag: Some("a\r\nHost: b".to_owned()), ..answer(200, LIST) };
            assert_eq!(known.take(Ok(odd), 6), Outcome::Answered);
            assert_eq!(known.etag, "");
        }

        #[test]
        fn github_says_how_long_to_wait_within_reason() {
            let now = 1_800_000_000;
            let limit = |after: Option<&str>, reset: Option<String>| {
                let mut known = Known::default();
                let answer = Answer { retry_after: after.map(str::to_owned), reset, ..answer(403, "") };
                let outcome = known.take(Ok(answer), now);
                assert_eq!(known.minutes_to_wait(now).map(Outcome::Limit), Some(outcome));
                assert_eq!(known.minutes_to_wait(now + HOUR + 1), None);
                assert_eq!(known.minutes_to_wait(now - DAY), None);
                outcome
            };
            assert_eq!(limit(Some("120"), None), Outcome::Limit(2));
            assert_eq!(limit(None, Some((now + 601).to_string())), Outcome::Limit(11));
            for odd in ["-5", "x", "99999999999999999999999", "18446744073709551615"] {
                assert_eq!(limit(Some(odd), None), Outcome::Limit(60), "{odd}");
            }
            assert_eq!(limit(None, Some("5".to_owned())), Outcome::Limit(60));
            assert_eq!(limit(Some("0"), None), Outcome::Limit(1));
        }

        #[test]
        fn windows_share_one_file_and_a_damaged_one_is_as_none() {
            let folder = Folder(std::env::temp_dir().join(format!("kanisub-test-updates-{}", std::process::id())));
            let _ = fs::remove_dir_all(&folder.0);
            assert_eq!(folder.read(), Known::default());
            let mut known = Known { may: Some(true), skipped: "0.3.0".to_owned(), asked: 7, ..Known::default() };
            known.take(Ok(answer(200, LIST)), 7);
            let set = |kept: &mut Known| {
                kept.clone_from(&known);
                Some(())
            };
            folder.change(set).unwrap();
            assert_eq!(folder.read(), known);
            let more = |kept: &mut Known| {
                kept.asked += 1;
                Some(())
            };
            // Many at the same time, and each finds what the last one left.
            std::thread::scope(|scope| {
                for _ in 0..8 {
                    scope.spawn(|| (0..5).for_each(|_| assert!(folder.change(more).unwrap().is_some())));
                }
            });
            assert_eq!(folder.read().asked, 47);
            for bad in ["", "{", "[]", r#"{"may": "yes", "asked": -1, "releases": [5, {"version": "x"}], "etag": "a"}"#]
            {
                fs::write(folder.file(), bad).unwrap();
                assert_eq!(folder.read(), Known::default(), "{bad}");
            }
            fs::remove_dir_all(&folder.0).unwrap();
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) use here::{Folder, Known, Outcome, folder};

/// Whether KaniSub can hear of new versions at all.
pub(crate) fn are_possible() -> bool {
    #[cfg(not(target_arch = "wasm32"))]
    return folder().is_some();
    #[cfg(target_arch = "wasm32")]
    return false;
}
