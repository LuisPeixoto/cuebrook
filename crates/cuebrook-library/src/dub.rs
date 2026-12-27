//! Dubbing: each line of a translation said by a ready voice, in the time of the original, and mixed over it (docs/adr/0012-dubbing.md).

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use cuebrook_core::{LayerId, LayerKind, MediaId, Segment, SegmentId, SpeakerId, TaskId, base_language};
use cuebrook_media::{Blend, FULL, Raw, SoundFile, blend};
use cuebrook_storage::{NewTask, Task, TaskKind};
use cuebrook_voice::{SAID, Sayer, doubtful};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::queue::Runner;
use crate::share::free_name;
use crate::{Event, Library, Problem, Result, lock, now, work_dir};

/// The model of the catalogue that says a text.
pub(crate) const VOICE: &str = "supertonic-3";
const FOLDER: &str = "dub";
const MADE: &str = "made.json";
const MIX: &str = "mix.flac";
/// What stays between a line and the next one, in milliseconds.
const BREATH: u64 = 80;
/// A line that a person wants faster never goes beyond this, in thousandths. After it nobody follows.
const FASTEST: u64 = 1_400;

/// What a person decided about a line that does not fit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Accepted {
    /// Faster than the others.
    Faster,
    /// Longer than the original.
    Over,
}

/// What a person chose for the dubbing of a translation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DubChoice {
    /// The voice of each speaker. Without one here, it is a ready one by turn. `None` keeps the original voice.
    pub voices: BTreeMap<String, Option<String>>,
    /// How low the original voice stays, in decibels.
    pub original: f32,
    pub rest: f32,
    /// The music goes down while someone speaks.
    pub duck: bool,
    /// Voice and music apart. It needs its model.
    pub separate: bool,
    /// How much faster a line can be without asking, in percent.
    pub faster: u8,
    /// Texts only for the dubbing.
    pub texts: BTreeMap<SegmentId, String>,
    pub accepted: BTreeMap<SegmentId, Accepted>,
}

impl Default for DubChoice {
    fn default() -> Self {
        Self {
            voices: BTreeMap::new(),
            original: -24.0,
            rest: 0.0,
            duck: true,
            separate: false,
            faster: 10,
            texts: BTreeMap::new(),
            accepted: BTreeMap::new(),
        }
    }
}

/// What is in the options of a translation. The subtitles have others, in layers of their own.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Kept {
    dub: DubChoice,
}

/// A line that was said.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Made {
    /// The text, the voice and the speed that it was made with.
    of: String,
    /// How long the voice takes by itself.
    natural: u64,
    length: u64,
    speed: u64,
}

