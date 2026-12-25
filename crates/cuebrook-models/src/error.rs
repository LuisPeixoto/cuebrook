use std::fmt;
use std::io;

use cuebrook_network::NetworkError;

pub type Result<T> = std::result::Result<T, ModelError>;

#[derive(Debug)]
pub enum ModelError {
    /// Strict offline mode is on.
    Offline,
    /// The network did not answer, after insisting.
    Network,
    /// The server answered that the file is not there, or something else that insisting does not change.
    Refused(u16),
    Cancelled,
    DiskFull {
        needed: u64,
        free: u64,
    },
    /// The file is complete and is not the one that was published. It was removed.
    Corrupted,
    /// It is not a model of Whisper.
    NotAModel,
    NotFound,
    Io(io::Error),
}

impl fmt::Display for ModelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for ModelError {}

impl From<NetworkError> for ModelError {
    fn from(error: NetworkError) -> Self {
        match error {
            NetworkError::Offline => Self::Offline,
            NetworkError::NoAnswer => Self::Network,
            NetworkError::Refused(code) => Self::Refused(code),
        }
    }
}

impl From<io::Error> for ModelError {
    fn from(error: io::Error) -> Self {
        match error.kind() {
            io::ErrorKind::NotFound => Self::NotFound,
            _ => Self::Io(error),
        }
    }
}
