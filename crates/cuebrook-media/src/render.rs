//! Makes a file of video or of sound: the picture as it was or with something drawn over it, the tracks of sound and the ones of text.

use std::ffi::OsString;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use cuebrook_core::Millis;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::prepare::Progress;
use crate::tools::{Limits, MediaError, Result, Tools, arguments, input};

/// A day of rendering. The person can stop it at any moment.
const PATIENCE: Duration = Duration::from_secs(24 * 60 * 60);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Codec {
    H264,
    Hevc,
    Av1,
}

/// Something that writes a codec in this computer, and was seen doing it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Encoder {
    pub codec: Codec,
    /// The name that FFmpeg gives it.
    pub name: &'static str,
    /// It is done by the video card or by a part of the processor made for it.
    pub hardware: bool,
    #[serde(skip)]
    pub(crate) more: &'static [&'static str],
    #[serde(skip)]
    pub(crate) vaapi: bool,
}

const fn encoder(codec: Codec, name: &'static str, hardware: bool, more: &'static [&'static str]) -> Encoder {
    Encoder { codec, name, hardware, more, vaapi: false }
}

/// In the order they are tried. The first one of each codec that works is the one used.
#[cfg(target_os = "macos")]
const KNOWN: &[Encoder] = &[
    encoder(Codec::H264, "h264_videotoolbox", true, &[]),
    encoder(Codec::H264, "h264_videotoolbox", false, &["-allow_sw", "1"]),
    encoder(Codec::Hevc, "hevc_videotoolbox", true, &[]),
    encoder(Codec::Hevc, "hevc_videotoolbox", false, &["-allow_sw", "1"]),
    encoder(Codec::Av1, "libsvtav1", false, &["-preset", "9"]),
];
#[cfg(windows)]
const KNOWN: &[Encoder] = &[
    encoder(Codec::H264, "h264_nvenc", true, &["-preset", "p5"]),
    encoder(Codec::H264, "h264_mf", true, &["-hw_encoding", "1"]),
    encoder(Codec::H264, "h264_mf", false, &[]),
    encoder(Codec::Hevc, "hevc_nvenc", true, &["-preset", "p5"]),
    encoder(Codec::Hevc, "hevc_mf", true, &["-hw_encoding", "1"]),
    encoder(Codec::Av1, "libsvtav1", false, &["-preset", "9"]),
];
#[cfg(not(any(windows, target_os = "macos")))]
const KNOWN: &[Encoder] = &[
    encoder(Codec::H264, "h264_nvenc", true, &["-preset", "p5"]),
    Encoder { codec: Codec::H264, name: "h264_vaapi", hardware: true, more: &[], vaapi: true },
    encoder(Codec::Hevc, "hevc_nvenc", true, &["-preset", "p5"]),
    Encoder { codec: Codec::Hevc, name: "hevc_vaapi", hardware: true, more: &[], vaapi: true },
    encoder(Codec::Av1, "libsvtav1", false, &["-preset", "9"]),
];

/// The picture of a file, as it has to be shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Look {
    pub codec: String,
    /// After turning it, for the videos of phones.
    pub width: u32,
    pub height: u32,
    pub rate: (u32, u32),
    pub bit_rate: Option<u64>,
    pub ten_bits: bool,
    /// Brighter than a common screen shows.
    pub hdr: bool,
    matrix: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Image {
    /// Only sound.
    None,
    /// As it is in the source, with nothing lost and no time spent.
    Copy,
    Encode {
        encoder: Encoder,
        width: u32,
        height: u32,
        /// Another number of pictures in a second. None keeps the one of the source, also when it varies.
        rate: Option<(u32, u32)>,
        bit_rate: u64,
        ten_bits: bool,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SoundCodec {
    Copy,
    Aac,
    Mp3,
    /// With no loss and no compression, as WAV has it.
    Pcm,
}

/// A track of sound, from the source or from another file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoundTrack {
    pub file: PathBuf,
    pub stream: u32,
    pub codec: SoundCodec,
    pub language: String,
    pub title: String,
    /// It has a voice that a machine made, and the file says so.
    pub synthetic: bool,
}

/// A track of subtitles that who watches turns on and off.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextTrack {
    pub file: PathBuf,
    pub language: String,
    pub title: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Container {
    Mp4,
    Mkv,
    Mp3,
    Wav,
}

impl Container {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Mp4 => "mp4",
            Self::Mkv => "mkv",
            Self::Mp3 => "mp3",
            Self::Wav => "wav",
        }
    }

    /// Whether a picture of this codec goes in as it is.
    pub fn takes_picture(self, codec: &str) -> bool {
        match self {
            Self::Mp4 => matches!(codec, "h264" | "hevc" | "av1" | "vp9" | "mpeg4"),
            Self::Mkv => true,
            Self::Mp3 | Self::Wav => false,
        }
    }

    pub fn takes_sound(self, codec: &str) -> bool {
        match self {
            Self::Mp4 => matches!(codec, "aac" | "mp3" | "ac3" | "eac3" | "alac"),
            Self::Mkv => true,
            Self::Mp3 => codec == "mp3",
            Self::Wav => false,
        }
    }
}

