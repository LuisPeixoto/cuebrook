use std::fmt;

use cuebrook_core::Refusal;
use rusqlite::ErrorCode;

pub type Result<T> = std::result::Result<T, StorageError>;

#[derive(Debug)]
pub enum StorageError {
    /// The library was written by a newer version of the app. It is not touched.
    Newer {
        found: u32,
        known: u32,
    },
    /// The file is not a database, or part of it cannot be read.
    Damaged,
    /// The disk is full.
    Full,
    NotFound,
    Refused(Refusal),
    Io(std::io::Error),
    Database(rusqlite::Error),
    /// A value in the database is not one this version writes.
    Unexpected(String),
}

impl fmt::Display for StorageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Newer { found, known } => {
                write!(f, "the library is version {found} and this app knows up to {known}")
            }
            Self::Damaged => f.write_str("the library file is damaged"),
            Self::Full => f.write_str("the disk is full"),
            Self::NotFound => f.write_str("it is not in the library"),
            Self::Refused(refusal) => refusal.fmt(f),
            Self::Io(error) => error.fmt(f),
            Self::Database(error) => error.fmt(f),
            Self::Unexpected(what) => write!(f, "unexpected value in the library: {what}"),
        }
    }
}

impl std::error::Error for StorageError {}

impl From<rusqlite::Error> for StorageError {
    fn from(error: rusqlite::Error) -> Self {
        match error.sqlite_error_code() {
            Some(ErrorCode::NotADatabase | ErrorCode::DatabaseCorrupt) => Self::Damaged,
            Some(ErrorCode::DiskFull) => Self::Full,
            _ if error == rusqlite::Error::QueryReturnedNoRows => Self::NotFound,
            _ => Self::Database(error),
        }
    }
}

impl From<std::io::Error> for StorageError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}

impl From<Refusal> for StorageError {
    fn from(refusal: Refusal) -> Self {
        Self::Refused(refusal)
    }
}
