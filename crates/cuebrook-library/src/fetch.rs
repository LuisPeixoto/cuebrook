//! A file from the internet that is only used when it is the one that was promised.

use std::fs::{self, File};
use std::io::{ErrorKind, Read as _, Write as _};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

use cuebrook_network::{Call, Network, NetworkError, Purpose};
use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};

use crate::{Problem, Result};

const PIECE: u64 = 16 << 20;
const TRIES: u32 = 5;
/// A list is a text that a person could read.
const LARGEST_LIST: usize = 1 << 20;

/// What is promised of a file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Promise {
    pub url: String,
    pub size: u64,
    pub sha256: String,
}

impl From<NetworkError> for Problem {
    fn from(error: NetworkError) -> Self {
        match error {
            NetworkError::Offline => Self::Offline,
            NetworkError::NoAnswer => Self::Network,
            NetworkError::Refused(code) => Self::Unexpected(format!("download: status {code}")),
        }
    }
}

/// A small text, such as a list.
pub(crate) fn text(network: &Network, url: &str, purpose: Purpose) -> Result<String> {
    let mut url = url.to_owned();
    // The files of a release are in another address, that the first one says. Nothing is sent, so nothing goes to someone else.
    for _ in 0..3 {
        let answer = network.call(&Call { method: "GET", url: &url, headers: &[], body: &[], purpose })?;
        match (answer.status, answer.location) {
            (200, _) if answer.text.len() <= LARGEST_LIST => return Ok(answer.text),
            (301 | 302 | 303 | 307 | 308, Some(next)) => url = next,
            (404, _) => return Err(Problem::NotFound),
            (code, _) => return Err(Problem::Unexpected(format!("download: status {code}"))),
        }
    }
    Err(Problem::Network)
}

/// Brings a file to a place. It only has its name after its size and its checksum are right.
pub(crate) fn file(
    network: &Network,
    promise: &Promise,
    purpose: Purpose,
    to: &Path,
    cancel: &AtomicBool,
    told: &mut dyn FnMut(u64),
) -> Result<()> {
    if let Some(folder) = to.parent() {
        fs::create_dir_all(folder)?;
    }
    let part = to.with_file_name(format!("{}.part", to.file_name().unwrap_or_default().to_string_lossy()));
    let answer = bring(network, promise, purpose, &part, cancel, told);
    if answer.is_err() {
        let _ = fs::remove_file(&part);
        return answer;
    }
    Ok(fs::rename(part, to)?)
}

fn bring(
    network: &Network,
    promise: &Promise,
    purpose: Purpose,
    part: &Path,
    cancel: &AtomicBool,
    told: &mut dyn FnMut(u64),
) -> Result<()> {
    let mut out = File::create(part)?;
    let mut hash = Sha256::new();
    let (mut done, mut faults) = (0, 0);
    let mut buffer = vec![0; 128 << 10];
    while done < promise.size {
        let before = done;
        let to = (done + PIECE).min(promise.size) - 1;
        let answer = network.piece_for(&promise.url, done, to, purpose);
        match answer {
            // One that begins again after a part has arrived would mix two files.
            Ok(piece) if !piece.from_start || done == 0 => {
                let mut body = piece.body;
                loop {
                    if cancel.load(Ordering::Relaxed) {
                        return Err(Problem::Cancelled);
                    }
                    let size = match body.read(&mut buffer) {
                        Ok(0) => break,
                        Ok(size) => size,
                        Err(error) if error.kind() == ErrorKind::Interrupted => continue,
                        Err(_) => break,
                    };
                    if done + size as u64 > promise.size {
                        return Err(Problem::FileChanged);
                    }
                    out.write_all(&buffer[..size])?;
                    hash.update(&buffer[..size]);
                    done += size as u64;
                    told(done);
                }
            }
            Ok(_) | Err(NetworkError::NoAnswer) => {}
            Err(error) => return Err(error.into()),
        }
        faults = if done > before { 0 } else { faults + 1 };
        if faults >= TRIES {
            return Err(Problem::Network);
        }
        if faults > 0 {
            thread::sleep(Duration::from_millis(200 << faults));
        }
    }
    out.sync_all()?;
    let sum: String = hash.finalize().iter().map(|byte| format!("{byte:02x}")).collect();
    if sum == promise.sha256.to_lowercase() { Ok(()) } else { Err(Problem::FileChanged) }
}

