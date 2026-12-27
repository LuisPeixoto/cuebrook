//! The steps of a treatment that FFmpeg does. Between one step and the next the sound is raw, with 32-bit floats, so nothing is lost and
//! everyone reads it.

use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use cuebrook_core::Treatment;

use crate::sound::{FULL, Measured, Meter, equalizer};
use crate::tools::{Limits, MediaError, Result, Tools, arguments, input};

const PATIENCE: Duration = Duration::from_secs(12 * 60 * 60);

/// A raw sound in the disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Raw {
    pub file: PathBuf,
    pub rate: u32,
    pub channels: usize,
}

impl Raw {
    pub fn at(file: &Path, rate: u32, channels: usize) -> Self {
        Self { file: file.to_owned(), rate, channels }
    }

    pub fn length(&self) -> Result<u64> {
        Ok(fs::metadata(&self.file)?.len() * 1_000 / (u64::from(self.rate) * self.channels.max(1) as u64 * 4))
    }

    /// Reads it once and says what it is made of. It has to be at [`FULL`].
    pub fn measure(&self, cancel: &AtomicBool) -> Result<Measured> {
        let mut meter = Meter::new(self.channels);
        let mut file = File::open(&self.file)?;
        let mut piece = vec![0; 1 << 18];
        loop {
            if cancel.load(Ordering::Relaxed) {
                return Err(MediaError::Cancelled);
            }
            match file.read(&mut piece)? {
                0 => return Ok(meter.finish()),
                size => meter.take(&piece[..size]),
            }
        }
    }
}

/// A source of a recording: raw sound at [`FULL`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recorded {
    pub file: PathBuf,
    pub channels: usize,
    /// 32-bit floats, and not 16 bits.
    pub fine: bool,
    pub title: String,
}

/// How a sound is written for people.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SoundFile {
    /// Without loss, and half of the size.
    Flac,
    Wav,
    Mp3,
}

impl SoundFile {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Flac => "flac",
            Self::Wav => "wav",
            Self::Mp3 => "mp3",
        }
    }
}

/// What is done before anything is cut: the echo of the room and the equaliser. `voice` is the volume of the sound, in LUFS.
pub fn tone_filters(treatment: &Treatment, voice: Option<f32>) -> Vec<String> {
    let mut list = Vec::new();
    if treatment.reverb {
        // The echo is what stays between the words, much lower than them. It is taken down there, and the words are not touched.
        let line = 10_f32.powf((voice.unwrap_or(-24.0) - 15.0) / 20.0).clamp(0.000_1, 0.5);
        list.push(format!("agate=threshold={line:.5}:ratio=2.5:range=0.12:attack=4:release=90:knee=4:detection=rms"));
    }
    list.extend(treatment.equalizer.iter().flat_map(equalizer));
    list
}

/// What is done at the end: the speed, the pitch and the volume. The first number is the rate at which the raw sound has to be read, because a
/// sound read faster is higher. `gain` is in decibels.
pub fn last_filters(treatment: &Treatment, gain: f32) -> (u32, Vec<String>) {
    let mut list = Vec::new();
    let ratio = 2_f64.powf(f64::from(treatment.pitch.unwrap_or(0)) / 12.0);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "from half to twice of 48 kHz")]
    let rate = (f64::from(FULL) * ratio).round() as u32;
    if rate != FULL {
        list.push(format!("aresample={FULL}"));
    }
    let speed = f64::from(treatment.speed.unwrap_or(1.0)) / ratio;
    if (speed - 1.0).abs() > 0.000_5 {
        list.push(format!("atempo={speed:.6}"));
    }
    if gain.abs() >= 0.05 {
        list.push(format!("volume={gain:.2}dB"));
        // Only what would pass of the top is held, a decibel below it.
        list.push("alimiter=limit=0.891:attack=5:release=60:level=0".to_owned());
    }
    (rate, list)
}