/// Everything about a file to make.
#[derive(Debug, Clone)]
pub struct Render {
    pub source: PathBuf,
    pub out: PathBuf,
    pub container: Container,
    pub image: Image,
    pub sound: Vec<SoundTrack>,
    pub texts: Vec<TextTrack>,
    /// Only this stretch.
    pub range: Option<(Millis, Millis)>,
    pub duration: Millis,
    /// Threads of the processor, so the computer goes on being useful. The card is not counted.
    pub threads: usize,
}

/// What is drawn over the picture: a part of it, always of the same size, for each moment.
pub struct Over<'a> {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    pub rate: (u32, u32),
    /// Fills the part for a moment of the source, with red, green, blue and opacity. They are not multiplied.
    pub draw: &'a mut (dyn FnMut(u64, &mut [u8]) + Send),
}

fn fraction(text: &str) -> Option<(u32, u32)> {
    let (up, down) = text.split_once('/')?;
    let (up, down) = (up.parse().ok()?, down.parse().ok()?);
    (up > 0 && down > 0).then_some((up, down))
}

impl Tools {
    /// Reads what the picture of a file is, to keep it so.
    pub fn look(&self, source: &Path, cancel: &AtomicBool) -> Result<Look> {
        let list = arguments([
            &"-v",
            &"error",
            &"-select_streams",
            &"V:0",
            &"-show_streams",
            &"-show_format",
            &"-of",
            &"json",
            &input(source),
        ]);
        let limits = Limits { time: Duration::from_secs(60), output: 4 << 20 };
        let bytes = Self::read(&self.ffprobe, &list, limits, cancel)?;
        let all: Value = serde_json::from_slice(&bytes).map_err(|_| MediaError::Failed("no answer".into()))?;
        let one = &all["streams"][0];
        let text = |name: &str| one[name].as_str().unwrap_or_default().to_owned();
        let number = |name: &str| one[name].as_u64().and_then(|value| u32::try_from(value).ok()).unwrap_or(0);
        let turn = one["side_data_list"].as_array().into_iter().flatten().find_map(|side| side["rotation"].as_i64());
        let turned = turn.unwrap_or(0).rem_euclid(180) == 90;
        let (mut width, mut height) = (number("width"), number("height"));
        if width == 0 || height == 0 {
            return Err(MediaError::Failed("no picture".into()));
        }
        if turned {
            (width, height) = (height, width);
        }
        let rate = fraction(&text("avg_frame_rate")).or(fraction(&text("r_frame_rate"))).unwrap_or((25, 1));
        let rate = if rate.0 / rate.1 > 240 { (30, 1) } else { rate };
        let said = |value: &Value| value.as_str().and_then(|text| text.parse().ok());
        let pixels = text("pix_fmt");
        let matrix = match text("color_space").as_str() {
            "bt2020nc" | "bt2020c" => "bt2020",
            "bt709" => "bt709",
            "smpte170m" | "bt470bg" => "bt601",
            // Not said: this is what players assume.
            _ if height >= 720 => "bt709",
            _ => "bt601",
        };
        Ok(Look {
            codec: text("codec_name"),
            width,
            height,
            rate,
            bit_rate: said(&one["bit_rate"]).or(said(&all["format"]["bit_rate"])),
            ten_bits: pixels.contains("10") || pixels.contains("12"),
            hdr: matches!(text("color_transfer").as_str(), "smpte2084" | "arib-std-b67"),
            matrix: matrix.to_owned(),
        })
    }

