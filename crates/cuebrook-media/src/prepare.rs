//! The working files of a media: a light copy of the sound, for the engines, and the peaks, for the waveform. The file of the
//! user is read once and both come out of the same reading.

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use cuebrook_core::Millis;

use crate::tools::{Limits, MediaError, Result, Tools, arguments, input};

const AUDIO: &str = "audio.flac";
const PEAKS: &str = "peaks.bin";
const PICTURE: &str = "picture.jpg";
/// What every speech engine takes: 16 kHz, one channel.
const RATE: usize = 16_000;
const PER_SECOND: usize = 100;
const SAMPLES: usize = RATE / PER_SECOND;
const BYTES_PER_SECOND: u64 = RATE as u64 * 2;
/// Marks the file and its version; another version is simply prepared again.
const MARK: &[u8; 8] = b"CBPEAKS1";
/// The length a file declares can be wrong, so what comes out has its own limit: two days of sound.
const LONGEST: u64 = 48 * 60 * 60 * BYTES_PER_SECOND;
const PATIENCE: Duration = Duration::from_secs(12 * 60 * 60);

/// The lowest and the highest sample of one hundredth of a second, from -127 to 127.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Peak {
    pub low: i8,
    pub high: i8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Peaks(Vec<Peak>);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Prepared {
    /// Measured, not declared.
    pub duration: Millis,
}

/// Whether both working files are there and whole.
pub fn prepared(dir: &Path) -> bool {
    dir.join(AUDIO).is_file() && Peaks::read(dir).is_ok()
}

impl Tools {
    /// Prepares one track into `dir`. The files only get their names when they are whole, so a crash leaves nothing to trust.
    pub fn prepare(
        &self,
        source: &Path,
        stream: u32,
        dir: &Path,
        cancel: &AtomicBool,
        mut progress: impl FnMut(Millis),
    ) -> Result<Prepared> {
        fs::create_dir_all(dir)?;
        let fresh = dir.join(format!("{AUDIO}.new"));
        let map = format!("0:{stream}");
        // Sound that starts after the picture, or has holes, is filled with silence: the times of the text must fit the video.
        let steady: [&str; 6] = ["-af", "aresample=async=1:first_pts=0", "-ac", "1", "-ar", "16000"];
        let mut list = arguments([&"-nostdin", &"-v", &"error", &"-y", &"-i", &input(source), &"-map", &map]);
        list.extend(arguments(steady.each_ref().map(|item| item as &dyn AsRef<std::ffi::OsStr>)));
        list.extend(arguments([&"-c:a", &"flac", &"-f", &"flac", &input(&fresh), &"-map", &map]));
        list.extend(arguments(steady.each_ref().map(|item| item as &dyn AsRef<std::ffi::OsStr>)));
        list.extend(arguments([&"-f", &"s16le", &"pipe:1"]));

        let mut meter = Meter::default();
        let limits = Limits { time: PATIENCE, output: LONGEST };
        let ran = Self::stream(&self.ffmpeg, &list, limits, cancel, |piece| {
            meter.take(piece);
            progress(meter.duration());
        });
        let done = ran.and_then(|()| {
            let duration = meter.duration();
            write_whole(dir, PEAKS, &meter.finish().to_bytes())?;
            File::options().write(true).open(&fresh)?.sync_all()?;
            fs::rename(&fresh, dir.join(AUDIO))?;
            Ok(Prepared { duration })
        });
        if done.is_err() {
            let _ = fs::remove_file(&fresh);
        }
        done
    }
}

/// The small picture of a video, when it has one.
pub fn picture(dir: &Path) -> io::Result<Vec<u8>> {
    fs::read(dir.join(PICTURE))
}

impl Tools {
    /// Takes one picture of a video for the lists. The files of phones and cameras start in the dark, so it is taken a little later.
    pub fn take_picture(
        &self,
        source: &Path,
        stream: u32,
        duration: Option<Millis>,
        dir: &Path,
        cancel: &AtomicBool,
    ) -> Result<()> {
        let later = duration.map_or(0, |Millis(all)| (all / 10).min(60_000));
        let mut bytes = self.picture_at(source, stream, later, cancel)?;
        if bytes.is_empty() {
            bytes = self.picture_at(source, stream, 0, cancel)?;
        }
        if !bytes.starts_with(&[0xFF, 0xD8]) {
            return Err(MediaError::Failed("no picture".into()));
        }
        fs::create_dir_all(dir)?;
        Ok(write_whole(dir, PICTURE, &bytes)?)
    }

