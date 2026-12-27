//! Runs the two programs of FFmpeg that ship beside the app (docs/adr/0004-ffmpeg.md).

use std::ffi::{OsStr, OsString};
use std::fmt;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

pub use cuebrook_process::Limits;
use cuebrook_process::ProcessError;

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
    /// The encoder did not accept the work. Another one still can.
    Encoder,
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
            Self::Encoder => f.write_str("the encoder refused"),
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

impl From<ProcessError> for MediaError {
    fn from(error: ProcessError) -> Self {
        match error {
            // FFmpeg only says this in words, and on every system with the same ones.
            ProcessError::Failed(why) if why.contains("No space left on device") => Self::DiskFull,
            ProcessError::Failed(why) if why.contains("pen encoder") || why.contains("opening encoder") => {
                Self::Encoder
            }
            ProcessError::Failed(why) => Self::Failed(why),
            ProcessError::Cancelled => Self::Cancelled,
            ProcessError::TimedOut => Self::TimedOut,
            ProcessError::TooMuchOutput => Self::TooMuchOutput,
            ProcessError::Io(error) => error.into(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Tools {
    pub(crate) ffmpeg: PathBuf,
    pub(crate) ffprobe: PathBuf,
    /// The one that reaches the cards of Intel and AMD on Linux, when it is there.
    pub(crate) vaapi: Option<PathBuf>,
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
        Ok(Self {
            ffmpeg: find("cuebrook-ffmpeg")?,
            ffprobe: find("cuebrook-ffprobe")?,
            vaapi: find("cuebrook-ffmpeg-vaapi").ok(),
        })
    }

    /// Runs a program and hands over its output piece by piece, so a long file never sits whole in memory.
    pub(crate) fn stream(
        program: &Path,
        arguments: &[OsString],
        limits: Limits,
        cancel: &AtomicBool,
        take: impl FnMut(&[u8]),
    ) -> Result<()> {
        cuebrook_process::stream(program, arguments, limits, cancel, take).map_err(Into::into)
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
    use std::time::{Duration, Instant};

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
