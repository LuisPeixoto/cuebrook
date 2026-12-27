//! The working files of a media: a light copy of the sound, for the engines, and the peaks, for the waveform. The file of the
//! user is read once and both come out of the same reading.

use std::fs::{self, File};
use std::io::{self, BufWriter, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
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

/// The peaks as they are in the file: one byte for the lowest and one for the highest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Peaks(Vec<[u8; 2]>);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Prepared {
    /// Measured, not declared.
    pub duration: Millis,
}

/// The light copy of the sound of a media.
pub fn light_copy(dir: &Path) -> PathBuf {
    dir.join(AUDIO)
}

/// Whether both working files are there and whole.
pub fn prepared(dir: &Path) -> bool {
    dir.join(AUDIO).is_file() && Peaks::open(dir).is_ok()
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
        let fresh_peaks = dir.join(format!("{PEAKS}.new"));
        let done = self.light_copy(source, stream, &fresh, cancel, &mut progress).and_then(|()| {
            let duration = self.measure(&fresh, &fresh_peaks, cancel)?;
            progress(duration);
            fs::rename(&fresh_peaks, dir.join(PEAKS))?;
            File::options().write(true).open(&fresh)?.sync_all()?;
            fs::rename(&fresh, dir.join(AUDIO))?;
            Ok(Prepared { duration })
        });
        if done.is_err() {
            let _ = fs::remove_file(&fresh);
            let _ = fs::remove_file(&fresh_peaks);
        }
        done
    }

    /// One output and never two. With two, the threads of FFmpeg 9.0.3 sometimes end up all waiting for each other: twice in a
    /// thousand short files, and for ever.
    fn light_copy(
        &self,
        source: &Path,
        stream: u32,
        out: &Path,
        cancel: &AtomicBool,
        progress: &mut impl FnMut(Millis),
    ) -> Result<()> {
        let map = format!("0:{stream}");
        let list = arguments([
            &"-nostdin",
            &"-v",
            &"error",
            &"-y",
            &"-progress",
            &"pipe:1",
            &"-stats_period",
            &"0.25",
            &"-i",
            &input(source),
            &"-map",
            &map,
            // Sound that starts after the picture, or has holes, is filled with silence: the times of the text must fit the video.
            &"-af",
            &"aresample=async=1:first_pts=0",
            &"-ac",
            &"1",
            &"-ar",
            &"16000",
            &"-c:a",
            &"flac",
            // Without this, a source with decimals becomes 24 bits: larger than the sound with no compression at all.
            &"-sample_fmt",
            &"s16",
            // By itself it writes tiny blocks: twelve times slower and six times larger.
            &"-frame_size",
            &"4096",
            &"-f",
            &"flac",
            &input(out),
        ]);
        let mut said = Progress::default();
        // It says some lines four times in a second. The limit only stops a program that lost its mind.
        let limits = Limits { time: PATIENCE, output: 1 << 30 };
        Self::stream(&self.ffmpeg, &list, limits, cancel, |piece| said.take(piece, progress))
    }

    /// Reads the light copy once more, which takes a moment, and writes the peaks.
    fn measure(&self, audio: &Path, out: &Path, cancel: &AtomicBool) -> Result<Millis> {
        let list = arguments([&"-nostdin", &"-v", &"error", &"-i", &input(audio), &"-f", &"s16le", &"pipe:1"]);
        let mut file = BufWriter::new(File::create(out)?);
        // The count goes in its place at the end. Until then the file says zero, and nobody trusts it.
        file.write_all(MARK)?;
        file.write_all(&[0; 8])?;
        let mut meter = Meter::new(file);
        let limits = Limits { time: PATIENCE, output: LONGEST };
        Self::stream(&self.ffmpeg, &list, limits, cancel, |piece| meter.take(piece))?;
        let duration = meter.duration();
        let (count, file) = meter.finish()?;
        let mut file = file.into_inner().map_err(io::IntoInnerError::into_error)?;
        file.seek(SeekFrom::Start(MARK.len() as u64))?;
        file.write_all(&count.to_le_bytes())?;
        file.sync_all()?;
        Ok(duration)
    }
}

