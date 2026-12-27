//! The sound of a file: what it is made of, its treatment in a copy, and the pieces that are taken from it. The original is only read, and
//! every time that leaves here is of the original.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use cuebrook_core::treat::Channels;
use cuebrook_core::{MediaId, TaskId, TimeMap, Treatment};
use cuebrook_media::{FULL, Measured, Raw, SoundFile, cut, last_filters, silences, tone_filters};
use cuebrook_storage::{MediaEntry, NewTask, Task, TaskKind};
use cuebrook_voice::Noise;
use serde::{Deserialize, Serialize};

use crate::queue::Runner;
use crate::share::free_name;
use crate::{Event, Library, Problem, Result, lock, now, work_dir};

/// The model of the catalogue that takes a voice out of everything else.
pub(crate) const STEMS: &str = "spleeter-2";
const HEARD: &str = "heard.json";
const TREATED: &str = "treated";
const MAP: &str = "map.json";
const WHOLE: &str = "sound.flac";

/// What a person chose for a file.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SoundChoice {
    pub treatment: Treatment,
    /// The text is made from the treated sound.
    pub before_text: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Level {
    pub peak: f32,
    pub loudness: Option<f32>,
}

impl From<&Measured> for Level {
    fn from(measured: &Measured) -> Self {
        Self { peak: measured.peak, loudness: measured.loudness }
    }
}

/// Stretches with the same noise, by its name in the catalogue of the interface.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Noises {
    pub kind: String,
    pub places: Vec<(u64, u64)>,
    /// The frequency of a hum.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hertz: Option<u32>,
}

/// What a sound is made of.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HeardSound {
    /// The track that was heard. With another one chosen, this says nothing.
    stream: u32,
    pub level: Level,
    pub silences: Vec<(u64, u64)>,
    pub speech: Vec<(u64, u64)>,
    pub noises: Vec<Noises>,
}

/// A treated copy: how it was made, and where each of its moments is in the original.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TreatedSound {
    stream: u32,
    pub treatment: Treatment,
    pub map: TimeMap,
    pub level: Level,
}

#[derive(Debug, Clone, Serialize)]
pub struct SavedTreatment {
    pub id: String,
    pub name: String,
    pub treatment: Treatment,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SoundView {
    pub choice: SoundChoice,
    pub heard: Option<HeardSound>,
    pub treated: Option<TreatedSound>,
    /// How long the treated copy is.
    pub treated_length: Option<u64>,
    pub channels: u32,
    pub saved: Vec<SavedTreatment>,
    /// The model that separates a voice is in this computer.
    pub separates: bool,
}

/// What a task of sound does.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "lowercase", tag = "what")]
enum Job {
    Listen,
    Treat {
        treatment: Treatment,
    },
    /// Writes a part of the sound, with or without a treatment, for a person.
    Save {
        treatment: Treatment,
        from: u64,
        to: u64,
        file: PathBuf,
        kind: SoundFile,
    },
}

/// What is heard in AudioSet, by the name that the interface gives to it. What is not here is not a noise that someone looks for.
fn noise_of(name: &str) -> Option<&'static str> {
    const NAMES: &[(&str, &[&str])] = &[
        ("wind", &["Wind", "Wind noise (microphone)", "Rustling leaves"]),
        (
            "traffic",
            &[
                "Traffic noise, roadway noise",
                "Car passing by",
                "Vehicle horn, car horn, honking",
                "Truck",
                "Motorcycle",
            ],
        ),
        ("rain", &["Rain", "Raindrop", "Rain on surface", "Thunderstorm", "Thunder"]),
        ("water", &["Water", "Stream", "Waterfall", "Ocean", "Waves, surf"]),
        ("animals", &["Dog", "Bark", "Cat", "Bird", "Insect", "Cricket", "Rooster"]),
        ("music", &["Music", "Background music", "Theme music"]),
        ("applause", &["Applause", "Clapping", "Cheering"]),
        ("laughter", &["Laughter"]),
        ("crowd", &["Crowd", "Chatter", "Hubbub, speech noise, speech babble"]),
        ("engine", &["Engine", "Aircraft", "Aircraft engine", "Helicopter", "Train", "Lawn mower"]),
        ("fan", &["Air conditioning", "Mechanical fan", "Vacuum cleaner"]),
        ("typing", &["Typing", "Computer keyboard"]),
        ("siren", &["Siren", "Police car (siren)", "Ambulance (siren)", "Alarm"]),
        ("phone", &["Telephone", "Telephone bell ringing", "Ringtone"]),
        ("cough", &["Cough", "Sneeze", "Throat clearing"]),
        ("static", &["Static", "White noise", "Pink noise", "Noise", "Hiss"]),
    ];
    NAMES.iter().find(|(_, names)| names.contains(&name)).map(|(kind, _)| *kind)
}

