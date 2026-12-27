//! With a server on this computer in the place of GitHub, and the whole
//! interface without a window. The one that people get asks nobody else than
//! [`GITHUB`]: the other address is only in here.

use std::{
    fs,
    io::{BufRead, BufReader, Write},
    net::{TcpListener, TcpStream},
    path::PathBuf,
    sync::{Arc, LazyLock, Mutex, MutexGuard, PoisonError},
    thread,
    time::{Duration, Instant, SystemTime},
};

use kanisub_ui::platform::updates::{MOST, host_with};
use nsh_core::{Size, geometry::px, time::Clock};
use nsh_engine::EngineConfig;
use nsh_testing::{Headless, MemoryStorage};

use super::*;

// --- The server ---

const PATH: &str = "/repos/x/releases?per_page=20";
const SECOND: Duration = Duration::from_secs(1);
const HOUR: Duration = Duration::from_secs(60 * 60);

/// What it answers next, and all it was asked.
#[derive(Default)]
struct Said {
    answer: Vec<u8>,
    questions: Vec<String>,
}

type Shared = Arc<Mutex<Said>>;

/// Who is asked by the interface now, and one test at a time.
static NOW: Mutex<Option<Server>> = Mutex::new(None);
static TURN: LazyLock<Mutex<()>> = LazyLock::new(|| {
    let ask = |etag: Option<&str>| {
        let port = NOW.lock().unwrap().as_ref().map_or(1, |server| server.port);
        web::ask(&local(port), etag)
    };
    host_with(Host { ask, package: Some(Package::Portable) });
    Mutex::new(())
});

fn turn() -> MutexGuard<'static, ()> {
    TURN.lock().unwrap_or_else(PoisonError::into_inner)
}

fn local(port: u16) -> Server {
    Server { name: "127.0.0.1", port, is_secure: false, path: PATH, step: SECOND, whole: SECOND * 3 }
}

fn meet(mut visitor: TcpStream, said: &Shared) {
    let mut question = String::new();
    let mut lines = BufReader::new(visitor.try_clone().unwrap());
    while lines.read_line(&mut question).is_ok_and(|length| length > 2) {}
    let answer = {
        let mut said = said.lock().unwrap();
        said.questions.push(question);
        said.answer.clone()
    };
    let _ = visitor.write_all(&answer);
    let _ = visitor.shutdown(std::net::Shutdown::Write);
}

fn serve() -> (u16, Shared) {
    let door = TcpListener::bind("127.0.0.1:0").unwrap();
    let (port, said) = (door.local_addr().unwrap().port(), Shared::default());
    let here = said.clone();
    thread::spawn(move || door.incoming().flatten().for_each(|visitor| meet(visitor, &here)));
    (port, said)
}

fn answer(status: &str, headers: &str, body: &[u8]) -> Vec<u8> {
    let head = format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\n{headers}\r\n", body.len());
    [head.as_bytes(), body].concat()
}