impl Tools {
    /// Reads a track to raw sound. A track that begins after the picture, or that has holes, gets silence there: the times are the ones of
    /// the video.
    pub fn to_raw(
        &self,
        source: &Path,
        stream: u32,
        into: Raw,
        filters: &[String],
        cancel: &AtomicBool,
    ) -> Result<Raw> {
        let chain = chain(std::iter::once("aresample=async=1:first_pts=0".to_owned()).chain(filters.iter().cloned()));
        let list = arguments([
            &"-nostdin",
            &"-v",
            &"error",
            &"-y",
            &"-i",
            &input(source),
            &"-map",
            &format!("0:{stream}"),
            &"-af",
            &chain,
            &"-ac",
            &into.channels.to_string(),
            &"-ar",
            &into.rate.to_string(),
            &"-f",
            &"f32le",
            &input(&into.file),
        ]);
        self.quiet(&list, cancel)?;
        Ok(into)
    }

    /// Changes a raw sound into another one. `pick` takes one channel of it.
    pub fn change_raw(
        &self,
        source: &Raw,
        into: Raw,
        filters: &[String],
        pick: Option<usize>,
        cancel: &AtomicBool,
    ) -> Result<Raw> {
        let picked = pick.map(|channel| format!("pan=mono|c0=c{channel}"));
        let chain = chain(picked.into_iter().chain(filters.iter().cloned()));
        let mut list = arguments([&"-nostdin", &"-v", &"error", &"-y"]);
        list.extend(read_raw(source, source.rate));
        list.extend(arguments([
            &"-af",
            &chain,
            &"-ac",
            &into.channels.to_string(),
            &"-ar",
            &into.rate.to_string(),
            &"-f",
            &"f32le",
            &input(&into.file),
        ]));
        self.quiet(&list, cancel)?;
        Ok(into)
    }

    /// Puts raw sounds together, each one with its volume in decibels. With `side_by_side`, each one is a channel.
    pub fn mix_raw(&self, sounds: &[(Raw, f32)], side_by_side: bool, into: Raw, cancel: &AtomicBool) -> Result<Raw> {
        let mut list = arguments([&"-nostdin", &"-v", &"error", &"-y"]);
        for (sound, _) in sounds {
            list.extend(read_raw(sound, sound.rate));
        }
        let mut graph: String =
            sounds.iter().enumerate().map(|(at, (_, gain))| format!("[{at}:a]volume={gain:.2}dB[v{at}];")).collect();
        graph.extend((0..sounds.len()).map(|at| format!("[v{at}]")));
        let count = sounds.len();
        graph += &format!("amix=inputs={count}:duration=longest:normalize=0[out]");
        if side_by_side {
            // Each one goes only to its side, and then they are put together without touching each other.
            graph = sounds
                .iter()
                .enumerate()
                .map(|(at, (_, gain))| {
                    let side = if at == 0 { "stereo|c0=c0|c1=0*c0" } else { "stereo|c0=0*c0|c1=c0" };
                    format!("[{at}:a]volume={gain:.2}dB,pan={side}[v{at}];")
                })
                .collect::<String>()
                + &format!("[v0][v1]amix=inputs={count}:duration=longest:normalize=0[out]");
        }
        list.extend(arguments([
            &"-filter_complex",
            &graph,
            &"-map",
            &"[out]",
            &"-ac",
            &into.channels.to_string(),
            &"-ar",
            &into.rate.to_string(),
            &"-f",
            &"f32le",
            &input(&into.file),
        ]));
        self.quiet(&list, cancel)?;
        Ok(into)
    }

    /// Writes a raw sound as a file for people. It only gets its name when it is whole. `rate` is the one at which it is read, and `synthetic` marks
    /// what has a voice that a machine made.
    #[allow(clippy::too_many_arguments, reason = "each one is a part of one order")]
    pub fn write_sound(
        &self,
        source: &Raw,
        rate: u32,
        filters: &[String],
        kind: SoundFile,
        synthetic: bool,
        out: &Path,
        cancel: &AtomicBool,
    ) -> Result<()> {
        let fresh = out.with_extension("new");
        let mut list = arguments([&"-nostdin", &"-v", &"error", &"-y"]);
        list.extend(read_raw(source, rate));
        list.extend(arguments([&"-af", &chain(filters.iter().cloned()), &"-ar", &FULL.to_string()]));
        list.extend(match kind {
            SoundFile::Flac => {
                arguments([&"-c:a", &"flac", &"-sample_fmt", &"s16", &"-frame_size", &"4096", &"-f", &"flac"])
            }
            SoundFile::Wav => arguments([&"-c:a", &"pcm_s16le", &"-rf64", &"auto", &"-f", &"wav"]),
            SoundFile::Mp3 => arguments([&"-c:a", &"libmp3lame", &"-b:a", &"192k", &"-f", &"mp3"]),
        });
        if synthetic {
            list.extend(made_by_a_machine());
        }
        list.push(input(&fresh));
        let done = self.quiet(&list, cancel).and_then(|()| {
            File::options().write(true).open(&fresh)?.sync_all()?;
            Ok(fs::rename(&fresh, out)?)
        });
        if done.is_err() {
            let _ = fs::remove_file(&fresh);
        }
        done
    }