/// A noise is under the speech, so it is never very sure.
const SURE: f32 = 0.2;

/// Puts together what is the same and follows.
fn noises(found: &[Noise], hum: Option<u32>, length: u64) -> Vec<Noises> {
    let mut out: Vec<Noises> = Vec::new();
    for one in found.iter().filter(|one| one.chance >= SURE) {
        let Some(kind) = noise_of(&one.name) else { continue };
        let at = out.iter().position(|noise| noise.kind == kind).unwrap_or_else(|| {
            out.push(Noises { kind: kind.to_owned(), places: Vec::new(), hertz: None });
            out.len() - 1
        });
        match out[at].places.last_mut() {
            Some(last) if one.from <= last.1 => last.1 = last.1.max(one.to),
            _ => out[at].places.push((one.from, one.to)),
        }
    }
    if let Some(hertz) = hum {
        out.push(Noises { kind: "hum".to_owned(), places: vec![(0, length)], hertz: Some(hertz) });
    }
    out.sort_by_key(|noise| std::cmp::Reverse(noise.places.len()));
    out
}

/// Where someone speaks: what is not silent, in the stretches where a voice was heard.
fn speech(found: &[Noise], silent: &[(u64, u64)], length: u64) -> Vec<(u64, u64)> {
    let mut out = Vec::new();
    let talks = found.iter().filter(|one| one.index == 0 && one.chance >= 0.3);
    let mut voices: Vec<(u64, u64)> = Vec::new();
    for one in talks {
        match voices.last_mut() {
            Some(last) if one.from <= last.1 => last.1 = one.to,
            _ => voices.push((one.from, one.to)),
        }
    }
    for (from, to) in voices {
        let mut at = from;
        for (start, end) in silent.iter().filter(|(start, end)| *end > from && *start < to) {
            if *start > at {
                out.push((at, *start));
            }
            at = at.max(*end);
        }
        if at < to.min(length) {
            out.push((at, to.min(length)));
        }
    }
    out
}

fn read<T: serde::de::DeserializeOwned>(path: &Path) -> Option<T> {
    serde_json::from_slice(&fs::read(path).ok()?).ok()
}

/// It only gets its name when it is whole.
fn write<T: Serialize>(path: &Path, value: &T) -> Result<()> {
    let bytes = serde_json::to_vec(value).map_err(|_| Problem::Unexpected("sound: write".into()))?;
    let fresh = path.with_extension("new");
    fs::write(&fresh, bytes)?;
    Ok(fs::rename(fresh, path)?)
}

fn stream_of(entry: &MediaEntry) -> Option<(u32, u32)> {
    let track = entry.tracks.iter().find(|track| Some(track.id) == entry.media.chosen)?;
    Some((track.track.stream, u32::from(track.track.channels)))
}

