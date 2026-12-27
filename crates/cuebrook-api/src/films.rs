//! Plays the films of the library in the window of Linux. There, what plays a video does not read the addresses of the app, only the ones of the
//! web (docs/adr/0018-films-on-linux.md). It listens only to this computer, gives only files that the library knows, and asks for a secret that
//! is made at each opening and that only the window has.

use std::fs::File;
use std::io::{self, BufReader, Read, Seek, SeekFrom, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use aws_lc_rs::constant_time::verify_slices_are_equal;

use crate::{Answer, MOST_AT_ONCE, PATIENCE, Until, head_of, new_password, write, wrong};

/// Finds the file of an address, that has names and never a path, and says its type.
pub type Find = dyn Fn(&[&str]) -> Option<(PathBuf, &'static str)> + Send + Sync;

/// It stops when it leaves.
pub struct Films {
    port: u16,
    secret: Arc<str>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Films {
    pub fn start(find: Arc<Find>) -> io::Result<Self> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        let port = listener.local_addr()?.port();
        let secret = Arc::<str>::from(new_password()?);
        let stop = Arc::new(AtomicBool::new(false));
        let (known, over) = (Arc::clone(&secret), Arc::clone(&stop));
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
                let (inside, known, find, over) =
                    (Arc::clone(&inside), Arc::clone(&known), Arc::clone(&find), Arc::clone(&over));
                thread::spawn(move || {
                    // Whoever plays closes the connection at each jump, and that is not a problem.
                    let _ = match open(&stream, port, &known, find.as_ref()) {
                        Ok(part) => give(&stream, part, &over),
                        Err(answer) => write(&stream, &answer),
                    };
                    inside.fetch_sub(1, Ordering::SeqCst);
                });
            }
        });
        Ok(Self { port, secret, stop, thread: Some(thread) })
    }

    /// Where the addresses begin.
    pub fn address(&self) -> String {
        format!("http://127.0.0.1:{}/{}", self.port, self.secret)
    }
}

