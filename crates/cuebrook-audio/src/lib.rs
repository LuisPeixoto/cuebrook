//! Plays the light copy of a sound. The webview of each system plays and seeks in its own way, so the sound comes from here and the
//! interface only shows where it is.

mod player;
mod source;
mod stretch;

pub use player::{Player, Spot};
pub use source::{RATE, SoundError, Source};
pub use stretch::Stretch;