type Said = BTreeMap<SegmentId, Made>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum DubState {
    /// The original voice stays.
    Original,
    Waiting,
    Fits,
    /// Faster than the voice by itself, inside of what was allowed.
    Faster,
    /// It does not fit, and nobody decided yet.
    Long,
    /// It does not fit, and a person let it.
    Over,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DubLine {
    pub segment: SegmentId,
    pub from: u64,
    pub to: u64,
    /// Until where it can go: the pause after it is its own.
    pub room: u64,
    pub speaker: Option<SpeakerId>,
    pub text: String,
    /// It is not the text of the translation.
    pub own_text: bool,
    pub voice: Option<String>,
    pub state: DubState,
    pub natural: Option<u64>,
    pub length: Option<u64>,
    /// In thousandths.
    pub speed: Option<u64>,
    /// Numbers that the voice can say wrong.
    pub doubtful: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DubView {
    pub choice: DubChoice,
    pub lines: Vec<DubLine>,
    /// The voice of each speaker, with the ones that were given by turn. The empty name is who has none.
    pub voices: BTreeMap<String, Option<String>>,
    /// The names of the ready voices.
    pub ready: Vec<String>,
    /// The voice speaks this language.
    pub speaks: bool,
    pub installed: bool,
    pub separates: bool,
    /// The mixed sound is there, and it is of what is here now.
    pub mixed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "lowercase", tag = "what")]
enum Job {
    /// Says the lines that are missing, or these again, and mixes.
    Make {
        layer: LayerId,
        only: Vec<SegmentId>,
    },
    Save {
        layer: LayerId,
        file: PathBuf,
        kind: SoundFile,
    },
}

/// A line with everything that says how it has to sound.
struct Plan {
    segment: Segment,
    room: u64,
    text: String,
    voice: Option<String>,
}

/// Five and five, one after the other: two people in a conversation begin with voices that nobody confuses.
const READY: [&str; 10] = ["F1", "M1", "F2", "M2", "F3", "M3", "F4", "M4", "F5", "M5"];

fn key(speaker: Option<SpeakerId>) -> String {
    speaker.map(|id| id.to_string()).unwrap_or_default()
}

/// The voice of each one, with the ones that nobody chose given by turn.
fn cast(segments: &[Segment], choice: &DubChoice) -> BTreeMap<String, Option<String>> {
    let mut out: BTreeMap<String, Option<String>> = BTreeMap::new();
    let mut order: Vec<String> = Vec::new();
    for segment in segments {
        let key = key(segment.speaker);
        if !order.contains(&key) {
            order.push(key);
        }
    }
    let mut free = READY.iter().filter(|name| !choice.voices.values().flatten().any(|taken| taken == *name)).cycle();
    for key in order {
        let voice = match choice.voices.get(&key) {
            Some(Some(name)) if READY.contains(&name.as_str()) => Some(name.clone()),
            Some(None) => None,
            _ => Some((*free.next().unwrap_or(&READY[0])).to_owned()),
        };
        out.insert(key, voice);
    }
    out
}

fn plans(segments: &[Segment], choice: &DubChoice, length: u64) -> Vec<Plan> {
    let voices = cast(segments, choice);
    let mut list: Vec<_> = segments.iter().filter(|one| !one.text.trim().is_empty()).cloned().collect();
    list.sort_by_key(|one| (one.from, one.to, one.id));
    let ends: Vec<_> = (0..list.len())
        .map(|at| list.get(at + 1).map_or(length.max(list[at].to), |next| next.from.saturating_sub(BREATH)))
        .collect();
    list.into_iter()
        .zip(ends)
        .map(|(segment, end)| Plan {
            room: end.max(segment.to).saturating_sub(segment.from).max(1),
            text: choice.texts.get(&segment.id).cloned().unwrap_or_else(|| segment.text.clone()),
            voice: voices.get(&key(segment.speaker)).cloned().flatten(),
            segment,
        })
        .collect()
}

/// The speed of a line, and how it stays. `natural` is how long the voice takes by itself.
fn fit(natural: u64, slot: u64, room: u64, faster: u8, accepted: Option<Accepted>) -> (u64, DubState) {
    if natural <= room.max(slot) {
        return (1_000, DubState::Fits);
    }
    let needed = (natural * 1_000).div_ceil(room.max(1));
    let free = 1_000 + u64::from(faster) * 10;
    if needed <= free {
        return (needed, DubState::Faster);
    }
    match accepted {
        Some(Accepted::Faster) if needed <= FASTEST => (needed, DubState::Faster),
        Some(Accepted::Faster) => (FASTEST, DubState::Long),
        Some(Accepted::Over) => (free, DubState::Over),
        None => (free, DubState::Long),
    }
}

fn mark(text: &str, voice: &str, speed: u64) -> String {
    let hash = Sha256::digest(format!("1|{voice}|{speed}|{text}").as_bytes());
    hash.iter().take(12).map(|byte| format!("{byte:02x}")).collect()
}

fn read_made(dir: &Path) -> Said {
    fs::read(dir.join(MADE)).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default()
}

fn write_json<T: Serialize>(path: &Path, value: &T) -> Result<()> {
    let bytes = serde_json::to_vec(value).map_err(|_| Problem::Unexpected("dub: write".into()))?;
    let fresh = path.with_extension("new");
    fs::write(&fresh, bytes)?;
    Ok(fs::rename(fresh, path)?)
}

/// What the mixed sound was made of, so a change is seen.
fn stamp(plans: &[Plan], made: &Said, choice: &DubChoice) -> String {
    let mut hash = Sha256::new();
    for plan in plans {
        let said = made.get(&plan.segment.id).filter(|_| plan.voice.is_some()).map(|one| one.of.as_str());
        hash.update(format!("{}|{}|{}|", plan.segment.from, plan.segment.to, said.unwrap_or_default()));
    }
    hash.update(format!("{}|{}|{}|{}", choice.original, choice.rest, choice.duck, choice.separate));
    hash.finalize().iter().take(12).map(|byte| format!("{byte:02x}")).collect()
}

impl Runner {
    pub(crate) fn dub(&self, task: &Task, cancel: &AtomicBool) -> Result<()> {
        let job: Job = serde_json::from_str(&task.options).map_err(|_| Problem::Unexpected("task: options".into()))?;
        let entry = lock(&self.store).one_media(task.media)?;
        let total = entry.media.probe.duration.map_or(1, |duration| duration.0.max(1));
        let told = |percent: u64| {
            (self.tell)(Event::Transcribing { task: task.id, done: total * percent.min(100) / 100, total });
        };
        let temporary = self.dir.join("temporary").join(format!("{}.dub", task.id));
        fs::create_dir_all(&temporary)?;
        let work = work_dir(&self.dir, entry.media.project, task.media).join(FOLDER);
        let done = match job {
            Job::Make { layer, only } => {
                let dir = work.join(layer.to_string());
                self.say_lines(layer, &dir, &temporary, &only, total, cancel, &|percent| told(percent * 7 / 10))
                    .and_then(|()| {
                        self.mix(&entry, layer, &dir, &temporary, total, cancel, &|percent| told(70 + percent * 3 / 10))
                    })
            }
            Job::Save { layer, file, kind } => (|| {
                let mix = work.join(layer.to_string()).join(MIX);
                let raw = self.tools.to_raw(&mix, 0, Raw::at(&temporary.join("raw"), FULL, 2), &[], cancel)?;
                Ok(self.tools.write_sound(&raw, FULL, &[], kind, true, &free_name(&file), cancel)?)
            })(),
        };
        let _ = fs::remove_dir_all(temporary);
        (self.tell)(Event::Library);
        if cancel.load(Ordering::Relaxed) { Err(Problem::Cancelled) } else { done }
    }

    #[allow(clippy::too_many_arguments, reason = "each one is a part of one order")]
    fn say_lines(
        &self,
        layer: LayerId,
        dir: &Path,
        temporary: &Path,
        only: &[SegmentId],
        length: u64,
        cancel: &AtomicBool,
        told: &dyn Fn(u64),
    ) -> Result<()> {
        let (language, plans, choice) = {
            let store = lock(&self.store);
            let of = store.layer(layer)?;
            let choice = choice(&store, layer)?;
            (base_language(&of.language).to_owned(), plans(&store.segments(layer)?, &choice, length), choice)
        };
        fs::create_dir_all(dir)?;
        let mut made = read_made(dir);
        let spoken: Vec<_> = plans.iter().filter_map(|plan| Some((plan, plan.voice.as_ref()?))).collect();
        // The model is only read when there is something to say.
        let mut sayer: Option<Sayer> = None;
        for (at, (plan, voice)) in spoken.iter().enumerate() {
            if cancel.load(Ordering::Relaxed) {
                return Err(Problem::Cancelled);
            }
            told(at as u64 * 100 / spoken.len() as u64);
            let (id, file) = (plan.segment.id, dir.join(format!("{}.s16", plan.segment.id)));
            let slot = plan.segment.to - plan.segment.from;
            let accepted = choice.accepted.get(&id).copied();
            let same = |one: &&Made| one.of == mark(&plan.text, voice, one.speed);
            let old = made.get(&id).filter(same).cloned();
            if let Some(old) = &old
                && fit(old.natural, slot, plan.room, choice.faster, accepted).0 == old.speed
                && file.is_file()
                && !only.contains(&id)
            {
                continue;
            }
            if sayer.is_none() {
                let voices = self.engines.voices()?;
                sayer = Some(voices.say(&self.engines.speaking()?, temporary, self.threads())?);
            }
            let Some(sayer) = &mut sayer else { return Err(Problem::EngineFailed) };
            let natural = match &old {
                Some(old) => old.natural,
                None => sayer.length(&plan.text, &language, voice)?,
            };
            let (speed, _) = fit(natural, slot, plan.room, choice.faster, accepted);
            let sound = sayer.say(&plan.text, &language, voice, u32::try_from(speed).unwrap_or(1_000))?;
            #[allow(clippy::cast_possible_truncation, reason = "it is brought inside the limits")]
            let bytes: Vec<u8> =
                sound.iter().flat_map(|value| ((value.clamp(-1.0, 1.0) * 32_767.0) as i16).to_le_bytes()).collect();
            let fresh = file.with_extension("new");
            fs::write(&fresh, bytes)?;
            fs::rename(fresh, &file)?;
            let length = sound.len() as u64 * 1_000 / u64::from(SAID);
            made.insert(id, Made { of: mark(&plan.text, voice, speed), natural, length, speed });
            // After each one, so what was said is not said again.
            write_json(&dir.join(MADE), &made)?;
            (self.tell)(Event::Library);
        }
        // What belongs to lines that are not there any more.
        let known: Vec<_> = plans.iter().map(|plan| plan.segment.id).collect();
        made.retain(|id, _| {
            let stays = known.contains(id);
            if !stays {
                let _ = fs::remove_file(dir.join(format!("{id}.s16")));
            }
            stays
        });
        write_json(&dir.join(MADE), &made)
    }

    #[allow(clippy::too_many_arguments, reason = "each one is a part of one order")]
    fn mix(
        &self,
        entry: &cuebrook_storage::MediaEntry,
        layer: LayerId,
        dir: &Path,
        temporary: &Path,
        length: u64,
        cancel: &AtomicBool,
        told: &dyn Fn(u64),
    ) -> Result<()> {
        let (plans, choice) = {
            let store = lock(&self.store);
            let choice = choice(&store, layer)?;
            (plans(&store.segments(layer)?, &choice, length), choice)
        };
        let made = read_made(dir);
        let tools = &self.tools;
        let source = PathBuf::from(&entry.media.path);
        if !source.is_file() {
            return Err(Problem::FileMissing);
        }
        let track = entry.tracks.iter().find(|track| Some(track.id) == entry.media.chosen).ok_or(Problem::NoSound)?;
        // One line after the other in one file. A line that goes over the next one pushes it a little.
        let voice = temporary.join("voice.s16");
        let said = assemble(&plans, &made, dir, &voice, length)?;
        let voice_16 = temporary.join("voice.f32");
        to_floats(&voice, &voice_16)?;
        let dub = tools.change_raw(
            &Raw::at(&voice_16, SAID, 1),
            Raw::at(&temporary.join("dub"), FULL, 1),
            &[],
            None,
            cancel,
        )?;
        told(20);
        let original;
        let mut rest = None;
        if choice.separate {
            let models = self.engines.stems()?;
            let all =
                tools.to_raw(&source, track.track.stream, Raw::at(&temporary.join("all"), 44_100, 2), &[], cancel)?;
            let [a, b] = ["a", "b"].map(|name| Raw::at(&temporary.join(name), 44_100, 2));
            let outs = [a.file.as_path(), b.file.as_path()];
            let mut told_more = |percent: u8| told(20 + u64::from(percent) * 40 / 100);
            self.engines.voices()?.separate(
                [&models[0], &models[1]],
                &all.file,
                outs,
                self.threads(),
                cancel,
                &mut told_more,
            )?;
            original = tools.change_raw(&a, Raw::at(&temporary.join("original"), FULL, 2), &[], None, cancel)?;
            rest = Some(tools.change_raw(&b, Raw::at(&temporary.join("rest"), FULL, 2), &[], None, cancel)?);
        } else {
            original = tools.to_raw(
                &source,
                track.track.stream,
                Raw::at(&temporary.join("original"), FULL, 2),
                &[],
                cancel,
            )?;
        }
        told(65);
        // As loud as who spoke before, so nobody reaches for the volume.
        let loud = |raw: &Raw| Ok::<_, Problem>(raw.measure(cancel)?.loudness);
        let dub_gain = match (loud(&original)?, loud(&dub)?) {
            (Some(before), Some(now)) => (before - now).clamp(-12.0, 12.0),
            _ => 0.0,
        };
        let kept: Vec<_> =
            plans.iter().filter(|plan| plan.voice.is_none()).map(|plan| (plan.segment.from, plan.segment.to)).collect();
        let mixed = Raw::at(&temporary.join("mixed"), FULL, 2);
        let how = Blend {
            original: &original.file,
            rest: rest.as_ref().map(|raw| raw.file.as_path()),
            dub: &dub.file,
            original_gain: choice.original,
            rest_gain: choice.rest,
            dub_gain,
            duck: choice.duck,
            said: &said,
            kept: &kept,
        };
        blend(&how, &mixed.file)?;
        told(80);
        let top = ["alimiter=limit=0.94:attack=5:release=60:level=0".to_owned()];
        tools.write_sound(&mixed, FULL, &top, SoundFile::Flac, true, &dir.join(MIX), cancel)?;
        tools.prepare(&dir.join(MIX), 0, dir, cancel, |_| {})?;
        write_json(&dir.join("mix.json"), &stamp(&plans, &made, &choice))
    }
}

/// Puts every line in its place in one raw sound of 16 bits, at the rate of the voice. Says where each one speaks.
fn assemble(plans: &[Plan], made: &Said, dir: &Path, out: &Path, length: u64) -> Result<Vec<(u64, u64)>> {
    use std::io::Write as _;
    let mut file = std::io::BufWriter::with_capacity(1 << 20, fs::File::create(out)?);
    let samples = |time: u64| time * u64::from(SAID) / 1_000;
    let mut at = 0;
    let mut said = Vec::new();
    let silence = vec![0_u8; 1 << 16];
    let quiet = |file: &mut std::io::BufWriter<fs::File>, mut count: u64| -> Result<()> {
        while count > 0 {
            let now = count.min(silence.len() as u64 / 2);
            file.write_all(&silence[..usize::try_from(now).unwrap_or(0) * 2])?;
            count -= now;
        }
        Ok(())
    };
    for plan in plans.iter().filter(|plan| plan.voice.is_some()) {
        if !made.contains_key(&plan.segment.id) {
            continue;
        }
        let bytes = fs::read(dir.join(format!("{}.s16", plan.segment.id)))?;
        let start = samples(plan.segment.from).max(at);
        quiet(&mut file, start - at)?;
        file.write_all(&bytes)?;
        let end = start + bytes.len() as u64 / 2;
        said.push((start * 1_000 / u64::from(SAID), end * 1_000 / u64::from(SAID)));
        at = end;
    }
    quiet(&mut file, samples(length).saturating_sub(at))?;
    file.flush()?;
    Ok(said)
}

fn to_floats(from: &Path, to: &Path) -> Result<()> {
    use std::io::{Read as _, Write as _};
    let mut from = std::io::BufReader::with_capacity(1 << 20, fs::File::open(from)?);
    let mut to = std::io::BufWriter::with_capacity(1 << 20, fs::File::create(to)?);
    let mut piece = vec![0; 1 << 16];
    loop {
        // The size is even, and the file too, so no sample is cut between two pieces.
        let mut size = 0;
        while size < piece.len() {
            match from.read(&mut piece[size..])? {
                0 => break,
                more => size += more,
            }
        }
        if size == 0 {
            return Ok(to.flush()?);
        }
        for pair in piece[..size].as_chunks::<2>().0 {
            to.write_all(&(f32::from(i16::from_le_bytes(*pair)) / 32_768.0).to_le_bytes())?;
        }
    }
}

fn choice(store: &cuebrook_storage::Store, layer: LayerId) -> Result<DubChoice> {
    // What cannot be read is of another version, and is as if nothing had been chosen.
    Ok(serde_json::from_str::<Kept>(&store.layer_options(layer)?).unwrap_or_default().dub)
}

impl Library {
    /// `installed` and `separates` are said by who has the models, and `languages` are the ones of the voice.
    pub fn dub_view(
        &self,
        media: MediaId,
        layer: LayerId,
        installed: bool,
        separates: bool,
        languages: &[String],
    ) -> Result<DubView> {
        let (of, segments, choice, entry) = {
            let store = self.store();
            (store.layer(layer)?, store.segments(layer)?, choice(&store, layer)?, store.one_media(media)?)
        };
        if of.media != media || of.kind == LayerKind::Subtitles {
            return Err(Problem::NotFound);
        }
        let language = base_language(&of.language).to_owned();
        let length = entry.media.probe.duration.map_or(0, |duration| duration.0);
        let dir = self.dub_dir(&entry, layer);
        let made = read_made(&dir);
        let plans = plans(&segments, &choice, length);
        let stamped: Option<String> =
            fs::read(dir.join("mix.json")).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok());
        let complete = plans.iter().all(|plan| {
            plan.voice.as_ref().is_none_or(|voice| {
                made.get(&plan.segment.id).is_some_and(|one| one.of == mark(&plan.text, voice, one.speed))
            })
        });
        let mixed =
            complete && dir.join(MIX).is_file() && stamped.is_some_and(|old| old == stamp(&plans, &made, &choice));
        let lines = plans
            .iter()
            .map(|plan| {
                let id = plan.segment.id;
                let slot = plan.segment.to - plan.segment.from;
                let accepted = choice.accepted.get(&id).copied();
                let one = plan
                    .voice
                    .as_ref()
                    .and_then(|voice| made.get(&id).filter(|one| one.of == mark(&plan.text, voice, one.speed)));
                let state = match (&plan.voice, one) {
                    (None, _) => DubState::Original,
                    (_, None) => DubState::Waiting,
                    (_, Some(one)) => fit(one.natural, slot, plan.room, choice.faster, accepted).1,
                };
                DubLine {
                    segment: id,
                    from: plan.segment.from,
                    to: plan.segment.to,
                    room: plan.room,
                    speaker: plan.segment.speaker,
                    text: plan.text.clone(),
                    own_text: choice.texts.contains_key(&id),
                    voice: plan.voice.clone(),
                    state,
                    natural: one.map(|one| one.natural),
                    length: one.map(|one| one.length),
                    speed: one.map(|one| one.speed),
                    doubtful: plan.voice.is_some() && doubtful(&plan.text, &language),
                }
            })
            .collect();
        Ok(DubView {
            voices: cast(&segments, &choice),
            lines,
            ready: READY.iter().map(|name| (*name).to_owned()).collect(),
            speaks: languages.contains(&language),
            installed,
            separates,
            mixed,
            choice,
        })
    }

    fn dub_dir(&self, entry: &cuebrook_storage::MediaEntry, layer: LayerId) -> PathBuf {
        work_dir(&self.dir, entry.media.project, entry.media.id).join(FOLDER).join(layer.to_string())
    }

    pub fn choose_dub(&self, layer: LayerId, mut choice: DubChoice) -> Result<()> {
        let near = |value: f32, from: f32, to: f32| if value.is_finite() { value.clamp(from, to) } else { from };
        choice.original = near(choice.original, -60.0, 6.0);
        choice.rest = near(choice.rest, -60.0, 12.0);
        choice.faster = choice.faster.min(40);
        choice.voices.retain(|_, voice| voice.as_ref().is_none_or(|name| READY.contains(&name.as_str())));
        choice.texts.retain(|_, text| !text.trim().is_empty() && text.chars().count() <= 5_000);
        let kept = Kept { dub: choice };
        let text = serde_json::to_string(&kept).map_err(|_| Problem::Unexpected("dub: options".into()))?;
        self.change(|store, _| store.set_layer_options(layer, &text))
    }

    /// Says what is missing and mixes everything. `only` are lines to say again.
    pub fn make_dub(&self, layer: LayerId, only: &[SegmentId]) -> Result<TaskId> {
        if self.store().segments(layer)?.is_empty() {
            return Err(Problem::NoText);
        }
        self.dub_job(layer, &Job::Make { layer, only: only.to_vec() })
    }

    /// Writes the mixed sound as a file for a person.
    pub fn save_dub(&self, layer: LayerId, file: PathBuf, kind: SoundFile) -> Result<TaskId> {
        let media = self.store().layer(layer)?.media;
        self.mixed_dub(media, layer)?;
        self.dub_job(layer, &Job::Save { layer, file, kind })
    }

    fn dub_job(&self, layer: LayerId, job: &Job) -> Result<TaskId> {
        let media = self.store().layer(layer)?.media;
        let seconds = self.store().one_media(media)?.media.probe.duration.map_or(0, |duration| duration.0 / 1_000);
        // The original, the rest and the voice on their way, each one with its samples whole.
        if cuebrook_models::free_space(&self.dir).is_some_and(|free| free < seconds * 2_000_000 + 200_000_000) {
            return Err(Problem::DiskFull);
        }
        let options = serde_json::to_string(job).map_err(|_| Problem::Unexpected("task: options".into()))?;
        let task = NewTask {
            kind: TaskKind::Dub,
            layer: None,
            into: None,
            ..NewTask::transcription(media, &options, None, 1_000)
        };
        let id = self.store().add_tasks(&[task], now())?.first().copied().ok_or(Problem::NoSound)?;
        self.tasks_changed();
        Ok(id)
    }

    /// The mixed sound of a dubbing.
    pub(crate) fn mixed_dub(&self, media: MediaId, layer: LayerId) -> Result<PathBuf> {
        let entry = self.store().one_media(media)?;
        let file = self.dub_dir(&entry, layer).join(MIX);
        if file.is_file() { Ok(file) } else { Err(Problem::SoundNotReady) }
    }

    /// The translations of a file whose dubbing is mixed.
    pub(crate) fn mixed_dubs(&self, media: MediaId) -> Result<Vec<LayerId>> {
        let (entry, layers) = {
            let store = self.store();
            (store.one_media(media)?, store.layers(media)?)
        };
        let ready = |layer: &LayerId| self.dub_dir(&entry, *layer).join(MIX).is_file();
        Ok(layers.into_iter().map(|layer| layer.id).filter(ready).collect())
    }

    /// The light copy of the mixed sound, to be heard with the video.
    pub fn light_dub(&self, media: MediaId, layer: LayerId) -> Result<PathBuf> {
        let entry = self.store().one_media(media)?;
        let dir = self.dub_dir(&entry, layer);
        if cuebrook_media::prepared(&dir) { Ok(cuebrook_media::light_copy(&dir)) } else { Err(Problem::SoundNotReady) }
    }
}

