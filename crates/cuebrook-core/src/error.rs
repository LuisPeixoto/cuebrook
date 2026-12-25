use std::fmt;

use serde::Serialize;

/// Why a rule said no. The interface turns each one into a sentence of its catalogue, so no text for people lives here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Refusal {
    NameEmpty,
    NameTooLong,
    NameHasControlCharacters,
    FolderInsideItself,
    InvalidId,
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NameEmpty => "the name is empty",
            Self::NameTooLong => "the name is too long",
            Self::NameHasControlCharacters => "the name has characters that cannot be shown",
            Self::FolderInsideItself => "a folder cannot go inside itself",
            Self::InvalidId => "this is not an identifier",
        })
    }
}

impl std::error::Error for Refusal {}
