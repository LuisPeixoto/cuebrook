use std::ffi::OsString;
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::time::{Duration, UNIX_EPOCH};

use cuebrook_core::{AudioTrack, Check, Format, Millis, Moment, Probe, Signature, VideoTrack};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::structure;
use crate::tools::{Limits, MediaError, Result, Tools, input};

const PROBE: Limits = Limits { time: Duration::from_secs(60), output: 8 << 20 };
const PIECE: u64 = 64 * 1024;

/// Why a file is damaged, so the screen can say what to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Damage {
    /// It has nothing inside.
    Empty,
    /// It says it is longer than it is: the copy stopped in the middle.
    EndsEarly,
    /// It is not media, or its index is lost.
    Unreadable,
}

/// The answer about one file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Examined {
    pub size: u64,
    pub modified: Moment,
    pub signature: Signature,
    pub format: Format,
    pub probe: Probe,
    pub check: Check,
    pub damage: Option<Damage>,
}

impl Tools {
    /// Reads what a file is. Damage and protection are answers, not errors; an error is a file that cannot be opened.
    pub fn examine(&self, path: &Path, format: Format, cancel: &AtomicBool) -> Result<Examined> {
        let mut file = File::open(path)?;
        let details = file.metadata()?;
        if !details.is_file() {
            return Err(io::Error::from(io::ErrorKind::InvalidInput).into());
        }
        let size = details.len();
        let modified = match details.modified()?.duration_since(UNIX_EPOCH) {
            Ok(since) => i64::try_from(since.as_millis()).unwrap_or(i64::MAX),
            Err(before) => -i64::try_from(before.duration().as_millis()).unwrap_or(i64::MAX),
        };
        let signature = signature(&mut file, size)?;
        let structure = structure::read(&mut file, size)?;
        drop(file);

        let probed = match self.probe(path, cancel) {
            // FFmpeg refusing the file says something about the file. Anything else says something about the computer.
            Err(MediaError::Failed(_)) => None,
            other => Some(other?),
        };
        let mut probe = probed.clone().unwrap_or_default().into_probe();
        probe.protected = structure.protected;
        let damage = match () {
            () if structure.protected => None,
            () if size == 0 => Some(Damage::Empty),
            () if structure.ends_early => Some(Damage::EndsEarly),
            () if probed.is_none() || Check::of(&probe) == Check::Damaged => Some(Damage::Unreadable),
            () => None,
        };
        let check = if damage.is_some() { Check::Damaged } else { Check::of(&probe) };
        Ok(Examined { size, modified: Moment(modified), signature, format, probe, check, damage })
    }

    fn probe(&self, path: &Path, cancel: &AtomicBool) -> Result<Answer> {
        let mut arguments: Vec<OsString> =
            ["-v", "error", "-show_format", "-show_streams", "-of", "json", "-i"].iter().map(OsString::from).collect();
        arguments.push(input(path));
        let answer = Self::read(&self.ffprobe, &arguments, PROBE, cancel)?;
        serde_json::from_slice(&answer).map_err(|error| MediaError::Failed(error.to_string()))
    }
}

/// SHA-256 of the size and of the start, the middle and the end. See docs/adr/0005-storage.md for what it is not.
pub fn signature(file: &mut (impl Read + Seek), size: u64) -> io::Result<Signature> {
    let mut hash = Sha256::new();
    hash.update(size.to_le_bytes());
    for start in [0, (size / 2).saturating_sub(PIECE / 2), size.saturating_sub(PIECE)] {
        file.seek(SeekFrom::Start(start))?;
        io::copy(&mut file.take(PIECE), &mut hash)?;
    }
    Ok(Signature(hash.finalize().iter().map(|byte| format!("{byte:02x}")).collect()))
}

/// What ffprobe answers. Most of its numbers come as text.
#[derive(Debug, Clone, Default, Deserialize)]
struct Answer {
    #[serde(default)]
    streams: Vec<Stream>,
    #[serde(default)]
    format: Container,
}

