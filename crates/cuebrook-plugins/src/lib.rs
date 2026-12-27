//! Plugins: what they are, where they live, what they may do, and the box where they run (docs/adr/0014-plugins.md).

pub mod cage;
mod folder;
mod manifest;
mod package;
mod run;

pub use folder::{Installed, Plugins, Trouble};
pub use manifest::{Allowed, Format, Kind, Manifest, Need, PROTOCOL, Version, valid_id};
pub use package::{Package, Seal, new_key, pack, seal};
pub use run::{Call, Fetch, Reply, Runner};

pub type Result<T> = std::result::Result<T, PluginError>;

#[derive(Debug)]
pub enum PluginError {
    /// The file is not a plugin, or its manifest has a mistake. The text says which.
    NotAPlugin(String),
    /// Something in it does not match its signature.
    BadSignature,
    /// It is an update of a plugin that another author signed.
    OtherAuthor,
    /// It asks for another version of the app or of the protocol.
    Incompatible,
    NotFound,
    /// It needs something that the person did not allow.
    NotAllowed(Need),
    /// It ended, or answered something that is not an answer.
    Failed(String),
    TimedOut,
    Cancelled,
    Io(std::io::Error),
}

impl std::fmt::Display for PluginError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotAPlugin(why) => write!(f, "this is not a plugin: {why}"),
            Self::BadSignature => f.write_str("the file does not match its signature"),
            Self::OtherAuthor => f.write_str("the version that is installed is from another author"),
            Self::Incompatible => f.write_str("it was made for another version of Cuebrook"),
            Self::NotFound => f.write_str("there is no such plugin"),
            Self::NotAllowed(need) => write!(f, "it was not allowed: {need:?}"),
            Self::Failed(why) => write!(f, "it failed: {why}"),
            Self::TimedOut => f.write_str("it took too long"),
            Self::Cancelled => f.write_str("cancelled"),
            Self::Io(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for PluginError {}

impl From<std::io::Error> for PluginError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}
