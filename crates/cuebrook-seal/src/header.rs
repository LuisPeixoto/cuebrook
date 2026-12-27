use std::io::{BufRead, Read, Seek, SeekFrom, Write};

use aws_lc_rs::aead::{Aad, CHACHA20_POLY1305, LessSafeKey, Nonce, UnboundKey};
use aws_lc_rs::hmac;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD_NO_PAD;

use crate::{Private, Public, Reader, Result, SealError, Writer, derive, random};

const VERSION: &str = "age-encryption.org/v1";
const FOR_KEY: &[u8] = b"age-encryption.org/v1/X25519";
const FOR_PASSWORD: &[u8] = b"age-encryption.org/v1/scrypt";
/// Some 256 MB and one second, for each password that someone tries.
const EFFORT: u8 = 18;
/// A file of someone else cannot ask for more than this.
const MOST_EFFORT: u8 = 20;
/// A header that is larger was not made for a person.
const LARGEST: u64 = 64 << 10;

/// What closes a file.
pub enum Lock<'a> {
    Password(&'a str),
    Key(&'a Public),
}

/// What opens one.
pub enum Opening<'a> {
    Password(&'a str),
    Key(&'a Private),
}

struct Stanza {
    words: Vec<String>,
    body: Vec<u8>,
}

/// Whether a file starts as one that is closed.
pub fn is_sealed(start: &[u8]) -> bool {
    start.starts_with(VERSION.as_bytes())
}

pub(crate) fn cipher(key: &[u8; 32]) -> LessSafeKey {
    LessSafeKey::new(UnboundKey::new(&CHACHA20_POLY1305, key).expect("the key has its size"))
}

/// The key of the file, closed with another one. That one is never used again, so its number is zero.
fn wrap(key: &[u8; 32], file: &[u8; 16]) -> Vec<u8> {
    let mut out = file.to_vec();
    cipher(key)
        .seal_in_place_append_tag(Nonce::assume_unique_for_key([0; 12]), Aad::empty(), &mut out)
        .expect("16 bytes can always be closed");
    out
}

fn unwrap(key: &[u8; 32], body: &[u8]) -> Option<[u8; 16]> {
    let mut body = <[u8; 32]>::try_from(body).ok()?;
    let nonce = Nonce::assume_unique_for_key([0; 12]);
    let file = cipher(key).open_in_place(nonce, Aad::empty(), &mut body).ok()?;
    <[u8; 16]>::try_from(&*file).ok()
}

fn stretch(password: &str, salt: &[u8], effort: u8) -> Result<[u8; 32]> {
    let how = scrypt::Params::new(effort, 8, 1, 32).map_err(|_| SealError::Damaged)?;
    let mut out = [0; 32];
    scrypt::scrypt(password.as_bytes(), &[FOR_PASSWORD, salt].concat(), &how, &mut out)
        .map_err(|_| SealError::Damaged)?;
    Ok(out)
}

fn sum(file: &[u8; 16], header: &str) -> hmac::Tag {
    let key = hmac::Key::new(hmac::HMAC_SHA256, &derive(file, &[], b"header"));
    hmac::sign(&key, header.as_bytes())
}

fn stanza(file: &[u8; 16], lock: &Lock, effort: u8) -> Result<String> {
    let encode = |bytes: &[u8]| STANDARD_NO_PAD.encode(bytes);
    let (words, body) = match lock {
        Lock::Password(password) => {
            let salt: [u8; 16] = random()?;
            (format!("scrypt {} {effort}", encode(&salt)), wrap(&stretch(password, &salt, effort)?, file))
        }
        Lock::Key(key) => {
            let once = Private::new()?;
            let share = once.public()?;
            let secret = derive(&once.with(key)?, &[share.0, key.0].concat(), FOR_KEY);
            (format!("X25519 {}", encode(&share.0)), wrap(&secret, file))
        }
    };
    Ok(format!("-> {words}\n{}\n", encode(&body)))
}

impl<W: Write> Writer<W> {
    /// Starts a file that only opens with this. It is only whole after `finish`.
    pub fn new(out: W, lock: &Lock) -> Result<Self> {
        Self::with_effort(out, lock, EFFORT)
    }

    pub(crate) fn with_effort(mut out: W, lock: &Lock, effort: u8) -> Result<Self> {
        let file: [u8; 16] = random()?;
        let header = format!("{VERSION}\n{}---", stanza(&file, lock, effort)?);
        writeln!(out, "{header} {}", STANDARD_NO_PAD.encode(sum(&file, &header)))?;
        let nonce: [u8; 16] = random()?;
        out.write_all(&nonce)?;
        Ok(Self::start(out, derive(&file, &nonce, b"payload")))
    }
}

/// The numbers and letters of base64, written in the only way that is right.
fn plain(text: &str) -> Result<Vec<u8>> {
    STANDARD_NO_PAD.decode(text).map_err(|_| SealError::Damaged)
}

fn is_word(word: &str) -> bool {
    !word.is_empty() && word.bytes().all(|byte| (33..=126).contains(&byte))
}

fn read(from: &mut impl BufRead) -> Result<(String, Vec<Stanza>, Vec<u8>)> {
    let mut from = from.take(LARGEST);
    let mut header = String::new();
    let mut line = || -> Result<String> {
        let mut line = String::new();
        from.read_line(&mut line).map_err(|error| match error.kind() {
            std::io::ErrorKind::InvalidData => SealError::Damaged,
            _ => SealError::Io(error),
        })?;
        line.strip_suffix('\n').map(str::to_owned).ok_or(SealError::Damaged)
    };
    if line()? != VERSION {
        return Err(SealError::Damaged);
    }
    header += VERSION;
    header += "\n";
    let mut all = Vec::new();
    loop {
        let next = line()?;
        if let Some(tag) = next.strip_prefix("--- ") {
            header += "---";
            if all.is_empty() {
                return Err(SealError::Damaged);
            }
            return Ok((header, all, plain(tag)?));
        }
        let words: Vec<_> = next.strip_prefix("-> ").ok_or(SealError::Damaged)?.split(' ').map(str::to_owned).collect();
        if !words.iter().all(|word| is_word(word)) {
            return Err(SealError::Damaged);
        }
        header += &format!("{next}\n");
        let mut body = Vec::new();
        loop {
            let part = line()?;
            header += &format!("{part}\n");
            if part.len() > 64 {
                return Err(SealError::Damaged);
            }
            body.extend(plain(&part)?);
            if part.len() < 64 {
                break;
            }
        }
        all.push(Stanza { words, body });
    }
}

fn open_one(one: &Stanza, opening: &Opening) -> Result<Option<[u8; 16]>> {
    let words: Vec<_> = one.words.iter().map(String::as_str).collect();
    match (opening, &words[..]) {
        (Opening::Password(password), ["scrypt", salt, effort]) => {
            let salt = plain(salt)?;
            // Written as a number is, with no zero before.
            let number: u8 = effort.parse().map_err(|_| SealError::Damaged)?;
            if salt.len() != 16 || number.to_string() != *effort || !(1..=MOST_EFFORT).contains(&number) {
                return Err(SealError::Damaged);
            }
            if one.body.len() != 32 {
                return Err(SealError::Damaged);
            }
            Ok(unwrap(&stretch(password, &salt, number)?, &one.body))
        }
        (Opening::Key(key), ["X25519", share]) => {
            let share = Public(plain(share)?.try_into().map_err(|_| SealError::Damaged)?);
            if one.body.len() != 32 {
                return Err(SealError::Damaged);
            }
            let secret = derive(&key.with(&share)?, &[share.0, key.public()?.0].concat(), FOR_KEY);
            Ok(unwrap(&secret, &one.body))
        }
        (Opening::Key(_), ["X25519", ..]) | (Opening::Password(_), ["scrypt", ..]) => Err(SealError::Damaged),
        _ => Ok(None),
    }
}

impl<R: BufRead + Seek> Reader<R> {
    /// Opens a file. Nothing of it is read before the header and the end are known to be right.
    pub fn new(mut from: R, opening: &Opening) -> Result<Self> {
        let (header, stanzas, tag) = read(&mut from)?;
        // A password is always alone, or who gets the file could not know who made it.
        if stanzas.len() > 1 && stanzas.iter().any(|one| one.words[0] == "scrypt") {
            return Err(SealError::Damaged);
        }
        let mut file = None;
        for one in &stanzas {
            file = file.or(open_one(one, opening)?);
        }
        let file = file.ok_or(SealError::Wrong)?;
        let key = hmac::Key::new(hmac::HMAC_SHA256, &derive(&file, &[], b"header"));
        hmac::verify(&key, header.as_bytes(), &tag).map_err(|_| SealError::Damaged)?;
        let mut nonce = [0; 16];
        from.read_exact(&mut nonce).map_err(|_| SealError::Damaged)?;
        let start = from.stream_position()?;
        let end = from.seek(SeekFrom::End(0))?;
        Self::start(from, &derive(&file, &nonce, b"payload"), start, end)
    }
}
