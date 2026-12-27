//! Subtitles: the formats, how a text becomes subtitles, and the rules of reading. Nothing here opens a file or a connection.

mod check;
mod cut;
mod read;
mod rules;
mod style;
mod write;

use std::fmt;

use serde::{Deserialize, Serialize};

pub use check::{Fault, Line, Warning, check, fix};
pub use cut::{Made, cut, wrap};
pub use read::{Encoding, read, rows};
pub use rules::{Rules, speed, width};
pub use style::{Animation, Color, Mode, Side, Spot, Style};
pub use write::{styled, write};

/// A subtitle. The lines are parted by `\n`, and the marks of the format are gone.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cue {
    pub from: u64,
    pub to: u64,
    pub text: String,
    /// Who speaks, in the formats that say it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub speaker: String,
}

/// A subtitle with everything that a drawing needs.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Shown {
    pub from: u64,
    pub to: u64,
    pub text: String,
    /// Each word and when it is said.
    pub words: Vec<(String, u64, u64)>,
    pub speaker: String,
    /// The number of the colour of who speaks.
    pub tone: Option<u8>,
    /// The other language, under this one.
    pub beside: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SubtitleFormat {
    Srt,
    Vtt,
    Ass,
    Ssa,
    Sbv,
    Txt,
    Csv,
    Json,
}

impl SubtitleFormat {
    pub const ALL: [Self; 8] =
        [Self::Srt, Self::Vtt, Self::Ass, Self::Ssa, Self::Sbv, Self::Txt, Self::Csv, Self::Json];

    pub fn extension(self) -> &'static str {
        match self {
            Self::Srt => "srt",
            Self::Vtt => "vtt",
            Self::Ass => "ass",
            Self::Ssa => "ssa",
            Self::Sbv => "sbv",
            Self::Txt => "txt",
            Self::Csv => "csv",
            Self::Json => "json",
        }
    }
}

/// What a file of subtitles says.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Opened {
    pub format: SubtitleFormat,
    /// How the letters were written, such as `UTF-8` or `windows-1252`.
    pub encoding: String,
    pub cues: Vec<Cue>,
    /// Blocks that could not be read. They are said, and never guessed.
    pub skipped: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SubtitleError {
    TooLarge,
    /// It has no subtitle of any format that is known.
    Unknown,
    /// This format does not say when each line is shown.
    NoTimes,
}

impl fmt::Display for SubtitleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for SubtitleError {}
