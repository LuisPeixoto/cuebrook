//! Files of video and of sound, made from what the project has.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use cuebrook_core::{LayerId, MediaId, Millis, TaskId};
use cuebrook_draw::{Drawer, state};
use cuebrook_media::{
    Codec, Container, Encoder, Image, Look, MediaError, Over, Render, SoundCodec, SoundTrack, TextTrack, Tools,
};
use cuebrook_storage::{NewTask, Task, TaskKind};
use cuebrook_subtitles::{Shown, Style, SubtitleFormat, styled, write};
use serde::{Deserialize, Serialize};

use crate::captions::{make, shown};
use crate::export::{clean_name, date, save};
use crate::queue::Runner;
use crate::share::free_name;
use crate::{Event, Library, Note, Problem, Result, lock, now};

/// How the subtitles go in the video.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum How {
    #[default]
    None,
    /// Tracks that who watches turns on and off.
    Soft,
    /// Drawn in the picture. One video for each language.
    Burned,
    /// The original and the translation, drawn in the picture.
    Bilingual,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Quality {
    Low,
    Medium,
    #[default]
    High,
}

/// A track of sound of the source, or a file that the person added.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SoundAsk {
    #[serde(default)]
    pub stream: Option<u32>,
    /// The number of an added file.
    #[serde(default)]
    pub extra: Option<usize>,
    /// The dubbing of this translation, already mixed.
    #[serde(default)]
    pub dub: Option<LayerId>,
    pub language: String,
    pub title: String,
}

/// A language, with its name in the words of who asks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Said {
    /// The text, and not its subtitles: they are found, or made.
    pub text: LayerId,
    pub title: String,
}

/// What to make. With burned subtitles, each language is a video.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RenderAsk {
    pub media: MediaId,
    pub container: Container,
    #[serde(default)]
    pub how: How,
    #[serde(default)]
    pub languages: Vec<Said>,
    /// The other language of a bilingual video.
    #[serde(default)]
    pub beside: Option<LayerId>,
    /// None keeps the picture as it is, when nothing is drawn over it.
    #[serde(default)]
    pub codec: Option<Codec>,
    /// Lines of the picture. None keeps the ones of the source.
    #[serde(default)]
    pub height: Option<u32>,
    #[serde(default)]
    pub rate: Option<(u32, u32)>,
    #[serde(default)]
    pub quality: Quality,
    #[serde(default)]
    pub bit_rate: Option<u64>,
    pub hardware: bool,
    pub sound: Vec<SoundAsk>,
    /// `{project}`, `{media}`, `{language}` and `{date}` take their values.
    pub name: String,
}

/// One file, as the task keeps it. The paths never leave this computer: the interface has no way to read them.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Work {
    container: Container,
    how: How,
    languages: Vec<Said>,
    beside: Option<LayerId>,
    codec: Option<Codec>,
    height: Option<u32>,
    rate: Option<(u32, u32)>,
    quality: Quality,
    bit_rate: Option<u64>,
    hardware: bool,
    sound: Vec<(PathBuf, u32, SoundAsk)>,
    folder: PathBuf,
    name: String,
    /// The language of the video, for the list of tasks.
    language: String,
}

/// What the screen of the video shows about a file and about this computer.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VideoView {
    pub codec: String,
    pub width: u32,
    pub height: u32,
    pub rate: (u32, u32),
    pub bit_rate: Option<u64>,
    pub hdr: bool,
    /// Whether the picture can go as it is into each kind of file.
    pub copies_mp4: bool,
    pub encoders: Vec<Encoder>,
    pub folder: Option<String>,
    pub free: Option<u64>,
    pub extras: Vec<ExtraView>,
    /// The translations that have a dubbing ready to go in a video.
    pub dubs: Vec<LayerId>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ExtraView {
    pub name: String,
    pub duration: Option<Millis>,
}

/// A short piece, made as the whole one will be, to be watched before.
#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Sample {
    /// Milliseconds of work for each second of video.
    pub pace: u64,
    /// Bits in a second of the finished file.
    pub bit_rate: u64,
}

/// Where the videos go, and the files of sound that were added. They live while the app is open.
#[derive(Default)]
pub(crate) struct Studio {
    folder: Option<PathBuf>,
    extras: Vec<(MediaId, PathBuf, ExtraView)>,
    encoders: Option<Vec<Encoder>>,
}

