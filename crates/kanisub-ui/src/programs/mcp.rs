//! The Model Context Protocol, as much of it as a program with six tools
//! needs, and the small program that speaks it: an AI program starts KaniSub
//! with the word `mcp`, which shows no window, reads requests from its input
//! and passes them to the KaniSub that is open.
//!
//! It follows revision 2026-07-28, where every request stands alone, and still
//! answers programs of the revisions before, which begin with `initialize`.
//! Why this is our own and not the official SDK: docs/decisions/ai-programs.md.

use std::io::{BufRead, BufReader, Read, Write};

use serde_json::{Value, json};

use super::tools;
use crate::platform::programs::{Talk, Windows};

/// The word that makes this of KaniSub, on its command line.
pub const WORD: &str = "mcp";

const VERSION: &str = "2026-07-28";
/// Those with a handshake, the newest first.
const BEFORE: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

const PARSE_ERROR: i32 = -32700;
const INVALID_REQUEST: i32 = -32600;
const NO_METHOD: i32 = -32601;
const INVALID_PARAMS: i32 = -32602;
const UNSUPPORTED_VERSION: i32 = -32022;

/// How long an answer may be kept by the client: the tools of a version of
/// KaniSub do not change.
const KEPT_FOR: u32 = 3_600_000;

/// The longest message taken from another program, in bytes.
pub const LONGEST: u64 = 16 << 20;

pub(super) const NOT_OPEN: &str = "KaniSub is not open, or it does not let AI apps connect. Ask the person to open the \
    subtitles in KaniSub and to turn on “Let AI apps connect” in its Preferences, on the page “MCP” (in Thai: \
    “ให้แอป AI เชื่อมต่อได้” in การตั้งค่า, on the page “MCP”). Then try again.";
const NOT_THERE: &str = "This script is no longer open in KaniSub: its tab was closed, another file was opened there, or \
    this one was opened again. Call get_open_subtitles for the script that is open now, and read its lines again before you \
    propose anything. What you proposed before is still beside its lines if it is the same file.";

struct Failed(i32, String, Value);

fn failed(code: i32, message: impl Into<String>) -> Failed {
    Failed(code, message.into(), Value::Null)
}

fn answered(id: &Value, result: Result<Value, Failed>) -> Value {
    match result {
        Ok(result) => json!({ "jsonrpc": "2.0", "id": id, "result": result }),
        Err(Failed(code, message, data)) => {
            let mut error = json!({ "code": code, "message": message });
            if !data.is_null() {
                error["data"] = data;
            }
            json!({ "jsonrpc": "2.0", "id": id, "error": error })
        }
    }
}

/// Reads a line, which may be no longer than [`LONGEST`]. `None` at the end.
pub fn read_line(from: &mut impl BufRead) -> Option<String> {
    let mut line = Vec::new();
    from.take(LONGEST).read_until(b'\n', &mut line).ok()?;
    // One that is cut off has no end, and nothing after it can be read.
    (line.pop()? == b'\n').then(|| String::from_utf8_lossy(&line).into_owned())
}

/// What stands between an AI program and the windows of KaniSub.
pub struct Bridge<F> {
    /// Looks which windows there are; those it knows stay.
    find: F,
    windows: Windows,
    /// What the AI program calls itself.
    by: String,
}

impl<F: FnMut(&mut Windows)> Bridge<F> {
    pub fn new(find: F) -> Self {
        Bridge { find, windows: Windows::new(), by: String::new() }
    }

    /// Answers until there is nothing more to read.
    pub fn run(mut self, mut input: impl BufRead, mut output: impl Write) {
        while let Some(line) = read_line(&mut input) {
            let Some(answer) = self.answer(&line) else { continue };
            // No text has a break of its own: JSON writes it as `\n`.
            if writeln!(output, "{answer}").and_then(|()| output.flush()).is_err() {
                return;
            }
        }
    }