impl Drop for Films {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        // It is waiting for someone to come in, so someone does.
        let _ = TcpStream::connect_timeout(&SocketAddr::from((Ipv4Addr::LOCALHOST, self.port)), Duration::from_secs(1));
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// A stretch of a file on its way.
struct Part {
    file: File,
    kind: &'static str,
    from: u64,
    to: u64,
    size: u64,
    whole: bool,
}

fn open(stream: &TcpStream, port: u16, secret: &str, find: &Find) -> Result<Part, Answer> {
    let nothing = || Answer::bad(404, "not-found");
    let head = head_of(stream, &mut BufReader::new(Until { stream, end: Instant::now() + PATIENCE }))?;
    if !head.names_us(port)? {
        return Err(Answer::bad(403, "not-from-here"));
    }
    if head.method != "GET" {
        return Err(wrong());
    }
    let mut parts = head.target.trim_start_matches('/').split('/');
    let given = parts.next().unwrap_or_default();
    if verify_slices_are_equal(given.as_bytes(), secret.as_bytes()).is_err() {
        return Err(nothing());
    }
    let (path, kind) = find(&parts.collect::<Vec<_>>()).ok_or_else(nothing)?;
    let mut file = File::open(path).map_err(|_| nothing())?;
    let size = file.metadata().map_err(|_| nothing())?.len();
    let range = head.only("range")?;
    let (from, to) = stretch(range, size).ok_or_else(|| Answer::bad(416, "not-in-the-file"))?;
    file.seek(SeekFrom::Start(from)).map_err(|_| nothing())?;
    Ok(Part { file, kind, from, to, size, whole: range.is_none() })
}

/// The first and the last byte. None when what was asked is not in the file.
fn stretch(range: Option<&str>, size: u64) -> Option<(u64, u64)> {
    let last = size.checked_sub(1)?;
    let Some(range) = range else { return Some((0, last)) };
    let (from, to) = range.strip_prefix("bytes=")?.trim().split_once('-')?;
    let (from, to) = match (from.parse::<u64>(), to) {
        (Ok(from), "") => (from, last),
        (Ok(from), to) => (from, to.parse::<u64>().ok()?.min(last)),
        // Only the end: the last so many bytes.
        (Err(_), to) if from.is_empty() => (size.saturating_sub(to.parse::<u64>().ok()?.max(1)), last),
        _ => return None,
    };
    (from <= to).then_some((from, to))
}

fn give(stream: &TcpStream, part: Part, stop: &AtomicBool) -> io::Result<()> {
    let Part { file, kind, from, to, size, whole } = part;
    let status = if whole { "200 OK" } else { "206 Partial Content" };
    let mut head = format!("HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\n", to - from + 1);
    if !whole {
        head += &format!("Content-Range: bytes {from}-{to}/{size}\r\n");
    }
    head += "Accept-Ranges: bytes\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n\r\n";
    stream.set_write_timeout(Some(Duration::from_millis(500)))?;
    say(stream, head.as_bytes(), stop)?;
    let mut file = file.take(to - from + 1);
    let mut piece = vec![0; 256 << 10];
    loop {
        match file.read(&mut piece)? {
            0 => return stream.shutdown(std::net::Shutdown::Write),
            count => say(stream, &piece[..count], stop)?,
        }
    }
}

/// A film that is paused reads nothing for as long as the person wants, so only the end of the app, or of the connection, is an end.
fn say(mut stream: &TcpStream, mut bytes: &[u8], stop: &AtomicBool) -> io::Result<()> {
    while !bytes.is_empty() {
        match stream.write(bytes) {
            Ok(0) => return Err(io::ErrorKind::WriteZero.into()),
            Ok(count) => bytes = &bytes[count..],
            Err(error) if matches!(error.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut) => {
                if stop.load(Ordering::Relaxed) {
                    return Err(error);
                }
            }
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(error) => return Err(error),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two megabytes and a little, where each byte says its place.
    fn film() -> Vec<u8> {
        (0..2_100_000_u32).map(|at| (at % 251) as u8).collect()
    }

    fn server(dir: &std::path::Path) -> Films {
        let path = dir.join("film.mp4");
        std::fs::write(&path, film()).unwrap();
        Films::start(Arc::new(move |parts: &[&str]| (parts == ["film", "one"]).then(|| (path.clone(), "video/mp4"))))
            .unwrap()
    }

    fn ask(films: &Films, method: &str, path: &str, more: &str) -> (String, Vec<u8>) {
        let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, films.port)).unwrap();
        let text = format!("{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\n{more}\r\n", films.port);
        stream.write_all(text.as_bytes()).unwrap();
        let mut all = Vec::new();
        stream.read_to_end(&mut all).unwrap();
        let end = all.windows(4).position(|part| part == b"\r\n\r\n").unwrap();
        (String::from_utf8(all[..end].to_vec()).unwrap(), all[end + 4..].to_vec())
    }

    #[test]
    fn a_film_is_given_whole_and_in_stretches() {
        let dir = tempfile::tempdir().unwrap();
        let (films, film) = (server(dir.path()), film());
        let path = format!("/{}/film/one", films.secret);
        assert!(films.address().ends_with(&*films.secret) && films.address().starts_with("http://127.0.0.1:"));
        let (head, body) = ask(&films, "GET", &path, "");
        assert!(head.starts_with("HTTP/1.1 200 ") && head.contains("Content-Type: video/mp4") && body == film);
        for (range, from, to) in [
            ("bytes=0-1", 0, 1),
            ("bytes=2000000-", 2_000_000, 2_099_999),
            ("bytes=-10", 2_099_990, 2_099_999),
            ("bytes=5-99999999", 5, 2_099_999),
        ] {
            let (head, body) = ask(&films, "GET", &path, &format!("Range: {range}\r\n"));
            assert!(head.starts_with("HTTP/1.1 206 ") && body == film[from..=to], "{range}");
            assert!(head.contains(&format!("Content-Range: bytes {from}-{to}/2100000")), "{head}");
        }
    }

    #[test]
    fn nobody_else_gets_anything() {
        let dir = tempfile::tempdir().unwrap();
        let films = server(dir.path());
        let secret = Arc::clone(&films.secret);
        let good = format!("/{secret}/film/one");
        let other = new_password().unwrap();
        for (what, method, path, more, status) in [
            ("no secret", "GET", "/film/one".to_owned(), "", 404),
            ("another secret", "GET", format!("/{other}/film/one"), "", 404),
            ("a piece of the secret", "GET", format!("/{}/film/one", &secret[..20]), "", 404),
            ("another file", "GET", format!("/{secret}/film/two"), "", 404),
            ("a path", "GET", format!("/{secret}/film/../../etc/passwd"), "", 404),
            ("writing", "POST", good.clone(), "", 400),
            ("a stretch that is not there", "GET", good.clone(), "Range: bytes=9999999-\r\n", 416),
            ("a stretch that goes back", "GET", good.clone(), "Range: bytes=9-3\r\n", 416),
            ("two stretches", "GET", good.clone(), "Range: bytes=0-1,3-4\r\n", 416),
            ("two hosts", "GET", good.clone(), "Host: example.com\r\n", 400),
        ] {
            let (head, body) = ask(&films, method, &path, more);
            assert!(head.starts_with(&format!("HTTP/1.1 {status} ")) && body.len() < 100, "{what}: {head}");
        }
        // Another name that leads here is how a page of the internet would try.
        let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, films.port)).unwrap();
        stream.write_all(format!("GET {good} HTTP/1.1\r\nHost: evil.example.com\r\n\r\n").as_bytes()).unwrap();
        let mut all = String::new();
        stream.read_to_string(&mut all).unwrap();
        assert!(all.starts_with("HTTP/1.1 403 "), "{all}");
    }

    #[test]
    fn one_that_is_paused_waits_and_one_that_leaves_is_forgotten() {
        let dir = tempfile::tempdir().unwrap();
        let (films, film) = (server(dir.path()), film());
        let text = format!("GET /{}/film/one HTTP/1.1\r\nHost: 127.0.0.1:{}\r\n\r\n", films.secret, films.port);
        // Many that ask and leave do not take the places of the next ones.
        for _ in 0..3 * MOST_AT_ONCE {
            let mut gone = TcpStream::connect((Ipv4Addr::LOCALHOST, films.port)).unwrap();
            gone.write_all(text.as_bytes()).unwrap();
            let _ = gone.read(&mut [0; 10]);
            drop(gone);
            thread::sleep(Duration::from_millis(5));
        }
        let mut slow = TcpStream::connect((Ipv4Addr::LOCALHOST, films.port)).unwrap();
        slow.write_all(text.as_bytes()).unwrap();
        thread::sleep(Duration::from_millis(1_500));
        let mut all = Vec::new();
        slow.read_to_end(&mut all).unwrap();
        assert!(all.ends_with(&film[film.len() - 1_000..]) && all.len() > film.len());
        // The app leaves with a film that is paused in the middle, and does not wait for it.
        let mut held = TcpStream::connect((Ipv4Addr::LOCALHOST, films.port)).unwrap();
        held.write_all(text.as_bytes()).unwrap();
        let start = Instant::now();
        drop(films);
        assert!(start.elapsed() < Duration::from_secs(2));
    }
}