/// Seconds of the piece that is watched before.
const SAMPLE: u64 = 6_000;

/// Bits in a second that a picture of this size needs.
fn bits(codec: Codec, (width, height): (u32, u32), rate: (u32, u32), quality: Quality) -> u64 {
    let points = u64::from(width) * u64::from(height) * u64::from(rate.0) / u64::from(rate.1.max(1));
    // Thousandths of a bit for each point.
    let each = match quality {
        Quality::Low => 45,
        Quality::Medium => 85,
        Quality::High => 150,
    };
    let better = match codec {
        Codec::H264 => 100,
        Codec::Hevc => 62,
        Codec::Av1 => 48,
    };
    (points * each * better / 100_000).clamp(200_000, 200_000_000)
}

fn even(value: u32) -> u32 {
    (value / 2 * 2).max(2)
}

/// The encoder for a codec, and the ones to try when it gives up: a card can be busy, or refuse this size.
fn choices(all: &[Encoder], codec: Codec, hardware: bool) -> Vec<Encoder> {
    let of = |codec: Codec| all.iter().filter(move |one| one.codec == codec);
    let mut list: Vec<_> = of(codec).filter(|one| hardware || !one.hardware).cloned().collect();
    // Without a card, some computers only write a codec by it.
    list.extend(of(codec).filter(|one| !hardware && one.hardware).cloned());
    list.extend(of(Codec::Av1).filter(|_| codec != Codec::Av1).cloned());
    list
}

/// Where the drawings of a video fall, so only that part goes to the encoder.
fn part(
    cues: &[Shown],
    style: &Style,
    drawer: &mut Drawer,
    (width, height): (u32, u32),
) -> Option<(u32, u32, u32, u32)> {
    let mut all: Option<(i32, i32, i32, i32)> = None;
    for cue in cues {
        // After its entrance, when it has its whole size.
        let at = (cue.from + u64::from(style.entrance)).min(cue.to.saturating_sub(1));
        if let Some(one) = drawer.draw(cue, style, at, width, height) {
            let (right, bottom) = (one.x + one.width.cast_signed(), one.y + one.height.cast_signed());
            all = Some(all.map_or((one.x, one.y, right, bottom), |(x, y, r, b)| {
                (x.min(one.x), y.min(one.y), r.max(right), b.max(bottom))
            }));
        }
    }
    let (x, y, right, bottom) = all?;
    // The entrance that rises begins lower.
    let more = (height / 24).cast_signed();
    let clip = |value: i32, most: u32| u32::try_from(value.max(0)).unwrap_or(0).min(most) / 2 * 2;
    let (x, y) = (clip(x, width - 2), clip(y, height - 2));
    let (right, bottom) = (clip(right + 2, width), clip(bottom + more, height));
    (right > x && bottom > y).then(|| (x, y, right - x, bottom - y))
}

/// Puts a drawing in its place inside the part. The encoder wants the colours whole, and not multiplied by the opacity.
fn place(part: &mut [u8], (x, y, width, height): (u32, u32, u32, u32), one: &cuebrook_draw::Picture) {
    let (left, top) = (one.x - x.cast_signed(), one.y - y.cast_signed());
    for (row, line) in one.pixels.chunks_exact(one.width as usize * 4).enumerate() {
        let to_row = top + i32::try_from(row).unwrap_or(i32::MAX);
        if to_row < 0 || to_row >= height.cast_signed() {
            continue;
        }
        for (column, point) in line.as_chunks::<4>().0.iter().enumerate() {
            let to = left + i32::try_from(column).unwrap_or(i32::MAX);
            if point[3] == 0 || to < 0 || to >= width.cast_signed() {
                continue;
            }
            let start = (to_row.cast_unsigned() as usize * width as usize + to.cast_unsigned() as usize) * 4;
            let over = u32::from(point[3]);
            #[allow(clippy::cast_possible_truncation, reason = "it is at most 255")]
            let whole = |value: u8| ((u32::from(value) * 255 + over / 2) / over).min(255) as u8;
            part[start..start + 4].copy_from_slice(&[whole(point[0]), whole(point[1]), whole(point[2]), point[3]]);
        }
    }
}

/// Everything that a rendering reads, already found.
struct Scene {
    look: Option<Look>,
    render: Render,
    encoders: Vec<Encoder>,
    burned: Option<(Vec<Shown>, Style, String)>,
}