    /// The place of the first sound in a file.
    pub fn first_sound(&self, source: &Path, cancel: &AtomicBool) -> Result<u32> {
        let list = arguments([
            &"-v",
            &"error",
            &"-select_streams",
            &"a:0",
            &"-show_entries",
            &"stream=index",
            &"-of",
            &"csv=p=0",
            &input(source),
        ]);
        let limits = Limits { time: Duration::from_secs(60), output: 1 << 16 };
        let bytes = Self::read(&self.ffprobe, &list, limits, cancel)?;
        let text = String::from_utf8_lossy(&bytes);
        let first = text.lines().next().and_then(|line| line.trim().trim_end_matches(',').parse().ok());
        first.ok_or_else(|| MediaError::Failed("no sound".into()))
    }

    /// The encoders that work here. Each one writes a few pictures, because having the name of one says nothing about the computer.
    pub fn encoders(&self, cancel: &AtomicBool) -> Vec<Encoder> {
        let mut found: Vec<Encoder> = Vec::new();
        for one in KNOWN {
            let there = found.iter().any(|other| other.codec == one.codec && other.hardware == one.hardware);
            if !there && self.works(one, cancel) {
                found.push(one.clone());
            }
        }
        found
    }

    fn program(&self, encoder: &Encoder) -> Option<&Path> {
        if encoder.vaapi { self.vaapi.as_deref() } else { Some(&self.ffmpeg) }
    }

    fn works(&self, encoder: &Encoder, cancel: &AtomicBool) -> bool {
        let Some(program) = self.program(encoder) else { return false };
        let mut list = arguments([&"-v", &"error"]);
        if encoder.vaapi {
            list.extend(arguments([&"-vaapi_device", &"/dev/dri/renderD128"]));
        }
        list.extend(arguments([
            &"-f",
            &"rawvideo",
            &"-pixel_format",
            &"yuv420p",
            &"-video_size",
            &"640x360",
            &"-framerate",
            &"25",
            &"-i",
            &"pipe:0",
        ]));
        if encoder.vaapi {
            list.extend(arguments([&"-vf", &"format=nv12,hwupload"]));
        }
        list.extend(arguments([&"-c:v", &encoder.name]));
        list.extend(encoder.more.iter().map(OsString::from));
        list.extend(arguments([&"-b:v", &"1M", &"-f", &"null", &"-"]));
        let limits = Limits { time: Duration::from_secs(20), output: 1 << 16 };
        let feed =
            |to: &mut dyn Write| (0..12_u8).try_for_each(|at| to.write_all(&vec![at * 8 + 64; 640 * 360 * 3 / 2]));
        cuebrook_process::pump(program, &list, limits, cancel, feed, |_| {}).is_ok()
    }

    /// Makes the file. It only gets its name when it is whole.
    pub fn render(
        &self,
        ask: &Render,
        look: Option<&Look>,
        over: Option<Over<'_>>,
        cancel: &AtomicBool,
        mut progress: impl FnMut(Millis),
    ) -> Result<()> {
        let program = match &ask.image {
            Image::Encode { encoder, .. } => self.program(encoder).ok_or(MediaError::ToolsMissing)?,
            _ => &self.ffmpeg,
        };
        let fresh = ask.out.with_extension(format!("{}.part", ask.container.extension()));
        let list = orders(ask, look, over.as_ref(), &fresh);
        let limits = Limits { time: PATIENCE, output: 1 << 30 };
        let mut said = Progress::default();
        let take = |piece: &[u8]| said.take(piece, &mut progress);
        let done = match over {
            Some(over) => {
                let (from, to) = ask.range.unwrap_or((Millis(0), ask.duration));
                let feed = move |to_program: &mut dyn Write| pictures(over, from.0, to.0, to_program);
                cuebrook_process::pump(program, &list, limits, cancel, feed, take).map_err(MediaError::from)
            }
            None => Self::stream(program, &list, limits, cancel, take),
        };
        let done = done.and_then(|()| {
            fs::File::options().write(true).open(&fresh)?.sync_all()?;
            Ok(fs::rename(&fresh, &ask.out)?)
        });
        if done.is_err() {
            let _ = fs::remove_file(&fresh);
        }
        done
    }
}