fn list(versions: &[&str]) -> String {
    let one = |version: &&str| {
        let text =
            "Intro.\\n\\n## What is new\\n\\n- A **better** grid\\u202e\\n\\n## ไทย\\n\\n### มีอะไรใหม่\\n\\n- ตารางที่ดีขึ้น";
        format!(r#"{{"tag_name": "v{version}", "draft": false, "prerelease": false, "body": "{text}"}}"#)
    };
    format!("[{}]", versions.iter().map(one).collect::<Vec<_>>().join(","))
}

fn count(said: &Shared) -> usize {
    said.lock().unwrap().questions.len()
}

// --- The question itself ---

#[test]
fn a_question_says_no_more_than_it_has_to() {
    let (port, said) = serve();
    said.lock().unwrap().answer =
        answer("200 OK", "ETag: W/\"abc\"\r\nRetry-After: 7\r\nX-RateLimit-Reset: 9\r\nSet-Cookie: a=b\r\n", b"[1]");
    let got = web::ask(&local(port), None).unwrap();
    assert_eq!((got.status, &*got.body), (200, &b"[1]"[..]));
    assert_eq!(got.etag.as_deref(), Some("W/\"abc\""));
    assert_eq!((got.retry_after.as_deref(), got.reset.as_deref()), (Some("7"), Some("9")));
    said.lock().unwrap().answer = answer("304 Not Modified", "", b"");
    assert_eq!(web::ask(&local(port), got.etag.as_deref()).unwrap().status, 304);
    let questions = said.lock().unwrap().questions.clone();
    for (question, etag) in questions.iter().zip([None, Some("if-none-match: W/\"abc\"")]) {
        let mut lines = question.trim_end().lines();
        assert_eq!(lines.next(), Some(&*format!("GET {PATH} HTTP/1.1")));
        let mut rest: Vec<_> = lines
            .map(|line| line.split_once(": ").map(|(name, value)| format!("{}: {value}", name.to_lowercase())).unwrap())
            .collect();
        rest.sort();
        let host = format!("host: 127.0.0.1:{port}");
        let mut wanted = vec!["connection: close", &*host, "user-agent: KaniSub"];
        wanted.extend(etag);
        wanted.sort_unstable();
        // Word for word, whichever way the system writes it.
        let rest: Vec<_> = rest.iter().map(|line| line.replace(": Close", ": close")).collect();
        assert_eq!(rest, wanted);
    }
}

#[test]
fn bad_answers_end_in_time_and_in_no_more_room() {
    let (port, said) = serve();
    let ask = |bytes: Vec<u8>| {
        said.lock().unwrap().answer = bytes;
        web::ask(&local(port), None)
    };
    // It sends elsewhere: nobody goes there.
    let away = answer("302 Found", &format!("Location: http://127.0.0.1:{port}/other\r\n"), b"");
    assert_eq!(ask(away).unwrap().status, 302);
    assert_eq!(count(&said), 1);
    assert_eq!(ask(answer("200 OK", "", &vec![b' '; MOST])).unwrap().body.len(), MOST);
    let endless = b"HTTP/1.1 200 OK\r\n\r\n".iter().copied().chain(std::iter::repeat_n(b' ', MOST + 100_000)).collect();
    for bad in [answer("200 OK", "", &vec![b' '; MOST + 1]), endless, Vec::new(), b"nonsense\r\n\r\n".to_vec()] {
        let got = ask(bad);
        assert!(matches!(got, Err(Trouble::Lost(_) | Trouble::NoWay(_))), "{:?}", got.map(|got| got.status));
    }
    // It broke off.
    assert!(matches!(ask(b"HTTP/1.1 200 OK\r\nContent-Length: 50\r\n\r\n[".to_vec()), Err(Trouble::Lost(_))));
    // Nobody is there.
    let door = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = door.local_addr().unwrap().port();
    drop(door);
    assert!(matches!(web::ask(&local(port), None), Err(Trouble::NoWay(_))));
}

/// One that says nothing at all, and one that says a little at a time.
#[test]
fn a_slow_answer_is_given_up() {
    let door = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = door.local_addr().unwrap().port();
    let _held = thread::spawn(move || door.incoming().flatten().take(1).for_each(|_| thread::sleep(SECOND * 60)));
    let slow = TcpListener::bind("127.0.0.1:0").unwrap();
    let slow_port = slow.local_addr().unwrap().port();
    thread::spawn(move || {
        let mut visitor = slow.incoming().flatten().next().unwrap();
        // An answer before the question would be none.
        let _ = BufReader::new(&visitor).read_line(&mut String::new());
        let _ = visitor.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 1000000\r\n\r\n");
        while visitor.write_all(b" ").is_ok() {
            thread::sleep(Duration::from_millis(300));
        }
    });
    thread::scope(|scope| {
        for port in [port, slow_port] {
            scope.spawn(move || {
                let start = Instant::now();
                let got = web::ask(&local(port), None);
                assert!(matches!(got, Err(Trouble::Lost(_))), "{:?}", got.map(|got| (got.status, got.body.len())));
                let took = start.elapsed();
                assert!(took < SECOND * 8, "{took:?}");
            });
        }
    });
}

/// The second half needs a server on this computer with a certificate nobody
/// trusts, whose port `KANISUB_TEST_TLS` says.
#[test]
fn it_asks_nobody_who_cannot_prove_to_be_github() {
    assert!(GITHUB.is_secure && GITHUB.port == 443 && GITHUB.name == "api.github.com");
    let Some(port) = std::env::var("KANISUB_TEST_TLS").ok().and_then(|port| port.parse().ok()) else { return };
    let server = Server { name: "localhost", is_secure: true, ..local(port) };
    let got = web::ask(&server, None);
    assert!(matches!(got, Err(Trouble::NotSecure(_))), "{:?}", got.map(|got| got.status));
}

#[test]
fn it_knows_how_it_came_here() {
    let all = std::env::temp_dir().join(format!("kanisub-test-package-{}", std::process::id()));
    let _ = fs::remove_dir_all(&all);
    let own = all.join("usr/lib/kanisub");
    fs::create_dir_all(&own).unwrap();
    let make = |name: &str| {
        let file = all.join(name);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, "").unwrap();
    };
    assert_eq!(package_of(&own, false, &all), None);
    if cfg!(windows) {
        make("usr/lib/kanisub/unins000.exe");
        assert_eq!(package_of(&own, false, &all), Some(Package::Installer));
    } else {
        assert_eq!(package_of(&own, true, &all), Some(Package::AppImage));
        make("var/lib/rpm/x");
        assert_eq!(package_of(&own, false, &all), Some(Package::Rpm));
        assert_eq!(package_of(&all, false, &all), None);
        make("var/lib/dpkg/info/kanisub.list");
        assert_eq!(package_of(&own, false, &all), Some(Package::Deb));
    }
    make("usr/lib/kanisub/portable.txt");
    assert_eq!(package_of(&own, false, &all), Some(Package::Portable));
    fs::remove_dir_all(&all).unwrap();
}

