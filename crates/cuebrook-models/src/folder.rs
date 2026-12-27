use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::{Model, ModelError, Network, Part, Result, catalogue};

/// Asked in pieces, so a connection that sleeps is noticed and little is asked twice.
const PIECE: u64 = 64 << 20;
/// What is left free on the disk, for the system and for the work that follows.
const MARGIN: u64 = 500_000_000;
const TRIES: u32 = 6;
/// The first four bytes of a model of whisper.cpp.
const MARK: [u8; 4] = 0x6767_6d6c_u32.to_le_bytes();
/// The one of the models of language, from llama.cpp.
const GGUF: [u8; 4] = *b"GGUF";

/// Where the models are.
#[derive(Debug, Clone)]
pub struct Folder {
    dir: PathBuf,
    /// The first wait after a fault. It doubles at each one.
    patience: Duration,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case", tag = "state")]
pub enum State {
    Absent,
    /// A download that stopped, and how much is here.
    Partial {
        bytes: u64,
    },
    Installed,
    /// The file has another size: it was changed, or cut.
    Changed,
}

/// A file the user brought.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Installed {
    pub file: String,
    pub size: u64,
}

impl Folder {
    pub fn new(dir: &Path) -> Self {
        Self { dir: dir.to_owned(), patience: Duration::from_secs(1) }
    }

    pub fn path(&self, model: &Model) -> PathBuf {
        self.dir.join(&model.file)
    }

    /// Where each file of a model is, in the order of the catalogue.
    pub fn paths(&self, model: &Model) -> Vec<PathBuf> {
        model.files().iter().map(|part| self.dir.join(&part.file)).collect()
    }

    fn partial(&self, part: &Part) -> PathBuf {
        self.dir.join(format!("{}.part", part.file))
    }

    pub fn state(&self, model: &Model) -> State {
        let size = |path: PathBuf| fs::metadata(path).ok().filter(fs::Metadata::is_file).map(|details| details.len());
        let (mut bytes, mut whole, mut found) = (0, true, false);
        for part in model.files() {
            match (size(self.dir.join(&part.file)), size(self.partial(&part))) {
                (Some(size), _) if size == part.size => bytes += size,
                (Some(_), _) => return State::Changed,
                (None, Some(size)) => {
                    bytes += size.min(part.size);
                    whole = false;
                }
                (None, None) => {
                    whole = false;
                    continue;
                }
            }
            found = true;
        }
        match (whole, found) {
            (true, _) => State::Installed,
            (false, true) => State::Partial { bytes },
            (false, false) => State::Absent,
        }
    }

    /// The models in the folder that are not of the catalogue.
    pub fn others(&self) -> Vec<Installed> {
        let known = |name: &str| catalogue().iter().flat_map(Model::files).any(|part| part.file == name);
        let mut found: Vec<_> = fs::read_dir(&self.dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|entry| {
                let file = entry.file_name().into_string().ok()?;
                let extension = mark(&entry.path())?;
                let ours = file.ends_with(extension) && !known(&file);
                ours.then(|| Installed { size: entry.metadata().map_or(0, |details| details.len()), file })
            })
            .collect();
        found.sort_by(|a, b| a.file.cmp(&b.file));
        found
    }

    /// Brings a model, or the rest of it. Cancelling keeps what arrived. The file only gets its name after its checksum is right.
    pub fn download(
        &self,
        model: &Model,
        network: &Network,
        cancel: &AtomicBool,
        mut progress: impl FnMut(u64),
    ) -> Result<()> {
        fs::create_dir_all(&self.dir)?;
        let mut before = 0;
        for part in model.files() {
            let here = self.dir.join(&part.file);
            if !fs::metadata(&here).is_ok_and(|details| details.len() == part.size) {
                self.bring_file(&part, network, cancel, |bytes| progress(before + bytes))?;
            }
            before += part.size;
        }
        Ok(())
    }

