//! The local API. It is off until a person turns it on, listens only to this computer, and asks for a password in every request
//! (docs/adr/0015-local-api.md). What it answers comes from who starts it.

mod films;

pub use films::Films;

use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use aws_lc_rs::constant_time::verify_slices_are_equal;
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde_json::{Value, json};

/// The first line and the headers.
const LARGEST_HEAD: u64 = 16 << 10;
const LARGEST_BODY: usize = 1 << 20;
/// How long someone has to say everything. A connection that says nothing does not keep a place.
const PATIENCE: Duration = Duration::from_secs(10);
const MOST_AT_ONCE: usize = 16;
/// A wrong password costs this, so guessing takes longer than anyone lives.
const SLOW: Duration = Duration::from_millis(300);

#[derive(Debug, Clone, PartialEq)]
pub struct Ask {
    pub method: String,
    /// The parts of the path, without the empty ones.
    pub path: Vec<String>,
    pub query: Vec<(String, String)>,
    pub body: Value,
}

impl Ask {
    pub fn get(&self, name: &str) -> Option<&str> {
        self.query.iter().find(|(key, _)| key == name).map(|(_, value)| value.as_str())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Answer {
    pub status: u16,
    pub body: Value,
}

impl Answer {
    pub fn good(body: Value) -> Self {
        Self { status: 200, body }
    }

    pub fn bad(status: u16, code: &str) -> Self {
        Self { status, body: json!({ "error": code }) }
    }
}

/// Who knows the answers.
pub type Handler = dyn Fn(&Ask) -> Answer + Send + Sync;

/// A server that stops when it leaves.
pub struct Server {
    port: u16,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

/// A password that nobody guesses, with letters that go in any place.
pub fn new_password() -> io::Result<String> {
    let mut bytes = [0; 32];
    aws_lc_rs::rand::fill(&mut bytes).map_err(|_| io::Error::other("no random numbers"))?;
    Ok(URL_SAFE_NO_PAD.encode(bytes))
}

impl Server {
    /// Starts to listen in this port. Zero is any that is free.
    pub fn start(port: u16, password: &str, handler: Arc<Handler>) -> io::Result<Self> {
        if password.len() < 20 {
            return Err(io::Error::other("the password is too short"));
        }
        // Only this address: nobody of the network can even knock.
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port))?;
        let port = listener.local_addr()?.port();
        let stop = Arc::new(AtomicBool::new(false));
        let (password, over) = (Arc::<str>::from(password), Arc::clone(&stop));
        let thread = thread::spawn(move || {
            let inside = Arc::new(AtomicUsize::new(0));
            for stream in listener.incoming() {
                if over.load(Ordering::Relaxed) {
                    return;
                }
                let Ok(stream) = stream else { continue };
                if inside.fetch_add(1, Ordering::SeqCst) >= MOST_AT_ONCE {
                    inside.fetch_sub(1, Ordering::SeqCst);
                    let _ = write(&stream, &Answer::bad(503, "busy"));
                    continue;
                }
                let (inside, password, handler) = (Arc::clone(&inside), Arc::clone(&password), Arc::clone(&handler));
                thread::spawn(move || {
                    let answer = read(&stream, port, &password).map_or_else(|answer| answer, |ask| handler(&ask));
                    let _ = write(&stream, &answer);
                    inside.fetch_sub(1, Ordering::SeqCst);
                });
            }
        });
        Ok(Self { port, stop, thread: Some(thread) })
    }

    pub fn port(&self) -> u16 {
        self.port
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        // It is waiting for someone to come in, so someone does.
        let _ = TcpStream::connect_timeout(&SocketAddr::from((Ipv4Addr::LOCALHOST, self.port)), Duration::from_secs(1));
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// Reads from a stream until a moment. Someone who sends a letter each second does not go on for ever.
struct Until<'a> {
    stream: &'a TcpStream,
    end: Instant,
}

impl Read for Until<'_> {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        let left = self.end.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(io::ErrorKind::TimedOut.into());
        }
        self.stream.set_read_timeout(Some(left))?;
        (&mut self.stream).read(into)
    }
}

/// `%20` is a space, and what is not two digits after it is a mistake.
fn plain(text: &str) -> Option<String> {
    let mut out = Vec::new();
    let mut bytes = text.bytes();
    while let Some(byte) = bytes.next() {
        out.push(match byte {
            b'%' => {
                let pair = [bytes.next()?, bytes.next()?];
                let pair =
                    std::str::from_utf8(&pair).ok().filter(|pair| pair.bytes().all(|c| c.is_ascii_hexdigit()))?;
                u8::from_str_radix(pair, 16).ok()?
            }
            b'+' => b' ',
            other => other,
        });
    }
    String::from_utf8(out).ok().filter(|text| !text.contains('\0'))
}

fn wrong() -> Answer {
    Answer::bad(400, "bad-request")
}

