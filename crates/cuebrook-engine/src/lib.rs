//! The contract of transcription (docs/adr/0006-engine-process.md). The app asks an engine for passages and never knows which model,
//! program or service gave them.

mod accuracy;
mod careful;
mod live;
mod names;
mod worker;

use std::fmt;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;

pub use cuebrook_core::{Passage, Word};

pub use accuracy::{proves, word_errors};
pub use careful::Careful;
pub use live::{Cutter, Listener, LiveAsk, Piece};
pub use names::context;
pub use worker::{Device, Worker};

pub type Result<T> = std::result::Result<T, EngineError>;

/// What an engine can do. The interface offers only this.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Abilities {
    pub word_times: bool,
    pub word_confidence: bool,
    pub finds_language: bool,
    /// It can start in the middle, so a task that stopped goes on.
    pub resumes: bool,
    /// The sound leaves this computer.
    pub external: bool,
}

#[derive(Debug, Clone)]
pub struct Request {
    pub model: PathBuf,
    /// Raw sound: 16 kHz, one channel, 16 bits.
    pub audio: PathBuf,
    /// The detector of speech. Without it, a model writes sentences where there is only silence or music.
    pub voice: Option<PathBuf>,
    /// A language of Whisper, such as `pt`. Without one, the engine finds it.
    pub language: Option<String>,
    /// The file has more than one language, and these are the ones it can have. With none of them, it can be any. Without this, there is one.
    pub many: Option<Vec<String>>,
    /// Names and terms to expect, with commas between them.
    pub prompt: String,
    pub threads: usize,
    pub beam: usize,
    /// Where to start, in milliseconds.
    pub offset: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Heard {
    /// The model is in memory.
    Ready,
    Progress(u8),
    Passage(Passage),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EngineError {
    ProgramMissing,
    Cancelled,
    TimedOut,
    /// The model could not be read: damaged, or not a model.
    Model,
    Audio,
    /// The detector of speech could not be used.
    Voice,
    Language,
    Memory,
    /// It ended without the last word: most of the time, the system ended it for lack of memory.
    Crashed,
    /// Strict offline mode is on, and this engine is a service.
    Offline,
    /// The service did not answer, after insisting.
    NoAnswer,
    /// The service does not know the key, or the key cannot do this.
    Key,
    NoCredit,
    /// Too many requests, or the service is not well. It is tried again.
    Busy,
    /// The service did not accept what was asked.
    Refused,
    Unexpected(&'static str),
}

impl fmt::Display for EngineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for EngineError {}

pub trait Engine {
    fn abilities(&self) -> Abilities;

    /// Hands over each passage as it is ready, and gives back the language when it ends.
    fn transcribe(&self, request: &Request, cancel: &AtomicBool, hear: &mut dyn FnMut(Heard))
    -> Result<Option<String>>;
}
