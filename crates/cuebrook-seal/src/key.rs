use aws_lc_rs::agreement::{PrivateKey, UnparsedPublicKey, X25519, agree};

use crate::{Result, SealError, random};

const LETTERS: &[u8; 32] = b"qpzry9x8gf2tvdw0s3jn54khce6mua7l";
const PRIVATE: &str = "age-secret-key-";
const PUBLIC: &str = "age";

/// A key that opens. It is never shown nor written to a log.
#[derive(Clone)]
pub struct Private([u8; 32]);

/// A key that only closes. Who has it cannot open anything.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Public(pub(crate) [u8; 32]);

impl std::fmt::Debug for Private {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Private(…)")
    }
}

impl Private {
    pub fn new() -> Result<Self> {
        Ok(Self(random()?))
    }

    fn inside(&self) -> Result<PrivateKey> {
        PrivateKey::from_private_key(&X25519, &self.0).map_err(|_| SealError::Damaged)
    }

    pub fn public(&self) -> Result<Public> {
        let key = self.inside()?.compute_public_key().map_err(|_| SealError::Damaged)?;
        key.as_ref().try_into().map(Public).map_err(|_| SealError::Damaged)
    }

    /// The secret that this key and the one of someone else have in common.
    pub(crate) fn with(&self, other: &Public) -> Result<[u8; 32]> {
        let other = UnparsedPublicKey::new(&X25519, other.0);
        // A key of zeros, that gives the same secret to everyone, is refused by the library.
        agree(&self.inside()?, other, SealError::Damaged, |secret| secret.try_into().map_err(|_| SealError::Damaged))
    }

    /// As age writes it.
    pub fn to_text(&self) -> String {
        encode(PRIVATE, &self.0).to_uppercase()
    }

    pub fn from_text(text: &str) -> Result<Self> {
        decode(PRIVATE, &text.trim().to_lowercase()).map(Self)
    }
}

impl Public {
    pub fn to_text(&self) -> String {
        encode(PUBLIC, &self.0)
    }

    pub fn from_text(text: &str) -> Result<Self> {
        decode(PUBLIC, text.trim()).map(Self)
    }
}

/// The check of Bech32 (BIP 173).
fn check(values: impl IntoIterator<Item = u8>) -> u32 {
    values.into_iter().fold(1, |sum, value| {
        let top = sum >> 25;
        let sum = ((sum & 0x1ff_ffff) << 5) ^ u32::from(value);
        [0x3b6a_57b2, 0x2650_8e6d, 0x1ea1_19fa, 0x3d42_33dd, 0x2a14_62b3]
            .iter()
            .enumerate()
            .fold(sum, |sum, (at, number)| if top >> at & 1 == 1 { sum ^ number } else { sum })
    })
}

fn name_values(name: &str) -> Vec<u8> {
    name.bytes().map(|byte| byte >> 5).chain([0]).chain(name.bytes().map(|byte| byte & 31)).collect()
}

/// The same bits, in groups of another size.
fn groups(from: &[u8], had: u32, wants: u32) -> (Vec<u8>, u32, u32) {
    let (mut out, mut kept, mut bits) = (Vec::new(), 0_u32, 0);
    for value in from {
        kept = (kept << had | u32::from(*value)) & 0xfff;
        bits += had;
        while bits >= wants {
            bits -= wants;
            out.push(u8::try_from(kept >> bits & ((1 << wants) - 1)).expect("it has at most 8 bits"));
        }
    }
    (out, kept, bits)
}

fn encode(name: &str, bytes: &[u8; 32]) -> String {
    let (mut values, kept, bits) = groups(bytes, 8, 5);
    if bits > 0 {
        values.push(u8::try_from(kept << (5 - bits) & 31).expect("it has 5 bits"));
    }
    let sum = check(name_values(name).into_iter().chain(values.iter().copied()).chain([0; 6])) ^ 1;
    values.extend((0..6).map(|at| u8::try_from(sum >> (5 * (5 - at)) & 31).expect("it has 5 bits")));
    let letters: String = values.iter().map(|value| char::from(LETTERS[usize::from(*value)])).collect();
    format!("{name}1{letters}")
}

fn decode(name: &str, text: &str) -> Result<[u8; 32]> {
    let letters = text.strip_prefix(name).and_then(|rest| rest.strip_prefix('1')).ok_or(SealError::Damaged)?;
    let values = letters
        .bytes()
        .map(|byte| LETTERS.iter().position(|letter| *letter == byte).and_then(|at| u8::try_from(at).ok()))
        .collect::<Option<Vec<_>>>()
        .ok_or(SealError::Damaged)?;
    if values.len() < 6 || check(name_values(name).into_iter().chain(values.iter().copied())) != 1 {
        return Err(SealError::Damaged);
    }
    let (bytes, kept, bits) = groups(&values[..values.len() - 6], 5, 8);
    if kept & ((1 << bits) - 1) != 0 {
        return Err(SealError::Damaged);
    }
    bytes.try_into().map_err(|_| SealError::Damaged)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_written_as_age_writes_them() {
        // The pair of the documentation of age.
        let text = "AGE-SECRET-KEY-1GFPYYSJZGFPYYSJZGFPYYSJZGFPYYSJZGFPYYSJZGFPYYSJZGFPQ4EGAEX";
        let key = Private::from_text(text).unwrap();
        assert_eq!(key.0, [0x42; 32]);
        assert_eq!(key.to_text(), text);
        let public = key.public().unwrap();
        assert_eq!(public.to_text(), "age1zvkyg2lqzraa2lnjvqej32nkuu0ues2s82hzrye869xeexvn73equnujwj");
        assert_eq!(Public::from_text(&public.to_text()).unwrap(), public);
        for bad in [&text[..50], &text.replace("GFP", "GFQ"), "age1", "", "AGE-SECRET-KEY-1"] {
            assert!(Private::from_text(bad).is_err(), "{bad}");
        }
        assert!(!format!("{key:?}").contains("42"));
    }
}
