//! AI programs come through a named pipe that only this user can open, from
//! this machine: docs/decisions/ai-programs.md. Each window of KaniSub has one,
//! with its process in the name.

use std::{
    fs::{self, File, OpenOptions},
    io::{self, BufReader},
    os::windows::{
        fs::OpenOptionsExt,
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
    },
    process,
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicBool, Ordering::Relaxed},
    },
    thread::{self, JoinHandle},
    time::Duration,
};

use kanisub_ui::platform::programs::{Closer, Host, Meet, Windows};
use windows::{
    Win32::{
        Foundation::{CloseHandle, ERROR_PIPE_BUSY, ERROR_PIPE_CONNECTED, HANDLE, HLOCAL, LocalFree},
        Security::{
            Authorization::{
                ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW, GetSecurityInfo,
                SDDL_REVISION_1, SE_KERNEL_OBJECT,
            },
            GetTokenInformation, OWNER_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, PSID, SECURITY_ATTRIBUTES,
            TOKEN_QUERY, TOKEN_USER, TokenUser,
        },
        Storage::FileSystem::{FILE_FLAG_FIRST_PIPE_INSTANCE, FILE_FLAGS_AND_ATTRIBUTES, PIPE_ACCESS_DUPLEX},
        System::{
            IO::CancelSynchronousIo,
            Pipes::{
                ConnectNamedPipe, CreateNamedPipeW, PIPE_READMODE_BYTE, PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE,
                PIPE_UNLIMITED_INSTANCES, PIPE_WAIT,
            },
            Threading::{CreateEventW, GetCurrentProcess, INFINITE, OpenProcessToken, WaitForSingleObject},
        },
    },
    core::{HSTRING, PWSTR},
};

use crate::data;

#[allow(clippy::unnecessary_wraps, reason = "on Linux there may be none")]
pub fn host() -> Option<Host> {
    Some(Host { listen, program })
}

pub(super) const FOLDER: &str = r"\\.\pipe\";
/// Programs that can be here at once. Nobody has more.
const MOST: usize = 16;

fn program() -> Option<String> {
    Some(std::env::current_exe().ok()?.to_string_lossy().into_owned())
}

/// What the pipes of the KaniSub with this folder of data begin with.
fn beginning() -> String {
    format!("KaniSub-{}-", data::address())
}

/// Takes the text of a SID and frees it.
fn text_of(sid: PSID) -> io::Result<String> {
    let mut text = PWSTR::null();
    // SAFETY: Windows makes the text, which is read and freed once.
    unsafe {
        ConvertSidToStringSidW(sid, &raw mut text)?;
        let said = text.to_string();
        LocalFree(Some(HLOCAL(text.0.cast())));
        said.map_err(io::Error::other)
    }
}

/// The user this runs as.
pub(super) fn user() -> io::Result<String> {
    let mut token = HANDLE::default();
    // As `u64` it lies as TOKEN_USER has to. Name of the user and its SID fit.
    let mut room = [0_u64; 32];
    let mut length = 0;
    // SAFETY: the room is as long as is said, and the SID in it is read while
    // it is there.
    unsafe {
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &raw mut token)?;
        let size = size_of_val(&room) as u32;
        let asked = GetTokenInformation(token, TokenUser, Some(room.as_mut_ptr().cast()), size, &raw mut length);
        let _ = CloseHandle(token);
        asked?;
        text_of((*room.as_ptr().cast::<TOKEN_USER>()).User.Sid)
    }
}

/// Whether the other end is this user's too: anyone on the machine can make a
/// pipe with a name like ours.
fn is_ours(pipe: &File, user: &str) -> bool {
    let mut owner = PSID::default();
    let mut all = PSECURITY_DESCRIPTOR::default();
    // SAFETY: the owner lies in what is freed after it was read.
    unsafe {
        let asked = GetSecurityInfo(
            HANDLE(pipe.as_raw_handle()),
            SE_KERNEL_OBJECT,
            OWNER_SECURITY_INFORMATION,
            Some(&raw mut owner),
            None,
            None,
            None,
            Some(&raw mut all),
        );
        let is_ours = asked.is_ok() && text_of(owner).is_ok_and(|owner| owner == user);
        LocalFree(Some(HLOCAL(all.0)));
        is_ours
    }
}