impl Scene {
    /// Runs it with the first encoder that accepts the work.
    fn play(mut self, tools: &Tools, cancel: &AtomicBool, mut progress: impl FnMut(Millis)) -> Result<Option<Encoder>> {
        let Image::Encode { width, height, .. } = self.render.image else {
            tools.render(&self.render, self.look.as_ref(), None, cancel, progress)?;
            return Ok(None);
        };
        let mut drawer = self.burned.as_ref().map(|(_, _, language)| Drawer::new(language, true));
        let area = match (&self.burned, &mut drawer) {
            (Some((cues, style, _)), Some(drawer)) => part(cues, style, drawer, (width, height)),
            _ => None,
        };
        let rate = self.look.as_ref().map_or((25, 1), |look| look.rate);
        let encoders = std::mem::take(&mut self.encoders);
        for (index, encoder) in encoders.iter().enumerate() {
            if let Image::Encode { encoder: used, .. } = &mut self.render.image {
                *used = encoder.clone();
            }
            let answer = match (&self.burned, &mut drawer, area) {
                (Some((cues, style, _)), Some(drawer), Some(area)) => {
                    let mut last = (usize::MAX, 0);
                    let mut from = 0;
                    let mut draw = |at: u64, buffer: &mut [u8]| {
                        // Time only goes on, so what ended is not looked at again.
                        while from < cues.len() && cues[from].to <= at {
                            from += 1;
                        }
                        let found = cues[from..].iter().take_while(|cue| cue.from <= at).position(|cue| cue.to > at);
                        let index = found.map_or(usize::MAX, |found| found + from);
                        let seen = (index, cues.get(index).map_or(0, |cue| state(cue, style, at)));
                        if seen != last {
                            last = seen;
                            buffer.fill(0);
                            if let Some(one) =
                                cues.get(index).and_then(|cue| drawer.draw(cue, style, at, width, height))
                            {
                                place(buffer, area, &one);
                            }
                        }
                    };
                    let (x, y, wide, high) = area;
                    let over = Over { x, y, width: wide, height: high, rate, draw: &mut draw };
                    tools.render(&self.render, self.look.as_ref(), Some(over), cancel, &mut progress)
                }
                _ => tools.render(&self.render, self.look.as_ref(), None, cancel, &mut progress),
            };
            match answer {
                Ok(()) => return Ok(Some(encoder.clone())),
                // A card can be busy, or refuse a picture of this size. Another encoder can still do it.
                Err(MediaError::Encoder) if index + 1 < encoders.len() => {}
                Err(error) => return Err(error.into()),
            }
        }
        Err(Problem::NoEncoder)
    }
}

impl Runner {
    pub(crate) fn render(&self, task: &Task, cancel: &AtomicBool) -> Result<()> {
        let work: Work =
            serde_json::from_str(&task.options).map_err(|_| Problem::Unexpected("task: options".into()))?;
        let temporary = self.dir.join("temporary").join(task.id.to_string());
        let start = Instant::now();
        let done = (|| {
            let out = free_name(&work.folder.join(format!("{}.{}", work.name, work.container.extension())));
            let scene = scene(
                &self.store,
                &self.tools,
                &self.studio,
                task.media,
                &work,
                &out,
                &temporary,
                None,
                self.threads(),
                cancel,
            )?;
            let total = scene.render.duration.0;
            scene.play(&self.tools, cancel, |at| {
                (self.tell)(Event::Transcribing { task: task.id, done: at.0.min(total), total });
            })?;
            self.journal.write(Note::Rendered { seconds: total / 1_000, took: start.elapsed().as_secs() });
            Ok(())
        })();
        let _ = fs::remove_dir_all(&temporary);
        // What was asked to stop is not a problem of the file.
        if cancel.load(Ordering::Relaxed) { Err(Problem::Cancelled) } else { done }
    }
}

