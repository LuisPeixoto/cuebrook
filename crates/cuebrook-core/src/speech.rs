use serde::{Deserialize, Serialize};

/// Times are milliseconds from the start of the media.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Word {
    pub text: String,
    pub from: u64,
    pub to: u64,
    pub confidence: f32,
}

/// A stretch of speech, as the engine heard it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Passage {
    pub from: u64,
    pub to: u64,
    pub text: String,
    /// How likely it is that nobody speaks here, from 0 to 1.
    pub silence: f32,
    pub words: Vec<Word>,
    /// Its language, in a file that has more than one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TaskState {
    Waiting,
    Running,
    Paused,
    Done,
    Failed,
    Cancelled,
}