    /// Only frames that are whole by themselves are read: the others, right after a jump, come out grey.
    fn picture_at(&self, source: &Path, stream: u32, at: u64, cancel: &AtomicBool) -> Result<Vec<u8>> {
        let at = format!("{}.{:03}", at / 1000, at % 1000);
        let map = format!("0:{stream}");
        let list = arguments([
            &"-nostdin",
            &"-v",
            &"error",
            &"-skip_frame",
            &"nokey",
            &"-ss",
            &at,
            &"-i",
            &input(source),
            &"-map",
            &map,
            &"-frames:v",
            &"1",
            &"-vf",
            &"scale=w='min(480,iw)':h=-2,format=yuvj420p",
            &"-c:v",
            &"mjpeg",
            &"-q:v",
            &"5",
            &"-f",
            &"image2pipe",
            &"pipe:1",
        ]);
        let limits = Limits { time: Duration::from_secs(60), output: 4 << 20 };
        match Self::read(&self.ffmpeg, &list, limits, cancel) {
            Err(MediaError::Failed(_)) => Ok(Vec::new()),
            other => other,
        }
    }
}

fn write_whole(dir: &Path, name: &str, bytes: &[u8]) -> io::Result<()> {
    let fresh = dir.join(format!("{name}.new"));
    let mut file = File::create(&fresh)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    drop(file);
    fs::rename(fresh, dir.join(name))
}

/// Turns samples into peaks as they arrive, keeping only the peaks.
#[derive(Default)]
struct Meter {
    peaks: Vec<Peak>,
    low: i16,
    high: i16,
    samples: usize,
    /// The first half of a sample that was cut between two pieces.
    half: Option<u8>,
}

impl Meter {
    fn take(&mut self, mut piece: &[u8]) {
        if let (Some(first), [second, rest @ ..]) = (self.half, piece) {
            self.sample(i16::from_le_bytes([first, *second]));
            self.half = None;
            piece = rest;
        }
        let (pairs, rest) = piece.as_chunks::<2>();
        for pair in pairs {
            self.sample(i16::from_le_bytes(*pair));
        }
        if let [first] = rest {
            self.half = Some(*first);
        }
    }

    fn sample(&mut self, value: i16) {
        self.low = self.low.min(value);
        self.high = self.high.max(value);
        self.samples += 1;
        if self.samples == SAMPLES {
            self.close();
        }
    }

    fn close(&mut self) {
        // From 16 bits to 8, rounding away from zero so a quiet sound still shows.
        let small = |value: i16| {
            let size = (u32::from(value.unsigned_abs()) * 127).div_ceil(32_768).min(127);
            let size = i8::try_from(size).unwrap_or(i8::MAX);
            if value < 0 { -size } else { size }
        };
        self.peaks.push(Peak { low: small(self.low), high: small(self.high) });
        (self.low, self.high, self.samples) = (0, 0, 0);
    }

    fn duration(&self) -> Millis {
        Millis((self.peaks.len() * 1000 / PER_SECOND + self.samples * 1000 / RATE) as u64)
    }

    fn finish(mut self) -> Peaks {
        if self.samples > 0 {
            self.close();
        }
        Peaks(self.peaks)
    }
}

impl Peaks {
    pub fn read(dir: &Path) -> io::Result<Self> {
        let bytes = fs::read(dir.join(PEAKS))?;
        let wrong = || io::Error::from(io::ErrorKind::InvalidData);
        let rest = bytes.strip_prefix(MARK).ok_or_else(wrong)?;
        let (count, rest) = rest.split_first_chunk::<8>().ok_or_else(wrong)?;
        if u64::from_le_bytes(*count).checked_mul(2) != Some(rest.len() as u64) {
            return Err(wrong());
        }
        let peaks =
            rest.as_chunks::<2>().0.iter().map(|[low, high]| Peak { low: low.cast_signed(), high: high.cast_signed() });
        Ok(Self(peaks.collect()))
    }

    fn to_bytes(&self) -> Vec<u8> {
        let mut bytes = MARK.to_vec();
        bytes.extend_from_slice(&(self.0.len() as u64).to_le_bytes());
        bytes.extend(self.0.iter().flat_map(|peak| [peak.low.cast_unsigned(), peak.high.cast_unsigned()]));
        bytes
    }

    /// The part between two moments in `width` columns, which is what a waveform draws. No peak is ever left out of a column.
    pub fn columns(&self, from: Millis, to: Millis, width: usize) -> Vec<Peak> {
        let at = |Millis(value): Millis| {
            usize::try_from(value).unwrap_or(usize::MAX).saturating_mul(PER_SECOND).div_ceil(1000).min(self.0.len())
        };
        let part = &self.0[at(from)..at(to).max(at(from))];
        let width = width.min(part.len());
        (0..width)
            .map(|column| {
                let piece = &part[column * part.len() / width..(column + 1) * part.len() / width];
                let low = piece.iter().map(|peak| peak.low).min().unwrap_or(0);
                Peak { low, high: piece.iter().map(|peak| peak.high).max().unwrap_or(0) }
            })
            .collect()
    }

