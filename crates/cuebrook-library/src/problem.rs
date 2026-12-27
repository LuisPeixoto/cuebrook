use std::fmt;
use std::io;

use cuebrook_core::Refusal;
use cuebrook_media::MediaError;
use cuebrook_storage::StorageError;
use serde::Serialize;

use crate::journal::Code;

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
    ModelMissing,
    /// A folder that the user chose and has none of the models of the catalogue.
    NoModelsThere,
    /// A file that the user chose and is not a model.
    NotAModel,
    /// Strict offline mode is on.
    Offline,
    /// The internet did not answer.
    Network,
    /// The service has no key yet.
    KeyMissing,
    KeyRefused,
    /// The system has no place to keep a key, or did not let the app use it.
    NoVault,
    VaultDenied,
    /// The limit of the month that the user set would be passed.
    LimitReached,
    NoCredit,
    ServiceBusy,
    ServiceRefused,
    ModelDamaged,
    OutOfMemory,
    /// A translation into the language it is already in.
    SameLanguage,
    /// There is no text to translate yet.
    NoText,
    /// The sound of the file is still being prepared.
    SoundNotReady,
    /// Nothing in this computer writes this codec.
    NoEncoder,
    /// A file with neither picture nor sound was asked.
    NothingToMake,
    /// Nobody said where the files go.
    NoFolder,
    /// A file that was chosen for its sound, and has none.
    NoSound,
    /// A person locked it.
    Locked,
    /// A file that the user chose and has no subtitle that can be read.
    NotSubtitles,
    /// A file that is not a project or a backup of this app, or that is damaged.
    NotAProject,
    /// A table without a column of terms.
    NotAGlossary,
    /// A file that is not a plugin, and why.
    NotAPlugin(String),
    /// The file of a plugin does not match its signature.
    PluginChanged,
    /// The one that is installed was signed by another author.
    PluginOfAnother,
    /// It was made for another version of the app.
    PluginTooNew,
    /// It is not installed, or it is off.
    PluginMissing,
    /// The person did not allow something that it needs.
    PluginNotAllowed(cuebrook_plugins::Need),
    /// It ended, or its answer is not one.
    PluginFailed(String),
    /// This copy of the app does not know who publishes, so it cannot check an update.
    NotSigned,
    /// A file that arrived and is not the one that was promised.
    FileChanged,
    /// A file or a project that opens with a password, and none was given.
    PasswordNeeded,
    WrongPassword,
    PasswordShort,
    /// Something of the project is still being made.
    ProjectBusy,
    /// Another program has the port of the local API.
    PortBusy,
    /// There is no microphone, or the one that was chosen left.
    NoDevice,
    /// The system did not let the app hear.
    NotAllowed,
    AlreadyRecording,
    /// The engine ended without an answer.
    EngineFailed,
    Cancelled,
    /// For the log and the report. It never has a path or a name of the user.
    Unexpected(String),
}

impl Problem {
    /// The name of the problem, for the log. It is one of ours, so it never says anything about the user.
    pub fn code(&self) -> Code {
        match self {
            Self::Unexpected(what) => what.clone().into(),
            other => match serde_json::to_value(other) {
                Ok(value) => value["code"].as_str().unwrap_or("unknown").to_owned().into(),
                Err(_) => "unknown".into(),
            },
        }
    }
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
            MediaError::Encoder => Self::NoEncoder,
            MediaError::Failed(_) => Self::Unexpected("media: failed".into()),
        }
    }
}