/// Finds everything that the work needs, and says before starting when it cannot be done.
#[allow(clippy::too_many_arguments, reason = "the queue and the sample give them from different places")]
fn scene(
    store: &std::sync::Mutex<cuebrook_storage::Store>,
    tools: &Tools,
    studio: &std::sync::Mutex<Studio>,
    media: MediaId,
    work: &Work,
    out: &Path,
    temporary: &Path,
    range: Option<(u64, u64)>,
    threads: usize,
    cancel: &AtomicBool,
) -> Result<Scene> {
    let entry = lock(store).one_media(media)?;
    let source = PathBuf::from(&entry.media.path);
    if !source.is_file() {
        return Err(Problem::FileMissing);
    }
    let video = entry.media.probe.video.is_some() && matches!(work.container, Container::Mp4 | Container::Mkv);
    let duration = entry.media.probe.duration.unwrap_or(Millis(0));
    let look = if video { Some(tools.look(&source, cancel)?) } else { None };
    let mut burned = None;
    let mut texts = Vec::new();
    match work.how {
        How::Burned | How::Bilingual if video => {
            let of = work.languages.first().ok_or(Problem::NoText)?;
            let layer = make(store, of.text, None)?;
            burned = Some(shown(store, layer, work.beside.filter(|_| work.how == How::Bilingual))?);
        }
        How::Soft if video => {
            fs::create_dir_all(temporary)?;
            for (index, of) in work.languages.iter().enumerate() {
                let layer = make(store, of.text, None)?;
                let (cues, style, language) = shown(store, layer, None)?;
                // MP4 has only plain text. The other one keeps the look.
                let (text, end) = if work.container == Container::Mkv {
                    (styled(&cues, SubtitleFormat::Ass, &style), "ass")
                } else {
                    let plain: Vec<_> = cues
                        .into_iter()
                        .map(|one| cuebrook_subtitles::Cue {
                            from: one.from,
                            to: one.to,
                            text: one.text,
                            speaker: String::new(),
                        })
                        .collect();
                    (write(&plain, SubtitleFormat::Srt), "srt")
                };
                let file = temporary.join(format!("{index}.{end}"));
                save(&file, text.as_bytes())?;
                texts.push(TextTrack { file, language, title: of.title.clone() });
            }
        }
        _ => {}
    }
    let mut encoders = Vec::new();
    let image = match &look {
        None => Image::None,
        Some(look) => {
            let changes = work.height.is_some_and(|height| height != look.height) || work.rate.is_some();
            let takes = work.container.takes_picture(&look.codec);
            if burned.is_none() && !changes && work.codec.is_none() && takes {
                Image::Copy
            } else {
                // A picture brighter than a common screen loses its light in H.264.
                let codec = work.codec.unwrap_or(if look.hdr { Codec::Hevc } else { Codec::H264 });
                encoders = choices(&known(studio, tools, cancel), codec, work.hardware);
                let first = encoders.first().ok_or(Problem::NoEncoder)?.clone();
                let height = even(work.height.unwrap_or(look.height).min(4_320));
                let width = u64::from(look.width) * u64::from(height) / u64::from(look.height);
                let width = even(u32::try_from(width).unwrap_or(look.width));
                let rate = work.rate.or(Some(look.rate)).unwrap_or((25, 1));
                let mut bit_rate =
                    work.bit_rate.unwrap_or_else(|| bits(first.codec, (width, height), rate, work.quality));
                // More bits than the source has only make the file larger.
                if let (Some(had), None) = (look.bit_rate, work.bit_rate) {
                    bit_rate = bit_rate.min((had * 3 / 2).max(400_000));
                }
                Image::Encode {
                    encoder: first,
                    width,
                    height,
                    rate: work.rate,
                    bit_rate: bit_rate.clamp(100_000, 400_000_000),
                    ten_bits: look.ten_bits,
                }
            }
        }
    };
    let sound = work
        .sound
        .iter()
        .map(|(file, stream, of)| {
            let codec = entry.media.probe.audio.iter().find(|track| track.stream == *stream && *file == source);
            let codec = match work.container {
                Container::Wav => SoundCodec::Pcm,
                container if codec.is_some_and(|track| container.takes_sound(&track.codec)) => SoundCodec::Copy,
                Container::Mp3 => SoundCodec::Mp3,
                Container::Mp4 | Container::Mkv => SoundCodec::Aac,
            };
            SoundTrack {
                file: file.clone(),
                stream: *stream,
                codec,
                language: of.language.clone(),
                title: of.title.clone(),
                synthetic: of.dub.is_some(),
            }
        })
        .collect::<Vec<_>>();
    if look.is_none() && sound.is_empty() {
        return Err(Problem::NothingToMake);
    }
    let length = range.map_or(duration.0, |(from, to)| to - from);
    let needed = match &image {
        Image::Encode { bit_rate, .. } => bit_rate * length / 8_000,
        Image::Copy => entry.media.size,
        Image::None => 1_500 * length / 8,
    };
    let folder = out.parent().ok_or(Problem::NoPermission)?;
    // Said before hours of work, and not after them.
    if cuebrook_models::free_space(folder).is_some_and(|free| free < needed + (50 << 20)) {
        return Err(Problem::DiskFull);
    }
    let range = range.map(|(from, to)| (Millis(from), Millis(to)));
    let render = Render {
        source,
        out: out.to_owned(),
        container: work.container,
        image,
        sound,
        texts,
        range,
        duration,
        threads,
    };
    Ok(Scene { look, render, encoders, burned })
}