impl Tools {
    /// The light copy as raw samples, which is how an engine reads it. It only gets its name when it is whole.
    pub fn raw_sound(&self, dir: &Path, out: &Path, cancel: &AtomicBool) -> Result<()> {
        let fresh = out.with_extension("new");
        let source = dir.join(AUDIO);
        let list = arguments([
            &"-nostdin",
            &"-v",
            &"error",
            &"-y",
            &"-i",
            &input(&source),
            &"-f",
            &"s16le",
            &"-ar",
            &"16000",
            &"-ac",
            &"1",
            &input(&fresh),
        ]);
        let ran = Self::read(&self.ffmpeg, &list, Limits { time: Duration::from_secs(60 * 60), output: 4096 }, cancel);
        let done = ran.and_then(|_| Ok(fs::rename(&fresh, out)?));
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

/// Reads how far FFmpeg is, from the lines it writes about itself.
#[derive(Default)]
pub(crate) struct Progress {
    rest: Vec<u8>,
    last: u64,
}

impl Progress {
    pub(crate) fn take(&mut self, piece: &[u8], progress: &mut impl FnMut(Millis)) {
        self.rest.extend_from_slice(piece);
        while let Some(at) = self.rest.iter().position(|byte| *byte == b'\n') {
            let line: Vec<u8> = self.rest.drain(..=at).collect();
            let time =
                String::from_utf8_lossy(&line).trim().strip_prefix("out_time_us=").and_then(|value| value.parse().ok());
            // It says "N/A" at the start, and can go back a little at the end.
            if let Some(time) = time.map(|time: u64| time / 1000).filter(|time| *time > self.last) {
                self.last = time;
                progress(Millis(time));
            }
        }
    }
}

/// Turns samples into peaks and writes them as they arrive, so four hours take the same memory as ten minutes.
struct Meter<W: Write> {
    out: W,
    count: u64,
    /// The first fault of the disk. It is told at the end, when the program that sends the samples has stopped.
    fault: Option<io::Error>,
    low: i16,
    high: i16,
    samples: usize,
    /// The first half of a sample that was cut between two pieces.
    half: Option<u8>,
}

impl<W: Write> Meter<W> {
    fn new(out: W) -> Self {
        Self { out, count: 0, fault: None, low: 0, high: 0, samples: 0, half: None }
    }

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
        let peak = [small(self.low).cast_unsigned(), small(self.high).cast_unsigned()];
        if let Err(error) = self.out.write_all(&peak) {
            self.fault.get_or_insert(error);
        }
        self.count += 1;
        (self.low, self.high, self.samples) = (0, 0, 0);
    }

    fn duration(&self) -> Millis {
        Millis(self.count * 1000 / PER_SECOND as u64 + (self.samples * 1000 / RATE) as u64)
    }

    fn finish(mut self) -> io::Result<(u64, W)> {
        if self.samples > 0 {
            self.close();
        }
        self.fault.map_or(Ok((self.count, self.out)), Err)
    }
}

impl Peaks {
    /// Opens the file and says how many peaks it has, when it is whole.
    fn open(dir: &Path) -> io::Result<(File, usize)> {
        let mut file = File::open(dir.join(PEAKS))?;
        let mut head = [0; 16];
        file.read_exact(&mut head)?;
        let (mark, count) = head.split_at(MARK.len());
        let count = u64::from_le_bytes(count.try_into().expect("eight bytes"));
        let whole = count.checked_mul(2).and_then(|bytes| bytes.checked_add(16)) == Some(file.metadata()?.len());
        if mark != MARK || !whole || count == 0 {
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok((file, usize::try_from(count).map_err(|_| io::ErrorKind::InvalidData)?))
    }

    pub fn read(dir: &Path) -> io::Result<Self> {
        let (mut file, count) = Self::open(dir)?;
        let mut peaks = vec![[0; 2]; count];
        file.read_exact(peaks.as_flattened_mut())?;
        Ok(Self(peaks))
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
                let low = piece.iter().map(|[low, _]| low.cast_signed()).min().unwrap_or(0);
                Peak { low, high: piece.iter().map(|[_, high]| high.cast_signed()).max().unwrap_or(0) }
            })
            .collect()
    }

    /// The loudest moment in decibels below the limit of the file, or none when there is only silence.
    pub fn loudest(&self) -> Option<f32> {
        let most = self.0.as_flattened().iter().map(|value| value.cast_signed().unsigned_abs()).max()?;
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
        assert_eq!(seen.last(), Some(&done.duration));
        assert!(seen.iter().all(|at| at.0 <= done.duration.0 + 100), "{seen:?}");
        assert!(prepared(dir.path()));
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 2, "no temporary file stays");
        assert_eq!(fs::read(source).unwrap(), before);

        let copy = built().examine(&dir.path().join(AUDIO), cuebrook_core::Format::Flac, &never).unwrap();
        let sound = &copy.probe.audio[0];
        assert_eq!((sound.sample_rate, sound.channels, sound.bits), (16_000, 1, Some(16)));
        assert!(copy.size < done.duration.0 * 32, "smaller than the sound with no compression");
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
            let mut meter = Meter::new(Vec::new());
            bytes.chunks(size).for_each(|piece| meter.take(piece));
            assert_eq!(meter.duration(), Millis(312));
            meter.finish().unwrap()
        };
        let whole = peaks(bytes.len());
        assert_eq!((whole.0, whole.1.len()), (32, 64));
        for size in [1, 3, 7, 1024] {
            assert_eq!(peaks(size), whole, "{size}");
        }
    }

    #[test]
    fn a_column_shows_the_loudest_of_what_it_covers() {
        let mut peaks = vec![[0; 2]; 1_000];
        peaks[777] = [(-90_i8).cast_unsigned(), 100];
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
        let bytes = [&MARK[..], &3_u64.to_le_bytes(), &[1; 6]].concat();
        fs::write(dir.path().join(PEAKS), &bytes).unwrap();
        assert_eq!(Peaks::read(dir.path()).unwrap().0.len(), 3);
        let unfinished = [&MARK[..], &[0; 8], &[1; 6]].concat();
        for bad in [&unfinished[..], &bytes[..bytes.len() - 1], &bytes[..9], b"", b"CBPEAKS0aaaaaaaa"] {
            fs::write(dir.path().join(PEAKS), bad).unwrap();
            assert!(Peaks::read(dir.path()).is_err());
        }
    }
}