    /// Makes one file of what was recorded. One source is a WAV. With more than one, the first track is all of them together, for who only
    /// listens, and each one follows alone. It only gets its name when it is whole.
    pub fn write_recording(&self, sources: &[Recorded], together: &str, out: &Path, cancel: &AtomicBool) -> Result<()> {
        let fresh = out.with_extension("new");
        let mut list = arguments([&"-nostdin", &"-v", &"error", &"-y"]);
        for one in sources {
            let format = if one.fine { "f32le" } else { "s16le" };
            let channels = one.channels.to_string();
            list.extend(arguments([
                &"-f",
                &format,
                &"-ar",
                &FULL.to_string(),
                &"-ac",
                &channels,
                &"-i",
                &input(&one.file),
            ]));
        }
        let fine = sources.iter().any(|one| one.fine);
        if let [_] = sources {
            let codec = if fine { "pcm_s24le" } else { "pcm_s16le" };
            list.extend(arguments([&"-c:a", &codec, &"-rf64", &"auto", &"-f", &"wav"]));
        } else {
            let all: String = (0..sources.len()).map(|at| format!("[{at}:a]")).collect();
            let graph = format!(
                "{all}amix=inputs={}:duration=longest:normalize=0,alimiter=limit=0.97:level=0[all]",
                sources.len()
            );
            list.extend(arguments([&"-filter_complex", &graph, &"-map", &"[all]"]));
            for at in 0..sources.len() {
                list.extend(arguments([&"-map", &format!("{at}:a")]));
            }
            let sample = if fine { "s32" } else { "s16" };
            list.extend(arguments([&"-c:a", &"flac", &"-sample_fmt", &sample, &"-frame_size", &"4096"]));
            let titles = std::iter::once(together).chain(sources.iter().map(|one| one.title.as_str()));
            for (at, title) in titles.enumerate() {
                list.extend(arguments([&format!("-metadata:s:a:{at}"), &format!("title={title}")]));
            }
            list.extend(arguments([&"-f", &"matroska"]));
        }
        list.push(input(&fresh));
        let done = self.quiet(&list, cancel).and_then(|()| {
            File::options().write(true).open(&fresh)?.sync_all()?;
            Ok(fs::rename(&fresh, out)?)
        });
        if done.is_err() {
            let _ = fs::remove_file(&fresh);
        }
        done
    }

    /// What a track of a file is made of, without writing anything.
    pub fn measure_sound(&self, source: &Path, stream: u32, channels: usize, cancel: &AtomicBool) -> Result<Measured> {
        let list = arguments([
            &"-nostdin",
            &"-v",
            &"error",
            &"-i",
            &input(source),
            &"-map",
            &format!("0:{stream}"),
            &"-af",
            &"aresample=async=1:first_pts=0",
            &"-ac",
            &channels.to_string(),
            &"-ar",
            &FULL.to_string(),
            &"-f",
            &"f32le",
            &"pipe:1",
        ]);
        let mut meter = Meter::new(channels);
        let limits = Limits { time: PATIENCE, output: u64::MAX };
        Self::stream(&self.ffmpeg, &list, limits, cancel, |piece| meter.take(piece))?;
        Ok(meter.finish())
    }

    fn quiet(&self, list: &[std::ffi::OsString], cancel: &AtomicBool) -> Result<()> {
        Self::read(&self.ffmpeg, list, Limits { time: PATIENCE, output: 1 << 16 }, cancel).map(|_| ())
    }
}

/// What every file with a synthetic voice says about itself, in words and with the term of the IPTC.
pub(crate) fn made_by_a_machine() -> Vec<std::ffi::OsString> {
    arguments([
        &"-metadata",
        &"comment=AI-generated voice. Digital source type: trainedAlgorithmicMedia. Made with Cuebrook.",
        &"-metadata",
        &"genre=Synthetic voice",
    ])
}

