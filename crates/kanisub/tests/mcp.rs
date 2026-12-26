//! What an AI program starts of KaniSub, as a program of its own.
#![cfg(windows)]

use std::{
    io::{BufRead, BufReader, Write},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

use windows::{
    Win32::System::Threading::{EVENT_MODIFY_STATE, OpenEventW, SetEvent},
    core::HSTRING,
};

/// Else Windows could not replace the file, and nobody would see why.
#[test]
fn it_ends_when_the_installer_says_so() {
    let exe = env!("CARGO_BIN_EXE_kanisub");
    let start = || {
        let mut program =
            Command::new(exe).arg("mcp").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().expect("it starts");
        let mut input = program.stdin.take().unwrap();
        let mut output = BufReader::new(program.stdout.take().unwrap());
        input.write_all(b"{\"jsonrpc\":\"2.0\",\"id\":7,\"method\":\"ping\"}\n").unwrap();
        let mut answer = String::new();
        output.read_line(&mut answer).unwrap();
        assert!(answer.contains("\"id\":7"), "{answer}");
        (program, input)
    };
    let mut both = [start(), start()];
    assert!(std::fs::File::options().write(true).open(exe).is_err());
    // As tools/win/setup.iss calls it.
    let path = exe.replace('\\', "/").to_ascii_lowercase();
    let name = format!("Local\\KaniSub-mcp-ends-{}", &path[path.len().saturating_sub(200)..]);
    // SAFETY: an event of this user, opened and set.
    unsafe {
        let event = OpenEventW(EVENT_MODIFY_STATE, false, &HSTRING::from(name)).expect("it waits for the installer");
        SetEvent(event).unwrap();
    }
    let began = Instant::now();
    for (program, _input) in &mut both {
        while program.try_wait().unwrap().is_none() {
            assert!(began.elapsed() < Duration::from_secs(5), "it goes on");
            thread::sleep(Duration::from_millis(10));
        }
    }
}
