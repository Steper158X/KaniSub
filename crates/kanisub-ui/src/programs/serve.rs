//! The side of the window: a thread for every AI program that is here. It
//! gets a copy of the script from the interface, works on that, and sends back
//! at most proposals.

use std::{
    io::{self, BufReader, Write},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering::Relaxed},
        mpsc,
    },
    time::Duration,
};

use kanisub_core::{
    glossary::{Glossary, merge::merge},
    proposals::{LineId, Places},
};
use nsh_core::prelude::*;
use serde_json::{Value, json};

use super::{
    mcp::read_line,
    tools::{self, Look, Wish},
};
use crate::{
    editor::{Editor, Status},
    platform::{
        programs::{Closer, Talk, host},
        work::{self, Sender},
    },
};

/// How long the interface may take for its part. It is asked for next to
/// nothing, but may stand still for something else.
const PATIENCE: Duration = Duration::from_secs(20);

type Reply<T> = mpsc::Sender<T>;

/// All that a program can make the interface do.
enum Letter {
    Came(u64, String),
    Left(u64),
    Look(Reply<Look>),
    /// Proposals for lines of the script that is called so, from whom.
    Propose(String, Arc<str>, Vec<(LineId, String)>, Reply<bool>),
    /// Takes back those for these lines, or all from there.
    Withdraw(String, String, Option<Vec<LineId>>, Reply<usize>),
    /// What waits for the glossary, as it was and with what a program
    /// proposes, and how many entries that are.
    Offer(String, String, Box<[Arc<Glossary>; 2]>, usize, Reply<Offered>),
}

/// What became of entries for the glossary.
enum Offered {
    Kept,
    OtherScript,
    /// The user turned the glossary off.
    Off,
}

/// What a program calls itself, short enough for the interface.
fn name(raw: Option<&str>) -> String {
    let name: String = raw.unwrap_or_default().chars().filter(|c| !c.is_control()).take(40).collect();
    if name.trim().is_empty() { "AI".to_owned() } else { name.trim().to_owned() }
}

/// Lets programs in, if the host has a way.
pub fn listen(editor: Editor) -> Option<io::Result<Closer>> {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let host = host()?;
    let (tell, mut told) = work::mail();
    let meet = move |talk: Box<dyn Talk>| {
        let id = NEXT.fetch_add(1, Relaxed);
        talk_with(talk, id, &tell);
        tell.send(Letter::Left(id));
    };
    let closer = (host.listen)(Arc::new(meet));
    if closer.is_ok() {
        work::start(async move {
            while let Some(letter) = told.next().await {
                editor.receive(letter);
            }
        });
    }
    Some(closer)
}

fn talk_with(talk: Box<dyn Talk>, id: u64, tell: &Sender<Letter>) {
    let mut talk = BufReader::new(talk);
    let mut known = String::new();
    while let Some(line) = read_line(&mut talk) {
        let Ok(question) = serde_json::from_str::<Value>(&line) else { return };
        let by = name(question["by"].as_str());
        if by != known {
            known.clone_from(&by);
            tell.send(Letter::Came(id, by.clone()));
        }
        let Some(answer) = answer(&question, &by, tell) else { return };
        let answer = format!("{answer}\n");
        if talk.get_mut().write_all(answer.as_bytes()).and_then(|()| talk.get_mut().flush()).is_err() {
            return;
        }
    }
}

/// Has the interface do something and waits for it. `None` when it no longer
/// listens.
fn have<T>(tell: &Sender<Letter>, letter: impl FnOnce(Reply<T>) -> Letter) -> Option<T> {
    let (reply, answer) = mpsc::channel();
    tell.send(letter(reply));
    answer.recv_timeout(PATIENCE).ok()
}