fn read_raw(sound: &Raw, rate: u32) -> Vec<std::ffi::OsString> {
    arguments([
        &"-f",
        &"f32le",
        &"-ar",
        &rate.to_string(),
        &"-ac",
        &sound.channels.to_string(),
        &"-i",
        &input(&sound.file),
    ])
}

fn chain(filters: impl Iterator<Item = String>) -> String {
    let list: Vec<_> = filters.collect();
    if list.is_empty() { "anull".to_owned() } else { list.join(",") }
}

#[cfg(test)]
#[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation, reason = "short sounds that are made here")]
mod tests {
    use std::f64::consts::TAU;

    use super::*;
    use crate::tools::built;

    static GO: AtomicBool = AtomicBool::new(false);

    struct Bench {
        dir: tempfile::TempDir,
        tools: Tools,
    }

    impl Bench {
        fn new() -> Self {
            Self { dir: tempfile::tempdir().unwrap(), tools: built() }
        }

        fn raw(&self, name: &str, channels: usize, seconds: f64, value: impl Fn(f64) -> f64) -> Raw {
            let bytes: Vec<u8> = (0..(f64::from(FULL) * seconds) as usize)
                .flat_map(|at| (value(at as f64 / f64::from(FULL)) as f32).to_le_bytes())
                .collect();
            let file = self.dir.path().join(name);
            fs::write(&file, bytes).unwrap();
            Raw { file, rate: FULL, channels }
        }

        /// Writes it as a file for people, and reads it back.
        fn finish(&self, raw: &Raw, treatment: &Treatment, gain: f32) -> Vec<f32> {
            let (rate, filters) = last_filters(treatment, gain);
            let out = self.dir.path().join("ação final.flac");
            self.tools.write_sound(raw, rate, &filters, SoundFile::Flac, false, &out, &GO).unwrap();
            let back = self.dir.path().join("back");
            samples(&self.tools.to_raw(&out, 0, Raw::at(&back, FULL, raw.channels), &[], &GO).unwrap())
        }
    }

    fn samples(raw: &Raw) -> Vec<f32> {
        fs::read(&raw.file).unwrap().as_chunks::<4>().0.iter().map(|value| f32::from_le_bytes(*value)).collect()
    }

    /// How strong a frequency is, in decibels.
    fn strength(sound: &[f32], hertz: f64) -> f64 {
        let (mut a, mut b) = (0.0, 0.0);
        for (at, value) in sound.iter().enumerate() {
            let angle = TAU * hertz * at as f64 / f64::from(FULL);
            a += f64::from(*value) * angle.cos();
            b += f64::from(*value) * angle.sin();
        }
        20.0 * (2.0 * a.hypot(b) / sound.len() as f64).max(1e-9).log10()
    }

    #[test]
    fn speed_keeps_the_pitch_and_pitch_keeps_the_time() {
        let bench = Bench::new();
        let tone = bench.raw("tone", 1, 4.0, |time| (TAU * 440.0 * time).sin() * 0.3);
        let fast = bench.finish(&tone, &Treatment { speed: Some(1.6), ..Treatment::default() }, 0.0);
        assert!((fast.len() as f64 / 48_000.0 - 2.5).abs() < 0.06, "{}", fast.len());
        let middle = |sound: &[f32]| sound[24_000..72_000].to_vec();
        assert!(strength(&middle(&fast), 440.0) > strength(&middle(&fast), 704.0) + 20.0);
        let high = bench.finish(&tone, &Treatment { pitch: Some(12), ..Treatment::default() }, 0.0);
        assert!((high.len() as f64 / 48_000.0 - 4.0).abs() < 0.06, "{}", high.len());
        assert!(strength(&middle(&high), 880.0) > strength(&middle(&high), 440.0) + 20.0);
        let same = bench.finish(&tone, &Treatment::default(), 0.0);
        assert!(same.len() == 192_000 && same.iter().zip(samples(&tone)).all(|(a, b)| (a - b).abs() < 0.000_1));
    }

