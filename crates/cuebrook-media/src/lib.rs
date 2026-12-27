//! Everything that reads media. The files of the user are only ever opened to be read.

mod examine;
mod prepare;
mod scan;
mod structure;
mod tools;

pub use examine::{Damage, Examined, signature};
pub use prepare::{Peak, Peaks, Prepared, light_copy, picture, prepared};
pub use scan::{Found, scan};
pub use tools::{Limits, MediaError, Result, Tools};