// --- The interface ---

/// A folder for the data, and a server in the place of GitHub.
struct Home {
    folder: PathBuf,
    said: Shared,
    _turn: MutexGuard<'static, ()>,
}

impl Home {
    fn new(name: &str) -> Self {
        let turn = turn();
        let folder = std::env::temp_dir().join(format!("kanisub-test-updates-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        let (port, said) = serve();
        *NOW.lock().unwrap() = Some(local(port));
        Home { folder, said, _turn: turn }
    }

    fn will_answer(&self, answer: Vec<u8>) {
        self.said.lock().unwrap().answer = answer;
    }

    fn asked(&self) -> usize {
        count(&self.said)
    }

    /// As it starts for someone who had it open before.
    fn start(&self) -> Headless {
        self.start_with("en", &[("settings_version", "1")])
    }

    fn start_with(&self, language: &str, kept: &[(&str, &str)]) -> Headless {
        let language = [("language", language)];
        let kept = kept.iter().chain(&language).map(|(key, value)| ((*key).to_owned(), (*value).to_owned()));
        let mut config = EngineConfig::new(crate::root());
        config.ui_sets = vec![nsh_base::registry()];
        config.viewport = Size { width: px(1586.0), height: px(862.0) };
        config.environment.os = nsh_core::platform::Os::Windows;
        config.storage = Some(MemoryStorage::new(kept.collect::<Vec<_>>()));
        config.data_dir = Some(self.folder.clone());
        config.clock = Clock::manual(SystemTime::now());
        let mut app = Headless::start(config).unwrap();
        app.first_render().unwrap();
        app.settle();
        app
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.folder);
    }
}

/// Waits for what is done on other threads, in real time.
fn soon(app: &mut Headless, what: &str, is_so: impl Fn(&Headless) -> bool) {
    let start = Instant::now();
    loop {
        app.settle();
        if is_so(app) {
            return;
        }
        assert!(start.elapsed() < Duration::from_secs(15), "{what} never came: {:?}", app.screen().texts());
        thread::sleep(Duration::from_millis(5));
    }
}

/// Lets `time` go by for the app, in steps in which its other threads can be
/// done.
fn pass(app: &mut Headless, time: Duration) {
    // One timer starts when what the one before it began is done.
    let step = (time / 8).min(Duration::from_secs(10 * 60));
    let mut left = time;
    while !left.is_zero() {
        let now = left.min(step);
        app.fast_forward(now).unwrap();
        left -= now;
        for _ in 0..4 {
            thread::sleep(Duration::from_millis(5));
            app.settle();
        }
    }
}

const QUESTION: &str = "May KaniSub check once a day for a new version? It asks GitHub for the list of versions, and \
                        sends nothing about you or your files.";
const SIGN: &str = "New Version 9.1.0";

/// Until the question or the first look would be there.
const FIRST: Duration = Duration::from_secs(40);

#[test]
fn nothing_is_sent_before_a_yes_and_nobody_is_asked_twice() {
    let home = Home::new("ask");
    home.will_answer(answer("200 OK", "ETag: \"1\"\r\n", list(&["9.1.0", "9.0.0"]).as_bytes()));
    // At the very first start there is no question.
    let mut app = home.start_with("en", &[]);
    pass(&mut app, HOUR);
    assert!(!app.shows(QUESTION));
    drop(app);
    // It waits a while, and then for as long as the user likes.
    let mut app = home.start();
    assert!(!app.shows(QUESTION));
    pass(&mut app, FIRST);
    assert!(app.shows(QUESTION));
    pass(&mut app, HOUR * 50);
    assert!(app.shows(QUESTION));
    assert_eq!(home.asked(), 0);
    drop(app);
    let mut app = home.start();
    pass(&mut app, FIRST);
    app.press("No").unwrap();
    app.settle();
    assert!(!app.shows(QUESTION));
    let file = home.folder.join("updates.json");
    soon(&mut app, "the answer in its file", |_| {
        fs::read_to_string(&file).is_ok_and(|text| text.contains("\"may\":false"))
    });
    pass(&mut app, HOUR * 50);
    drop(app);
    let mut app = home.start();
    pass(&mut app, HOUR * 50);
    assert!(!app.shows(QUESTION) && !app.shows(SIGN));
    assert_eq!(home.asked(), 0);
}

#[test]
fn after_a_yes_it_asks_once_a_day_and_shows_a_sign() {
    let home = Home::new("yes");
    home.will_answer(answer("200 OK", "ETag: W/\"1\"\r\n", list(&["9.0.0", "9.1.0", "0.0.1"]).as_bytes()));
    let mut app = home.start();
    let mut other = home.start();
    pass(&mut app, FIRST);
    pass(&mut other, FIRST);
    assert!(app.shows(QUESTION) && other.shows(QUESTION));
    app.press("Yes").unwrap();
    soon(&mut app, "the sign", |app| app.shows(SIGN));
    assert!(!app.shows(QUESTION) && app.screen().count("role:dialog").unwrap() == 0);
    assert_eq!(home.asked(), 1);
    // The other window hears of both, and asks nobody.
    pass(&mut other, HOUR);
    assert!(other.shows(SIGN) && !other.shows(QUESTION));
    pass(&mut app, HOUR * 22);
    pass(&mut other, HOUR * 21);
    // Nor does one that starts.
    drop(home.start());
    assert_eq!(home.asked(), 1);
    // The next day one of them does, and says what it knows already.
    home.will_answer(answer("304 Not Modified", "", b""));
    pass(&mut app, HOUR * 3);
    pass(&mut other, HOUR * 4);
    soon(&mut app, "the next question", |_| home.asked() == 2);
    assert!(home.said.lock().unwrap().questions[1].to_lowercase().contains("if-none-match: w/\"1\""));
    pass(&mut app, HOUR);
    assert!(app.shows(SIGN) && other.shows(SIGN));
    assert_eq!(home.asked(), 2);
    // With the switch it is over, in both.
    app.press_key("alt+o").unwrap();
    app.settle();
    app.press("label:Check for a new version once a day").unwrap();
    app.settle();
    assert!(!app.shows(SIGN));
    pass(&mut app, HOUR * 30);
    pass(&mut other, HOUR * 30);
    assert!(!other.shows(SIGN));
    assert_eq!(home.asked(), 2);
}

#[test]
fn a_clock_that_jumps_brings_no_more_questions() {
    let home = Home::new("clock");
    home.will_answer(answer("200 OK", "", list(&["9.1.0"]).as_bytes()));
    let start = SystemTime::now();
    let mut app = home.start();
    pass(&mut app, FIRST);
    app.press("Yes").unwrap();
    soon(&mut app, "the sign", |app| app.shows(SIGN));
    for days in [400, 0, 9000, 3, 700, 1] {
        app.set_system_time(start + HOUR * 24 * days).unwrap();
        pass(&mut app, HOUR);
    }
    assert_eq!(home.asked(), 1);
    drop(app);
    // One set right again does not keep it silent for years.
    let file = home.folder.join("updates.json");
    let mut kept: String = fs::read_to_string(&file).unwrap();
    let (at, rest) = kept.split_once("\"asked\":").unwrap();
    kept = format!("{at}\"asked\":9999999999,{}", rest.split_once(',').unwrap().1);
    fs::write(&file, kept).unwrap();
    let mut app = home.start();
    pass(&mut app, FIRST);
    soon(&mut app, "the next question", |_| home.asked() == 2);
}

#[test]
fn the_dialog_says_what_is_new_and_a_skipped_version_is_silent() {
    let home = Home::new("dialog");
    home.will_answer(answer("200 OK", "", list(&["9.1.0"]).as_bytes()));
    fs::write(home.folder.join("updates.json"), r#"{"may": true}"#).unwrap();
    let mut app = home.start();
    pass(&mut app, FIRST);
    soon(&mut app, "the sign", |app| app.shows(SIGN));
    let open = |app: &mut Headless| {
        app.press(SIGN).unwrap();
        app.settle();
        assert!(
            app.shows("What is new") && app.shows("A better grid") && !app.shows("Intro."),
            "{:?}",
            app.screen().texts()
        );
        assert!(app.shows("To update, extract the new version and copy the folder “data” from this one into it."));
    };
    open(&mut app);
    app.press("Later").unwrap();
    app.settle();
    assert!(!app.shows("What is new") && app.shows(SIGN));
    open(&mut app);
    app.press("Open Download Page").unwrap();
    app.settle();
    assert_eq!(app.screen().opened_urls(), ["https://github.com/Steper158X/KaniSub/releases/tag/v9.1.0"]);
    soon(&mut app, "the end of the dialog", |app| !app.shows("What is new"));
    open(&mut app);
    app.fail_open_urls("*").unwrap();
    app.press("Open Download Page").unwrap();
    let address =
        "The browser could not be opened. The page is https://github.com/Steper158X/KaniSub/releases/tag/v9.1.0";
    soon(&mut app, "the address", |app| app.shows(address));
    app.press("Close").unwrap();
    app.settle();
    open(&mut app);
    app.press("Skip This Version").unwrap();
    app.settle();
    assert!(!app.shows(SIGN));
    pass(&mut app, HOUR);
    assert!(!app.shows(SIGN));
    drop(app);
    let mut app = home.start();
    home.will_answer(answer("200 OK", "", list(&["9.1.0", "9.2.0"]).as_bytes()));
    pass(&mut app, HOUR);
    assert!(!app.shows(SIGN));
    // Until there is another one.
    pass(&mut app, HOUR * 24);
    soon(&mut app, "the next sign", |app| app.shows("New Version 9.2.0"));
    // In Thai it is the Thai part.
    drop(app);
    let mut app = home.start_with("th", &[("settings_version", "1")]);
    pass(&mut app, FIRST);
    app.press("มีรุ่นใหม่ 9.2.0").unwrap();
    app.settle();
    assert!(app.shows("ตารางที่ดีขึ้น") && !app.shows("A better grid"));
}

#[test]
fn who_asks_by_hand_gets_an_answer_in_any_case() {
    let home = Home::new("hand");
    let mut app = home.start();
    pass(&mut app, FIRST);
    let mut look = |bytes: Vec<u8>, wanted: &str| {
        home.will_answer(bytes);
        app.press("Help").unwrap();
        app.press("Check for Updates…").unwrap();
        soon(&mut app, wanted, |app| app.shows(wanted));
        app.press_key("escape").unwrap();
        app.settle();
    };
    let newest = concat!("You have the newest version, KaniSub ", env!("CARGO_PKG_VERSION"), ".");
    look(answer("200 OK", "", b"[]"), newest);
    look(answer("200 OK", "ETag: \"1\"\r\n", list(&["9.1.0"]).as_bytes()), "A better grid");
    look(answer("304 Not Modified", "", b""), "A better grid");
    let no_answer = "GitHub gave no answer that KaniSub can use. Try again later.";
    look(answer("200 OK", "", b"<html>"), no_answer);
    look(answer("500 Oh", "", b"[]"), no_answer);
    let asked = home.asked();
    let limit = "GitHub takes no more questions from this network for now. Try again in 5 min.";
    look(answer("403 Forbidden", "Retry-After: 300\r\n", b"{}"), limit);
    assert_eq!(home.asked(), asked + 1);
    // It is not asked again before that.
    look(answer("200 OK", "", b"[]"), limit);
    assert_eq!(home.asked(), asked + 1);
    app.fast_forward(Duration::from_secs(301)).unwrap();
    *NOW.lock().unwrap() = Some(local(1));
    app.press("Help").unwrap();
    app.press("Check for Updates…").unwrap();
    let no_way =
        "KaniSub could not reach GitHub. Check that this computer is connected to the internet, and try again.";
    soon(&mut app, "no network", |app| app.shows(no_way));
    app.press("Close").unwrap();
    app.settle();
    // None of this was a yes.
    assert!(app.shows(QUESTION) && !app.shows(SIGN));
}

#[test]
fn without_a_network_it_is_silent_and_tries_again_later() {
    let home = Home::new("offline");
    fs::write(home.folder.join("updates.json"), r#"{"may": true}"#).unwrap();
    let port = NOW.lock().unwrap().replace(local(1)).unwrap().port;
    let mut app = home.start();
    let before = app.screen().texts().len();
    pass(&mut app, FIRST);
    let file = home.folder.join("updates.json");
    soon(&mut app, "the first try", |_| fs::read_to_string(&file).is_ok_and(|text| text.contains("\"unheard\":true")));
    app.settle();
    assert_eq!(app.screen().texts().len(), before);
    home.will_answer(answer("200 OK", "", list(&["9.1.0"]).as_bytes()));
    *NOW.lock().unwrap() = Some(local(port));
    pass(&mut app, HOUR * 3);
    assert_eq!(home.asked(), 0);
    // A busy computer may miss some of the steps, but not all.
    let mut hours = 3;
    while !app.shows(SIGN) {
        assert!(hours < 12, "the sign never came");
        pass(&mut app, HOUR);
        hours += 1;
    }
    assert_eq!(home.asked(), 1);
}

/// What is in the folder is as good as what comes from outside.
#[test]
fn a_damaged_file_does_no_harm() {
    let home = Home::new("damaged");
    for bad in ["{", "[[[[", r#"{"may": 5, "releases": {"a": 1}, "asked": "x"}"#] {
        fs::write(home.folder.join("updates.json"), bad).unwrap();
        let mut app = home.start();
        pass(&mut app, FIRST);
        assert!(app.shows(QUESTION), "{bad}");
    }
    assert_eq!(home.asked(), 0);
}
