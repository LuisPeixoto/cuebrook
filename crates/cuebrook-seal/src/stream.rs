use std::io::{self, Read, Seek, SeekFrom, Write};

use aws_lc_rs::aead::{Aad, LessSafeKey, Nonce};

use crate::header::cipher;
use crate::{Result, SealError};

const PIECE: usize = 64 << 10;
const TAG: usize = 16;

fn nonce(count: u64, last: bool) -> Nonce {
    let mut out = [0; 12];
    out[3..11].copy_from_slice(&count.to_be_bytes());
    out[11] = u8::from(last);
    Nonce::assume_unique_for_key(out)
}

/// Closes what is written, in pieces. The last one says that it is the last, so a file that was cut is noticed.
pub struct Writer<W: Write> {
    out: W,
    key: LessSafeKey,
    piece: Vec<u8>,
    count: u64,
}

impl<W: Write> Writer<W> {
    pub(crate) fn start(out: W, key: [u8; 32]) -> Self {
        Self { out, key: cipher(&key), piece: Vec::with_capacity(PIECE + TAG), count: 0 }
    }

    fn close(&mut self, last: bool) -> io::Result<()> {
        self.key
            .seal_in_place_append_tag(nonce(self.count, last), Aad::empty(), &mut self.piece)
            .map_err(|_| io::Error::other("a piece was not closed"))?;
        self.out.write_all(&self.piece)?;
        self.piece.clear();
        self.count += 1;
        Ok(())
    }

    /// Writes the last piece, and gives back what is under it.
    pub fn finish(mut self) -> io::Result<W> {
        self.close(true)?;
        self.out.flush()?;
        Ok(self.out)
    }
}

impl<W: Write> Write for Writer<W> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        // A full piece waits, because it can be the last one.
        if self.piece.len() == PIECE {
            self.close(false)?;
        }
        let size = bytes.len().min(PIECE - self.piece.len());
        self.piece.extend_from_slice(&bytes[..size]);
        Ok(size)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.out.flush()
    }
}

/// Reads any part of a closed file. A piece that was changed is an error, and never something else to read.
pub struct Reader<R> {
    from: R,
    key: LessSafeKey,
    start: u64,
    /// Pieces, and the size of what is inside.
    pieces: u64,
    length: u64,
    at: u64,
    /// The piece that is open now.
    open: Option<(u64, Vec<u8>)>,
}

impl<R: Read + Seek> Reader<R> {
    pub(crate) fn start(from: R, key: &[u8; 32], start: u64, end: u64) -> Result<Self> {
        let closed = end - start;
        let whole = (PIECE + TAG) as u64;
        let pieces = closed.div_ceil(whole);
        let length = closed.checked_sub(pieces * TAG as u64).ok_or(SealError::Damaged)?;
        if pieces == 0 {
            return Err(SealError::Damaged);
        }
        let mut reader = Self { from, key: cipher(key), start, pieces, length, at: 0, open: None };
        // The last piece says that the size is right. An empty one is only right when it is alone.
        let last = reader.piece(pieces - 1).map_err(|_| SealError::Damaged)?;
        if last.is_empty() && pieces > 1 {
            return Err(SealError::Damaged);
        }
        Ok(reader)
    }

    pub fn length(&self) -> u64 {
        self.length
    }

    fn piece(&mut self, at: u64) -> io::Result<&[u8]> {
        if self.open.as_ref().is_none_or(|(open, _)| *open != at) {
            self.open = None;
            let whole = (PIECE + TAG) as u64;
            self.from.seek(SeekFrom::Start(self.start + at * whole))?;
            let mut bytes = Vec::with_capacity(PIECE + TAG);
            (&mut self.from).take(whole).read_to_end(&mut bytes)?;
            let last = at + 1 == self.pieces;
            let size = self
                .key
                .open_in_place(nonce(at, last), Aad::empty(), &mut bytes)
                .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "a piece was changed"))?
                .len();
            bytes.truncate(size);
            self.open = Some((at, bytes));
        }
        Ok(self.open.as_ref().map(|(_, bytes)| bytes.as_slice()).unwrap_or_default())
    }
}

impl<R: Read + Seek> Read for Reader<R> {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        if self.at >= self.length || into.is_empty() {
            return Ok(0);
        }
        let place = usize::try_from(self.at % PIECE as u64).unwrap_or(0);
        let piece = &self.piece(self.at / PIECE as u64)?[place..];
        let size = piece.len().min(into.len());
        into[..size].copy_from_slice(&piece[..size]);
        self.at += size as u64;
        Ok(size)
    }
}

