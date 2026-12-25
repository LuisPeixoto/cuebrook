//! Runs the two programs of FFmpeg that ship beside the app (docs/adr/0004-ffmpeg.md).

use std::ffi::{OsStr, OsString};
use std::fmt;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{RecvTimeoutError, channel, sync_channel};
use std::thread;
use std::time::{Duration, Instant};

pub type Result<T> = std::result::Result<T, MediaError>;

#[derive(Debug)]
pub enum MediaError {
    /// The programs are not beside the app: the installation is incomplete.
    ToolsMissing,
    Cancelled,
    TimedOut,
    /// More output than any real file gives.
    TooMuchOutput,
    DiskFull,
    /// FFmpeg gave up. The text is for the log; it can have the path of the file, so it is never written there as it is.
    Failed(String),
    Io(io::Error),
}

impl fmt::Display for MediaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ToolsMissing => f.write_str("the media programs are missing"),
            Self::Cancelled => f.write_str("cancelled"),
            Self::TimedOut => f.write_str("it took too long"),
            Self::TooMuchOutput => f.write_str("it answered too much"),
            Self::DiskFull => f.write_str("the disk is full"),
            Self::Failed(why) => write!(f, "the file could not be read: {why}"),
            Self::Io(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for MediaError {}

impl From<io::Error> for MediaError {
    fn from(error: io::Error) -> Self {
        match error.kind() {
            io::ErrorKind::StorageFull => Self::DiskFull,
            _ => Self::Io(error),
        }
    }
}

/// How far a run can go before it is stopped.
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub time: Duration,
    pub output: u64,
}

const CHUNK: usize = 64 * 1024;
/// What is kept of the messages of FFmpeg: the end, where the reason is.
const MESSAGES: usize = 4 * 1024;

#[derive(Debug, Clone)]
pub struct Tools {
    pub(crate) ffmpeg: PathBuf,
    pub(crate) ffprobe: PathBuf,
}

impl Tools {
    /// The programs beside the running app, where the installers put them.
    pub fn beside_the_app() -> Result<Self> {
        let app = std::env::current_exe()?;
        Self::inside(app.parent().ok_or(MediaError::ToolsMissing)?, "")
    }

    /// The programs in a folder, with what comes after their names. The build leaves them with the target there.
    pub fn inside(dir: &Path, after: &str) -> Result<Self> {
        let find = |name: &str| {
            let path = dir.join(format!("{name}{after}{}", std::env::consts::EXE_SUFFIX));
            if path.is_file() { Ok(path) } else { Err(MediaError::ToolsMissing) }
        };
        Ok(Self { ffmpeg: find("cuebrook-ffmpeg")?, ffprobe: find("cuebrook-ffprobe")? })
    }