/// The treated copy of a file, when there is one of the track in use.
pub(crate) fn treated(dir: &Path, entry: &MediaEntry) -> Option<(PathBuf, TreatedSound)> {
    let dir = dir.join(TREATED);
    let found: TreatedSound = read(&dir.join(MAP))?;
    let same = stream_of(entry).is_some_and(|(stream, _)| stream == found.stream);
    (same && cuebrook_media::prepared(&dir)).then_some((dir, found))
}

fn choice(store: &cuebrook_storage::Store, media: MediaId) -> Result<SoundChoice> {
    // What cannot be read is of another version, and is as if nothing had been chosen.
    let text = store.sound_choice(media)?;
    let choice: SoundChoice = serde_json::from_str(&text).unwrap_or_default();
    Ok(SoundChoice { treatment: choice.treatment.tidy(), ..choice })
}

/// A sound on its way, with the files that it leaves behind.
struct Bench<'a> {
    runner: &'a Runner,
    dir: PathBuf,
    cancel: &'a AtomicBool,
    /// From 0 to 100.
    told: &'a dyn Fn(u64),
}

/// What comes out of the bench: the raw sound without the cuts, how to finish it, and its map.
struct Done {
    raw: Raw,
    rate: u32,
    filters: Vec<String>,
    map: TimeMap,
}

