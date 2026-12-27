//! Files that only open with a password or with a key, in the format of [age](https://age-encryption.org/v1), so they can also be opened without
//! this app. The pieces of cryptography are from aws-lc-rs and scrypt: here is only how they are put together (docs/adr/0016-encryption.md).

mod header;
mod key;
mod stream;

pub use header::{Lock, Opening, is_sealed};
pub use key::{Private, Public};
pub use stream::{Reader, Writer};

use std::io;

#[derive(Debug)]
pub enum SealError {
    /// It is not a file of age, or it was changed.
    Damaged,
    /// It opens with another password or another key.
    Wrong,
    Io(io::Error),
}

impl From<io::Error> for SealError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

impl std::fmt::Display for SealError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for SealError {}

pub type Result<T> = std::result::Result<T, SealError>;

fn random<const N: usize>() -> Result<[u8; N]> {
    let mut bytes = [0; N];
    aws_lc_rs::rand::fill(&mut bytes).map_err(|_| io::Error::other("no random numbers"))?;
    Ok(bytes)
}

/// HKDF with SHA-256, that makes one key from another.
fn derive(from: &[u8], salt: &[u8], what: &[u8]) -> [u8; 32] {
    let made = aws_lc_rs::hkdf::Salt::new(aws_lc_rs::hkdf::HKDF_SHA256, salt).extract(from);
    let mut out = [0; 32];
    made.expand(&[what], aws_lc_rs::hkdf::HKDF_SHA256)
        .and_then(|okm| okm.fill(&mut out))
        .expect("32 bytes are always given");
    out
}