    /// Runs a program and hands over its output piece by piece, so a long file never sits whole in memory.
    pub(crate) fn stream(
        program: &Path,
        arguments: &[OsString],
        limits: Limits,
        cancel: &AtomicBool,
        mut take: impl FnMut(&[u8]),
    ) -> Result<()> {
        let mut command = Command::new(program);
        command.args(arguments).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
        #[cfg(windows)]
        {
            // Without this a black window would blink at every file.
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            command.creation_flags(CREATE_NO_WINDOW);
        }
        let mut child = Running(command.spawn()?);
        let mut output = child.0.stdout.take().expect("it was asked for");
        let messages = child.0.stderr.take().expect("it was asked for");
        let messages = thread::spawn(move || tail(messages));

        // Two pieces wait at most: when the app is slower than FFmpeg, FFmpeg waits.
        let (send, receive) = sync_channel::<io::Result<Vec<u8>>>(2);
        // The same pieces go round and round, instead of a new one for each reading of a file that can have hours.
        let (give_back, returned) = channel::<Vec<u8>>();
        thread::spawn(move || {
            loop {
                let mut piece = returned.try_recv().unwrap_or_default();
                piece.resize(CHUNK, 0);
                let answer = match output.read(&mut piece) {
                    Ok(0) => break,
                    Ok(size) => {
                        piece.truncate(size);
                        Ok(piece)
                    }
                    Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                    Err(error) => Err(error),
                };
                let last = answer.is_err();
                if send.send(answer).is_err() || last {
                    break;
                }
            }
        });

        let deadline = Instant::now() + limits.time;
        let mut total = 0;
        // Leaving this function on any path stops the program: see `Running`.
        loop {
            if cancel.load(Ordering::Relaxed) {
                return Err(MediaError::Cancelled);
            }
            if Instant::now() > deadline {
                return Err(MediaError::TimedOut);
            }
            match receive.recv_timeout(Duration::from_millis(50)) {
                Ok(piece) => {
                    let piece = piece?;
                    total += piece.len() as u64;
                    if total > limits.output {
                        return Err(MediaError::TooMuchOutput);
                    }
                    take(&piece);
                    let _ = give_back.send(piece);
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }
        // The output closed, so the program is leaving; the limits still hold until it does.
        let status = loop {
            if let Some(status) = child.0.try_wait()? {
                break status;
            }
            if Instant::now() > deadline {
                return Err(MediaError::TimedOut);
            }
            thread::sleep(Duration::from_millis(5));
        };
        if status.success() {
            return Ok(());
        }
        let messages = messages.join().unwrap_or_default();
        // FFmpeg only says this in words, and on every system with the same ones.
        Err(if messages.contains("No space left on device") {
            MediaError::DiskFull
        } else {
            MediaError::Failed(messages)
        })
    }

    pub(crate) fn read(program: &Path, arguments: &[OsString], limits: Limits, cancel: &AtomicBool) -> Result<Vec<u8>> {
        let mut all = Vec::new();
        Self::stream(program, arguments, limits, cancel, |piece| all.extend_from_slice(piece))?;
        Ok(all)
    }
}

/// `file:` before the path, so a name such as `pipe:0` or `-y` is a name and not an order.
pub(crate) fn input(path: &Path) -> OsString {
    let mut text = OsString::from("file:");
    text.push(path);
    text
}

pub(crate) fn arguments<const N: usize>(list: [&dyn AsRef<OsStr>; N]) -> Vec<OsString> {
    list.iter().map(|item| item.as_ref().to_owned()).collect()
}

fn tail(mut from: impl Read) -> String {
    let mut kept = Vec::new();
    let mut piece = [0; 1024];
    while let Ok(size @ 1..) = from.read(&mut piece) {
        kept.extend_from_slice(&piece[..size]);
        if kept.len() > 2 * MESSAGES {
            kept.drain(..kept.len() - MESSAGES);
        }
    }
    String::from_utf8_lossy(&kept).trim().to_owned()
}

/// A program that never outlives who started it.
struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// The programs the build script left in the project, for the tests.
#[cfg(test)]
pub(crate) fn built() -> Tools {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../apps/desktop/src-tauri/binaries");
    let target = std::fs::read_dir(&dir).ok().into_iter().flatten().flatten().find_map(|entry| {
        let name = entry.file_name().into_string().ok()?;
        let name = name.strip_suffix(std::env::consts::EXE_SUFFIX)?;
        let target = name.strip_prefix("cuebrook-ffprobe")?;
        target.starts_with(&format!("-{}-", std::env::consts::ARCH)).then(|| target.to_owned())
    });
    let target = target.expect("run tools/build-ffmpeg.sh before the tests");
    Tools::inside(&dir, &target).unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;

    const GENEROUS: Limits = Limits { time: Duration::from_secs(20), output: 1 << 20 };

    fn run(arguments: &[&str]) -> Result<Vec<u8>> {
        let arguments: Vec<_> = arguments.iter().map(OsString::from).collect();
        Tools::read(&built().ffmpeg, &arguments, GENEROUS, &AtomicBool::new(false))
    }

    /// The same two seconds, again and again.
    fn endless() -> Vec<OsString> {
        let tone = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/tone.wav");
        arguments([&"-v", &"error", &"-stream_loop", &"-1", &"-i", &input(&tone), &"-f", &"s16le", &"pipe:1"])
    }

    #[test]
    fn it_is_lgpl_and_has_no_network() {
        let licence = String::from_utf8(run(&["-L"]).unwrap()).unwrap();
        assert!(licence.contains("Lesser General Public") && !licence.contains("GNU General Public"), "{licence}");
        let protocols = String::from_utf8(run(&["-hide_banner", "-protocols"]).unwrap()).unwrap();
        let mut found: Vec<_> = protocols.lines().map(str::trim).filter(|line| !line.ends_with(':')).collect();
        found.sort_unstable();
        found.dedup();
        assert_eq!(found, ["file", "pipe"]);
    }

    #[test]
    fn a_failure_says_why() {
        let error = run(&["-v", "error", "-i", "file:not-here.mp4"]).unwrap_err();
        assert!(matches!(&error, MediaError::Failed(why) if why.contains("not-here.mp4")), "{error}");
    }

    #[test]
    fn it_stops_when_cancelled_late_or_too_long() {
        let run = |limits, cancel| Tools::read(&built().ffmpeg, &endless(), limits, &AtomicBool::new(cancel));
        assert!(matches!(run(GENEROUS, true), Err(MediaError::Cancelled)));
        assert!(matches!(run(GENEROUS, false), Err(MediaError::TooMuchOutput)));
        let short = Limits { time: Duration::from_millis(200), output: u64::MAX };
        let start = Instant::now();
        let slow = Tools::stream(&built().ffmpeg, &endless(), short, &AtomicBool::new(false), |_| {});
        assert!(matches!(slow, Err(MediaError::TimedOut)));
        assert!(start.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn an_incomplete_installation_is_noticed() {
        let dir = std::env::temp_dir();
        assert!(matches!(Tools::inside(&dir, "-nowhere"), Err(MediaError::ToolsMissing)));
    }
}
