//! Two things FFmpeg does not say: that a file is protected, and that it ends before it should. Both are written in the
//! structure of the file, so they are read there, without decoding anything.

use std::io::{self, Read, Seek, SeekFrom};

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Structure {
    pub protected: bool,
    pub ends_early: bool,
}

/// The names that protected tracks have in MP4, M4V, M4A and MOV: common encryption, then the one of the iTunes store.
const PROTECTED: [&[u8; 4]; 4] = [b"encv", b"enca", b"drms", b"drmi"];
/// The two objects that announce protection in WMA.
const PROTECTED_ASF: [[u8; 16]; 2] = [
    [0xFB, 0xB3, 0x11, 0x22, 0x23, 0xBD, 0xD2, 0x11, 0xB4, 0xB7, 0x00, 0xA0, 0xC9, 0x55, 0xFC, 0x6E],
    [0x14, 0xE6, 0x8A, 0x29, 0x22, 0x26, 0x17, 0x4C, 0xB9, 0x35, 0xDA, 0xE0, 0x7E, 0xE9, 0x28, 0x9C],
];
const ASF: [u8; 4] = [0x30, 0x26, 0xB2, 0x75];
/// A real file has some dozens of boxes in the levels that are read here. A hostile one does not make us read for ever.
const MOST_BOXES: usize = 10_000;
/// moov, trak, mdia, minf, stbl, stsd and the track inside it.
const DEEPEST: u8 = 6;

pub fn read(file: &mut (impl Read + Seek), size: u64) -> io::Result<Structure> {
    let mut start = Vec::new();
    file.seek(SeekFrom::Start(0))?;
    file.take(64 * 1024).read_to_end(&mut start)?;
    if start.starts_with(&ASF) {
        let protected = PROTECTED_ASF.iter().any(|mark| start.windows(16).any(|piece| piece == mark));
        return Ok(Structure { protected, ends_early: false });
    }
    let first = start.get(4..8);
    if !matches!(first, Some(b"ftyp" | b"moov" | b"mdat" | b"wide" | b"free" | b"skip")) {
        return Ok(Structure::default());
    }
    let mut found = Structure::default();
    let mut left = MOST_BOXES;
    boxes(file, (0, size), 0, &mut left, &mut found)?;
    Ok(found)
}

fn boxes(
    file: &mut (impl Read + Seek),
    (mut at, end): (u64, u64),
    depth: u8,
    left: &mut usize,
    found: &mut Structure,
) -> io::Result<()> {
    let top = depth == 0;
    while end.saturating_sub(at) >= 8 && *left > 0 {
        *left -= 1;
        file.seek(SeekFrom::Start(at))?;
        let mut head = [0; 8];
        file.read_exact(&mut head)?;
        let kind: [u8; 4] = head[4..].try_into().expect("four bytes");
        let mut header = 8;
        let length = match u32::from_be_bytes(head[..4].try_into().expect("four bytes")) {
            0 => end - at,
            1 => {
                let mut long = [0; 8];
                if end - at < 16 {
                    found.ends_early |= top;
                    return Ok(());
                }
                file.read_exact(&mut long)?;
                header = 16;
                u64::from_be_bytes(long)
            }
            short => u64::from(short),
        };
        if length < header {
            return Ok(());
        }
        let next = at.saturating_add(length);
        if next > end {
            found.ends_early |= top;
        }
        let inside = (at + header, next.min(end));
        match &kind {
            b"moov" | b"trak" | b"mdia" | b"minf" | b"stbl" if depth < DEEPEST => {
                boxes(file, inside, depth + 1, left, found)?
            }
            // Four bytes of version and four of count come before the list of tracks.
            b"stsd" if depth < DEEPEST => boxes(file, (inside.0 + 8, inside.1), depth + 1, left, found)?,
            _ => found.protected |= !top && PROTECTED.contains(&&kind),
        }
        at = next;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::*;

    fn read_bytes(bytes: &[u8]) -> Structure {
        read(&mut Cursor::new(bytes), bytes.len() as u64).unwrap()
    }

    fn boxed(kind: &[u8; 4], inside: &[u8]) -> Vec<u8> {
        let mut all = u32::try_from(inside.len() + 8).unwrap().to_be_bytes().to_vec();
        all.extend_from_slice(kind);
        all.extend_from_slice(inside);
        all
    }

    #[test]
    fn a_track_of_the_store_is_protected() {
        for (entry, expected) in [(b"drmi", true), (b"avc1", false)] {
            let list = [&[0; 8][..], &boxed(entry, &[0; 20])].concat();
            let track = [b"stsd", b"stbl", b"minf", b"mdia", b"trak", b"moov"]
                .iter()
                .fold(list, |inside, kind| boxed(kind, &inside));
            let file = [boxed(b"ftyp", b"M4V "), track].concat();
            assert_eq!(read_bytes(&file).protected, expected);
        }
    }

    #[test]
    fn protected_wma_is_recognised() {
        let mut file = [&ASF[..], &[0; 40]].concat();
        assert!(!read_bytes(&file).protected);
        file.extend_from_slice(&PROTECTED_ASF[0]);
        assert!(read_bytes(&file).protected);
    }

    #[test]
    fn hostile_sizes_neither_hang_nor_break() {
        for file in [
            &b""[..],
            b"\0\0\0\0ftyp",
            b"\0\0\0\x07ftypabcd",
            b"\0\0\0\x01ftyp\xff\xff\xff\xff\xff\xff\xff\xffxx",
            b"\0\0\0\x01mdat\0",
        ] {
            read_bytes(file);
        }
        let deep = (0..5_000).fold(Vec::new(), |inside, _| boxed(b"trak", &inside));
        read_bytes(&[boxed(b"ftyp", b""), deep].concat());
    }
}
