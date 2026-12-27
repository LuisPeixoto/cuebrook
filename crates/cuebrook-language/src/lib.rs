//! What reads and writes text with a language model: translation, and what understands a text (docs/adr/0007-local-translation.md).

mod frame;
mod lines;
mod local;
mod terms;
pub mod think;
mod writer;

use std::sync::atomic::AtomicBool;

pub use cuebrook_engine::{EngineError, Result};
use serde::{Deserialize, Serialize};

pub use frame::Family;
pub use lines::{Block, Request, blocks, read_lines, request};
pub use local::{LiveTranslator, LocalTranslator};
pub use terms::{Looked, Missing, find, missing, prefer};
pub use think::{Question, Thinker};
pub use writer::{Ask, OpenWriter, Part, Reply, Room, Writer};

/// How a translation should sound.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tone {
    #[default]
    Natural,
    Formal,
    Informal,
    Technical,
}

/// A term of a glossary, already for one language: what is said, and what has to be written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pair {
    pub from: String,
    pub to: String,
}

/// A text to translate, passage by passage.
#[derive(Debug, Clone, Default)]
pub struct Job {
    /// Without one, the engine finds it.
    pub from: Option<String>,
    pub to: String,
    pub lines: Vec<String>,
    /// What is already translated: it is not done again, and helps the rest to agree with it. It has the size of `lines`.
    pub done: Vec<Option<String>>,
    pub pairs: Vec<Pair>,
    pub tone: Tone,
    /// From 0, free, to 4, word by word. Two is the middle.
    pub literal: u8,
}

/// Turns passages into another language, one for each one, so the times stay.
pub trait Translator {
    /// Hands over each passage as it is ready, by its position. What an engine could not do is not handed over.
    fn translate(&self, job: &Job, cancel: &AtomicBool, hear: &mut dyn FnMut(usize, String)) -> Result<()>;

    /// The text leaves this computer.
    fn external(&self) -> bool;
}