    fn bring_file(
        &self,
        model: &Part,
        network: &Network,
        cancel: &AtomicBool,
        mut progress: impl FnMut(u64),
    ) -> Result<()> {
        let path = self.partial(model);
        let mut file = File::options().create(true).truncate(false).read(true).write(true).open(&path)?;
        let mut done = file.metadata()?.len();
        if done > model.size {
            file.set_len(0)?;
            done = 0;
        }
        self.check_space(model.size - done)?;
        let mut faults = 0;
        while done < model.size {
            let before = done;
            let answer = self.bring(model, network, cancel, &mut file, &mut done, &mut progress);
            // Any progress starts the count again: a bad connection is slow, and not a reason to give up.
            faults = if done > before { 0 } else { faults + 1 };
            match answer {
                Ok(()) | Err(ModelError::Network) if faults < TRIES => {}
                Ok(()) => return Err(ModelError::Network),
                Err(error) => return Err(error),
            }
            if faults > 0 || answer.is_err() {
                wait(self.patience * 2_u32.pow(faults.min(5)), cancel)?;
            }
        }
        file.sync_all()?;
        if checksum(&mut file, cancel)? != model.sha256 {
            drop(file);
            fs::remove_file(&path)?;
            return Err(ModelError::Corrupted);
        }
        drop(file);
        fs::rename(path, self.dir.join(&model.file))?;
        Ok(())
    }

    fn bring(
        &self,
        model: &Part,
        network: &Network,
        cancel: &AtomicBool,
        file: &mut File,
        done: &mut u64,
        progress: &mut impl FnMut(u64),
    ) -> Result<()> {
        let to = (*done + PIECE).min(model.size) - 1;
        let mut piece = network.piece(&model.url, *done, to)?;
        if piece.from_start {
            file.set_len(0)?;
            *done = 0;
        }
        file.seek(SeekFrom::Start(*done))?;
        let mut buffer = vec![0; 128 * 1024];
        loop {
            if cancel.load(Ordering::Relaxed) {
                file.sync_all()?;
                return Err(ModelError::Cancelled);
            }
            let size = match piece.body.read(&mut buffer) {
                Ok(0) => return Ok(()),
                Ok(size) => size,
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                Err(_) => return Err(ModelError::Network),
            };
            // More than was promised is not our file. What passes is left out, and the checksum says the rest.
            let size = size.min(usize::try_from(model.size - *done).unwrap_or(usize::MAX));
            if size == 0 {
                return Ok(());
            }
            if let Err(error) = file.write_all(&buffer[..size]) {
                if error.kind() == io::ErrorKind::StorageFull {
                    return Err(self.check_space(model.size - *done).err().unwrap_or(error.into()));
                }
                return Err(error.into());
            }
            *done += size as u64;
            progress(*done);
        }
    }

    fn check_space(&self, needed: u64) -> Result<()> {
        let free = fs4::available_space(&self.dir)?;
        if needed > 0 && free < needed + MARGIN { Err(ModelError::DiskFull { needed, free }) } else { Ok(()) }
    }

    pub fn free_space(&self) -> Result<u64> {
        fs::create_dir_all(&self.dir)?;
        Ok(fs4::available_space(&self.dir)?)
    }