#[derive(Debug, Clone, Default, Deserialize)]
struct Container {
    #[serde(default)]
    format_name: String,
    duration: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
struct Stream {
    index: u32,
    #[serde(default)]
    codec_type: String,
    #[serde(default)]
    codec_name: String,
    sample_rate: Option<String>,
    channels: Option<u16>,
    bits_per_sample: Option<u16>,
    bits_per_raw_sample: Option<String>,
    bit_rate: Option<String>,
    width: Option<u32>,
    height: Option<u32>,
    avg_frame_rate: Option<String>,
    #[serde(default)]
    disposition: Disposition,
    #[serde(default)]
    tags: Tags,
}

#[derive(Debug, Clone, Default, Deserialize)]
struct Disposition {
    #[serde(default)]
    attached_pic: u8,
}

#[derive(Debug, Clone, Default, Deserialize)]
struct Tags {
    language: Option<String>,
    title: Option<String>,
}

impl Answer {
    fn into_probe(self) -> Probe {
        let seconds = self.format.duration.and_then(|text| text.parse::<f64>().ok());
        let mut probe = Probe {
            container: self.format.format_name,
            // "as" is safe here: it stops at the limits, and what is not a positive number was left out.
            duration: seconds.filter(|value| *value > 0.0).map(|value| Millis((value * 1000.0).round() as u64)),
            audio: Vec::new(),
            video: None,
            protected: false,
        };
        for stream in self.streams {
            match stream.codec_type.as_str() {
                "audio" => probe.audio.extend(stream.audio()),
                // The cover of an album is a video stream of one picture; it does not make a song a video.
                "video" if probe.video.is_none() && stream.disposition.attached_pic == 0 => {
                    probe.video = stream.video()
                }
                _ => {}
            }
        }
        probe
    }
}

fn number<T: std::str::FromStr>(text: Option<&String>) -> Option<T> {
    text?.parse().ok()
}

impl Stream {
    fn audio(self) -> Option<AudioTrack> {
        // Without these two there is nothing to decode, so the track does not count.
        let sample_rate = number(self.sample_rate.as_ref()).filter(|rate| *rate > 0)?;
        let channels = self.channels.filter(|channels| *channels > 0)?;
        let bits = number(self.bits_per_raw_sample.as_ref()).or(self.bits_per_sample).filter(|bits| *bits > 0);
        Some(AudioTrack {
            stream: self.index,
            codec: self.codec_name,
            sample_rate,
            channels,
            bits,
            bit_rate: number(self.bit_rate.as_ref()),
            language: self.tags.language.filter(|language| language != "und"),
            title: self.tags.title,
        })
    }

    fn video(self) -> Option<VideoTrack> {
        let frame_rate = self.avg_frame_rate.as_ref().and_then(|text| {
            let (frames, seconds) = text.split_once('/')?;
            Some((frames.parse().ok()?, seconds.parse().ok()?)).filter(|(frames, seconds)| *frames > 0 && *seconds > 0)
        });
        Some(VideoTrack {
            stream: self.index,
            codec: self.codec_name,
            width: self.width?,
            height: self.height?,
            frame_rate,
        })
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;
    use std::fs;
    use std::path::PathBuf;

    use cuebrook_core::Kind;

    use super::*;
    use crate::tools::built;

    fn fixture(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name)
    }

    fn examine(name: &str) -> Examined {
        let format = Format::from_file_name(name).unwrap();
        built().examine(&fixture(name), format, &AtomicBool::new(false)).unwrap()
    }