    /// The answer to a message, if it is one that gets any.
    pub fn answer(&mut self, line: &str) -> Option<String> {
        if line.trim().is_empty() {
            return None;
        }
        let answer = match serde_json::from_str::<Value>(line) {
            Err(error) => Some(answered(&Value::Null, Err(failed(PARSE_ERROR, format!("Parse error: {error}"))))),
            // Several at once, as revision 2025-03-26 has it.
            Ok(Value::Array(all)) if !all.is_empty() => {
                let answers: Vec<_> = all.iter().filter_map(|message| self.answer_one(message)).collect();
                (!answers.is_empty()).then(|| answers.into())
            }
            Ok(message) => self.answer_one(&message),
        };
        answer.map(|answer| answer.to_string())
    }

    fn answer_one(&mut self, message: &Value) -> Option<Value> {
        let method = message["method"].as_str();
        let id = message.get("id").filter(|id| id.is_string() || id.is_number());
        let result = match (id, method) {
            (Some(_), Some(method)) => self.request(method, &message["params"]),
            // Told of something, or answered: neither is asked here.
            (None, Some(_)) => return None,
            _ if message.get("result").is_some() || message.get("error").is_some() => return None,
            (_, None) => Err(failed(INVALID_REQUEST, "This is not a request.")),
        };
        Some(answered(id.unwrap_or(&Value::Null), result))
    }

    fn request(&mut self, method: &str, params: &Value) -> Result<Value, Failed> {
        let server = json!({ "name": "kanisub", "title": crate::NAME, "version": env!("CARGO_PKG_VERSION") });
        let about = |key: &str| &params["_meta"][format!("io.modelcontextprotocol/{key}")];
        let version = about("protocolVersion").as_str();
        if let Some(version) = version.filter(|version| *version != VERSION) {
            let supported: Vec<_> = [VERSION].iter().chain(&BEFORE).collect();
            let data = json!({ "supported": supported, "requested": version });
            return Err(Failed(UNSUPPORTED_VERSION, "Unsupported protocol version".to_owned(), data));
        }
        self.meet(about("clientInfo"));
        let mut result = match method {
            "initialize" => {
                self.meet(&params["clientInfo"]);
                let wanted = params["protocolVersion"].as_str().unwrap_or_default();
                let version = BEFORE.iter().find(|known| **known == wanted).unwrap_or(&BEFORE[0]);
                return Ok(json!({
                    "protocolVersion": version,
                    "capabilities": { "tools": {} },
                    "serverInfo": server,
                    "instructions": tools::INSTRUCTIONS,
                }));
            }
            "ping" => return Ok(json!({})),
            "server/discover" => json!({
                "supportedVersions": [VERSION],
                "capabilities": { "tools": {} },
                "instructions": tools::INSTRUCTIONS,
                "ttlMs": KEPT_FOR,
                "cacheScope": "public",
            }),
            "tools/list" => {
                let mut list = json!({ "tools": tools::list() });
                if version.is_some() {
                    list["ttlMs"] = KEPT_FOR.into();
                    list["cacheScope"] = "public".into();
                }
                list
            }
            "tools/call" => {
                let name = params["name"].as_str().unwrap_or_default();
                if !tools::NAMES.contains(&name) {
                    return Err(failed(INVALID_PARAMS, format!("Unknown tool: {name}")));
                }
                let (text, is_error) = match self.call(name, &params["arguments"]) {
                    Ok(answer) => (answer.to_string(), false),
                    Err(sentence) => (sentence, true),
                };
                json!({ "content": [{ "type": "text", "text": text }], "isError": is_error })
            }
            _ => return Err(failed(NO_METHOD, format!("Method not found: {method}"))),
        };
        if version.is_some() || method == "server/discover" {
            result["resultType"] = "complete".into();
            result["_meta"] = json!({ "io.modelcontextprotocol/serverInfo": server });
        }
        Ok(result)
    }

