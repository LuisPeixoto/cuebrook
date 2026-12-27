use std::ffi::OsString;
use std::io::ErrorKind;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use cuebrook_process::{ProcessError, Talk};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::{Manifest, PluginError, Plugins, Result};

/// What a plugin wants to ask a service.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Call {
    pub method: String,
    pub url: String,
    /// `{key}` in a value is where the app puts the key.
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reply {
    pub status: u16,
    pub body: Vec<u8>,
}

/// Asks services in the name of a plugin. What it can ask for was already checked.
pub trait Fetch: Send + Sync {
    fn fetch(&self, plugin: &Manifest, call: &Call) -> std::result::Result<Reply, String>;
}

/// What a plugin says.
#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Line {
    /// For who makes it. Nobody else sees it.
    Log(#[allow(dead_code, reason = "it is only accepted")] Value),
    /// It wants the next piece of what the app has to give.
    More(#[allow(dead_code, reason = "it says nothing more")] Value),
    /// A piece of the answer.
    Part(Value),
    Fetch(Ask),
    Done(Value),
    Error(String),
}

#[derive(Deserialize)]
struct Ask {
    #[serde(default)]
    method: String,
    url: String,
    #[serde(default)]
    headers: Vec<(String, String)>,
    /// Text, or bytes in base64.
    #[serde(default)]
    body: String,
    #[serde(default)]
    bytes: String,
}

/// How long a plugin can work without saying anything.
const SILENCE: Duration = Duration::from_secs(180);
const MOST_CALLS: usize = 20_000;

/// Runs plugins, each one in a process that ends with what was asked.
#[derive(Clone)]
pub struct Runner {
    /// `cuebrook-cli`.
    pub program: PathBuf,
    pub fetch: Arc<dyn Fetch>,
    pub silence: Duration,
}

/// The address is one of the manifest, by HTTPS, with no tricks in it.
fn allowed(manifest: &Manifest, url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else { return false };
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    // A name before an @, a port or a bar of the other side are ways to look like another address.
    url.len() <= 8_000
        && url.bytes().all(|c| c.is_ascii_graphic() && c != b'\\')
        && manifest.hosts.iter().any(|one| one == host)
}

impl Runner {
    pub fn new(program: PathBuf, fetch: Arc<dyn Fetch>) -> Self {
        Self { program, fetch, silence: SILENCE }
    }

    /// Asks a plugin for something, and gives back what it says at the end. `give` hands over the pieces that it asks for, and `take` gets the ones
    /// that it makes. How it went is written down, and too many failures turn it off.
    pub fn ask(
        &self,
        plugins: &Plugins,
        id: &str,
        ask: &Value,
        cancel: &AtomicBool,
        give: &mut dyn FnMut() -> Result<Option<Value>>,
        take: &mut dyn FnMut(Value) -> Result<()>,
    ) -> Result<Value> {
        let (code, one) = plugins.code(id)?;
        let answer = self.talk(&code, &one.manifest, ask, cancel, give, take);
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis();
        let now = i64::try_from(now).unwrap_or(i64::MAX);
        match &answer {
            // What fails because of who asked, of the disk or of the network of the person is not a fault of the plugin.
            Err(PluginError::Failed(why)) => drop(plugins.went(id, Err(why), now)),
            Err(PluginError::TimedOut) => drop(plugins.went(id, Err("it stopped answering"), now)),
            Ok(_) => drop(plugins.went(id, Ok(()), now)),
            Err(_) => {}
        }
        answer
    }

    fn talk(
        &self,
        code: &std::path::Path,
        manifest: &Manifest,
        ask: &Value,
        cancel: &AtomicBool,
        give: &mut dyn FnMut() -> Result<Option<Value>>,
        take: &mut dyn FnMut(Value) -> Result<()>,
    ) -> Result<Value> {
        let arguments: [OsString; 2] = ["plugin-host".into(), code.into()];
        let mut talk = Talk::start(&self.program, &arguments).map_err(gone)?;
        let say = |talk: &mut Talk, line: &Value| -> Result<()> {
            let mut bytes = serde_json::to_vec(line).map_err(|_| PluginError::Failed("a request".into()))?;
            bytes.push(b'\n');
            match talk.give(&bytes) {
                // It left without waiting for this. What it said before is still to be heard, and may be the whole answer.
                Err(ProcessError::Io(error)) if error.kind() == ErrorKind::BrokenPipe => Ok(()),
                given => given.map_err(gone),
            }
        };
        say(&mut talk, ask)?;
        let (mut heard, mut calls) = (Instant::now(), 0);
        loop {
            if cancel.load(Ordering::Relaxed) {
                return Err(PluginError::Cancelled);
            }
            let Some(line) = talk.line(Duration::from_millis(100)).map_err(gone)? else {
                if heard.elapsed() > self.silence {
                    return Err(PluginError::TimedOut);
                }
                continue;
            };
            let line: Line = serde_json::from_slice(&line)
                .map_err(|_| PluginError::Failed("it said something that is not an answer".into()))?;
            match line {
                Line::Log(_) => {}
                Line::More(_) => {
                    let next = give()?.unwrap_or_else(|| json!({ "end": true }));
                    say(&mut talk, &next)?;
                }
                Line::Part(part) => take(part)?,
                Line::Fetch(ask) => {
                    calls += 1;
                    if calls > MOST_CALLS || !allowed(manifest, &ask.url) {
                        return Err(PluginError::Failed("it asked for an address that is not in its manifest".into()));
                    }
                    let answer = self.fetch(manifest, ask)?;
                    say(&mut talk, &answer)?;
                }
                Line::Done(answer) => {
                    talk.close(Duration::from_millis(200));
                    return Ok(answer);
                }
                Line::Error(why) => return Err(PluginError::Failed(why.chars().take(300).collect())),
            }
            // The time of the app and of the network is not counted.
            heard = Instant::now();
        }
    }

    fn fetch(&self, manifest: &Manifest, ask: Ask) -> Result<Value> {
        let method = if ask.method.is_empty() { "GET".to_owned() } else { ask.method.to_uppercase() };
        let safe = |(name, value): &(String, String)| {
            let name = name.to_lowercase();
            !name.is_empty()
                && name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
                // These change who is being asked, or say what the network already says.
                && !matches!(name.as_str(), "host" | "connection" | "content-length" | "transfer-encoding" | "cookie")
                && value.bytes().all(|c| (32..127).contains(&c))
        };
        if !matches!(method.as_str(), "GET" | "POST" | "PUT" | "DELETE")
            || ask.headers.len() > 40
            || !ask.headers.iter().all(safe)
        {
            return Err(PluginError::Failed("it asked in a way that is not possible".into()));
        }
        let body = if ask.bytes.is_empty() {
            ask.body.into_bytes()
        } else {
            STANDARD.decode(&ask.bytes).map_err(|_| PluginError::Failed("its bytes are not in base64".into()))?
        };
        let call = Call { method, url: ask.url, headers: ask.headers, body };
        // A service that is away is for the plugin to deal with, and to say.
        Ok(match self.fetch.fetch(manifest, &call) {
            Ok(reply) => match String::from_utf8(reply.body) {
                Ok(text) => json!({ "status": reply.status, "body": text }),
                Err(error) => json!({ "status": reply.status, "bytes": STANDARD.encode(error.into_bytes()) }),
            },
            Err(why) => json!({ "status": 0, "error": why }),
        })
    }
}

fn gone(error: ProcessError) -> PluginError {
    match error {
        ProcessError::Cancelled => PluginError::Cancelled,
        ProcessError::TimedOut => PluginError::TimedOut,
        ProcessError::Io(error) if error.kind() == ErrorKind::NotFound => PluginError::Io(error),
        _ => PluginError::Failed("it ended before it answered".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Need;
    use crate::manifest::tests::manifest;

    #[test]
    fn only_the_addresses_of_the_manifest_can_be_asked_for() {
        let one = Manifest { hosts: vec!["api.example.com".into()], needs: vec![Need::Internet], ..manifest() };
        assert!(allowed(&one, "https://api.example.com/v1/x?y=1") && allowed(&one, "https://api.example.com"));
        for bad in [
            "http://api.example.com/",
            "https://api.example.com.evil.com/",
            "https://api.example.com@evil.com/",
            "https://evil.com/#https://api.example.com",
            "https://evil.com\\@api.example.com/",
            "https://api.example.com:8443/",
            "https://API.example.com/",
            "https://127.0.0.1/",
            "file:///etc/passwd",
            "https://api.example.com/\n",
            "",
        ] {
            assert!(!allowed(&one, bad), "{bad:?}");
        }
        assert!(!allowed(&manifest(), "https://api.example.com/"), "one with no hosts has no internet");
    }
}
