use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::Path;

/// 16 kHz, one channel, 16 bits.
const BYTES_PER_MS: u64 = 32;
/// A window of a tenth of a second, to look for the quietest place.
const WINDOW: usize = 1_600;
/// Below this, there is nothing to hear: about -60 dB.
const SILENCE: i64 = 33;

/// A piece of the sound, ready to be sent.
pub(crate) struct Cut {
    /// Milliseconds from the start of the file.
    pub from: u64,
    pub to: u64,
    pub wav: Vec<u8>,
    /// A piece with nothing in it is not sent: it would cost money and bring invented text.
    pub silent: bool,
}

/// Reads the sound piece by piece, each one cut where it is quietest near its end, so a word is not cut in two.
pub(crate) struct Sound {
    file: File,
    total: u64,
    at: u64,
    longest: u64,
}

impl Sound {
    pub fn open(path: &Path, offset: u64, longest: u64) -> io::Result<Self> {
        let file = File::open(path)?;
        let total = file.metadata()?.len() / BYTES_PER_MS;
        Ok(Self { file, total, at: offset, longest })
    }

    pub fn total(&self) -> u64 {
        self.total
    }

    pub fn next(&mut self) -> io::Result<Option<Cut>> {
        if self.at >= self.total {
            return Ok(None);
        }
        let from = self.at;
        let want = self.longest.min(self.total - from);
        let mut bytes = vec![0; usize::try_from(want * BYTES_PER_MS).map_err(io::Error::other)?];
        self.file.seek(SeekFrom::Start(from * BYTES_PER_MS))?;
        self.file.read_exact(&mut bytes)?;
        let samples: Vec<i64> =
            bytes.as_chunks::<2>().0.iter().map(|pair| i64::from(i16::from_le_bytes(*pair)).abs()).collect();
        let loud: Vec<i64> = samples.chunks(WINDOW).map(|part| part.iter().sum::<i64>() / part.len() as i64).collect();
        if from + want < self.total {
            // The last third, from the end: of two places equally quiet, the later one makes fewer pieces.
            let start = loud.len() * 2 / 3;
            let quiet = (start..loud.len()).rev().min_by_key(|at| loud[*at]).unwrap_or(loud.len() - 1);
            bytes.truncate((quiet * WINDOW + WINDOW / 2) * 2);
        }
        let length = bytes.len() as u64 / BYTES_PER_MS;
        self.at = from + length;
        let kept = usize::try_from(length).map_err(io::Error::other)? * 16 / WINDOW;
        let silent = loud[..kept.clamp(1, loud.len())].iter().all(|value| *value < SILENCE);
        Ok(Some(Cut { from, to: self.at, wav: wav(&bytes), silent }))
    }
}

fn wav(samples: &[u8]) -> Vec<u8> {
    let size = u32::try_from(samples.len()).unwrap_or(u32::MAX - 36);
    let mut out = Vec::with_capacity(samples.len() + 44);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(size + 36).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16_u32.to_le_bytes());
    out.extend_from_slice(&1_u16.to_le_bytes());
    out.extend_from_slice(&1_u16.to_le_bytes());
    out.extend_from_slice(&16_000_u32.to_le_bytes());
    out.extend_from_slice(&32_000_u32.to_le_bytes());
    out.extend_from_slice(&2_u16.to_le_bytes());
    out.extend_from_slice(&16_u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&size.to_le_bytes());
    out.extend_from_slice(samples);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_cuts_where_it_is_quiet_and_loses_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.raw");
        // Ninety seconds of noise, with a pause of half a second at 25 and at 50, and nothing at all after 70.
        let samples: Vec<u8> = (0..90 * 16_000_i32)
            .flat_map(|n| {
                let ms = n / 16;
                let quiet = (25_000..25_500).contains(&ms) || (50_000..50_500).contains(&ms) || ms >= 70_000;
                (if quiet { 0 } else { ((n % 10_007 * 7919) % 12_000 - 6_000) as i16 }).to_le_bytes()
            })
            .collect();
        std::fs::write(&path, &samples).unwrap();
        let mut sound = Sound::open(&path, 0, 30_000).unwrap();
        let mut cuts = Vec::new();
        while let Some(cut) = sound.next().unwrap() {
            cuts.push(cut);
        }
        assert!((25_000..=25_500).contains(&cuts[0].to), "{}", cuts[0].to);
        assert!((50_000..=50_500).contains(&cuts[1].to), "{}", cuts[1].to);
        assert!(cuts.windows(2).all(|pair| pair[0].to == pair[1].from) && cuts.last().unwrap().to == 90_000);
        assert!(cuts.last().unwrap().silent && !cuts[0].silent);
        let whole: Vec<u8> = cuts.iter().flat_map(|cut| cut.wav[44..].to_vec()).collect();
        assert!(whole == samples, "every sample is in one piece and only one");
        let mut late = Sound::open(&path, 89_000, 30_000).unwrap();
        assert_eq!(late.next().unwrap().map(|cut| (cut.from, cut.to)), Some((89_000, 90_000)));
        assert!(late.next().unwrap().is_none());
    }
}