/// Writes the part of each picture, one after the other, until the end of the stretch.
fn pictures(over: Over<'_>, from: u64, to: u64, out: &mut dyn Write) -> io::Result<()> {
    let mut part = vec![0; over.width as usize * over.height as usize * 4];
    let (up, down) = (u64::from(over.rate.0), u64::from(over.rate.1));
    for index in 0.. {
        // The middle of the time that the picture is on screen, so nothing enters before its moment and nothing waits a whole picture.
        let at = from + (index * 1_000 * down + 500 * down) / up;
        if at > to + 1_000 {
            break;
        }
        (over.draw)(at, &mut part);
        out.write_all(&part)?;
    }
    Ok(())
}

fn seconds(at: Millis) -> String {
    format!("{}.{:03}", at.0 / 1_000, at.0 % 1_000)
}

/// The three letters that films use for a language.
fn three(language: &str) -> &'static str {
    match language.split(['-', '_']).next().unwrap_or_default() {
        "pt" => "por",
        "en" => "eng",
        "es" => "spa",
        "fr" => "fra",
        "de" => "deu",
        "it" => "ita",
        "ru" => "rus",
        "uk" => "ukr",
        "pl" => "pol",
        "nl" => "nld",
        "sv" => "swe",
        "no" | "nb" => "nor",
        "da" => "dan",
        "fi" => "fin",
        "cs" => "ces",
        "sk" => "slk",
        "ro" => "ron",
        "hu" => "hun",
        "el" => "ell",
        "bg" => "bul",
        "hr" => "hrv",
        "sr" => "srp",
        "tr" => "tur",
        "ar" => "ara",
        "he" => "heb",
        "fa" => "fas",
        "hi" => "hin",
        "bn" => "ben",
        "ur" => "urd",
        "ta" => "tam",
        "te" => "tel",
        "id" => "ind",
        "ms" => "msa",
        "vi" => "vie",
        "th" => "tha",
        "zh" => "zho",
        "ja" => "jpn",
        "ko" => "kor",
        "ca" => "cat",
        "gl" => "glg",
        "eu" => "eus",
        _ => "und",
    }
}