fn known(studio: &std::sync::Mutex<Studio>, tools: &Tools, cancel: &AtomicBool) -> Vec<Encoder> {
    if let Some(found) = &lock(studio).encoders {
        return found.clone();
    }
    let found = tools.encoders(cancel);
    lock(studio).encoders = Some(found.clone());
    found
}

impl Library {
    fn renders(&self) -> Result<&Tools> {
        self.tools.as_ref().ok_or(Problem::ToolsMissing)
    }

    pub fn video_view(&self, media: MediaId) -> Result<VideoView> {
        let tools = self.renders()?;
        let entry = self.store().one_media(media)?;
        let never = AtomicBool::new(false);
        let look = match entry.media.probe.video {
            Some(_) => tools.look(Path::new(&entry.media.path), &never)?,
            None => return Err(Problem::NothingToMake),
        };
        let encoders = known(&self.studio, tools, &never);
        let studio = lock(&self.studio);
        let folder = studio.folder.clone();
        Ok(VideoView {
            copies_mp4: Container::Mp4.takes_picture(&look.codec),
            codec: look.codec,
            width: look.width,
            height: look.height,
            rate: look.rate,
            bit_rate: look.bit_rate,
            hdr: look.hdr,
            encoders,
            free: folder.as_deref().and_then(cuebrook_models::free_space),
            folder: folder.map(|folder| folder.to_string_lossy().into_owned()),
            dubs: self.mixed_dubs(media)?,
            extras: studio.extras.iter().filter(|(of, ..)| *of == media).map(|(.., view)| view.clone()).collect(),
        })
    }

    /// Where the files go. Only a window of the system calls this.
    pub fn set_video_folder(&self, folder: PathBuf) {
        lock(&self.studio).folder = Some(folder);
    }

    pub fn video_folder(&self) -> Option<PathBuf> {
        lock(&self.studio).folder.clone()
    }

    /// Adds a file of sound to the tracks of a video: a narration, or another version of the voice.
    pub fn add_sound(&self, media: MediaId, path: &Path) -> Result<()> {
        let never = AtomicBool::new(false);
        let end = path.extension().map(|end| end.to_string_lossy().to_lowercase()).unwrap_or_default();
        let format = cuebrook_core::Format::ALL.iter().find(|one| one.extensions().contains(&end.as_str()));
        let found = self.renders()?.examine(path, *format.ok_or(Problem::NoSound)?, &never)?;
        if found.probe.audio.is_empty() || !found.check.can_import() {
            return Err(Problem::NoSound);
        }
        let name = path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
        let view = ExtraView { name, duration: found.probe.duration };
        lock(&self.studio).extras.push((media, path.to_owned(), view));
        Ok(())
    }

    fn sounds(&self, ask: &RenderAsk) -> Result<Vec<(PathBuf, u32, SoundAsk)>> {
        let entry = self.store().one_media(ask.media)?;
        let studio = lock(&self.studio);
        let mine: Vec<_> = studio.extras.iter().filter(|(of, ..)| *of == ask.media).map(|(_, path, _)| path).collect();
        ask.sound
            .iter()
            .map(|one| {
                if let Some(layer) = one.dub {
                    return Ok((self.mixed_dub(ask.media, layer)?, 0, one.clone()));
                }
                if let Some(extra) = one.extra {
                    let path = (*mine.get(extra).ok_or(Problem::NotFound)?).clone();
                    // The first sound of the file, that is after the picture when it is a video.
                    let never = AtomicBool::new(false);
                    let stream = self.renders()?.first_sound(&path, &never)?;
                    return Ok((path, stream, one.clone()));
                }
                let stream = one.stream.ok_or(Problem::NotFound)?;
                if !entry.media.probe.audio.iter().any(|track| track.stream == stream) {
                    return Err(Problem::NotFound);
                }
                Ok((PathBuf::from(&entry.media.path), stream, one.clone()))
            })
            .collect()
    }