impl Bench<'_> {
    fn file(&self, name: &str) -> PathBuf {
        self.dir.join(name)
    }

    fn drop_file(&self, raw: &Raw) {
        let _ = fs::remove_file(&raw.file);
    }

    /// Does everything that a treatment asks. `range` is what is wanted of the original.
    fn treat(&self, source: &Path, track: (u32, u32), how: &Treatment, range: Option<(u64, u64)>) -> Result<Done> {
        let (tools, cancel) = (&self.runner.tools, self.cancel);
        let sides = if how.channels == Channels::Mono || track.1 < 2 { 1 } else { 2 };
        let mut raw = match how.stems {
            Some(stems) => self.separate(source, track.0, sides, stems)?,
            None => tools.to_raw(source, track.0, Raw::at(&self.file("start"), FULL, sides), &[], cancel)?,
        };
        (self.told)(35);
        if let Some(plugin) = &how.plugin {
            let out = Raw::at(&self.file("plugin"), FULL, sides);
            let extensions = self.runner.engines.extensions()?;
            extensions.sound(plugin, &raw, &out.file, cancel, &mut |percent| {
                (self.told)(35 + u64::from(percent) * 20 / 100);
            })?;
            self.drop_file(&raw);
            raw = out;
        }
        if let Some(limit) = how.noise_limit() {
            raw = self.clean(&raw, limit)?;
        }
        (self.told)(75);
        // The first look at the volume is also where the silences are, and there the noise is already gone.
        let measured = raw.measure(cancel)?;
        let filters = tone_filters(how, measured.loudness);
        if !filters.is_empty() {
            let next = tools.change_raw(&raw, Raw::at(&self.file("tone"), FULL, sides), &filters, None, cancel)?;
            self.drop_file(&raw);
            raw = next;
        }
        (self.told)(80);
        let mut removed = how.removed(&silences(&measured.levels));
        if let Some((from, to)) = range {
            removed.extend([(0, from), (to, measured.length.max(to))]);
        }
        let map = TimeMap::new(measured.length, &removed, how.speed.unwrap_or(1.0));
        if map.pieces.is_empty() {
            return Err(Problem::NothingToMake);
        }
        if !removed.is_empty() {
            let keep: Vec<_> = map.pieces.iter().map(|piece| (piece.from, piece.to)).collect();
            let next = Raw::at(&self.file("cut"), FULL, sides);
            cut(&raw.file, &next.file, sides, &keep)?;
            self.drop_file(&raw);
            raw = next;
        }
        let gain = match how.loudness {
            Some(target) => raw.measure(cancel)?.loudness.map_or(0.0, |now| (target - now).clamp(-40.0, 40.0)),
            None => how.gain.unwrap_or(0.0),
        };
        (self.told)(88);
        let (rate, mut filters) = last_filters(how, gain);
        if how.channels == Channels::Stereo && sides == 1 {
            filters.push("pan=stereo|c0=c0|c1=c0".to_owned());
        }
        Ok(Done { raw, rate, filters, map })
    }

    fn separate(&self, source: &Path, stream: u32, sides: usize, stems: cuebrook_core::treat::Stems) -> Result<Raw> {
        let models = self.runner.engines.stems()?;
        let voices = self.runner.engines.voices()?;
        let (tools, cancel) = (&self.runner.tools, self.cancel);
        let all = tools.to_raw(source, stream, Raw::at(&self.file("all"), 44_100, 2), &[], cancel)?;
        let [voice, rest] = ["voice", "rest"].map(|name| Raw::at(&self.file(name), 44_100, 2));
        voices.separate(
            [&models[0], &models[1]],
            &all.file,
            [&voice.file, &rest.file],
            self.runner.threads(),
            cancel,
            &mut |percent| (self.told)(5 + u64::from(percent) * 25 / 100),
        )?;
        self.drop_file(&all);
        let wanted: Vec<_> = [(voice.clone(), stems.voice), (rest.clone(), stems.rest)]
            .into_iter()
            .filter_map(|(raw, gain)| Some((raw, gain?)))
            .collect();
        if wanted.is_empty() {
            return Err(Problem::NothingToMake);
        }
        let mixed = tools.mix_raw(&wanted, false, Raw::at(&self.file("mixed"), FULL, sides), cancel)?;
        self.drop_file(&voice);
        self.drop_file(&rest);
        Ok(mixed)
    }

    /// The model hears one channel, so each side goes alone.
    fn clean(&self, raw: &Raw, limit: u8) -> Result<Raw> {
        let voices = self.runner.engines.voices()?;
        let (tools, cancel, sides) = (&self.runner.tools, self.cancel, raw.channels);
        let mut made = Vec::new();
        for side in 0..sides {
            let one = if sides == 1 {
                raw.clone()
            } else {
                tools.change_raw(raw, Raw::at(&self.file(&format!("side{side}")), FULL, 1), &[], Some(side), cancel)?
            };
            let out = Raw::at(&self.file(&format!("clean{side}")), FULL, 1);
            voices.clean(&one.file, &out.file, limit, self.runner.threads(), cancel, &mut |percent| {
                (self.told)(35 + (side as u64 * 100 + u64::from(percent)) * 40 / (100 * sides as u64));
            })?;
            self.drop_file(&one);
            made.push((out, 0.0));
        }
        self.drop_file(raw);
        if let [(one, _)] = made.as_slice() {
            return Ok(one.clone());
        }
        let both = tools.mix_raw(&made, true, Raw::at(&self.file("sides"), FULL, 2), cancel)?;
        made.iter().for_each(|(one, _)| self.drop_file(one));
        Ok(both)
    }
}

impl Runner {
    pub(crate) fn sound_task(&self, task: &Task, cancel: &AtomicBool) -> Result<()> {
        let job: Job = serde_json::from_str(&task.options).map_err(|_| Problem::Unexpected("task: options".into()))?;
        let entry = lock(&self.store).one_media(task.media)?;
        let track = stream_of(&entry).ok_or(Problem::NoSound)?;
        let source = PathBuf::from(&entry.media.path);
        if !source.is_file() {
            return Err(Problem::FileMissing);
        }
        let total = entry.media.probe.duration.map_or(1, |duration| duration.0.max(1));
        let told = |percent: u64| {
            (self.tell)(Event::Transcribing { task: task.id, done: total * percent.min(100) / 100, total });
        };
        let done = match job {
            Job::Listen => self.hear(task, &entry, &source, track, cancel, &told),
            Job::Treat { treatment } => self.make_treated(task.id, &entry, &source, track, &treatment, cancel, &told),
            Job::Save { treatment, from, to, file, kind } => self.bench(task.id, cancel, &told, |bench| {
                let done = bench.treat(&source, track, &treatment, Some((from, to)))?;
                let out = free_name(&file);
                Ok(self.tools.write_sound(&done.raw, done.rate, &done.filters, kind, false, &out, cancel)?)
            }),
        };
        (self.tell)(Event::Library);
        // What was asked to stop is not a problem of the file.
        if cancel.load(Ordering::Relaxed) { Err(Problem::Cancelled) } else { done }
    }