impl<R: Read + Seek> Seek for Reader<R> {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        let place = match to {
            SeekFrom::Start(at) => Some(at),
            SeekFrom::End(by) => self.length.checked_add_signed(by),
            SeekFrom::Current(by) => self.at.checked_add_signed(by),
        };
        self.at = place.ok_or_else(|| io::Error::from(io::ErrorKind::InvalidInput))?;
        Ok(self.at)
    }
}

#[cfg(test)]
mod tests {
    use std::io::{BufReader, Cursor};

    use super::*;
    use crate::{Lock, Opening, Private, is_sealed};

    fn closed(bytes: &[u8], lock: &Lock) -> Vec<u8> {
        let mut writer = Writer::with_effort(Vec::new(), lock, 4).unwrap();
        writer.write_all(bytes).unwrap();
        writer.finish().unwrap()
    }

    fn opened(bytes: &[u8], opening: &Opening) -> Result<Vec<u8>> {
        let mut reader = Reader::new(BufReader::new(Cursor::new(bytes)), opening)?;
        let mut out = Vec::new();
        reader.read_to_end(&mut out)?;
        Ok(out)
    }

    #[test]
    fn what_is_closed_opens_with_the_same_and_with_nothing_else() {
        let (key, other) = (Private::new().unwrap(), Private::new().unwrap());
        let public = key.public().unwrap();
        for size in [0, 1, PIECE - 1, PIECE, PIECE + 1, PIECE * 2, PIECE * 2 + 77] {
            let bytes: Vec<u8> = (0..size).map(|at| u8::try_from(at % 251).unwrap()).collect();
            for (lock, right, wrong) in [
                (Lock::Password("ção 1"), Opening::Password("ção 1"), Opening::Password("ção 2")),
                (Lock::Key(&public), Opening::Key(&key), Opening::Key(&other)),
            ] {
                let file = closed(&bytes, &lock);
                assert!(is_sealed(&file) && opened(&file, &right).unwrap() == bytes, "{size}");
                assert!(matches!(opened(&file, &wrong), Err(SealError::Wrong)));
            }
            let file = closed(&bytes, &Lock::Key(&public));
            assert!(matches!(opened(&file, &Opening::Password("x")), Err(SealError::Wrong)));
        }
    }

    #[test]
    fn a_change_in_any_place_is_noticed() {
        let key = Private::new().unwrap();
        let bytes = vec![7; PIECE + 100];
        let file = closed(&bytes, &Lock::Key(&key.public().unwrap()));
        let opening = Opening::Key(&key);
        // All of the header, and some places of the rest.
        for at in (0..220).chain((220..file.len()).step_by(4_999)).chain([file.len() - 1]) {
            let mut bad = file.clone();
            bad[at] ^= 1;
            assert!(opened(&bad, &opening).is_err(), "{at}");
        }
        for size in [0, 10, 150, 220, PIECE + 200, file.len() - 101, file.len() - 1] {
            assert!(opened(&file[..size], &opening).is_err(), "cut at {size}");
        }
        assert!(opened(&[&file[..], b"x"].concat(), &opening).is_err());
    }

    #[test]
    fn any_part_can_be_read() {
        let bytes: Vec<u8> = (0..200_000_u32).map(|at| at.to_le_bytes()[0] ^ at.to_le_bytes()[1]).collect();
        let file = closed(&bytes, &Lock::Password("a"));
        let mut reader = Reader::new(BufReader::new(Cursor::new(&file)), &Opening::Password("a")).unwrap();
        assert_eq!(reader.length(), 200_000);
        for (at, size) in [(199_990, 10), (0, 5), (PIECE - 3, 6), (131_070, 60_000)] {
            reader.seek(SeekFrom::Start(at as u64)).unwrap();
            let mut part = vec![0; size];
            reader.read_exact(&mut part).unwrap();
            assert!(part == bytes[at..at + size]);
        }
        reader.seek(SeekFrom::End(-1)).unwrap();
        assert_eq!(reader.read_to_end(&mut Vec::new()).unwrap(), 1);
        assert!(reader.seek(SeekFrom::Current(-300_000)).is_err());
    }

    #[test]
    fn a_file_cannot_ask_for_all_the_memory() {
        let file = closed(b"a", &Lock::Password("a"));
        let at = file.iter().position(|byte| *byte == b'\n').unwrap() + 1;
        let end = at + file[at..].iter().position(|byte| *byte == b'\n').unwrap();
        let line = String::from_utf8(file[at..end].to_vec()).unwrap();
        for effort in ["30", "21", "0", "04", "+4", "-1", "x"] {
            let bad = [&file[..at], line.replace(" 4", &format!(" {effort}")).as_bytes(), &file[end..]].concat();
            assert!(matches!(opened(&bad, &Opening::Password("a")), Err(SealError::Damaged)), "{effort}");
        }
    }
}
