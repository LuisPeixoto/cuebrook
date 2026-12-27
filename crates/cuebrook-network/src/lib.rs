//! The only door of Cuebrook to the internet. Strict offline mode closes it, and what goes through it is written down for the user.

use std::collections::VecDeque;
use std::fmt;
use std::io::Read;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::Serialize;
use ureq::http::Uri;
use ureq::tls::{RootCerts, TlsConfig};
use ureq::{Agent, Error};

/// The largest answer that is read whole. A service that sends more is not answering what was asked.
const LARGEST_ANSWER: u64 = 64 << 20;
/// How many connections the page of privacy can show.
const REMEMBERED: usize = 200;

pub struct Network {
    agent: Agent,
    offline: AtomicBool,
    seen: Mutex<VecDeque<Connection>>,
}

/// What the user can read about a connection: who, why and how much left the computer. Never what.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Connection {
    /// Milliseconds since 1970.
    pub at: u64,
    pub host: String,
    pub purpose: Purpose,
    pub sent: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Purpose {
    Model,
    Audio,
    Text,
    KeyTest,
    /// A plugin asked, for an address that the person allowed.
    Plugin,
    /// The list of plugins, or the file of one, that the person asked for.
    PluginFile,
    /// The number of the newest version, or its file.
    Update,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NetworkError {
    Offline,
    /// Nobody answered, or the answer was cut.
    NoAnswer,
    /// The server said no, and insisting does not change it.
    Refused(u16),
}

impl fmt::Display for NetworkError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for NetworkError {}

/// A piece of a file, and whether it starts where it was asked.
pub struct Piece {
    pub from_start: bool,
    pub body: Box<dyn Read>,
}

pub struct Call<'a> {
    pub method: &'a str,
    pub url: &'a str,
    /// They can have a key, so they are never written anywhere.
    pub headers: &'a [(&'a str, &'a str)],
    pub body: &'a [u8],
    pub purpose: Purpose,
}

pub struct Answer {
    pub status: u16,
    /// Where the answer is, when it is not here.
    pub location: Option<String>,
    pub text: String,
}

impl Default for Network {
    fn default() -> Self {
        let tls = TlsConfig::builder()
            .root_certs(RootCerts::PlatformVerifier)
            .unversioned_rustls_crypto_provider(Arc::new(rustls::crypto::aws_lc_rs::default_provider()))
            .build();
        let config = Agent::config_builder()
            .tls_config(tls)
            // Nothing that identifies the computer, the version or the person.
            .user_agent("cuebrook")
            .timeout_connect(Some(Duration::from_secs(20)))
            .timeout_recv_response(Some(Duration::from_secs(30)))
            // A piece that takes longer than this is asked again from where it stopped.
            .timeout_recv_body(Some(Duration::from_secs(5 * 60)))
            .build();
        Self { agent: config.new_agent(), offline: AtomicBool::new(false), seen: Mutex::default() }
    }
}

impl Network {
    /// Strict offline mode: from now on every request is refused here, before a socket exists.
    pub fn set_offline(&self, offline: bool) {
        self.offline.store(offline, Ordering::SeqCst);
    }

    pub fn is_offline(&self) -> bool {
        self.offline.load(Ordering::SeqCst)
    }

    /// The connections of this session, newest first.
    pub fn connections(&self) -> Vec<Connection> {
        self.seen.lock().unwrap_or_else(PoisonError::into_inner).iter().cloned().collect()
    }

    /// Whether the door opens for this address, and to whom.
    fn enter(&self, url: &str) -> Result<String, NetworkError> {
        let uri: Uri = url.parse().map_err(|_| NetworkError::Refused(400))?;
        let host = uri.host().unwrap_or_default().to_owned();
        let here = matches!(host.as_str(), "127.0.0.1" | "localhost" | "[::1]");
        // Another program of this same computer is not the internet, and it can have no encryption.
        if self.is_offline() && !here {
            return Err(NetworkError::Offline);
        }
        if host.is_empty() || !(uri.scheme_str() == Some("https") || (here && uri.scheme_str() == Some("http"))) {
            return Err(NetworkError::Refused(400));
        }
        Ok(host)
    }