    #[test]
    fn the_equaliser_and_the_volume_do_what_they_say() {
        let bench = Bench::new();
        let two = bench.raw("two", 1, 3.0, |time| ((TAU * 200.0 * time).sin() + (TAU * 3_000.0 * time).sin()) * 0.05);
        let treatment = Treatment { equalizer: Some([0.0, -9.0, 0.0, 0.0, 6.0, 0.0, 0.0]), ..Treatment::default() };
        let out = bench.dir.path().join("equal");
        let made =
            bench.tools.change_raw(&two, Raw::at(&out, FULL, 1), &tone_filters(&treatment, None), None, &GO).unwrap();
        let (before, after) = (samples(&two), samples(&made));
        let change = |hertz| strength(&after, hertz) - strength(&before, hertz);
        assert!(
            (change(200.0) + 9.0).abs() < 0.7 && (change(3_000.0) - 6.0).abs() < 0.7,
            "{} {}",
            change(200.0),
            change(3_000.0)
        );

        let was = two.measure(&GO).unwrap().loudness.unwrap();
        let loud = bench.finish(&two, &Treatment::default(), -16.0 - was);
        let file = bench.dir.path().join("loud");
        fs::write(&file, loud.iter().flat_map(|value| value.to_le_bytes()).collect::<Vec<_>>()).unwrap();
        let now = Raw { file, rate: FULL, channels: 1 }.measure(&GO).unwrap();
        assert!((now.loudness.unwrap() + 16.0).abs() < 0.3 && now.peak <= -0.9, "{:?} {}", now.loudness, now.peak);
        // More than fits is held below the top, and never breaks.
        let much = bench.finish(&two, &Treatment::default(), 40.0);
        assert!(much.iter().all(|value| value.abs() <= 0.9), "{:?}", much.iter().copied().fold(0.0, f32::max));
    }

    #[test]
    fn the_echo_between_words_goes_down_and_the_words_stay() {
        let bench = Bench::new();
        // Half a second of voice in each second and a half, and then the room.
        let sound = bench.raw("room", 1, 6.0, |time| {
            let part = time % 1.5;
            let tail = if part < 0.5 { 1.0 } else { 0.18 * (-(part - 0.5) * 5.0).exp() };
            (TAU * 300.0 * time).sin() * 0.3 * tail
        });
        let voice = sound.measure(&GO).unwrap().loudness;
        let filters = tone_filters(&Treatment { reverb: true, ..Treatment::default() }, voice);
        let made = bench
            .tools
            .change_raw(&sound, Raw::at(&bench.dir.path().join("dry"), FULL, 1), &filters, None, &GO)
            .unwrap();
        let (before, after) = (samples(&sound), samples(&made));
        let part = |list: &[f32], from: f64, to: f64| {
            strength(&list[(from * 48_000.0) as usize..(to * 48_000.0) as usize], 300.0)
        };
        let (word, room) =
            (part(&after, 3.1, 3.45) - part(&before, 3.1, 3.45), part(&after, 3.8, 4.4) - part(&before, 3.8, 4.4));
        assert!(word.abs() < 1.0 && room < -9.0, "the words changed {word:.1} dB and the room {room:.1} dB");
    }

    #[test]
    fn sides_stay_apart_and_volumes_are_kept() {
        let bench = Bench::new();
        let (left, right) = (bench.raw("l", 1, 1.0, |_| 0.2), bench.raw("r", 1, 1.0, |_| -0.1));
        let out = bench.dir.path().join("both");
        let both = bench
            .tools
            .mix_raw(&[(left.clone(), 0.0), (right.clone(), 0.0)], true, Raw::at(&out, FULL, 2), &GO)
            .unwrap();
        let made = samples(&both);
        assert_eq!(made.len(), 96_000);
        assert!(
            made.as_chunks::<2>().0.iter().all(|pair| (pair[0] - 0.2).abs() < 0.001 && (pair[1] + 0.1).abs() < 0.001)
        );
        let one =
            bench.tools.change_raw(&both, Raw::at(&bench.dir.path().join("one"), FULL, 1), &[], Some(1), &GO).unwrap();
        assert!(samples(&one).iter().all(|value| (value + 0.1).abs() < 0.001));
        let mixed = bench.dir.path().join("mix");
        let mixed = bench.tools.mix_raw(&[(left, -6.02), (right, 0.0)], false, Raw::at(&mixed, FULL, 1), &GO).unwrap();
        assert!(samples(&mixed).iter().all(|value| value.abs() < 0.002), "{:?}", &samples(&mixed)[..3]);
        let stopped = AtomicBool::new(true);
        assert!(matches!(mixed.measure(&stopped), Err(MediaError::Cancelled)));
    }
}