    /// Reads the whole file and compares it with what was published.
    pub fn verify(&self, model: &Model, cancel: &AtomicBool) -> Result<bool> {
        for part in model.files() {
            if checksum(&mut File::open(self.dir.join(&part.file))?, cancel)? != part.sha256 {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// Removes a model and what is left of a download of it.
    pub fn remove(&self, model: &Model) -> Result<()> {
        let mut found = false;
        for path in model.files().iter().flat_map(|part| [self.dir.join(&part.file), self.partial(part)]) {
            match fs::remove_file(path) {
                Ok(()) => found = true,
                Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                Err(error) => return Err(error.into()),
            }
        }
        if found { Ok(()) } else { Err(ModelError::NotFound) }
    }

    /// Whether every file of a model is in another folder, by its name and its size.
    pub fn is_in(&self, model: &Model, other: &Path) -> bool {
        model.files().iter().all(|part| {
            fs::metadata(other.join(&part.file)).is_ok_and(|file| file.is_file() && file.len() == part.size)
        })
    }

    /// Copies a model of the catalogue from another folder, such as the one of the full installation. As with a download, a file only gets its
    /// name after its checksum is right.
    pub fn copy_from(
        &self,
        model: &Model,
        other: &Path,
        cancel: &AtomicBool,
        mut progress: impl FnMut(u64),
    ) -> Result<()> {
        fs::create_dir_all(&self.dir)?;
        let mut done = 0;
        let mut buffer = vec![0; 1 << 20];
        for part in model.files() {
            let here = self.dir.join(&part.file);
            if fs::metadata(&here).is_ok_and(|file| file.len() == part.size) {
                done += part.size;
                continue;
            }
            self.check_space(part.size)?;
            let (mut from, fresh) = (File::open(other.join(&part.file))?, self.partial(&part));
            let mut to = File::options().create(true).truncate(true).read(true).write(true).open(&fresh)?;
            loop {
                if cancel.load(Ordering::Relaxed) {
                    return Err(ModelError::Cancelled);
                }
                let size = from.read(&mut buffer)?;
                if size == 0 {
                    break;
                }
                to.write_all(&buffer[..size])?;
                done += size as u64;
                progress(done);
            }
            to.sync_all()?;
            // What is read back is what the disk has.
            let right = checksum(&mut to, cancel)? == part.sha256;
            drop(to);
            if !right {
                fs::remove_file(&fresh)?;
                return Err(ModelError::Corrupted);
            }
            fs::rename(fresh, here)?;
        }
        Ok(())
    }

    /// Copies a file of the user to the folder. The one it came from stays.
    pub fn import(&self, source: &Path) -> Result<Installed> {
        let extension = mark(source).ok_or(ModelError::NotAModel)?;
        let stem = source.file_stem().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
        fs::create_dir_all(&self.dir)?;
        let size = fs::metadata(source)?.len();
        self.check_space(size)?;
        // A name that is taken gets a number, so nothing is ever written over.
        let file = std::iter::once(format!("{stem}{extension}"))
            .chain((2..).map(|number| format!("{stem} {number}{extension}")))
            .find(|name| {
                !self.dir.join(name).exists()
                    && !catalogue().iter().flat_map(Model::files).any(|part| part.file == *name)
            })
            .expect("the numbers do not end");
        let fresh = self.dir.join(format!("{file}.new"));
        let copied = fs::copy(source, &fresh).and_then(|_| fs::rename(&fresh, self.dir.join(&file)));
        if let Err(error) = copied {
            let _ = fs::remove_file(fresh);
            return Err(error.into());
        }
        Ok(Installed { file, size })
    }
}

/// The extension of a model, by what it starts with. Its name says nothing.
fn mark(path: &Path) -> Option<&'static str> {
    let mut mark = [0; 4];
    File::open(path).and_then(|mut file| file.read_exact(&mut mark)).ok()?;
    match mark {
        MARK => Some(".bin"),
        GGUF => Some(".gguf"),
        _ => None,
    }
}

/// How a model of language that the user brought marks who speaks: what its own file says at the start, where its description is.
pub fn family_of(path: &Path) -> &'static str {
    let mut start = Vec::new();
    let read = File::open(path).and_then(|file| file.take(32 << 20).read_to_end(&mut start));
    let says = |text: &str| start.windows(text.len()).any(|part| part == text.as_bytes());
    match read {
        Ok(_) if says("hy_User") => "hy",
        Ok(_) if says("<|turn>") => "gemma",
        Ok(_) if says("t5.block_count") => "madlad",
        _ => "chatml",
    }
}

fn checksum(file: &mut File, cancel: &AtomicBool) -> Result<String> {
    file.seek(SeekFrom::Start(0))?;
    let mut hash = Sha256::new();
    let mut buffer = vec![0; 1 << 20];
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err(ModelError::Cancelled);
        }
        match file.read(&mut buffer)? {
            0 => return Ok(hash.finalize().iter().map(|byte| format!("{byte:02x}")).collect()),
            size => hash.update(&buffer[..size]),
        }
    }
}

fn wait(time: Duration, cancel: &AtomicBool) -> Result<()> {
    let end = Instant::now() + time;
    while Instant::now() < end {
        if cancel.load(Ordering::Relaxed) {
            return Err(ModelError::Cancelled);
        }
        thread::sleep(Duration::from_millis(20).min(time));
    }
    Ok(())
}

/// What is free in the disk of a folder. None when the system does not say.
pub fn free_space(folder: &std::path::Path) -> Option<u64> {
    fs4::available_space(folder).ok()
}

#[cfg(test)]
mod tests {
    use std::io::{BufRead, BufReader};
    use std::net::TcpListener;
    use std::sync::{Arc, Mutex};

    use super::*;

    /// A server with one file. It sends at most `most` bytes for each request and then hangs up, as a bad connection does.
    struct Server {
        url: String,
        asked: Arc<Mutex<Vec<String>>>,
    }