    fn remember(&self, host: String, purpose: Purpose, sent: u64) {
        let since = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
        let at = u64::try_from(since.as_millis()).unwrap_or(u64::MAX);
        let mut seen = self.seen.lock().unwrap_or_else(PoisonError::into_inner);
        // The pieces of one file are one line.
        if let Some(last) = seen.front_mut().filter(|last| last.host == host && last.purpose == purpose) {
            last.at = at;
            last.sent += sent;
            return;
        }
        seen.push_front(Connection { at, host, purpose, sent });
        seen.truncate(REMEMBERED);
    }

    /// Asks for a part of a file.
    pub fn piece(&self, url: &str, from: u64, to: u64) -> Result<Piece, NetworkError> {
        self.piece_for(url, from, to, Purpose::Model)
    }

    /// The same, of a file that is not a model.
    pub fn piece_for(&self, url: &str, from: u64, to: u64, purpose: Purpose) -> Result<Piece, NetworkError> {
        let host = self.enter(url)?;
        self.remember(host, purpose, 0);
        let answer =
            self.agent.get(url).header("Range", format!("bytes={from}-{to}")).call().map_err(|error| match error {
                Error::StatusCode(code @ 400..=499) if code != 408 && code != 429 => NetworkError::Refused(code),
                _ => NetworkError::NoAnswer,
            })?;
        let from_start = match answer.status().as_u16() {
            206 => {
                let range = answer.headers().get("content-range").and_then(|value| value.to_str().ok()).unwrap_or("");
                if !range.starts_with(&format!("bytes {from}-")) {
                    return Err(NetworkError::NoAnswer);
                }
                false
            }
            // A server that does not know how to go on sends everything again.
            200 => true,
            code => return Err(NetworkError::Refused(code)),
        };
        Ok(Piece { from_start, body: Box::new(answer.into_body().into_reader()) })
    }

    /// Asks a service, and gives back what it said, also when it said no: the reason is in the text. A redirection is not
    /// followed, because it would take the key to someone else.
    pub fn call(&self, call: &Call<'_>) -> Result<Answer, NetworkError> {
        let host = self.enter(call.url)?;
        self.remember(host, call.purpose, call.body.len() as u64);
        let mut request = ureq::http::Request::builder().method(call.method).uri(call.url);
        for (name, value) in call.headers {
            request = request.header(*name, *value);
        }
        // With its size said before: some services refuse a body that comes without it.
        let request = request.body(call.body).map_err(|_| NetworkError::Refused(400))?;
        let request = self
            .agent
            .configure_request(request)
            .http_status_as_error(false)
            .max_redirects(0)
            // A service listens to the whole piece before it says the first word.
            .timeout_recv_response(Some(Duration::from_secs(10 * 60)))
            .build();
        let answer = self.agent.run(request).map_err(|_| NetworkError::NoAnswer)?;
        let status = answer.status().as_u16();
        let location = answer.headers().get("location").and_then(|value| value.to_str().ok()).map(str::to_owned);
        let text = answer
            .into_body()
            .with_config()
            .limit(LARGEST_ANSWER)
            .read_to_string()
            .map_err(|_| NetworkError::NoAnswer)?;
        Ok(Answer { status, location, text })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_door_only_opens_with_encryption_and_when_it_is_not_closed() {
        let network = Network::default();
        for bad in ["http://example.com/a", "ftp://example.com", "example.com", "", "file:///etc/passwd"] {
            assert_eq!(network.enter(bad), Err(NetworkError::Refused(400)), "{bad}");
        }
        assert_eq!(network.enter("https://api.example.com/v1"), Ok("api.example.com".into()));
        assert_eq!(network.enter("http://127.0.0.1:8080/v1"), Ok("127.0.0.1".into()));
        network.set_offline(true);
        assert_eq!(network.enter("https://api.example.com/v1"), Err(NetworkError::Offline));
        assert!(network.enter("http://localhost:1234").is_ok(), "this computer is not the internet");
    }

    #[test]
    fn it_remembers_who_and_how_much() {
        let network = Network::default();
        network.remember("a".into(), Purpose::Audio, 10);
        network.remember("a".into(), Purpose::Audio, 5);
        network.remember("b".into(), Purpose::Model, 0);
        let seen: Vec<_> = network.connections().into_iter().map(|one| (one.host, one.sent)).collect();
        assert_eq!(seen, [("b".to_owned(), 0), ("a".to_owned(), 15)]);
        (0..500).for_each(|n| network.remember(n.to_string(), Purpose::Audio, 1));
        assert_eq!(network.connections().len(), REMEMBERED);
    }
}