/// One more end of the pipe for a program to come to.
pub(super) fn end(name: &HSTRING, user: &str, is_first: bool) -> io::Result<OwnedHandle> {
    // Owned by the user, who may do all, and nobody else anything. The owner
    // is said because that of an administrator would be all of them.
    let rights = HSTRING::from(format!("O:{user}D:P(A;;GA;;;{user})"));
    let mut descriptor = PSECURITY_DESCRIPTOR::default();
    // SAFETY: the descriptor is Windows' own until it is freed, after the pipe
    // has taken it over. The handle that comes is nobody else's.
    unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(&rights, SDDL_REVISION_1, &raw mut descriptor, None)?;
        let attributes = SECURITY_ATTRIBUTES {
            nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: descriptor.0,
            bInheritHandle: false.into(),
        };
        let first = if is_first { FILE_FLAG_FIRST_PIPE_INSTANCE } else { FILE_FLAGS_AND_ATTRIBUTES(0) };
        let made = CreateNamedPipeW(
            name,
            PIPE_ACCESS_DUPLEX | first,
            PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
            PIPE_UNLIMITED_INSTANCES,
            1 << 16,
            1 << 16,
            0,
            Some(&raw const attributes),
        );
        let error = io::Error::last_os_error();
        LocalFree(Some(HLOCAL(descriptor.0)));
        if made.is_invalid() { Err(error) } else { Ok(OwnedHandle::from_raw_handle(made.0)) }
    }
}

type Threads = Arc<Mutex<Vec<JoinHandle<()>>>>;

fn listen(meet: Meet) -> io::Result<Closer> {
    listen_at(&format!("{FOLDER}{}{}", beginning(), process::id()), meet)
}

pub(super) fn listen_at(name: &str, meet: Meet) -> io::Result<Closer> {
    let (name, user) = (HSTRING::from(name), user()?);
    let mut next = end(&name, &user, true)?;
    let ends = Arc::new(AtomicBool::new(false));
    let talks = Threads::default();
    let (is_over, all) = (ends.clone(), talks.clone());
    let door = thread::Builder::new().name("programs".into()).spawn(move || {
        while !is_over.load(Relaxed) {
            // SAFETY: waits for a program at a pipe that is open.
            let came = unsafe { ConnectNamedPipe(HANDLE(next.as_raw_handle()), None) };
            if is_over.load(Relaxed) {
                return;
            }
            if came.is_err_and(|error| error.code() != ERROR_PIPE_CONNECTED.to_hresult()) {
                // One that was gone again at once: the end is of no more use.
                thread::sleep(Duration::from_millis(10));
            } else {
                let mut all = all.lock().unwrap_or_else(PoisonError::into_inner);
                all.retain(|talk| !talk.is_finished());
                if all.len() < MOST
                    && let Ok(pipe) = next.try_clone()
                {
                    let meet = meet.clone();
                    let talk = move || meet(Box::new(File::from(pipe)));
                    all.extend(thread::Builder::new().name("program".into()).spawn(talk));
                }
            }
            next = match end(&name, &user, false) {
                Ok(next) => next,
                Err(error) => return log::warn!("nobody else can come in any more: {error}"),
            };
        }
    })?;
    Ok(Box::new(move || {
        ends.store(true, Relaxed);
        // Those threads mostly wait in a read, which has to be broken off; one
        // that is just before it is told once more.
        let closing = move || {
            let mut left = vec![door];
            left.append(&mut talks.lock().unwrap_or_else(PoisonError::into_inner));
            while !left.is_empty() {
                for thread in &left {
                    // SAFETY: the thread is known here until it is let go.
                    let _ = unsafe { CancelSynchronousIo(HANDLE(thread.as_raw_handle())) };
                }
                thread::sleep(Duration::from_millis(5));
                left.retain(|thread| !thread.is_finished());
                // It may have let one in at the last moment.
                left.append(&mut talks.lock().unwrap_or_else(PoisonError::into_inner));
            }
        };
        if let Err(error) = thread::Builder::new().name("programs end".into()).spawn(closing) {
            log::warn!("others are still connected: {error}");
        }
    }))
}

