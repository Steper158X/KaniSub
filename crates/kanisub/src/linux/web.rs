//! A question over HTTPS. No library for that is on every Linux, so this one
//! is in the program; which certificates are trusted the system says.

use std::io::Read;

use kanisub_ui::platform::updates::{Answer, MOST, Trouble};
use ureq::{
    Error,
    config::Config,
    tls::{RootCerts, TlsConfig},
};

use crate::updates::{AGENT, Server};

fn trouble(error: &Error) -> Trouble {
    let said = error.to_string();
    let is_certificate = match error {
        Error::Tls(_) | Error::Rustls(_) => true,
        // As rustls tells of it in the middle of reading.
        Error::Io(error) => error.kind() == std::io::ErrorKind::InvalidData,
        _ => false,
    };
    let is_before = match error {
        Error::HostNotFound | Error::ConnectionFailed | Error::InvalidProxyUrl => true,
        Error::Timeout(when) => matches!(when, ureq::Timeout::Resolve | ureq::Timeout::Connect),
        Error::Io(error) => {
            use std::io::ErrorKind::{ConnectionRefused, HostUnreachable, NetworkDown, NetworkUnreachable};
            matches!(error.kind(), ConnectionRefused | HostUnreachable | NetworkDown | NetworkUnreachable)
        }
        _ => false,
    };
    match (is_certificate, is_before) {
        (true, _) => Trouble::NotSecure(said),
        (_, true) => Trouble::NoWay(said),
        _ => Trouble::Lost(said),
    }
}

pub fn ask(server: &Server, etag: Option<&str>) -> Result<Answer, Trouble> {
    let mut config = Config::builder()
        .https_only(server.is_secure)
        .tls_config(TlsConfig::builder().root_certs(RootCerts::PlatformVerifier).build())
        .http_status_as_error(false)
        // An answer that sends elsewhere is none.
        .max_redirects(0)
        .max_redirects_will_error(false)
        .user_agent(AGENT)
        .accept("")
        .accept_encoding("")
        .timeout_global(Some(server.whole))
        .timeout_resolve(Some(server.step))
        .timeout_connect(Some(server.step))
        .timeout_recv_response(Some(server.step));
    if !server.is_secure {
        config = config.proxy(None);
    }
    let scheme = if server.is_secure { "https" } else { "http" };
    let address = format!("{scheme}://{}:{}{}", server.name, server.port, server.path);
    let mut question = config.build().new_agent().get(address).header("connection", "close");
    if let Some(etag) = etag {
        question = question.header("if-none-match", etag);
    }
    let mut answer = question.call().map_err(|error| trouble(&error))?;
    let header = |name: &str| Some(answer.headers().get(name)?.to_str().ok()?.to_owned());
    let (etag, retry_after, reset) = (header("etag"), header("retry-after"), header("x-ratelimit-reset"));
    let mut body = Vec::new();
    let read = answer.body_mut().as_reader().take(MOST as u64 + 1).read_to_end(&mut body);
    read.map_err(|error| Trouble::Lost(error.to_string()))?;
    if body.len() > MOST {
        return Err(Trouble::Lost("the answer is too long".to_owned()));
    }
    Ok(Answer { status: answer.status().as_u16(), etag, retry_after, reset, body })
}
