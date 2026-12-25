//! The only door of this crate to the internet.

use std::io::Read;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use ureq::tls::{RootCerts, TlsConfig};
use ureq::{Agent, Error};

use crate::{ModelError, Result};

pub struct Network {
    agent: Agent,
    offline: AtomicBool,
}

/// A piece of a file, and whether it starts where it was asked.
pub(crate) struct Piece {
    pub from_start: bool,
    pub body: Box<dyn Read>,
}

impl Default for Network {
    fn default() -> Self {
        Self::new(true)
    }
}

impl Network {
    fn new(https_only: bool) -> Self {
        let tls = TlsConfig::builder()
            .root_certs(RootCerts::PlatformVerifier)
            .unversioned_rustls_crypto_provider(Arc::new(rustls::crypto::aws_lc_rs::default_provider()))
            .build();
        let config = Agent::config_builder()
            .https_only(https_only)
            .tls_config(tls)
            // Nothing that identifies the computer, the version or the person.
            .user_agent("cuebrook")
            .timeout_connect(Some(Duration::from_secs(20)))
            .timeout_recv_response(Some(Duration::from_secs(30)))
            // A piece that takes longer than this is asked again from where it stopped.
            .timeout_recv_body(Some(Duration::from_secs(5 * 60)))
            .build();
        Self { agent: config.new_agent(), offline: AtomicBool::new(false) }
    }

    #[cfg(test)]
    pub(crate) fn for_tests() -> Self {
        Self::new(false)
    }

    /// Strict offline mode: from now on every request is refused here, before a socket exists.
    pub fn set_offline(&self, offline: bool) {
        self.offline.store(offline, Ordering::SeqCst);
    }

    pub fn is_offline(&self) -> bool {
        self.offline.load(Ordering::SeqCst)
    }

    pub(crate) fn piece(&self, url: &str, from: u64, to: u64) -> Result<Piece> {
        if self.is_offline() {
            return Err(ModelError::Offline);
        }
        let answer =
            self.agent.get(url).header("Range", format!("bytes={from}-{to}")).call().map_err(|error| match error {
                Error::StatusCode(code @ 400..=499) if code != 408 && code != 429 => ModelError::Refused(code),
                _ => ModelError::Network,
            })?;
        let from_start = match answer.status().as_u16() {
            206 => {
                let range = answer.headers().get("content-range").and_then(|value| value.to_str().ok()).unwrap_or("");
                if !range.starts_with(&format!("bytes {from}-")) {
                    return Err(ModelError::Network);
                }
                false
            }
            // A server that does not know how to go on sends everything again.
            200 => true,
            code => return Err(ModelError::Refused(code)),
        };
        Ok(Piece { from_start, body: Box::new(answer.into_body().into_reader()) })
    }
}