    #[test]
    fn the_seventeen_formats_are_read() {
        let mut seen = HashSet::new();
        for name in [
            "tone.mp3",
            "tone.wav",
            "tone.flac",
            "tone.aac",
            "tone.m4a",
            "tone.ogg",
            "tone.opus",
            "tone.wma",
            "tone.aiff",
            "clip.mp4",
            "clip.mkv",
            "clip.mov",
            "clip.avi",
            "clip.webm",
            "clip.mpg",
            "clip.m4v",
            "clip.ts",
        ] {
            let found = examine(name);
            seen.insert(found.format);
            assert_eq!((found.check, found.damage), (Check::Ready, None), "{name}");
            let Millis(duration) = found.probe.duration.unwrap();
            assert!((1_950..=2_100).contains(&duration), "{name}: {duration} ms");
            assert_eq!(found.probe.video.is_some(), found.format.kind() == Kind::Video, "{name}");
            if let Some(video) = found.probe.video {
                assert_eq!((video.width, video.height, video.frame_rate), (160, 90, Some((25, 1))), "{name}");
            }
        }
        assert_eq!(seen.len(), Format::ALL.len());
    }

    #[test]
    fn the_tracks_come_with_what_tells_them_apart() {
        let found = examine("two-tracks.mkv");
        assert_eq!(found.check, Check::ChooseTrack);
        let [first, second] = &found.probe.audio[..] else { panic!("two tracks") };
        assert_eq!((first.stream, first.sample_rate, first.language.as_deref()), (1, 48_000, Some("eng")));
        assert_eq!(first.title.as_deref(), Some("Lapel microphone"));
        assert_eq!((second.stream, second.sample_rate, second.language.as_deref()), (2, 44_100, Some("por")));
        assert_eq!(examine("tone.wav").probe.audio[0].bits, Some(16));
    }

    #[test]
    fn what_goes_wrong_has_a_name() {
        for (name, check, damage) in [
            ("no-sound.mp4", Check::PictureOnly, None),
            ("protected.m4a", Check::Protected, None),
            ("cut-end.mp4", Check::Damaged, Some(Damage::EndsEarly)),
            ("cut-index.mov", Check::Damaged, Some(Damage::Unreadable)),
            ("letter.mp4", Check::Damaged, Some(Damage::Unreadable)),
        ] {
            let found = examine(name);
            assert_eq!((found.check, found.damage), (check, damage), "{name}");
        }
        let dir = tempfile::tempdir().unwrap();
        let empty = dir.path().join("empty.mp3");
        fs::write(&empty, "").unwrap();
        let found = built().examine(&empty, Format::Mp3, &AtomicBool::new(false)).unwrap();
        assert_eq!(found.damage, Some(Damage::Empty));
        let missing = built().examine(&dir.path().join("gone.mp3"), Format::Mp3, &AtomicBool::new(false));
        assert!(matches!(missing, Err(MediaError::Io(_))));
    }

    #[test]
    fn difficult_names_are_only_names_and_the_file_does_not_change() {
        let dir = tempfile::tempdir().unwrap();
        let deep = (0..6).fold(dir.path().to_owned(), |path, _| path.join("a very long name of a folder, with spaces"));
        fs::create_dir_all(&deep).unwrap();
        let bytes = fs::read(fixture("tone.m4a")).unwrap();
        for name in ["Reunião de pauta – ação №1.m4a", "-y.m4a", "%d %s 100%.m4a", "東京 'quoted' [x].m4a"] {
            let path = deep.join(name);
            fs::write(&path, &bytes).unwrap();
            let found = built().examine(&path, Format::M4a, &AtomicBool::new(false)).unwrap();
            assert_eq!(found.check, Check::Ready, "{name}");
            assert_eq!(fs::read(&path).unwrap(), bytes);
        }
    }

    #[test]
    fn the_signature_follows_the_content_and_not_the_name() {
        let sign = |bytes: &[u8]| signature(&mut io::Cursor::new(bytes), bytes.len() as u64).unwrap();
        let mut bytes = vec![7; 1_000_000];
        let before = sign(&bytes);
        assert_eq!(before, sign(&bytes.clone()));
        for position in [0, 500_000, 999_999] {
            bytes[position] = 8;
            assert_ne!(before, sign(&bytes), "{position}");
            bytes[position] = 7;
        }
        assert_ne!(before, sign(&bytes[1..]));
        assert_ne!(sign(b""), sign(b"\0"));
    }
}