fn orders(ask: &Render, look: Option<&Look>, over: Option<&Over<'_>>, out: &Path) -> Vec<OsString> {
    let mut list: Vec<OsString> =
        ["-nostdin", "-v", "error", "-y", "-progress", "pipe:1", "-stats_period", "0.5"].map(OsString::from).to_vec();
    if over.is_some() {
        list.remove(0);
    }
    let mut add = |items: &[&str]| list.extend(items.iter().map(OsString::from));
    let encode = match &ask.image {
        Image::Encode { encoder, .. } => Some(encoder),
        _ => None,
    };
    if encode.is_some_and(|one| one.vaapi) {
        add(&["-vaapi_device", "/dev/dri/renderD128"]);
    }
    // The same stretch of each file that has sound or picture.
    let stretch = ask.range.map(|(from, to)| (seconds(from), seconds(Millis(to.0.saturating_sub(from.0)))));
    let mut files: Vec<PathBuf> = vec![ask.source.clone()];
    for track in &ask.sound {
        if !files.contains(&track.file) {
            files.push(track.file.clone());
        }
    }
    let threads = ask.threads.clamp(1, 64).to_string();
    list.extend(arguments([&"-filter_complex_threads", &threads]));
    for file in &files {
        list.extend(arguments([&"-threads", &threads]));
        if let Some((from, length)) = &stretch {
            list.extend(arguments([&"-ss", from, &"-t", length]));
        }
        list.extend(arguments([&"-i", &input(file)]));
    }
    for text in &ask.texts {
        list.extend(arguments([&"-i", &input(&text.file)]));
    }
    let mut add = |items: &[&str]| list.extend(items.iter().map(OsString::from));
    if let Some(over) = over {
        let size = format!("{}x{}", over.width, over.height);
        let rate = format!("{}/{}", over.rate.0, over.rate.1);
        add(&["-f", "rawvideo", "-pixel_format", "rgba", "-video_size", &size, "-framerate", &rate, "-i", "pipe:0"]);
    }
    let over_at = files.len() + ask.texts.len();
    match &ask.image {
        Image::None => {}
        Image::Copy => add(&["-map", "0:V:0", "-c:v", "copy"]),
        Image::Encode { encoder, width, height, rate, bit_rate, ten_bits } => {
            let source = look.map_or((0, 0), |look| (look.width, look.height));
            let mut chain: Vec<String> = Vec::new();
            if (*width, *height) != source {
                chain.push(format!("scale={width}:{height}:flags=lanczos"));
            }
            chain.push("setsar=1".into());
            if let Some((up, down)) = rate {
                chain.push(format!("fps={up}/{down}"));
            }
            let deep = *ten_bits && encoder.codec != Codec::H264;
            let pixels = if deep { "p010le" } else { "nv12" };
            let pixels =
                if encoder.name.starts_with("lib") { if deep { "yuv420p10le" } else { "yuv420p" } } else { pixels };
            let mut graph = format!("[0:V:0]{}", chain.join(","));
            if let Some(over) = over {
                let matrix = look.map_or("bt709", |look| look.matrix.as_str());
                graph += &format!(
                    "[below];[{over_at}:v]scale=out_color_matrix={matrix}:out_range=tv,format=yuva444p[above];[below][above]overlay={}:{}:format=auto:eof_action=pass",
                    over.x, over.y
                );
            }
            graph += &format!(",format={pixels}");
            if encoder.vaapi {
                graph += ",hwupload";
            }
            graph += "[picture]";
            add(&["-filter_complex", &graph, "-map", "[picture]", "-c:v", encoder.name]);
            add(encoder.more);
            let (bits, most) = (bit_rate.to_string(), (bit_rate * 3 / 2).to_string());
            add(&["-b:v", &bits]);
            if encoder.name == "libsvtav1" {
                add(&["-svtav1-params", &format!("lp={threads}")]);
            }
            if encoder.codec != Codec::Av1 {
                add(&["-maxrate", &most, "-bufsize", &(bit_rate * 2).to_string()]);
            }
            let rate = rate.or(look.map(|look| look.rate)).unwrap_or((25, 1));
            // A whole picture every two seconds, so jumping in the video is quick.
            add(&["-g", &(rate.0 * 2 / rate.1).clamp(24, 240).to_string(), "-fps_mode", "vfr"]);
            if encoder.codec == Codec::Hevc && ask.container == Container::Mp4 {
                // The name that Apple looks for.
                add(&["-tag:v", "hvc1"]);
            }
        }
    }
    for (at, track) in ask.sound.iter().enumerate() {
        let file = files.iter().position(|file| *file == track.file).unwrap_or(0);
        add(&["-map", &format!("{file}:{}", track.stream)]);
        let codec = format!("-c:a:{at}");
        match track.codec {
            SoundCodec::Copy => add(&[&codec, "copy"]),
            SoundCodec::Aac => add(&[&codec, "aac", &format!("-b:a:{at}"), "192k"]),
            SoundCodec::Mp3 => add(&[&codec, "libmp3lame", &format!("-b:a:{at}"), "192k"]),
            SoundCodec::Pcm => add(&[&codec, "pcm_s16le"]),
        }
        if ask.container != Container::Wav {
            let about = format!("-metadata:s:a:{at}");
            add(&[&about, &format!("language={}", three(&track.language))]);
            if !track.title.is_empty() {
                add(&[&about, &format!("title={}", track.title), &about, &format!("handler_name={}", track.title)]);
            }
            add(&[&format!("-disposition:a:{at}"), if at == 0 { "default" } else { "0" }]);
        }
    }
    for (at, track) in ask.texts.iter().enumerate() {
        add(&["-map", &format!("{}:0", files.len() + at)]);
        let about = format!("-metadata:s:s:{at}");
        add(&[&about, &format!("language={}", three(&track.language))]);
        add(&[&about, &format!("title={}", track.title), &about, &format!("handler_name={}", track.title)]);
        add(&[&format!("-disposition:s:{at}"), if at == 0 { "default" } else { "0" }]);
    }
    if !ask.texts.is_empty() {
        add(&["-c:s", if ask.container == Container::Mp4 { "mov_text" } else { "copy" }]);
    }
    add(&["-map_metadata", "0", "-map_chapters", "0"]);
    if ask.sound.iter().any(|track| track.synthetic) {
        list.extend(crate::treat::made_by_a_machine());
    }
    let mut add = |items: &[&str]| list.extend(items.iter().map(OsString::from));
    match ask.container {
        Container::Mp4 => add(&["-movflags", "+faststart", "-f", "mp4"]),
        Container::Mkv => add(&["-f", "matroska"]),
        Container::Mp3 => add(&["-f", "mp3"]),
        Container::Wav => add(&["-f", "wav"]),
    }
    list.push(input(out));
    list
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::built;

    static NEVER: AtomicBool = AtomicBool::new(false);

    fn fixture(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name)
    }

    fn ask(source: &str, out: PathBuf, container: Container, image: Image) -> Render {
        let source = fixture(source);
        Render {
            source,
            out,
            container,
            image,
            sound: Vec::new(),
            texts: Vec::new(),
            range: None,
            duration: Millis(2_000),
            threads: 4,
        }
    }

    /// The point in the middle of a part of each picture, in red, green and blue.
    fn points(file: &Path, x: u32, y: u32) -> Vec<[u8; 3]> {
        let crop = format!("crop=4:4:{x}:{y},scale=1:1,format=rgb24");
        let list = arguments([&"-v", &"error", &"-i", &input(file), &"-vf", &crop, &"-f", &"rawvideo", &"pipe:1"]);
        let limits = Limits { time: Duration::from_secs(60), output: 1 << 20 };
        let bytes = Tools::read(&built().ffmpeg, &list, limits, &NEVER).unwrap();
        bytes.as_chunks::<3>().0.to_vec()
    }

    fn streams(file: &Path) -> Vec<(String, String, String)> {
        let list = arguments([&"-v", &"error", &"-show_streams", &"-of", &"json", &input(file)]);
        let limits = Limits { time: Duration::from_secs(60), output: 1 << 20 };
        let bytes = Tools::read(&built().ffprobe, &list, limits, &NEVER).unwrap();
        let all: Value = serde_json::from_slice(&bytes).unwrap();
        let text = |value: &Value| value.as_str().unwrap_or_default().to_owned();
        let list = all["streams"].as_array().unwrap().iter();
        list.map(|one| (text(&one["codec_type"]), text(&one["codec_name"]), text(&one["tags"]["language"]))).collect()
    }

    #[test]
    fn what_is_drawn_is_in_its_place_and_in_its_moment() {
        let tools = built();
        let encoders = tools.encoders(&NEVER);
        assert!(encoders.iter().any(|one| one.codec == Codec::Av1), "AV1 is written on every computer");
        let dir = tempfile::tempdir().unwrap();
        let source = fixture("clip.mp4");
        let look = tools.look(&source, &NEVER).unwrap();
        let before = points(&source, 20, 8);
        for encoder in encoders {
            let out = dir.path().join(format!("{}-{}.mp4", encoder.name, encoder.hardware));
            let image = Image::Encode {
                encoder: encoder.clone(),
                // Cards refuse pictures as small as the one of this clip.
                width: 640,
                height: 360,
                rate: None,
                bit_rate: 2_000_000,
                ten_bits: false,
            };
            // A green part over the top, for half a second.
            let mut draw = |at: u64, part: &mut [u8]| {
                let on = (500..1_000).contains(&at);
                for point in part.as_chunks_mut::<4>().0 {
                    *point = if on { [0, 200, 0, 255] } else { [0; 4] };
                }
            };
            let over = Over { x: 0, y: 0, width: 640, height: 32, rate: look.rate, draw: &mut draw };
            let mut last = Millis(0);
            tools
                .render(&ask("clip.mp4", out.clone(), Container::Mp4, image), Some(&look), Some(over), &NEVER, |at| {
                    last = at
                })
                .unwrap_or_else(|error| panic!("{}: {error}", encoder.name));
            let made = tools.look(&out, &NEVER).unwrap();
            assert_eq!((made.width, made.height), (640, 360));
            let after = points(&out, 320, 8);
            assert!(after.len().abs_diff(before.len()) <= 1, "{} {}", after.len(), before.len());
            let green: Vec<_> = after
                .iter()
                .enumerate()
                .filter(|(_, [red, green, blue])| *green > 150 && *red < 70 && *blue < 70)
                .map(|(at, _)| at as u64 * 1_000 * u64::from(look.rate.1) / u64::from(look.rate.0))
                .collect();
            let frame = 1_000 * u64::from(look.rate.1) / u64::from(look.rate.0) + 1;
            assert!(
                green[0].abs_diff(500) <= frame && green[green.len() - 1].abs_diff(1_000) <= frame * 2,
                "{}: {green:?}",
                encoder.name
            );
            assert_eq!(
                green.len() as u64,
                green.last().unwrap().div_ceil(frame - 1) - green[0].div_ceil(frame - 1) + 1,
                "with no hole"
            );
            assert!(last.0 > 500, "it says how far it is");
        }
    }

    #[test]
    fn tracks_of_text_and_of_sound_go_in_without_touching_the_picture() {
        let tools = built();
        let dir = tempfile::tempdir().unwrap();
        let mut texts = Vec::new();
        for (language, text) in [("pt-BR", "Olá, água."), ("zh-Hans", "河流")] {
            let file = dir.path().join(format!("{language}.srt"));
            fs::write(&file, format!("1\n00:00:00,100 --> 00:00:01,000\n{text}\n")).unwrap();
            texts.push(TextTrack { file, language: language.into(), title: language.into() });
        }
        for container in [Container::Mp4, Container::Mkv] {
            let out = dir.path().join(format!("out.{}", container.extension()));
            let stream = streams(&fixture("clip.mp4")).iter().position(|one| one.0 == "audio").unwrap() as u32;
            let sound = [SoundCodec::Copy, SoundCodec::Aac].map(|codec| SoundTrack {
                file: fixture("clip.mp4"),
                stream,
                codec,
                language: "en".into(),
                title: "Original".into(),
                synthetic: false,
            });
            let ask = Render {
                sound: sound.into(),
                texts: texts.clone(),
                ..ask("clip.mp4", out.clone(), container, Image::Copy)
            };
            tools.render(&ask, None, None, &NEVER, |_| {}).unwrap();
            let kinds = streams(&out);
            let of =
                |kind: &str| kinds.iter().filter(|one| one.0 == kind).map(|one| one.2.as_str()).collect::<Vec<_>>();
            assert_eq!((of("audio"), of("subtitle")), (vec!["eng", "eng"], vec!["por", "zho"]), "{container:?}");
            assert_eq!(
                points(&out, 40, 40),
                points(&fixture("clip.mp4"), 40, 40),
                "the picture is the same, to the last point"
            );
        }
    }

    #[test]
    fn sound_alone_leaves_as_mp3_and_as_wav_and_only_the_stretch_that_was_asked() {
        let tools = built();
        let dir = tempfile::tempdir().unwrap();
        for (container, codec, name) in
            [(Container::Mp3, SoundCodec::Mp3, "mp3"), (Container::Wav, SoundCodec::Pcm, "pcm_s16le")]
        {
            let out = dir.path().join(format!("out.{}", container.extension()));
            let sound = SoundTrack {
                file: fixture("tone.wav"),
                stream: 0,
                codec,
                language: "und".into(),
                title: String::new(),
                synthetic: false,
            };
            let range = Some((Millis(500), Millis(1_500)));
            let ask = Render {
                source: fixture("tone.wav"),
                sound: vec![sound],
                range,
                ..ask("tone.wav", out.clone(), container, Image::None)
            };
            tools.render(&ask, None, None, &NEVER, |_| {}).unwrap();
            assert_eq!(streams(&out)[0].1, name);
            let list = arguments([
                &"-v",
                &"error",
                &"-i",
                &input(&out),
                &"-ac",
                &"1",
                &"-ar",
                &"8000",
                &"-f",
                &"s16le",
                &"pipe:1",
            ]);
            let limits = Limits { time: Duration::from_secs(20), output: 1 << 20 };
            let bytes = Tools::read(&tools.ffmpeg, &list, limits, &NEVER).unwrap().len();
            assert!(bytes.abs_diff(16_000) < 1_600, "one second: {bytes}");
        }
    }

    #[test]
    fn what_stops_in_the_middle_leaves_nothing() {
        let tools = built();
        let dir = tempfile::tempdir().unwrap();
        let ask = ask("clip.mp4", dir.path().join("out.mp4"), Container::Mp4, Image::Copy);
        assert!(matches!(tools.render(&ask, None, None, &AtomicBool::new(true), |_| {}), Err(MediaError::Cancelled)));
        let wrong = Render { source: fixture("not-here.mp4"), ..ask };
        assert!(tools.render(&wrong, None, None, &NEVER, |_| {}).is_err());
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
    }
}