#[cfg(test)]
mod tests {
    use cuebrook_core::Origin;

    use super::*;

    #[test]
    fn a_line_uses_its_pause_then_goes_faster_and_then_asks() {
        // Three seconds of speech and one of pause.
        assert_eq!(fit(2_800, 3_000, 4_000, 10, None), (1_000, DubState::Fits));
        assert_eq!(fit(3_900, 3_000, 4_000, 10, None), (1_000, DubState::Fits));
        assert_eq!(fit(4_200, 3_000, 4_000, 10, None), (1_050, DubState::Faster));
        assert_eq!(fit(5_000, 3_000, 4_000, 10, None), (1_100, DubState::Long));
        assert_eq!(fit(5_000, 3_000, 4_000, 10, Some(Accepted::Faster)), (1_250, DubState::Faster));
        assert_eq!(fit(9_000, 3_000, 4_000, 10, Some(Accepted::Faster)), (1_400, DubState::Long));
        assert_eq!(fit(5_000, 3_000, 4_000, 10, Some(Accepted::Over)), (1_100, DubState::Over));
    }

    #[test]
    fn everyone_has_a_voice_and_who_keeps_the_original_has_none() {
        let (ana, rui) = (SpeakerId::new(), SpeakerId::new());
        let one = |from: u64, speaker| Segment { speaker, ..Segment::new(from, from + 900, "texto", Origin::Machine) };
        let list = [one(0, Some(ana)), one(1_000, Some(rui)), one(2_000, Some(ana)), one(3_500, None)];
        let mut choice = DubChoice::default();
        let first = cast(&list, &choice);
        assert_eq!((first[&ana.to_string()].as_deref(), first[&rui.to_string()].as_deref()), (Some("F1"), Some("M1")));
        choice.voices.insert(rui.to_string(), None);
        choice.voices.insert(ana.to_string(), Some("F2".into()));
        choice.texts.insert(list[0].id, "outro".into());
        let made = plans(&list, &choice, 10_000);
        assert_eq!(
            made.iter().map(|plan| plan.voice.as_deref()).collect::<Vec<_>>(),
            [Some("F2"), None, Some("F2"), Some("F1")]
        );
        assert_eq!(made.iter().map(|plan| plan.room).collect::<Vec<_>>(), [920, 920, 1_420, 6_500]);
        assert_eq!(made[0].text, "outro");
    }