    /// The loudest moment in decibels below the limit of the file, or none when there is only silence.
    pub fn loudest(&self) -> Option<f32> {
        let most = self.0.iter().map(|peak| peak.high.unsigned_abs().max(peak.low.unsigned_abs())).max()?;
        (most > 0).then(|| 20.0 * (f32::from(most) / 127.0).log10())
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::tools::built;

    fn fixture(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name)
    }

    #[test]
    fn a_video_becomes_light_audio_and_peaks_and_stays_the_same() {
        let dir = tempfile::tempdir().unwrap();
        let before = fs::read(fixture("two-tracks.mkv")).unwrap();
        assert!(!prepared(dir.path()));
        let mut seen = Vec::new();
        let source = fixture("two-tracks.mkv");
        let never = AtomicBool::new(false);
        let done = built().prepare(&source, 2, dir.path(), &never, |at| seen.push(at)).unwrap();
        assert!((1_950..=2_100).contains(&done.duration.0), "{:?}", done.duration);
        assert!(seen.is_sorted() && seen.last() == Some(&done.duration));
        assert!(prepared(dir.path()));
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 2, "no temporary file stays");
        assert_eq!(fs::read(source).unwrap(), before);

        let copy = built().examine(&dir.path().join(AUDIO), cuebrook_core::Format::Flac, &never).unwrap();
        assert_eq!((copy.probe.audio[0].sample_rate, copy.probe.audio[0].channels), (16_000, 1));
        let loudest = Peaks::read(dir.path()).unwrap().loudest().unwrap();
        // The volumedetect filter of the full FFmpeg says -12.3 dB for this track.
        assert!((loudest + 12.3).abs() < 0.3, "{loudest}");
    }

    #[test]
    fn a_video_gives_a_small_picture() {
        let dir = tempfile::tempdir().unwrap();
        let never = AtomicBool::new(false);
        for name in ["clip.mp4", "clip.mkv", "clip.mov", "clip.avi", "clip.webm", "clip.mpg", "clip.m4v", "clip.ts"] {
            built().take_picture(&fixture(name), 0, Some(Millis(2_000)), dir.path(), &never).unwrap();
            assert!(picture(dir.path()).unwrap().len() > 500, "{name}");
        }
        assert!(built().take_picture(&fixture("tone.mp3"), 0, None, dir.path(), &never).is_err());
    }

    #[test]
    fn cancelling_or_failing_leaves_nothing_behind() {
        let dir = tempfile::tempdir().unwrap();
        let stop = AtomicBool::new(true);
        let cancelled = built().prepare(&fixture("clip.mp4"), 1, dir.path(), &stop, |_| {});
        assert!(matches!(cancelled, Err(MediaError::Cancelled)));
        let wrong = built().prepare(&fixture("clip.mp4"), 7, dir.path(), &AtomicBool::new(false), |_| {});
        assert!(matches!(wrong, Err(MediaError::Failed(_))));
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
    }

    #[test]
    fn pieces_of_any_size_give_the_same_peaks() {
        let bytes: Vec<u8> = (0..5_000_i32).flat_map(|n| ((n * 37 % 30_000 - 15_000) as i16).to_le_bytes()).collect();
        let peaks = |size: usize| {
            let mut meter = Meter::default();
            bytes.chunks(size).for_each(|piece| meter.take(piece));
            assert_eq!(meter.duration(), Millis(312));
            meter.finish()
        };
        let whole = peaks(bytes.len());
        assert_eq!(whole.0.len(), 32);
        for size in [1, 3, 7, 1024] {
            assert_eq!(peaks(size), whole, "{size}");
        }
    }

    #[test]
    fn a_column_shows_the_loudest_of_what_it_covers() {
        let mut peaks = vec![Peak { low: 0, high: 0 }; 1_000];
        peaks[777] = Peak { low: -90, high: 100 };
        let peaks = Peaks(peaks);
        let columns = peaks.columns(Millis(0), Millis(10_000), 7);
        assert_eq!(columns.len(), 7);
        assert_eq!(columns.iter().filter(|peak| (peak.low, peak.high) == (-90, 100)).count(), 1);
        assert_eq!(peaks.columns(Millis(7_770), Millis(7_780), 50), [Peak { low: -90, high: 100 }]);
        assert!(peaks.columns(Millis(5), Millis(0), 50).is_empty());
        assert!(peaks.columns(Millis(90_000), Millis(99_000), 50).is_empty());
    }

    #[test]
    fn a_file_of_peaks_that_was_cut_is_not_trusted() {
        let dir = tempfile::tempdir().unwrap();
        let bytes = Peaks(vec![Peak { low: -1, high: 1 }; 10]).to_bytes();
        for bad in [&bytes[..bytes.len() - 1], &bytes[..9], b"", b"CBPEAKS0aaaaaaaa"] {
            fs::write(dir.path().join(PEAKS), bad).unwrap();
            assert!(Peaks::read(dir.path()).is_err());
        }
    }
}
