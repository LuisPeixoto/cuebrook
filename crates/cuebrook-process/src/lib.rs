//! Runs the programs that ship beside the app: with a limit of time and of output, that stop when asked and never outlive it.

use std::ffi::OsString;
use std::fmt;
use std::io::{self, Read, Write};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{RecvTimeoutError, channel, sync_channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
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
/// How long a pipe can stay open after its program is over.
const GRACE: Duration = Duration::from_secs(1);

/// Runs a program and hands over its output piece by piece, so a long answer never sits whole in memory.
pub fn stream(
    program: &Path,
    arguments: &[OsString],
    limits: Limits,
    cancel: &AtomicBool,
    take: impl FnMut(&[u8]),
) -> Result<()> {
    run(program, arguments, limits, cancel, None::<fn(&mut dyn Write) -> io::Result<()>>, take)
}

/// The same, for a program that is also given something to read. `feed` writes until it has no more, and a program that leaves before that is
/// not a failure of who writes.
pub fn pump(
    program: &Path,
    arguments: &[OsString],
    limits: Limits,
    cancel: &AtomicBool,
    feed: impl FnOnce(&mut dyn Write) -> io::Result<()> + Send,
    take: impl FnMut(&[u8]),
) -> Result<()> {
    run(program, arguments, limits, cancel, Some(feed), take)
}

fn run(
    program: &Path,
    arguments: &[OsString],
    limits: Limits,
    cancel: &AtomicBool,
    feed: Option<impl FnOnce(&mut dyn Write) -> io::Result<()> + Send>,
    take: impl FnMut(&[u8]),
) -> Result<()> {
    let mut command = Command::new(program);
    let input = if feed.is_some() { Stdio::piped() } else { Stdio::null() };
    command.args(arguments).stdin(input).stdout(Stdio::piped()).stderr(Stdio::piped());
    hide(&mut command);
    let child = Running(command.spawn()?);
    let Some(feed) = feed else { return listen(child, limits, cancel, take) };
    thread::scope(|scope| {
        let mut child = child;
        let mut input = child.0.stdin.take().expect("it was asked for");
        let writer = scope.spawn(move || feed(&mut input));
        // The program is over when this returns, whatever happened, so who writes finds a closed pipe and leaves.
        let answer = listen(child, limits, cancel, take);
        let written = writer.join().unwrap_or_else(|_| Err(io::Error::other("the feeder stopped")));
        match (answer, written) {
            (Ok(()), Err(error)) if error.kind() != io::ErrorKind::BrokenPipe => Err(error.into()),
            (answer, _) => answer,
        }
    })
}

fn listen(mut child: Running, limits: Limits, cancel: &AtomicBool, mut take: impl FnMut(&[u8])) -> Result<()> {
    let mut output = child.0.stdout.take().expect("it was asked for");
    let messages = child.0.stderr.take().expect("it was asked for");
    let kept = Arc::new(Mutex::new(Vec::new()));
    let (over, closed) = channel::<()>();
    let keep = Arc::clone(&kept);
    thread::spawn(move || {
        tail(messages, &keep);
        drop(over);
    });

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
    // Since when the program is over and nothing more came. A pipe closes when everyone who has it leaves, and on Windows a
    // program that started at the same moment can have it by accident. What it said is already here long before this.
    let mut silent: Option<Instant> = None;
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
                silent = None;
                total += piece.len() as u64;
                if total > limits.output {
                    return Err(ProcessError::TooMuchOutput);
                }
                take(&piece);
                let _ = give_back.send(piece);
            }
            Err(RecvTimeoutError::Timeout) => {
                if child.0.try_wait()?.is_some() && silent.get_or_insert_with(Instant::now).elapsed() > GRACE {
                    break;
                }
            }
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
    // For the same reason, the messages are not waited for longer than this.
    let _ = closed.recv_timeout(GRACE);
    let messages = String::from_utf8_lossy(&lock(&kept)).trim().to_owned();
    Err(ProcessError::Failed(messages))
}

/// A program that stays open and answers in lines while it is given things to do. It ends when this is dropped.
pub struct Talk {
    // The order matters: closing the input is how the program learns that there is no more.
    input: Option<std::process::ChildStdin>,
    lines: std::sync::mpsc::Receiver<Vec<u8>>,
    child: Running,
}

/// A line larger than this is not ours.
const LONGEST_LINE: usize = 4 << 20;

impl Talk {
    pub fn start(program: &Path, arguments: &[OsString]) -> Result<Self> {
        let mut command = Command::new(program);
        command.args(arguments).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
        hide(&mut command);
        let mut child = Running(command.spawn()?);
        let input = child.0.stdin.take();
        let output = child.0.stdout.take().expect("it was asked for");
        // Someone who talks without end waits for who listens, and does not fill the memory.
        let (send, lines) = sync_channel(256);
        thread::spawn(move || {
            let mut output = io::BufReader::new(output);
            loop {
                let mut line = Vec::new();
                let most = LONGEST_LINE as u64;
                match io::BufRead::read_until(&mut (&mut output).take(most), b'\n', &mut line) {
                    Ok(1..) if line.ends_with(b"\n") && send.send(line).is_ok() => {}
                    _ => break,
                }
            }
        });
        Ok(Self { input, lines, child })
    }

    /// Gives it something. A program that left says so here.
    pub fn give(&mut self, bytes: &[u8]) -> Result<()> {
        let input = self.input.as_mut().ok_or(ProcessError::Cancelled)?;
        input.write_all(bytes)?;
        Ok(input.flush()?)
    }

