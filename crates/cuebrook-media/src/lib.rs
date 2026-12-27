//! Everything that reads media. The files of the user are only ever opened to be read.

mod examine;
mod frames;
mod prepare;
mod render;
mod scan;
mod sound;
mod structure;
mod tools;
mod treat;

pub use examine::{Damage, Examined, signature};
pub use frames::FRAMES;
pub use prepare::{Peak, Peaks, Prepared, light_copy, picture, prepared};
pub use render::{Codec, Container, Encoder, Image, Look, Over, Render, SoundCodec, SoundTrack, TextTrack};
pub use scan::{Found, scan};
pub use sound::{Blend, FULL, Measured, Meter, STEP, blend, cut, silences};
pub use tools::{Limits, MediaError, Result, Tools};
pub use treat::{Raw, Recorded, SoundFile, last_filters, tone_filters};
