//! A text as a document that other people open. The layout is simple on purpose: who receives it wants to read and to edit.

mod docx;
mod pdf;
mod sheet;

use std::fmt;

pub use docx::docx;
pub use pdf::{Pages, pdf};
pub use sheet::xlsx;

/// A text to print, already in the words of the language of who exports it.
#[derive(Debug, Clone, Default)]
pub struct Document {
    pub title: String,
    pub subtitle: String,
    /// The language of the text, and of the one beside it.
    pub language: String,
    pub beside_language: Option<String>,
    pub rows: Vec<Row>,
    /// The names of the columns: start, end, speaker, text and the text beside.
    pub columns: [String; 5],
    pub times: bool,
    pub speakers: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Row {
    pub from: u64,
    pub to: u64,
    pub speaker: String,
    pub text: String,
    pub beside: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DocumentError {
    /// The library that writes the format refused it.
    NotWritten,
    /// The computer has no letters to draw with.
    NoFonts,
}

impl fmt::Display for DocumentError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for DocumentError {}

pub(crate) fn clock(at: u64) -> String {
    let seconds = at / 1_000;
    format!("{:02}:{:02}:{:02}", seconds / 3_600, seconds / 60 % 60, seconds % 60)
}

/// Written from the right to the left.
pub(crate) fn is_rtl(language: &str) -> bool {
    let base = language.split(['-', '_']).next().unwrap_or(language);
    matches!(base, "ar" | "fa" | "he" | "ur" | "ps" | "yi" | "sd" | "ug" | "dv")
}

#[cfg(test)]
pub(crate) fn example() -> Document {
    let row = |from: u64, speaker: &str, text: &str, beside: &str| Row {
        from,
        to: from + 2_000,
        speaker: speaker.into(),
        text: text.into(),
        beside: Some(beside.into()),
    };
    Document {
        title: "Entrevista 04, Tomás Reis".into(),
        subtitle: "Documentário do rio".into(),
        language: "en".into(),
        beside_language: Some("ar".into()),
        rows: vec![
            row(864_000, "Marina", "When did you <first> notice & why?", "متى لاحظت لأول مرة أن الماء يرتفع؟"),
            row(868_000, "Tomás", "=1+1 is what he said. 河流不会等城市做决定。", "النهر لا ينتظر قرار المدينة."),
        ],
        columns: ["Start", "End", "Speaker", "Text", "Arabic"].map(String::from),
        times: true,
        speakers: true,
    }
}