    fn works(&self, ask: &RenderAsk, folder: &Path) -> Result<Vec<Work>> {
        let (media, project) = {
            let store = self.store();
            let media = store.one_media(ask.media)?.media;
            let project = store.project(media.project)?.name;
            (media, project)
        };
        let sound = self.sounds(ask)?;
        let apart = matches!(ask.how, How::Burned | How::Bilingual);
        let groups: Vec<Vec<Said>> = if apart {
            ask.languages.iter().map(|one| vec![one.clone()]).collect()
        } else {
            vec![ask.languages.clone()]
        };
        if (apart || ask.how == How::Soft) && ask.languages.is_empty() {
            return Err(Problem::NoText);
        }
        groups
            .into_iter()
            .map(|languages| {
                let language = match languages.first() {
                    Some(one) if apart => self.store().layer(one.text)?.language,
                    _ => String::new(),
                };
                let values = [
                    ("{project}", project.as_str()),
                    ("{media}", media.name.as_str()),
                    ("{language}", language.as_str()),
                    ("{date}", &date(now())),
                ];
                let name = values.iter().fold(ask.name.clone(), |name, (mark, value)| name.replace(mark, value));
                Ok(Work {
                    container: ask.container,
                    how: ask.how,
                    languages,
                    beside: ask.beside,
                    codec: ask.codec,
                    height: ask.height,
                    rate: ask.rate.filter(|(up, down)| *up > 0 && *down > 0 && up / down <= 240),
                    quality: ask.quality,
                    bit_rate: ask.bit_rate,
                    hardware: ask.hardware,
                    sound: sound.clone(),
                    folder: folder.to_owned(),
                    // A name with nothing after the last sign, when the video has no language.
                    name: clean_name(name.trim_end_matches(['_', '-', ' '])),
                    language,
                })
            })
            .collect()
    }

    /// Puts the files in the queue: one, or one for each language when the subtitles are drawn.
    pub fn render(&self, ask: &RenderAsk) -> Result<Vec<TaskId>> {
        let folder = self.video_folder().ok_or(Problem::NoFolder)?;
        let tasks = self
            .works(ask, &folder)?
            .into_iter()
            .map(|work| {
                Ok(NewTask {
                    kind: TaskKind::Render,
                    layer: None,
                    into: None,
                    options: serde_json::to_string(&work).map_err(|_| Problem::Unexpected("task: options".into()))?,
                    ..NewTask::transcription(ask.media, "", None, 0)
                })
            })
            .collect::<Result<Vec<_>>>()?;
        let ids = self.store().add_tasks(&tasks, now())?;
        self.tasks_changed();
        Ok(ids)
    }

    /// Makes a few seconds of the first file, exactly as it will be, and says how long the whole takes.
    pub fn render_sample(&self, ask: &RenderAsk, at: u64) -> Result<Sample> {
        let dir = self.dir.join("temporary");
        let work = self.works(ask, &dir)?.into_iter().next().ok_or(Problem::NothingToMake)?;
        let duration = self.store().one_media(ask.media)?.media.probe.duration.map_or(0, |duration| duration.0);
        let from = at.min(duration.saturating_sub(SAMPLE));
        let to = (from + SAMPLE).min(duration.max(1));
        let (out, texts) = (self.sample_file(), dir.join("sample"));
        fs::create_dir_all(&dir)?;
        let never = AtomicBool::new(false);
        let tools = self.renders()?;
        let scene = scene(
            &self.store,
            tools,
            &self.studio,
            ask.media,
            &work,
            &out,
            &texts,
            Some((from, to)),
            self.studio_threads(),
            &never,
        )?;
        let start = Instant::now();
        let done = scene.play(tools, &never, |_| {});
        let _ = fs::remove_dir_all(&texts);
        done?;
        let length = (to - from).max(1);
        let took = u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX);
        Ok(Sample { pace: took * 1_000 / length, bit_rate: fs::metadata(&out)?.len() * 8_000 / length })
    }

    /// The threads that a person allowed, or half of the processor.
    fn studio_threads(&self) -> usize {
        self.queue.as_ref().map_or(4, crate::queue::Queue::threads)
    }

    /// The piece that was made to be watched.
    pub fn sample_file(&self) -> PathBuf {
        self.dir.join("temporary").join("sample.mp4")
    }
}
