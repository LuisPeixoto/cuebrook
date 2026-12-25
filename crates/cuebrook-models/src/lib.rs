//! The models: which ones there are, how they arrive, and whether a file is the one its author published.

mod catalogue;
mod error;
mod folder;
mod network;

pub use catalogue::{Model, catalogue};
pub use error::{ModelError, Result};
pub use folder::{Folder, Installed, State};
pub use network::Network;