    /// A folder for what is only needed on the way. It goes away whatever happens.
    fn bench<T>(
        &self,
        task: TaskId,
        cancel: &AtomicBool,
        told: &dyn Fn(u64),
        work: impl FnOnce(&Bench<'_>) -> Result<T>,
    ) -> Result<T> {
        let dir = self.dir.join("temporary").join(format!("{task}.sound"));
        fs::create_dir_all(&dir)?;
        let done = work(&Bench { runner: self, dir: dir.clone(), cancel, told });
        let _ = fs::remove_dir_all(dir);
        done
    }

    fn hear(
        &self,
        task: &Task,
        entry: &MediaEntry,
        source: &Path,
        track: (u32, u32),
        cancel: &AtomicBool,
        told: &dyn Fn(u64),
    ) -> Result<()> {
        let dir = work_dir(&self.dir, entry.media.project, entry.media.id);
        let sides = if track.1 < 2 { 1 } else { 2 };
        let measured = self.tools.measure_sound(source, track.0, sides, cancel)?;
        told(30);
        let audio = self.sound(task);
        self.tools.raw_sound(&dir, &audio, cancel)?;
        let voices = self.engines.voices()?;
        let found =
            voices.listen(&audio, self.threads(), cancel, &mut |percent| told(35 + u64::from(percent) * 65 / 100))?;
        let silent = silences(&measured.levels);
        let heard = HeardSound {
            stream: track.0,
            level: (&measured).into(),
            speech: speech(&found, &silent, measured.length),
            noises: noises(&found, measured.hum, measured.length),
            silences: silent,
        };
        write(&dir.join(HEARD), &heard)
    }

    #[allow(clippy::too_many_arguments, reason = "a transcription and a task of sound give them from different places")]
    fn make_treated(
        &self,
        task: TaskId,
        entry: &MediaEntry,
        source: &Path,
        track: (u32, u32),
        treatment: &Treatment,
        cancel: &AtomicBool,
        told: &dyn Fn(u64),
    ) -> Result<()> {
        let dir = work_dir(&self.dir, entry.media.project, entry.media.id);
        let (fresh, place) = (dir.join("treated.new"), dir.join(TREATED));
        let _ = fs::remove_dir_all(&fresh);
        fs::create_dir_all(&fresh)?;
        let done = self.bench(task, cancel, told, |bench| {
            let done = bench.treat(source, track, treatment, None)?;
            let whole = fresh.join(WHOLE);
            self.tools.write_sound(&done.raw, done.rate, &done.filters, SoundFile::Flac, false, &whole, cancel)?;
            told(94);
            self.tools.prepare(&whole, 0, &fresh, cancel, |_| {})?;
            let sides = if treatment.channels == Channels::Stereo || done.raw.channels == 2 { 2 } else { 1 };
            let level = (&self.tools.measure_sound(&whole, 0, sides, cancel)?).into();
            write(
                &fresh.join(MAP),
                &TreatedSound { stream: track.0, treatment: treatment.clone(), map: done.map, level },
            )
        });
        if let Err(problem) = done {
            let _ = fs::remove_dir_all(&fresh);
            return Err(problem);
        }
        match fs::remove_dir_all(&place) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(error.into()),
            _ => {}
        }
        Ok(fs::rename(&fresh, &place)?)
    }