/// The first line and the headers, that were looked at.
struct Head {
    method: String,
    target: String,
    headers: Vec<(String, String)>,
}

impl Head {
    /// A header that can be there once.
    fn only(&self, name: &str) -> Result<Option<&str>, Answer> {
        let mut all = self.headers.iter().filter(|(key, _)| key == name).map(|(_, value)| value.as_str());
        let one = all.next();
        if all.next().is_some() { Err(wrong()) } else { Ok(one) }
    }

    /// Whether it was asked by the address of this computer, and not by another name that leads here.
    fn names_us(&self, port: u16) -> Result<bool, Answer> {
        let hosts = [format!("127.0.0.1:{port}"), format!("localhost:{port}")];
        Ok(self.only("host")?.is_some_and(|host| hosts.iter().any(|one| one == host)))
    }
}

fn head_of(stream: &TcpStream, reader: &mut impl BufRead) -> Result<Head, Answer> {
    // The address was already the one of this computer. It is looked at again, because it costs nothing.
    if !stream.peer_addr().is_ok_and(|from| from.ip().is_loopback()) {
        return Err(Answer::bad(403, "not-from-here"));
    }
    let mut head = String::new();
    let mut lines = reader.take(LARGEST_HEAD);
    while !head.ends_with("\r\n\r\n") {
        if lines.read_line(&mut head).map_err(|_| wrong())? == 0 {
            return Err(if head.len() as u64 >= LARGEST_HEAD { Answer::bad(431, "too-large") } else { wrong() });
        }
    }
    let mut lines = head.trim_end().split("\r\n");
    let mut first = lines.next().unwrap_or_default().split(' ');
    let (Some(method), Some(target), Some("HTTP/1.1" | "HTTP/1.0"), None) =
        (first.next(), first.next(), first.next(), first.next())
    else {
        return Err(wrong());
    };
    let mut headers = Vec::new();
    for line in lines {
        let (name, value) = line.split_once(':').ok_or_else(wrong)?;
        // A space before the two points, or a line that goes on, is how two servers read two different things.
        if name.is_empty() || !name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-') {
            return Err(wrong());
        }
        headers.push((name.to_ascii_lowercase(), value.trim().to_owned()));
    }
    Ok(Head { method: method.to_owned(), target: target.to_owned(), headers })
}

fn read(stream: &TcpStream, port: u16, password: &str) -> Result<Ask, Answer> {
    let mut reader = BufReader::new(Until { stream, end: Instant::now() + PATIENCE });
    let head = head_of(stream, &mut reader)?;
    // A page of the internet can make a browser ask this computer. It says from where, or calls it by another name, and gets nothing.
    if !head.names_us(port)? || head.only("origin")?.is_some() || head.only("sec-fetch-site")?.is_some() {
        return Err(Answer::bad(403, "not-from-here"));
    }
    let given = head.only("authorization")?.and_then(|text| text.strip_prefix("Bearer ")).unwrap_or_default();
    if verify_slices_are_equal(given.as_bytes(), password.as_bytes()).is_err() {
        thread::sleep(SLOW);
        return Err(Answer::bad(401, "password"));
    }
    if head.only("transfer-encoding")?.is_some() {
        return Err(wrong());
    }
    let size = head.only("content-length")?.map_or(Ok(0), str::parse::<usize>).map_err(|_| wrong())?;
    if size > LARGEST_BODY {
        return Err(Answer::bad(413, "too-large"));
    }
    let mut body = vec![0; size];
    reader.read_exact(&mut body).map_err(|_| wrong())?;
    let body = if body.is_empty() { Value::Null } else { serde_json::from_slice(&body).map_err(|_| wrong())? };
    let (path, query) = head.target.split_once('?').unwrap_or((&head.target, ""));
    if !path.starts_with('/') {
        return Err(wrong());
    }
    let path =
        path.split('/').filter(|part| !part.is_empty()).map(plain).collect::<Option<Vec<_>>>().ok_or_else(wrong)?;
    let query = query
        .split('&')
        .filter(|pair| !pair.is_empty())
        .map(|pair| {
            let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
            Some((plain(key)?, plain(value)?))
        })
        .collect::<Option<Vec<_>>>()
        .ok_or_else(wrong)?;
    Ok(Ask { method: head.method, path, query, body })
}

