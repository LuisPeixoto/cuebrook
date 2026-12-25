use std::fmt;
use std::io;

use cuebrook_core::Refusal;
use cuebrook_media::MediaError;
use cuebrook_storage::StorageError;
use serde::Serialize;

pub type Result<T> = std::result::Result<T, Problem>;

/// What the interface receives when something does not work: a code, that its catalogue turns into a sentence with a way out.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case", tag = "code", content = "detail")]
pub enum Problem {
    Refused(Refusal),
    AlreadyOpen,
    LibraryDamaged,
    LibraryNewer {
        found: u32,
        known: u32,
    },
    NotFound,
    DiskFull,
    NoPermission,
    FileMissing,
    /// The file chosen in the place of a lost one is not the same.
    DifferentFile,
    ToolsMissing,
    Cancelled,
    /// For the log and the report. It never has a path or a name of the user.
    Unexpected(String),
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for Problem {}

impl From<io::Error> for Problem {
    fn from(error: io::Error) -> Self {
        match error.kind() {
            io::ErrorKind::NotFound => Self::FileMissing,
            io::ErrorKind::PermissionDenied => Self::NoPermission,
            io::ErrorKind::StorageFull => Self::DiskFull,
            // Only the kind: the text of the system can have the path.
            kind => Self::Unexpected(format!("file: {kind}")),
        }
    }
}

impl From<StorageError> for Problem {
    fn from(error: StorageError) -> Self {
        match error {
            StorageError::Newer { found, known } => Self::LibraryNewer { found, known },
            StorageError::Damaged => Self::LibraryDamaged,
            StorageError::Full => Self::DiskFull,
            StorageError::NotFound => Self::NotFound,
            StorageError::Refused(refusal) => Self::Refused(refusal),
            StorageError::Io(error) => error.into(),
            StorageError::Database(error) => {
                Self::Unexpected(format!("database: {:?}", error.sqlite_error().map(|error| error.extended_code)))
            }
            StorageError::Unexpected(_) => Self::Unexpected("a value of the library".into()),
        }
    }
}

impl From<MediaError> for Problem {
    fn from(error: MediaError) -> Self {
        match error {
            MediaError::ToolsMissing => Self::ToolsMissing,
            MediaError::Cancelled => Self::Cancelled,
            MediaError::DiskFull => Self::DiskFull,
            MediaError::Io(error) => error.into(),
            MediaError::TimedOut => Self::Unexpected("media: too long".into()),
            MediaError::TooMuchOutput => Self::Unexpected("media: too much output".into()),
            MediaError::Failed(_) => Self::Unexpected("media: failed".into()),
        }
    }
}