    /// Where the sound of a text comes from: the light copy of the file, or the one of its treatment with its map. A treatment that is not made
    /// yet, or that changed, is made now.
    pub(crate) fn sound_of(
        &self,
        task: TaskId,
        entry: &MediaEntry,
        cancel: &AtomicBool,
    ) -> Result<(PathBuf, Option<TimeMap>)> {
        let dir = work_dir(&self.dir, entry.media.project, entry.media.id);
        let choice = choice(&lock(&self.store), entry.media.id)?;
        if !choice.before_text || choice.treatment.is_nothing() {
            return Ok((dir, None));
        }
        let ready = treated(&dir, entry).filter(|(_, one)| one.treatment == choice.treatment);
        if ready.is_none() {
            let track = stream_of(entry).ok_or(Problem::NoSound)?;
            let source = PathBuf::from(&entry.media.path);
            if !source.is_file() {
                return Err(Problem::FileMissing);
            }
            self.make_treated(task, entry, &source, track, &choice.treatment, cancel, &|_| {})?;
            (self.tell)(Event::Library);
        }
        let (place, one) = ready.or_else(|| treated(&dir, entry)).ok_or(Problem::SoundNotReady)?;
        Ok((place, Some(one.map)))
    }
}

impl Library {
    /// `separates` is said by who has the models.
    pub fn sound_view(&self, media: MediaId, separates: bool) -> Result<SoundView> {
        let (entry, choice, saved) = {
            let store = self.store();
            (store.one_media(media)?, choice(&store, media)?, store.treatments()?)
        };
        let dir = work_dir(&self.dir, entry.media.project, media);
        let track = stream_of(&entry);
        let heard =
            read::<HeardSound>(&dir.join(HEARD)).filter(|heard| track.is_some_and(|(id, _)| id == heard.stream));
        let treated = treated(&dir, &entry).map(|(_, one)| one);
        Ok(SoundView {
            choice,
            heard,
            treated_length: treated.as_ref().map(|one| one.map.length()),
            treated,
            channels: track.map_or(0, |(_, channels)| channels),
            saved: saved
                .into_iter()
                .filter_map(|(id, name, text)| {
                    Some(SavedTreatment { id, name, treatment: serde_json::from_str::<Treatment>(&text).ok()?.tidy() })
                })
                .collect(),
            separates,
        })
    }

    pub fn choose_sound(&self, media: MediaId, choice: SoundChoice) -> Result<()> {
        let choice = SoundChoice { treatment: choice.treatment.tidy(), ..choice };
        let text = serde_json::to_string(&choice).map_err(|_| Problem::Unexpected("sound: choice".into()))?;
        self.change(|store, _| store.set_sound_choice(media, &text))
    }

    pub fn save_treatment(&self, name: &str, treatment: &Treatment) -> Result<()> {
        let name: String = name.trim().chars().take(60).collect();
        if name.is_empty() || name.chars().any(char::is_control) {
            return Err(Problem::Refused(cuebrook_core::Refusal::NameEmpty));
        }
        // What was cut by hand is of one file, and says nothing about another.
        let treatment = Treatment { cuts: Vec::new(), ..treatment.clone() }.tidy();
        let text = serde_json::to_string(&treatment).map_err(|_| Problem::Unexpected("sound: choice".into()))?;
        self.change(|store, now| store.save_treatment(&name, &text, now))
    }

    pub fn remove_treatment(&self, id: &str) -> Result<()> {
        self.change(|store, _| store.remove_treatment(id))
    }

    /// Listens to what a file is made of: volume, silence, speech and noises.
    pub fn listen_to(&self, media: MediaId) -> Result<TaskId> {
        self.sound_job(media, &Job::Listen, 0)
    }

    /// Makes the treated copy with what was chosen.
    pub fn treat_sound(&self, media: MediaId) -> Result<TaskId> {
        let treatment = choice(&self.store(), media)?.treatment;
        if treatment.is_nothing() {
            return Err(Problem::NothingToMake);
        }
        // Voice, noise and the sound on its way: each second takes some hundreds of kilobytes for each channel.
        self.sound_job(media, &Job::Treat { treatment }, 1_600_000)
    }

