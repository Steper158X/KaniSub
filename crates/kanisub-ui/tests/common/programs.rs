//! An AI program that reaches the windows of the tests, all in one process.

use std::{
    fs,
    io::{self, BufReader, PipeReader, PipeWriter, Read, Write},
    path::Path,
    sync::{
        Arc, LazyLock, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, Ordering::Relaxed},
    },
    thread,
    time::{Duration, Instant},
};

use kanisub_ui::{
    mcp::Bridge,
    platform::programs::{Closer, Host, Meet, Windows, host_with},
};
use nsh_testing::Headless;
use serde_json::{Value, json};

use super::{soon, start_in};

// --- A host whose windows are all in this process ---

pub struct Door {
    meet: Meet,
    pub is_open: Arc<AtomicBool>,
}

/// The windows that listen now, and one test at a time.
pub static DOORS: Mutex<Vec<Door>> = Mutex::new(Vec::new());
static TURN: LazyLock<Mutex<()>> = LazyLock::new(|| {
    host_with(Host { listen, program: || Some(r"C:\Kani Sub\KaniSub.exe".to_owned()) });
    Mutex::new(())
});

pub fn turn() -> MutexGuard<'static, ()> {
    let turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    DOORS.lock().unwrap_or_else(PoisonError::into_inner).clear();
    turn
}

struct End(PipeReader, PipeWriter, Arc<AtomicBool>);

impl Read for End {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        if self.2.load(Relaxed) { self.0.read(into) } else { Ok(0) }
    }
}

