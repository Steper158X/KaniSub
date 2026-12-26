//! A question over HTTPS with WinHTTP, which every Windows has: with its
//! proxy, its certificates and its updates.

use std::{
    ffi::c_void,
    time::{Duration, Instant},
};

use kanisub_ui::platform::updates::{Answer, MOST, Trouble};
use windows::{
    Win32::{
        Foundation::GetLastError,
        Networking::WinHttp::{
            ERROR_WINHTTP_SECURE_FAILURE, ERROR_WINHTTP_SECURE_FAILURE_PROXY, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            WINHTTP_ACCESS_TYPE_NO_PROXY, WINHTTP_DISABLE_AUTHENTICATION, WINHTTP_DISABLE_COOKIES,
            WINHTTP_DISABLE_KEEP_ALIVE, WINHTTP_DISABLE_REDIRECTS, WINHTTP_FLAG_SECURE, WINHTTP_OPEN_REQUEST_FLAGS,
            WINHTTP_OPTION_DISABLE_FEATURE, WINHTTP_OPTION_RECEIVE_RESPONSE_TIMEOUT, WINHTTP_QUERY_CUSTOM,
            WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE, WinHttpCloseHandle, WinHttpConnect, WinHttpOpen,
            WinHttpOpenRequest, WinHttpQueryDataAvailable, WinHttpQueryHeaders, WinHttpReadData,
            WinHttpReceiveResponse, WinHttpSendRequest, WinHttpSetOption, WinHttpSetTimeouts,
        },
    },
    core::{Error, HRESULT, HSTRING, PCWSTR, w},
};

use crate::updates::{AGENT, Server};

/// One of WinHTTP's, closed when it is of no more use.
struct Handle(*mut c_void);

impl Handle {
    fn new(made: *mut c_void) -> Result<Self, Error> {
        // SAFETY: only reads what the call before this one left.
        if made.is_null() { Err(HRESULT::from_win32(unsafe { GetLastError() }.0).into()) } else { Ok(Handle(made)) }
    }

    fn set(&self, option: u32, value: u32) -> Result<(), Error> {
        // SAFETY: the handle is open, and both options are such a number.
        unsafe { WinHttpSetOption(Some(self.0), option, Some(&value.to_ne_bytes())) }
    }

    /// What the answer says under `name`.
    fn header(&self, name: PCWSTR) -> Option<String> {
        let mut text = [0_u16; 512];
        let mut length = size_of_val(&text) as u32;
        let to = Some(text.as_mut_ptr().cast());
        // SAFETY: the text has room for as many bytes as it says. A longer one
        // is an error.
        unsafe { WinHttpQueryHeaders(self.0, WINHTTP_QUERY_CUSTOM, name, to, &raw mut length, std::ptr::null_mut()) }
            .ok()?;
        String::from_utf16(text.get(..length as usize / 2)?).ok()
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: open until now, and nobody else has it.
        let _ = unsafe { WinHttpCloseHandle(self.0) };
    }
}

fn no_way(error: Error) -> Trouble {
    let is = |code| error.code() == HRESULT::from_win32(code);
    if is(ERROR_WINHTTP_SECURE_FAILURE) || is(ERROR_WINHTTP_SECURE_FAILURE_PROXY) {
        Trouble::NotSecure(error.to_string())
    } else {
        Trouble::NoWay(error.to_string())
    }
}

fn lost(error: Error) -> Trouble {
    Trouble::Lost(error.to_string())
}

pub fn ask(server: &Server, etag: Option<&str>) -> Result<Answer, Trouble> {
    let end = Instant::now() + server.whole;
    let (session, connection, request);
    // SAFETY: every text lives as long as its call, and each handle is closed
    // before the one it came from: the last made is the first dropped.
    unsafe {
        let proxy = if server.is_secure { WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY } else { WINHTTP_ACCESS_TYPE_NO_PROXY };
        session = Handle::new(WinHttpOpen(&HSTRING::from(AGENT), proxy, None, None, 0)).map_err(no_way)?;
        let step = server.step.as_millis() as i32;
        WinHttpSetTimeouts(session.0, step, step, step, step).map_err(no_way)?;
        connection =
            Handle::new(WinHttpConnect(session.0, &HSTRING::from(server.name), server.port, 0)).map_err(no_way)?;
        let flags = if server.is_secure { WINHTTP_FLAG_SECURE } else { WINHTTP_OPEN_REQUEST_FLAGS(0) };
        let path = HSTRING::from(server.path);
        request = Handle::new(WinHttpOpenRequest(connection.0, w!("GET"), &path, None, None, std::ptr::null(), flags))
            .map_err(no_way)?;
        // An answer that sends elsewhere is none, and nobody is told who the
        // user is.
        let off = WINHTTP_DISABLE_COOKIES
            | WINHTTP_DISABLE_REDIRECTS
            | WINHTTP_DISABLE_AUTHENTICATION
            | WINHTTP_DISABLE_KEEP_ALIVE;
        request.set(WINHTTP_OPTION_DISABLE_FEATURE, off).map_err(no_way)?;
        request.set(WINHTTP_OPTION_RECEIVE_RESPONSE_TIMEOUT, step as u32).map_err(no_way)?;
        let known: Option<Vec<u16>> = etag.map(|etag| format!("If-None-Match: {etag}").encode_utf16().collect());
        WinHttpSendRequest(request.0, known.as_deref(), None, 0, 0, 0).map_err(no_way)?;
        WinHttpReceiveResponse(request.0, std::ptr::null_mut()).map_err(lost)?;
    }
    let (mut status, mut length) = (0_u32, 4_u32);
    let what = WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER;
    let to = Some((&raw mut status).cast());
    // SAFETY: the number has the four bytes it is said to have.
    unsafe { WinHttpQueryHeaders(request.0, what, None, to, &raw mut length, std::ptr::null_mut()) }.map_err(lost)?;
    let mut body = Vec::new();
    let mut part = vec![0_u8; 1 << 16];
    loop {
        let (mut there, mut read) = (0, 0);
        // SAFETY: the part is as long as is said. Asking for more than is
        // there would wait for it, however slowly it comes.
        unsafe {
            WinHttpQueryDataAvailable(request.0, &raw mut there).map_err(lost)?;
            let length = part.len().min(there as usize) as u32;
            if length > 0 {
                WinHttpReadData(request.0, part.as_mut_ptr().cast(), length, &raw mut read).map_err(lost)?;
            }
        }
        if read == 0 {
            break;
        }
        body.extend_from_slice(&part[..read as usize]);
        if body.len() > MOST {
            return Err(Trouble::Lost("the answer is too long".to_owned()));
        }
        if end.saturating_duration_since(Instant::now()) == Duration::ZERO {
            return Err(Trouble::Lost("the answer takes too long".to_owned()));
        }
    }
    // WinHTTP says nothing of one that broke off.
    let length = request.header(w!("Content-Length")).and_then(|length| length.trim().parse().ok());
    if length.is_some_and(|length: usize| length != body.len() && status != 304) {
        return Err(Trouble::Lost("the answer broke off".to_owned()));
    }
    Ok(Answer {
        status: u16::try_from(status).unwrap_or_default(),
        etag: request.header(w!("ETag")),
        retry_after: request.header(w!("Retry-After")),
        reset: request.header(w!("X-RateLimit-Reset")),
        body,
    })
}
