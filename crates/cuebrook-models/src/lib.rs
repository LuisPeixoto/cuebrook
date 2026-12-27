//! The models: which ones there are, how they arrive, and whether a file is the one its author published.

mod catalogue;
mod error;
mod folder;

pub use catalogue::{Model, ModelKind, Part, catalogue};
pub use cuebrook_network::Network;
pub use error::{ModelError, Result};
pub use folder::{Folder, Installed, State, family_of, free_space};