/// Ends this program when the installer says so. An AI program starts it and
/// keeps it for as long as it runs itself, and Windows replaces and deletes no
/// program that runs. Nobody could see what has to be closed: there is no
/// window. `tools/win/setup.iss` makes the same name.
pub fn end_when_told() {
    let Ok(exe) = std::env::current_exe() else { return };
    // In English letters only, a sign for each unit of UTF-16 as there, and no
    // longer than the name of an event may be.
    let sign = |unit| match u8::try_from(unit).map(|byte| byte.to_ascii_lowercase()) {
        Ok(b'\\') => '/',
        Ok(byte) if byte <= 126 => char::from(byte),
        _ => '_',
    };
    let exe: Vec<char> = exe.to_string_lossy().encode_utf16().map(sign).collect();
    let last: String = exe[exe.len().saturating_sub(200)..].iter().collect();
    let name = HSTRING::from(format!("Local\\KaniSub-mcp-ends-{last}"));
    let _ = thread::Builder::new().name("end".into()).spawn(move || {
        // SAFETY: one event for all that run from this file, which closes with
        // the last of them.
        let told = unsafe {
            let Ok(event) = CreateEventW(None, true, false, &name) else { return };
            WaitForSingleObject(event, INFINITE)
        };
        if told.0 == 0 {
            process::exit(0);
        }
    });
}

/// Looks which windows of KaniSub let programs in, and goes to those that are
/// not among the known ones.
pub fn find(windows: &mut Windows) {
    find_those(&beginning(), windows);
}

pub(super) fn find_those(beginning: &str, windows: &mut Windows) {
    let Ok(user) = user() else { return };
    let names =
        fs::read_dir(FOLDER).into_iter().flatten().flatten().filter_map(|pipe| pipe.file_name().into_string().ok());
    for name in names.filter(|name| name.starts_with(beginning)) {
        if windows.contains_key(&name) {
            continue;
        }
        if let Some(pipe) = open(&format!("{FOLDER}{name}")).filter(|pipe| is_ours(pipe, &user)) {
            windows.insert(name, BufReader::new(Box::new(pipe)));
        }
    }
}

fn open(name: &str) -> Option<File> {
    /// The other end may ask who this is, but not act as this user.
    const SECURITY_IDENTIFICATION: u32 = 1 << 16;
    for _ in 0..50 {
        match OpenOptions::new().read(true).write(true).security_qos_flags(SECURITY_IDENTIFICATION).open(name) {
            Ok(pipe) => return Some(pipe),
            // Another one came just now, and the next end is being made.
            Err(error) if error.raw_os_error() == Some(ERROR_PIPE_BUSY.0 as i32) => {
                thread::sleep(Duration::from_millis(10));
            }
            Err(_) => return None,
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use std::io::{BufRead, Write};

    use super::*;

    fn say(window: &mut BufReader<Box<dyn kanisub_ui::platform::programs::Talk>>, text: &str) -> Option<String> {
        writeln!(window.get_mut(), "{text}").ok()?;
        let mut answer = String::new();
        window.read_line(&mut answer).ok().filter(|length| *length > 0)?;
        Some(answer)
    }

    #[test]
    fn programs_come_through_the_pipe_until_it_is_closed() {
        let beginning = format!("KaniSub-test{}-", process::id());
        let open = Arc::new(Mutex::new(0));
        let here = open.clone();
        let echo: Meet = Arc::new(move |talk| {
            *here.lock().unwrap() += 1;
            let mut talk = BufReader::new(talk);
            let mut line = String::new();
            while talk.read_line(&mut line).is_ok_and(|length| length > 0) {
                write!(talk.get_mut(), "heard {line}").unwrap();
                line.clear();
            }
            *here.lock().unwrap() -= 1;
        });
        // Two windows.
        let close = listen_at(&format!("{FOLDER}{beginning}1"), echo.clone()).unwrap();
        let close_other = listen_at(&format!("{FOLDER}{beginning}2"), echo.clone()).unwrap();
        // The name is taken by now.
        assert!(listen_at(&format!("{FOLDER}{beginning}1"), echo).is_err());
        let mut programs: Vec<Windows> = (0..5).map(|_| Windows::new()).collect();
        for windows in &mut programs {
            find_those(&beginning, windows);
            find_those(&beginning, windows);
            assert_eq!(windows.len(), 2);
            for window in windows.values_mut() {
                assert_eq!(say(window, "ก\\N").as_deref(), Some("heard ก\\N\n"));
            }
        }
        // One goes by itself.
        programs.pop();
        close();
        let start = std::time::Instant::now();
        while *open.lock().unwrap() > 4 {
            assert!(start.elapsed() < Duration::from_secs(5));
            thread::sleep(Duration::from_millis(5));
        }
        for windows in &mut programs {
            let answers: Vec<_> = windows.values_mut().map(|window| say(window, "x").is_some()).collect();
            assert_eq!(answers, [false, true]);
        }
        close_other();
        let mut late = Windows::new();
        thread::sleep(Duration::from_millis(200));
        find_those(&beginning, &mut late);
        assert!(late.is_empty());
    }
}
