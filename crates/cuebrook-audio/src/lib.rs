//! Plays the light copy of a sound, and records. The webview of each system plays and seeks in its own way, so the sound comes from here and the
//! interface only shows where it is.

mod capture;
mod player;
mod resample;
mod source;
mod stretch;

pub use capture::{
    Beat, Device, From, MOST_SOURCES, Order, RECORDED, Recorder, Speech, Track, Wanted, devices, pretend_with, tracks,
};
pub use player::{Player, Spot, pretend_without_a_card};
pub use source::{RATE, SoundError, Source};
pub use stretch::Stretch;