    /// Writes a stretch of the original as a file, with a treatment or as it is. A name that is taken gets a number.
    pub fn save_sound(
        &self,
        media: MediaId,
        treatment: &Treatment,
        range: (u64, u64),
        file: PathBuf,
        kind: SoundFile,
    ) -> Result<TaskId> {
        if range.0 >= range.1 {
            return Err(Problem::NothingToMake);
        }
        let job = Job::Save { treatment: treatment.clone().tidy(), from: range.0, to: range.1, file, kind };
        self.sound_job(media, &job, 1_600_000)
    }

    fn sound_job(&self, media: MediaId, job: &Job, bytes_per_second: u64) -> Result<TaskId> {
        let entry = self.store().one_media(media)?;
        let seconds = entry.media.probe.duration.map_or(0, |duration| duration.0 / 1_000);
        // Said before the work, and not in the middle of it.
        if cuebrook_models::free_space(&self.dir).is_some_and(|free| free < seconds * bytes_per_second + 200_000_000) {
            return Err(Problem::DiskFull);
        }
        let options = serde_json::to_string(job).map_err(|_| Problem::Unexpected("task: options".into()))?;
        let task = NewTask {
            kind: TaskKind::Sound,
            layer: None,
            into: None,
            ..NewTask::transcription(media, &options, None, 1_000)
        };
        let id = self.store().add_tasks(&[task], now())?.first().copied().ok_or(Problem::NoSound)?;
        self.tasks_changed();
        Ok(id)
    }

    /// The treated copy, to be heard and to be drawn.
    pub fn treated_dir(&self, media: MediaId) -> Result<PathBuf> {
        let entry = self.store().one_media(media)?;
        let dir = work_dir(&self.dir, entry.media.project, media);
        treated(&dir, &entry).map(|(dir, _)| dir).ok_or(Problem::SoundNotReady)
    }

    /// Takes the treated copy away. What was chosen stays.
    pub fn drop_treated(&self, media: MediaId) -> Result<()> {
        let project = self.store().one_media(media)?.media.project;
        match fs::remove_dir_all(work_dir(&self.dir, project, media).join(TREATED)) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(error.into()),
            _ => {}
        }
        (self.tell)(Event::Library);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn noise(from: u64, name: &str, index: u32, chance: f32) -> Noise {
        Noise { from, to: from + 5_000, index, name: name.into(), chance }
    }

    #[test]
    fn noises_that_follow_are_one_and_a_guess_is_none() {
        let found = [
            noise(0, "Wind", 283, 0.4),
            noise(5_000, "Wind noise (microphone)", 285, 0.3),
            noise(5_000, "Speech", 0, 0.9),
            noise(15_000, "Wind", 283, 0.5),
            noise(20_000, "Wind", 283, 0.05),
            noise(20_000, "Siren", 396, 0.6),
        ];
        let list = noises(&found, Some(60), 30_000);
        assert_eq!((list[0].kind.as_str(), list[0].places.clone()), ("wind", vec![(0, 10_000), (15_000, 20_000)]));
        assert_eq!(list.len(), 3);
        assert!(list.iter().any(|one| one.kind == "hum" && one.hertz == Some(60)));
    }

    #[test]
    fn speech_is_what_is_not_silent_where_there_is_a_voice() {
        let found = [noise(0, "Speech", 0, 0.8), noise(5_000, "Speech", 0, 0.8), noise(10_000, "Music", 137, 0.9)];
        let silent = [(1_000, 2_000), (9_000, 11_000)];
        assert_eq!(speech(&found, &silent, 14_000), [(0, 1_000), (2_000, 9_000)]);
        assert!(speech(&found, &[(0, 20_000)], 14_000).is_empty() && speech(&[], &[], 5).is_empty());
    }
}