impl Write for End {
    fn write(&mut self, from: &[u8]) -> io::Result<usize> {
        if self.2.load(Relaxed) { self.1.write(from) } else { Err(io::ErrorKind::BrokenPipe.into()) }
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

pub fn listen(meet: Meet) -> io::Result<Closer> {
    let is_open = Arc::new(AtomicBool::new(true));
    DOORS.lock().unwrap().push(Door { meet, is_open: is_open.clone() });
    Ok(Box::new(move || {
        is_open.store(false, Relaxed);
        DOORS.lock().unwrap().retain(|door| door.is_open.load(Relaxed));
    }))
}

pub fn find(windows: &mut Windows) {
    for door in DOORS.lock().unwrap().iter() {
        let name = format!("{:p}", Arc::as_ptr(&door.is_open));
        if windows.contains_key(&name) {
            continue;
        }
        let (to_window, to_program) = (io::pipe().unwrap(), io::pipe().unwrap());
        let theirs = End(to_window.0, to_program.1, door.is_open.clone());
        let ours = End(to_program.0, to_window.1, door.is_open.clone());
        let meet = door.meet.clone();
        thread::spawn(move || meet(Box::new(theirs)));
        windows.insert(name, BufReader::new(Box::new(ours)));
    }
}

/// An AI program, on a thread of its own, as the window has to go on meanwhile.
pub struct Client {
    ask: std::sync::mpsc::Sender<String>,
    answers: std::sync::mpsc::Receiver<Option<String>>,
}

impl Client {
    pub fn new(name: &str) -> Self {
        let (ask, asked) = std::sync::mpsc::channel::<String>();
        let (answer, answers) = std::sync::mpsc::channel();
        thread::spawn(move || {
            let mut bridge = Bridge::new(find);
            for line in asked {
                if answer.send(bridge.answer(&line)).is_err() {
                    return;
                }
            }
        });
        let client = Client { ask, answers };
        let hello = json!({
            "jsonrpc": "2.0", "id": 0, "method": "initialize",
            "params": { "protocolVersion": "2025-11-25", "capabilities": {}, "clientInfo": { "name": name, "version": "1" } },
        });
        client.ask.send(hello.to_string()).unwrap();
        let hello = client.answers.recv().unwrap().unwrap();
        assert!(hello.contains("\"protocolVersion\":\"2025-11-25\""), "{hello}");
        client
    }

    /// Calls a tool while the window goes on. An error is what it says.
    pub fn call(&self, app: &mut Headless, tool: &str, arguments: Value) -> Result<Value, String> {
        let params = json!({ "name": tool, "arguments": arguments });
        let question = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": params });
        self.ask.send(question.to_string()).unwrap();
        let start = Instant::now();
        let answer = loop {
            app.settle();
            if let Ok(answer) = self.answers.recv_timeout(Duration::from_millis(2)) {
                break answer.unwrap();
            }
            assert!(start.elapsed() < Duration::from_secs(20), "no answer to {tool}");
        };
        app.settle();
        let answer: Value = serde_json::from_str(&answer).unwrap();
        let result = &answer["result"];
        let text = result["content"][0]["text"].as_str().unwrap_or_else(|| panic!("{answer}"));
        if result["isError"] == true { Err(text.to_owned()) } else { Ok(serde_json::from_str(text).unwrap()) }
    }

    pub fn script(&self, app: &mut Headless) -> String {
        let open = self.call(app, "get_open_subtitles", json!({})).unwrap();
        open["open"][0]["script"].as_str().unwrap().to_owned()
    }

    /// The names of the lines that wait, by their numbers.
    pub fn lines(&self, app: &mut Headless, script: &str, which: &str) -> Vec<(u64, String)> {
        let read = self.call(app, "read_lines", json!({ "script": script, "which": which })).unwrap();
        let line = |line: &Value| (line["number"].as_u64().unwrap(), line["line"].as_str().unwrap().to_owned());
        read["lines"].as_array().unwrap().iter().map(line).collect()
    }

    pub fn propose(&self, app: &mut Headless, script: &str, texts: &[(&str, &str)]) -> Value {
        let texts: Vec<_> = texts.iter().map(|(line, text)| json!({ "line": line, "text": text })).collect();
        self.call(app, "propose_translations", json!({ "script": script, "translations": texts })).unwrap()
    }
}

pub fn see(app: &mut Headless, text: &str) {
    soon(app, text, |app| app.shows(text));
}

pub fn open(app: &mut Headless, file: &Path) {
    app.on_open_dialog(vec![file.to_owned()]).unwrap();
    app.press_key("mod+o").unwrap();
    let name = file.file_name().unwrap().to_str().unwrap();
    let begins = format!("Opened {name}");
    soon(app, &begins, |app| app.screen().texts().iter().any(|text| text.starts_with(&begins)));
}

pub fn translate(app: &mut Headless) {
    app.press_key("mod+shift+5").unwrap();
    see(app, "Show each line's picture");
    if app.run_for(Duration::from_millis(40)).is_err() {
        thread::sleep(Duration::from_millis(60));
    }
    app.settle();
}

/// The app with the script, letting programs in.
pub fn ready(folder: Option<&Path>, file: &Path) -> Headless {
    ready_in("tabs", folder, file)
}

/// The same where another file opens in `open_in`.
pub fn ready_in(open_in: &str, folder: Option<&Path>, file: &Path) -> Headless {
    let kept = [("language", "en"), ("ai_programs", "true"), ("open_in", open_in)]
        .map(|(key, value)| (key.to_owned(), value.to_owned()));
    let storage = nsh_testing::MemoryStorage::new(kept);
    let mut app = start_in(&storage, folder);
    app.wait_for("File").unwrap();
    open(&mut app, file);
    app
}

pub fn texts(file: &Path) -> Vec<String> {
    let script = kanisub_core::ass::read(&fs::read_to_string(file).unwrap()).unwrap().document;
    script.iter().map(|(_, line)| line.text.to_string()).collect()
}

/// Saves, and waits until the file begins with these texts.
pub fn save(app: &mut Headless, file: &Path, first: &[&str]) {
    app.press_key("mod+s").unwrap();
    soon(app, &format!("{first:?} in the file"), |_| texts(file)[..first.len()] == *first);
    see(app, &format!("Saved {}", file.file_name().unwrap().to_str().unwrap()));
}

pub fn key(app: &mut Headless, keys: &str) {
    app.press_key(keys).unwrap();
    app.settle();
}

/// The count comes a moment later, by a clock that the test may have to move.
pub fn counted(app: &mut Headless, text: &str) {
    let begun = Instant::now();
    while begun.elapsed() < Duration::from_secs(10) {
        let _ = app.fast_forward(Duration::from_millis(50));
        app.settle();
        if app.shows(text) {
            return;
        }
        thread::sleep(Duration::from_millis(5));
    }
    panic!("{text} never came");
}