    fn meet(&mut self, client: &Value) {
        if let Some(name) = client["title"].as_str().or_else(|| client["name"].as_str()) {
            name.clone_into(&mut self.by);
        }
    }

    /// Asks the windows of KaniSub. What goes wrong is a sentence for the
    /// person.
    fn call(&mut self, tool: &str, arguments: &Value) -> Result<Value, String> {
        let question = json!({ "by": self.by, "tool": tool, "arguments": arguments }).to_string();
        let mut open = Vec::new();
        let mut is_anyone_there = false;
        let mut found = None;
        // A window that was here may have ended this and let others in again
        // since: then it is asked once more, at its new door.
        let mut asked: Vec<String> = Vec::new();
        for is_again in [false, true] {
            let known: Vec<String> = self.windows.keys().cloned().collect();
            (self.find)(&mut self.windows);
            let mut has_lost = false;
            self.windows.retain(|name, window| {
                if found.is_some() || is_again && asked.contains(name) {
                    return true;
                }
                let Some(answer) = ask(window, &question) else {
                    has_lost |= known.contains(name);
                    return false;
                };
                asked.push(name.clone());
                is_anyone_there = true;
                if tool == tools::OPEN {
                    // One for each tab.
                    open.extend(answer["ok"].as_array().into_iter().flatten().cloned());
                } else if answer.get("other_script").is_none() {
                    found = Some(answer);
                }
                true
            });
            if !has_lost {
                break;
            }
        }
        if !is_anyone_there {
            return Err(NOT_OPEN.to_owned());
        }
        if tool == tools::OPEN {
            let note = tools::note(open.iter().any(|one| one.get(tools::GLOSSARY).is_some()));
            return Ok(json!({ "open": open, "note": note }));
        }
        let mut found = found.ok_or(NOT_THERE)?;
        match found["refused"].as_str() {
            Some(sentence) => Err(sentence.to_owned()),
            None => Ok(found["ok"].take()),
        }
    }
}

/// `None` when the window is gone or no longer lets this in.
fn ask(window: &mut BufReader<Box<dyn Talk>>, question: &str) -> Option<Value> {
    let line = format!("{question}\n");
    window.get_mut().write_all(line.as_bytes()).and_then(|()| window.get_mut().flush()).ok()?;
    serde_json::from_str(&read_line(window)?).ok()
}

#[cfg(test)]
mod tests {
    use std::io::{self, Cursor, Read};

    use super::*;

    /// A window that has these answers, and is gone then.
    struct Has(Cursor<Vec<u8>>);

    impl Read for Has {
        fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
            self.0.read(into)
        }
    }

    impl Write for Has {
        fn write(&mut self, from: &[u8]) -> io::Result<usize> {
            Ok(from.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    /// The user turned the switch off and on: the window is there again under
    /// the name it had.
    #[test]
    fn a_window_that_let_others_in_again_is_found_at_once() {
        let mut times = 0;
        let mut bridge = Bridge::new(|windows: &mut Windows| {
            windows.entry("one".to_owned()).or_insert_with(|| {
                times += 1;
                let one = json!({ "ok": [{ "script": format!("s{times}") }] });
                BufReader::new(Box::new(Has(Cursor::new(format!("{one}\n").into_bytes()))))
            });
            windows.entry("two".to_owned()).or_insert_with(|| {
                let two = json!({ "ok": [{ "script": "other" }] });
                BufReader::new(Box::new(Has(Cursor::new(format!("{two}\n").repeat(9).into_bytes()))))
            });
        });
        for wanted in ["s1", "s2", "s3"] {
            let open = bridge.call(tools::OPEN, &json!({})).unwrap()["open"].clone();
            let mut open: Vec<_> = open.as_array().unwrap().iter().map(|one| one["script"].as_str().unwrap()).collect();
            open.sort_unstable();
            assert_eq!(open, ["other", wanted]);
        }
    }
}