    #[test]
    fn lines_are_in_their_places_and_one_that_is_long_pushes_the_next() {
        let dir = tempfile::tempdir().unwrap();
        let list: Vec<_> =
            [0, 1_000, 5_000].iter().map(|from| Segment::new(*from, from + 900, "x", Origin::Machine)).collect();
        let mut made = Said::new();
        for (segment, length) in list.iter().zip([1_500_u64, 500, 1_000]) {
            let samples = usize::try_from(length * u64::from(SAID) / 1_000).unwrap();
            fs::write(dir.path().join(format!("{}.s16", segment.id)), [1_u8, 0].repeat(samples)).unwrap();
            made.insert(segment.id, Made { of: String::new(), natural: length, length, speed: 1_000 });
        }
        let out = dir.path().join("out");
        let said = assemble(&plans(&list, &DubChoice::default(), 8_000), &made, dir.path(), &out, 8_000).unwrap();
        assert_eq!(said, [(0, 1_500), (1_500, 2_000), (5_000, 6_000)]);
        assert_eq!(fs::metadata(&out).unwrap().len(), 8 * u64::from(SAID) * 2);
        let floats = dir.path().join("floats");
        to_floats(&out, &floats).unwrap();
        assert_eq!(fs::metadata(floats).unwrap().len(), 8 * u64::from(SAID) * 4);
    }
}
