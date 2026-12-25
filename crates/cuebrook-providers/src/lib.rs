//! Outside services that transcribe, for who wants them. Nothing here runs unless a person gave a key and chose the service.

mod keys;
mod service;
mod sound;
mod words;

pub use keys::{Key, KeyError, Vault};
pub use service::{Provider, Service};