    fn serve(body: Vec<u8>, most: usize, ranges: bool) -> Server {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/model.bin", listener.local_addr().unwrap());
        let asked = Arc::new(Mutex::new(Vec::new()));
        let log = Arc::clone(&asked);
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let mut range = String::new();
                for line in BufReader::new(&stream).lines().map_while(std::result::Result::ok) {
                    if line.is_empty() {
                        break;
                    }
                    if let Some(value) = line.to_lowercase().strip_prefix("range: bytes=") {
                        range = value.to_owned();
                    }
                }
                log.lock().unwrap().push(range.clone());
                let mut limits = range.split('-').map(|value| value.parse::<usize>().unwrap());
                let (from, to) = (limits.next().unwrap(), limits.next().unwrap());
                let (head, part) = if ranges {
                    (
                        format!("206 Partial Content\r\nContent-Range: bytes {from}-{to}/{}", body.len()),
                        &body[from..=to],
                    )
                } else {
                    ("200 OK".to_owned(), &body[..])
                };
                let mut stream = &stream;
                let _ =
                    write!(stream, "HTTP/1.1 {head}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", part.len());
                let _ = stream.write_all(&part[..part.len().min(most)]);
            }
        });
        Server { url, asked }
    }

    fn body() -> Vec<u8> {
        MARK.into_iter().chain((0..700_000_u32).map(|n| (n * 31 % 251) as u8)).collect()
    }

    fn model(url: &str, body: &[u8]) -> Model {
        let sha256 = Sha256::digest(body).iter().map(|byte| format!("{byte:02x}")).collect();
        Model { file: "model.bin".into(), url: url.into(), size: body.len() as u64, sha256, ..catalogue()[0].clone() }
    }

    fn folder() -> (tempfile::TempDir, Folder) {
        let dir = tempfile::tempdir().unwrap();
        let folder = Folder { dir: dir.path().join("models"), patience: Duration::from_millis(1) };
        (dir, folder)
    }

    static GO: AtomicBool = AtomicBool::new(false);

    #[test]
    fn a_connection_that_falls_again_and_again_still_brings_the_file() {
        let (_dir, folder) = folder();
        let server = serve(body(), 90_000, true);
        let model = model(&server.url, &body());
        let mut seen = Vec::new();
        folder.download(&model, &Network::default(), &GO, |bytes| seen.push(bytes)).unwrap();
        assert_eq!(fs::read(folder.path(&model)).unwrap(), body());
        assert!(seen.is_sorted() && seen.last() == Some(&model.size));
        assert_eq!(folder.state(&model), State::Installed);
        assert!(folder.verify(&model, &GO).unwrap());
        let asked = server.asked.lock().unwrap().clone();
        assert!(asked.len() >= 8 && asked[1].starts_with("90000-"), "it goes on and does not start again: {asked:?}");
    }

    #[test]
    fn stopping_keeps_what_arrived_and_the_next_time_goes_on() {
        let (_dir, folder) = folder();
        let server = serve(body(), usize::MAX, true);
        let model = model(&server.url, &body());
        let stop = AtomicBool::new(false);
        let stopped = folder.download(&model, &Network::default(), &stop, |_| stop.store(true, Ordering::Relaxed));
        assert!(matches!(stopped, Err(ModelError::Cancelled)));
        let State::Partial { bytes } = folder.state(&model) else { panic!("{:?}", folder.state(&model)) };
        assert!(bytes > 0 && bytes < model.size);
        folder.download(&model, &Network::default(), &GO, |_| {}).unwrap();
        assert!(server.asked.lock().unwrap()[1].starts_with(&format!("{bytes}-")));
        folder.remove(&model).unwrap();
        assert_eq!(folder.state(&model), State::Absent);
        assert!(matches!(folder.remove(&model), Err(ModelError::NotFound)));
    }

    #[test]
    fn a_model_of_two_files_is_here_only_when_both_are() {
        let (_dir, folder) = folder();
        let server = serve(body(), usize::MAX, true);
        let mut model = model(&server.url, &body());
        let part = |file: &str| Part { file: file.into(), ..model.files()[0].clone() };
        model.parts = vec![part(&model.file), part("second.bin")];
        model.size *= 2;
        // The first one is here and the second one stops.
        let (stop, half) = (AtomicBool::new(false), model.size / 2);
        let stopped = folder.download(&model, &Network::default(), &stop, |bytes| {
            stop.store(bytes > half, Ordering::Relaxed);
        });
        assert!(matches!(stopped, Err(ModelError::Cancelled)));
        assert!(matches!(folder.state(&model), State::Partial { bytes } if bytes > half && bytes < model.size));
        let mut seen = Vec::new();
        folder.download(&model, &Network::default(), &GO, |bytes| seen.push(bytes)).unwrap();
        assert!(seen.is_sorted() && seen[0] > half && seen.last() == Some(&model.size));
        assert_eq!(folder.state(&model), State::Installed);
        assert!(folder.verify(&model, &GO).unwrap());
        fs::write(&folder.paths(&model)[1], b"short").unwrap();
        assert_eq!(folder.state(&model), State::Changed);
        folder.remove(&model).unwrap();
        assert_eq!((folder.state(&model), folder.others().len()), (State::Absent, 0));
    }

    #[test]
    fn a_server_that_cannot_go_on_starts_again() {
        let (_dir, folder) = folder();
        let server = serve(body(), usize::MAX, false);
        let model = model(&server.url, &body());
        fs::create_dir_all(&folder.dir).unwrap();
        fs::write(folder.partial(&model.files()[0]), &body()[..1_000]).unwrap();
        folder.download(&model, &Network::default(), &GO, |_| {}).unwrap();
        assert_eq!(fs::read(folder.path(&model)).unwrap(), body());
    }

    #[test]
    fn a_file_that_is_not_the_published_one_never_gets_its_name() {
        let (_dir, folder) = folder();
        let mut other = body();
        other[5_000] ^= 1;
        let server = serve(other, usize::MAX, true);
        let model = model(&server.url, &body());
        let answer = folder.download(&model, &Network::default(), &GO, |_| {});
        assert!(matches!(answer, Err(ModelError::Corrupted)));
        assert_eq!(folder.state(&model), State::Absent);
    }

    #[test]
    fn offline_and_no_space_open_no_connection() {
        let (_dir, folder) = folder();
        let server = serve(body(), usize::MAX, true);
        let mut model = model(&server.url, &body());
        let network = Network::default();
        network.set_offline(true);
        let away = self::model("https://models.example.com/x", &body());
        assert!(matches!(folder.download(&away, &network, &GO, |_| {}), Err(ModelError::Offline)));
        network.set_offline(false);
        model.size = u64::MAX / 4;
        assert!(matches!(folder.download(&model, &network, &GO, |_| {}), Err(ModelError::DiskFull { .. })));
        assert!(server.asked.lock().unwrap().is_empty());
        assert!(matches!(
            folder.download(&self::model("http://127.0.0.1:1/x", &body()), &network, &GO, |_| {}),
            Err(ModelError::Network)
        ));
    }

    #[test]
    fn a_model_comes_from_another_folder_only_when_it_is_the_published_one() {
        let (dir, folder) = folder();
        let (model, other) = (model("", &body()), dir.path().join("full"));
        fs::create_dir_all(&other).unwrap();
        assert!(!folder.is_in(&model, &other));
        let go = AtomicBool::new(false);
        let mut bad = body();
        bad[7] ^= 1;
        fs::write(other.join(&model.file), &bad).unwrap();
        assert!(folder.is_in(&model, &other));
        assert!(matches!(folder.copy_from(&model, &other, &go, |_| {}), Err(ModelError::Corrupted)));
        assert_eq!(folder.state(&model), State::Absent, "nothing of it stays");
        fs::write(other.join(&model.file), body()).unwrap();
        folder.copy_from(&model, &other, &go, |_| {}).unwrap();
        assert_eq!(folder.state(&model), State::Installed);
        assert!(other.join(&model.file).is_file(), "the one it came from stays");
    }

    #[test]
    fn a_file_of_the_user_is_copied_and_never_written_over() {
        let (dir, folder) = folder();
        let own = dir.path().join("rádio AM.bin");
        fs::write(&own, body()).unwrap();
        assert_eq!(folder.import(&own).unwrap().file, "rádio AM.bin");
        assert_eq!(folder.import(&own).unwrap().file, "rádio AM 2.bin");
        assert_eq!(folder.others().len(), 2);
        assert!(own.exists());
        let letter = dir.path().join("letter.bin");
        fs::write(&letter, "not a model").unwrap();
        assert!(matches!(folder.import(&letter), Err(ModelError::NotAModel)));
        let famous = dir.path().join(&catalogue()[0].file);
        fs::write(&famous, body()).unwrap();
        assert_ne!(
            folder.import(&famous).unwrap().file,
            catalogue()[0].file,
            "it does not take the name of a known one"
        );
    }
}