fn answer(question: &Value, by: &str, tell: &Sender<Letter>) -> Option<Value> {
    let refused = |sentence: String| Some(json!({ "refused": sentence }));
    let other = || Some(json!({ "other_script": true }));
    let arguments = &question["arguments"];
    let wish = match Wish::of(question["tool"].as_str().unwrap_or_default(), arguments) {
        Ok(wish) => wish,
        Err(sentence) => return refused(sentence),
    };
    let mut look = have(tell, Letter::Look)?;
    if !matches!(wish, Wish::Open) && arguments["script"].as_str() != Some(&look.script) {
        return other();
    }
    let done = match wish {
        Wish::Open => tools::describe(&look),
        Wish::Read { which, from, to, count } => tools::read(&look, which, from, to, count),
        Wish::Propose(all) => {
            let (good, report) = tools::sort_out(&look, all);
            // Held here too they would be copied to be changed.
            look.proposals = kanisub_core::Proposals::default();
            if !good.is_empty() {
                let new = good.iter().map(|(_, id, text)| (*id, text.clone())).collect();
                let is_there = have(tell, |reply| Letter::Propose(look.script.clone(), by.into(), new, reply))?;
                if !is_there {
                    return other();
                }
            }
            tools::judge(&look, &good, report)
        }
        Wish::Withdraw(lines) => {
            let lines = lines.map(|lines| lines.iter().filter_map(|line| line.parse().ok()).collect());
            let count = have(tell, |reply| Letter::Withdraw(look.script.clone(), by.to_owned(), lines, reply))?;
            json!({ "withdrawn": count })
        }
        Wish::Offer(..) if !look.has_glossary => return refused(tools::GLOSSARY_OFF.to_owned()),
        Wish::Offer(words, characters) => {
            let (waiting, done) = tools::offer(&look, words, characters, by);
            let count = done["kept"].as_u64().unwrap_or_default() as usize;
            if count > 0 {
                let (both, by) = (Box::new([look.offered.clone(), Arc::new(waiting)]), by.to_owned());
                match have(tell, |reply| Letter::Offer(look.script.clone(), by, both, count, reply))? {
                    Offered::Kept => {}
                    Offered::OtherScript => return other(),
                    Offered::Off => return refused(tools::GLOSSARY_OFF.to_owned()),
                }
            }
            done
        }
    };
    Some(json!({ "ok": done }))
}

impl Editor {
    fn receive(self, letter: Letter) {
        let programs = self.programs;
        let is_open = |script: &str| programs.script.with_untracked(|open| open == script);
        match letter {
            Letter::Came(id, name) => programs.here.update(|here| {
                here.retain(|(other, _)| *other != id);
                here.push((id, name));
            }),
            Letter::Left(id) => programs.here.update(|here| here.retain(|(other, _)| *other != id)),
            Letter::Look(reply) => {
                let _ = reply.send(untracked(|| self.present()));
            }
            Letter::Propose(script, by, new, reply) => {
                let is_open = is_open(&script);
                let _ = reply.send(is_open);
                if is_open {
                    let count = new.len();
                    batch(|| {
                        programs.proposals.update(|all| {
                            for (id, text) in new {
                                all.put(id, &text, by.clone());
                            }
                        });
                        if !self.is_translating() {
                            self.status.set(Status::ProposalsCame(by.to_string(), count));
                        } else if self.status.get_untracked() == Status::NoProposals {
                            self.status.set(Status::Ready);
                        }
                    });
                    programs.keep_soon(self);
                }
            }
            Letter::Withdraw(script, by, lines, reply) => {
                let mut count = 0;
                if is_open(&script) {
                    let document = self.document();
                    let rows = match lines {
                        Some(lines) => {
                            let places = Places::of(&document);
                            lines.into_iter().filter_map(|id| places.row(id)).collect()
                        }
                        None => programs.proposals.with_untracked(|all| all.rows(&document)),
                    };
                    programs.proposals.update(|all| {
                        count = rows.into_iter().filter(|row| all.withdraw(&document, *row, &by)).count();
                    });
                    programs.keep_soon(self);
                }
                let _ = reply.send(count);
            }
            Letter::Offer(script, by, both, count, reply) => {
                let done = match (is_open(&script), self.glossary.is_on.get_untracked()) {
                    (false, _) => Offered::OtherScript,
                    (true, false) => Offered::Off,
                    (true, true) => {
                        let [before, after] = *both;
                        self.glossary.change_offers(self, |now| *now = merge(&before, &after, now));
                        self.status.set(Status::EntriesCame(by, count));
                        Offered::Kept
                    }
                };
                let _ = reply.send(done);
            }
        }
    }

    fn present(&self) -> Look {
        let name = self.file_name();
        let (picture, widths) = self.wide.measures().unzip();
        Look {
            script: self.programs.script.get(),
            file: if name.is_empty() { t!("file.untitled") } else { name },
            document: self.document(),
            proposals: self.programs.proposals.get(),
            pace: self.pace(),
            picture,
            widths,
            has_glossary: self.glossary.is_on.get(),
            glossary: self.glossary.checker.get(),
            offered: self.glossary.offered.get(),
        }
    }
}