/// The checksum of a file that is here.
#[cfg(test)]
pub(crate) fn checksum(path: &Path) -> Result<String> {
    let mut file = File::open(path)?;
    let mut hash = Sha256::new();
    std::io::copy(&mut file, &mut hash)?;
    Ok(hash.finalize().iter().map(|byte| format!("{byte:02x}")).collect())
}

#[cfg(test)]
pub(crate) mod tests {
    use std::collections::BTreeMap;
    use std::io::{BufRead as _, BufReader};
    use std::net::TcpListener;
    use std::sync::Arc;

    use super::*;

    /// A server of files, that knows how to give a part of one. Says its address.
    pub fn serve(files: BTreeMap<String, Vec<u8>>) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let files = Arc::new(files);
        let here = address.clone();
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let (files, here) = (Arc::clone(&files), here.clone());
                thread::spawn(move || {
                    let mut lines = BufReader::new(&stream).lines().map_while(std::io::Result::ok);
                    let path = lines.next().unwrap_or_default().split(' ').nth(1).unwrap_or_default().to_owned();
                    let range = lines.take_while(|line| !line.is_empty()).find_map(|line| {
                        let line = line.to_lowercase();
                        let (from, to) = line.strip_prefix("range: bytes=")?.split_once('-')?;
                        Some((from.parse::<usize>().ok()?, to.parse::<usize>().ok()?))
                    });
                    let mut out = &stream;
                    if let Some(next) = path.strip_prefix("/moved/") {
                        let _ = write!(
                            out,
                            "HTTP/1.1 302 Found\r\nLocation: {here}/{next}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                        );
                        return;
                    }
                    let Some(file) = files.get(&path) else {
                        let _ = out.write_all(b"HTTP/1.1 404 No\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
                        return;
                    };
                    let (status, part, more) = match range {
                        Some((from, to)) if from < file.len() => {
                            let to = to.min(file.len() - 1);
                            let more = format!("Content-Range: bytes {from}-{to}/{}\r\n", file.len());
                            ("206 Part", &file[from..=to], more)
                        }
                        _ => ("200 OK", &file[..], String::new()),
                    };
                    let _ = write!(
                        out,
                        "HTTP/1.1 {status}\r\n{more}Content-Length: {}\r\nConnection: close\r\n\r\n",
                        part.len()
                    );
                    let _ = out.write_all(part);
                });
            }
        });
        address
    }

    pub fn promise(address: &str, path: &str, bytes: &[u8]) -> Promise {
        let sha256 = Sha256::digest(bytes).iter().map(|byte| format!("{byte:02x}")).collect();
        Promise { url: format!("{address}{path}"), size: bytes.len() as u64, sha256 }
    }

    #[test]
    fn only_the_promised_file_gets_its_name() {
        let bytes: Vec<u8> = (0..20_000_000_u32).map(|at| at.to_le_bytes()[1]).collect();
        let address = serve([("/a".to_owned(), bytes.clone()), ("/list".to_owned(), b"hello".to_vec())].into());
        let (network, dir) = (Network::default(), tempfile::tempdir().unwrap());
        let to = dir.path().join("new/a.bin");
        let good = promise(&address, "/a", &bytes);
        let bring =
            |promise: &Promise| file(&network, promise, Purpose::Update, &to, &AtomicBool::new(false), &mut |_| {});
        for bad in
            [Promise { sha256: "00".repeat(32), ..good.clone() }, Promise { size: good.size - 1, ..good.clone() }]
        {
            assert_eq!(bring(&bad), Err(Problem::FileChanged));
            assert_eq!(fs::read_dir(to.parent().unwrap()).unwrap().count(), 0, "nothing stays");
        }
        bring(&good).unwrap();
        assert!(fs::read(&to).unwrap() == bytes && checksum(&to).unwrap() == good.sha256);
        assert_eq!(
            bring(&Promise { url: format!("{address}/none"), ..good.clone() }).unwrap_err().code().to_string(),
            "download: status 404"
        );
        let cancelled = file(&network, &good, Purpose::Update, &to, &AtomicBool::new(true), &mut |_| {});
        assert_eq!(cancelled, Err(Problem::Cancelled));

        assert_eq!(text(&network, &format!("{address}/list"), Purpose::Update).unwrap(), "hello");
        assert_eq!(text(&network, &format!("{address}/moved/list"), Purpose::Update).unwrap(), "hello");
        assert_eq!(text(&network, &format!("{address}/none"), Purpose::Update), Err(Problem::NotFound));
        assert_eq!(
            bring(&Promise { url: "http://example.com/a".into(), ..good }).unwrap_err().code().to_string(),
            "download: status 400"
        );
    }
}