    /// The next line, waiting this long at most. None is that nothing came, and an error is that nothing more will.
    pub fn line(&self, patience: Duration) -> Result<Option<Vec<u8>>> {
        match self.lines.recv_timeout(patience) {
            Ok(line) => Ok(Some(line)),
            Err(RecvTimeoutError::Timeout) => Ok(None),
            Err(RecvTimeoutError::Disconnected) => Err(ProcessError::Failed("it left".into())),
        }
    }

    /// Says that there is no more, and waits a moment for it to leave by itself.
    pub fn close(mut self, patience: Duration) {
        self.input = None;
        let start = Instant::now();
        while start.elapsed() < patience && matches!(self.child.0.try_wait(), Ok(None)) {
            thread::sleep(Duration::from_millis(10));
        }
    }
}

fn hide(command: &mut Command) {
    #[cfg(windows)]
    {
        // Without this a black window would blink at every file.
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(not(windows))]
    let _ = command;
}

/// Keeps the end of what comes, however much it is.
fn tail(mut from: impl Read, kept: &Mutex<Vec<u8>>) {
    let mut piece = [0; 1024];
    while let Ok(size @ 1..) = from.read(&mut piece) {
        let mut kept = lock(kept);
        kept.extend_from_slice(&piece[..size]);
        if kept.len() > 2 * MESSAGES {
            let extra = kept.len() - MESSAGES;
            kept.drain(..extra);
        }
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A program that never outlives who started it.
struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    fn shell(script: &str) -> (Result<()>, String, Duration) {
        let limits = Limits { time: Duration::from_secs(20), output: 1 << 20 };
        let (start, mut out) = (Instant::now(), Vec::new());
        let arguments = ["-c", script].map(OsString::from);
        let answer =
            stream(Path::new("/bin/sh"), &arguments, limits, &AtomicBool::new(false), |piece| out.extend(piece));
        (answer, String::from_utf8(out).unwrap(), start.elapsed())
    }

    /// On Windows, a program that starts at the same moment can take a copy of the pipe by accident, and keep it open.
    #[test]
    fn a_pipe_that_someone_else_keeps_open_does_not_hold_us() {
        let (answer, out, took) = shell("echo ready; sleep 15 & exit 0");
        assert!(answer.is_ok(), "{answer:?}");
        assert_eq!(out, "ready\n");
        assert!(took < Duration::from_secs(5), "{took:?}");
        let (answer, _, took) = shell("echo why >&2; sleep 15 & exit 3");
        assert!(matches!(&answer, Err(ProcessError::Failed(why)) if why == "why"), "{answer:?}");
        assert!(took < Duration::from_secs(5), "{took:?}");
    }

    #[test]
    fn a_program_reads_what_it_is_given_and_can_leave_before_the_end() {
        let limits = Limits { time: Duration::from_secs(20), output: 1 << 20 };
        let feed = |to: &mut dyn Write| (0..2_000).try_for_each(|_| to.write_all(&[b'a'; 1_000]));
        for (script, wanted) in [("wc -c | tr -d ' '", "2000000\n"), ("head -c 5", "aaaaa")] {
            let mut out = Vec::new();
            let arguments = ["-c", script].map(OsString::from);
            let never = AtomicBool::new(false);
            pump(Path::new("/bin/sh"), &arguments, limits, &never, feed, |piece| out.extend(piece)).unwrap();
            assert_eq!(String::from_utf8(out).unwrap(), wanted);
        }
        // Stopping it stops who writes too.
        let arguments = ["-c", "sleep 30"].map(OsString::from);
        let (start, now) = (Instant::now(), AtomicBool::new(true));
        let answer = pump(Path::new("/bin/sh"), &arguments, limits, &now, feed, |_| {});
        assert!(matches!(answer, Err(ProcessError::Cancelled)) && start.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn a_program_that_stays_open_answers_each_thing_and_leaves_when_told() {
        let script = ["-c", "while read x; do echo \"got $x\"; done; echo bye"].map(OsString::from);
        let mut talk = Talk::start(Path::new("/bin/sh"), &script).unwrap();
        for word in ["one", "água"] {
            talk.give(format!("{word}\n").as_bytes()).unwrap();
            assert_eq!(talk.line(Duration::from_secs(5)).unwrap().unwrap(), format!("got {word}\n").as_bytes());
        }
        assert!(talk.line(Duration::from_millis(20)).unwrap().is_none());
        let start = Instant::now();
        talk.close(Duration::from_secs(5));
        assert!(start.elapsed() < Duration::from_secs(3));
        // One that leaves by itself says it, and does not hang who waits.
        let mut gone = Talk::start(Path::new("/bin/sh"), &["-c", "exit 1"].map(OsString::from)).unwrap();
        assert!(gone.line(Duration::from_secs(5)).is_err());
        thread::sleep(Duration::from_millis(50));
        assert!(gone.give(b"x\n").is_err());
        // Dropping it stops one that would never leave.
        let deaf = Talk::start(Path::new("/bin/sh"), &["-c", "sleep 30"].map(OsString::from)).unwrap();
        let start = Instant::now();
        drop(deaf);
        assert!(start.elapsed() < Duration::from_secs(2));
    }

    #[test]
    fn a_slow_program_is_waited_for_and_all_it_says_is_heard() {
        let (answer, out, _) = shell("echo one; sleep 2; echo two; head -c 300000 /dev/zero | tr '\\0' a");
        assert!(answer.is_ok());
        assert_eq!(out.len(), 8 + 300_000);
    }
}