fn write(mut stream: &TcpStream, answer: &Answer) -> io::Result<()> {
    let reason = match answer.status {
        200 => "OK",
        202 => "Accepted",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        409 => "Conflict",
        413 | 431 => "Too Large",
        503 => "Service Unavailable",
        _ => "Error",
    };
    let body = answer.body.to_string();
    let head = format!(
        "HTTP/1.1 {} {reason}\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n\r\n",
        answer.status,
        body.len()
    );
    stream.set_write_timeout(Some(PATIENCE))?;
    stream.write_all(head.as_bytes())?;
    stream.write_all(body.as_bytes())?;
    stream.flush()?;
    // What was not read yet would make the system cut the answer.
    stream.shutdown(std::net::Shutdown::Write)?;
    stream.set_read_timeout(Some(Duration::from_millis(200)))?;
    let _ = io::copy(&mut stream.take(LARGEST_BODY as u64), &mut io::sink());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const PASSWORD: &str = "a-password-that-nobody-knows";

    fn server() -> Server {
        Server::start(
            0,
            PASSWORD,
            Arc::new(|ask: &Ask| Answer::good(json!([ask.method, ask.path, ask.query, ask.body]))),
        )
        .unwrap()
    }

    /// Says these bytes, and gives back the number and the text of the answer.
    fn say(port: u16, text: &str) -> (u16, String) {
        let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
        let _ = stream.write_all(text.as_bytes());
        let mut answer = String::new();
        let _ = stream.read_to_string(&mut answer);
        let status = answer.split(' ').nth(1).and_then(|text| text.parse().ok()).unwrap_or(0);
        (status, answer.split_once("\r\n\r\n").map(|(_, body)| body.to_owned()).unwrap_or_default())
    }

    fn head(port: u16, first: &str, more: &str) -> String {
        format!("{first} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nAuthorization: Bearer {PASSWORD}\r\n{more}\r\n")
    }

    #[test]
    fn who_has_the_password_is_answered() {
        let one = server();
        let port = one.port();
        assert_eq!(
            say(port, &head(port, "GET /v1/projects/a%20b?lang=pt-BR&x", "")),
            (200, r#"["GET",["v1","projects","a b"],[["lang","pt-BR"],["x",""]],null]"#.into())
        );
        let body = r#"{"file":"/a.mp4"}"#;
        let ask = head(port, "POST /v1/transcriptions", &format!("Content-Length: {}\r\n", body.len())) + body;
        assert_eq!(say(port, &ask), (200, format!(r#"["POST",["v1","transcriptions"],[],{body}]"#)));
        drop(one);
        assert!(TcpStream::connect((Ipv4Addr::LOCALHOST, port)).is_err(), "it stopped");
    }

    #[test]
    fn nobody_else_is() {
        let one = server();
        let port = one.port();
        let good = head(port, "GET /", "");
        for (what, text, status) in [
            ("no password", good.replace("Authorization", "X-Other"), 401),
            ("a wrong one", good.replace("nobody-knows", "somebody-knows"), 401),
            ("the start of it", good.replace(PASSWORD, "a-password"), 401),
            ("a name that points here", good.replace("127.0.0.1", "evil.example.com"), 403),
            ("no name", good.replace("Host", "X-Host"), 403),
            ("a page of the internet", head(port, "GET /", "Origin: https://evil.example.com\r\n"), 403),
            ("a page without its name", head(port, "GET /", "Origin: null\r\n"), 403),
            ("a browser", head(port, "GET /", "Sec-Fetch-Site: cross-site\r\n"), 403),
            ("two sizes", head(port, "POST /", "Content-Length: 0\r\nContent-Length: 5\r\n"), 400),
            ("pieces", head(port, "POST /", "Transfer-Encoding: chunked\r\n"), 400),
            ("a size too large", head(port, "POST /", "Content-Length: 99999999999\r\n"), 413),
            ("a size that is not one", head(port, "POST /", "Content-Length: -1\r\n"), 400),
            ("a body that is not JSON", head(port, "POST /", "Content-Length: 1\r\n") + "x", 400),
            ("a space in a name", head(port, "GET /", "X : 1\r\n"), 400),
            ("a mark that is not a letter", head(port, "GET /%zz", ""), 400),
            ("nothing in a path", head(port, "GET /%00", ""), 400),
            ("another language", "SSH-2.0-OpenSSH\r\n\r\n".into(), 400),
            ("a head without an end", format!("GET / HTTP/1.1\r\nX: {}", "a".repeat(20_000)), 431),
        ] {
            assert_eq!(say(port, &text).0, status, "{what}");
        }
        assert!(Server::start(0, "short", Arc::new(|_: &Ask| Answer::good(Value::Null))).is_err());
        assert_ne!(new_password().unwrap(), new_password().unwrap());
    }

    #[test]
    fn the_ones_that_say_nothing_do_not_close_the_door_for_ever() {
        let one = server();
        let port = one.port();
        let quiet: Vec<_> =
            (0..MOST_AT_ONCE).map(|_| TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap()).collect();
        thread::sleep(Duration::from_millis(200));
        assert_eq!(say(port, &head(port, "GET /", "")).0, 503);
        drop(quiet);
        thread::sleep(Duration::from_millis(500));
        assert_eq!(say(port, &head(port, "GET /", "")).0, 200);
    }
}
