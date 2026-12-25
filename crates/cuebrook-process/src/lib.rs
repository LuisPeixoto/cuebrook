//! Runs the programs that ship beside the app: with a limit of time and of output, that stop when asked and never outlive it.

use std::ffi::OsString;
use std::fmt;
use std::io::{self, Read};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{RecvTimeoutError, channel, sync_channel};
use std::thread;
use std::time::{Duration, Instant};

pub type Result<T> = std::result::Result<T, ProcessError>;

#[derive(Debug)]
pub enum ProcessError {
    Cancelled,
    TimedOut,
    /// More output than any real file gives.
    TooMuchOutput,
    /// It ended with a failure. The text is the end of what it said, and it can have a path of the user.
    Failed(String),
    Io(io::Error),
}

impl fmt::Display for ProcessError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Cancelled => f.write_str("cancelled"),
            Self::TimedOut => f.write_str("it took too long"),
            Self::TooMuchOutput => f.write_str("it answered too much"),
            Self::Failed(why) => write!(f, "it failed: {why}"),
            Self::Io(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for ProcessError {}

impl From<io::Error> for ProcessError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

/// How far a run can go before it is stopped.
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub time: Duration,
    pub output: u64,
}

const CHUNK: usize = 64 * 1024;
/// What is kept of the messages: the end, where the reason is.
const MESSAGES: usize = 4 * 1024;

/// Runs a program and hands over its output piece by piece, so a long answer never sits whole in memory.
pub fn stream(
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
            return Err(ProcessError::Cancelled);
        }
        if Instant::now() > deadline {
            return Err(ProcessError::TimedOut);
        }
        match receive.recv_timeout(Duration::from_millis(50)) {
            Ok(piece) => {
                let piece = piece?;
                total += piece.len() as u64;
                if total > limits.output {
                    return Err(ProcessError::TooMuchOutput);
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
            return Err(ProcessError::TimedOut);
        }
        thread::sleep(Duration::from_millis(5));
    };
    if status.success() {
        return Ok(());
    }
    let messages = messages.join().unwrap_or_default();
    Err(ProcessError::Failed(messages))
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
