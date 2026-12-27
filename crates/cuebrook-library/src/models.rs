use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant};

use cuebrook_engine::{Listener, Worker};
use cuebrook_language::{Family, LiveTranslator, LocalTranslator, Translator};
use cuebrook_models::{Folder, Installed, Model, ModelError, ModelKind, Network, State, catalogue, family_of};
use cuebrook_plugins::Plugins;
use cuebrook_voice::Voices;
use serde::Serialize;

use crate::acceleration::{Acceleration, Measure, Trial};
use crate::dub::VOICE;
use crate::hardware::{Hardware, hardware};
use crate::meaning::SENSE;
use crate::recordings::{LiveChoice, LiveEar, ask_of};
use crate::sound::STEMS;
use crate::speakers::{EARS, Ears};
use crate::{Chosen, Engines, Event, Journal, Mind, Note, Options, Problem, Result, Sense, Tell, lock};

/// The models of this computer: what is here, what is arriving, and what fits.
pub struct Models {
    folder: Folder,
    dir: PathBuf,
    network: Arc<Network>,
    downloads: Arc<Mutex<HashMap<String, Download>>>,
    /// One file at a time: two would only share the same connection.
    turn: Arc<Mutex<()>>,
    /// They can bring models.
    plugins: OnceLock<Arc<Plugins>>,
    journal: Arc<Journal>,
    tell: Tell,
}

/// A model that a plugin brought: `brought:com.example.radio/radio.bin`.
const BROUGHT: &str = "brought:";

#[derive(Clone)]
struct Download {
    cancel: Arc<AtomicBool>,
    bytes: Arc<AtomicU64>,
    problem: Option<Problem>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelView {
    #[serde(flatten)]
    pub model: Model,
    #[serde(flatten)]
    pub state: State,
    /// How much arrived, while it arrives.
    pub arriving: Option<u64>,
    pub problem: Option<Problem>,
    /// It works in half of the memory of this computer, so the rest of the system still breathes.
    pub fits: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelsView {
    pub models: Vec<ModelView>,
    /// The ones the user brought.
    pub own: Vec<Installed>,
    pub folder: PathBuf,
    pub free: u64,
    pub hardware: Hardware,
    pub suggested: String,
    pub suggested_translator: String,
    pub offline: bool,
}

impl ModelsView {
    /// The model that someone wants, when it is here. Without it, the suggestion for this computer, and then the most exact one that is here.
    pub fn best(&self, kind: ModelKind, wanted: Option<&str>) -> Option<&str> {
        let here = || self.models.iter().filter(|one| one.model.kind == kind && one.state == State::Installed);
        let suggested = if kind == ModelKind::Translation { &self.suggested_translator } else { &self.suggested };
        let own = wanted.and_then(|id| self.own.iter().find(|one| one.file == id)).map(|one| one.file.as_str());
        let of = |id: &str| here().find(|one| one.model.id == id).map(|one| one.model.id.as_str());
        wanted
            .and_then(of)
            .or(own)
            .or_else(|| of(suggested))
            .or_else(|| here().max_by_key(|one| one.model.accuracy).map(|one| one.model.id.as_str()))
    }
}

/// The name of the folder of a full installation.
const FULL: &str = "cuebrook-models";

/// Models that are in this computer, and not in the folder of the app.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Found {
    pub folder: PathBuf,
    pub models: Vec<String>,
    pub size: u64,
}

/// The translator to begin with: the best one that leaves half of the memory free.
fn suggest_translator(memory: u64) -> &'static str {
    if find("hy-mt3-7b").is_ok_and(|model| model.memory <= memory / 4) { "hy-mt3-7b" } else { "hy-mt3-1.8b" }
}

/// The best model that is comfortable here. Without a trusted GPU everything runs on the processor, so the cores say how large it
/// can be before the wait is longer than the recording.
fn suggest(memory: u64, cores: usize) -> &'static str {
    let fits = |id: &str| find(id).is_ok_and(|model| model.memory <= memory / 2);
    let wanted: &[&str] = match cores {
        8.. => &["whisper-large-v3-turbo-q5", "whisper-small", "whisper-base"],
        4..=7 => &["whisper-small", "whisper-base"],
        _ => &["whisper-base"],
    };
    wanted.iter().copied().find(|id| fits(id)).unwrap_or("whisper-tiny")
}

fn find(id: &str) -> Result<&'static Model> {
    catalogue().iter().find(|model| model.id == id).ok_or(Problem::ModelMissing)
}

impl Models {
    pub fn new(dir: &Path, journal: Arc<Journal>, tell: impl Fn(Event) + Send + Sync + 'static) -> Self {
        Self {
            folder: Folder::new(dir),
            dir: dir.to_owned(),
            network: Arc::default(),
            downloads: Arc::default(),
            turn: Arc::default(),
            plugins: OnceLock::new(),
            journal,
            tell: Arc::new(tell),
        }
    }

    /// From now on the models of the plugins that are on can be chosen too.
    pub fn with_plugins(&self, plugins: Arc<Plugins>) {
        let _ = self.plugins.set(plugins);
    }

    fn brought(&self) -> impl Iterator<Item = (Installed, PathBuf)> {
        let all = self.plugins.get().map(|plugins| plugins.models()).unwrap_or_default();
        all.into_iter().filter_map(|path| {
            let name = path.file_name()?.to_str()?;
            let plugin = path.parent()?.file_name()?.to_str()?;
            let size = path.metadata().ok()?.len();
            Some((Installed { file: format!("{BROUGHT}{plugin}/{name}"), size }, path))
        })
    }

    /// The door that the services share, so offline mode closes it for everyone.
    pub fn network(&self) -> Arc<Network> {
        Arc::clone(&self.network)
    }

    pub fn view(&self) -> Result<ModelsView> {
        let downloads = lock(&self.downloads).clone();
        let hardware = hardware();
        let models = catalogue()
            .iter()
            .map(|model| {
                let download = downloads.get(&model.id);
                let arriving = download.filter(|download| download.problem.is_none());
                ModelView {
                    state: self.folder.state(model),
                    arriving: arriving.map(|download| download.bytes.load(Ordering::Relaxed)),
                    problem: download.and_then(|download| download.problem.clone()),
                    fits: model.memory <= hardware.memory / 2,
                    model: model.clone(),
                }
            })
            .collect();
        Ok(ModelsView {
            models,
            own: self.folder.others().into_iter().chain(self.brought().map(|(own, _)| own)).collect(),
            folder: self.dir.clone(),
            free: self.folder.free_space()?,
            suggested: suggest(hardware.memory, hardware.cores).to_owned(),
            suggested_translator: suggest_translator(hardware.memory).to_owned(),
            hardware,
            offline: self.network.is_offline(),
        })
    }

    /// Closes the door to the internet, and stops what is coming through it.
    pub fn set_offline(&self, offline: bool) {
        self.network.set_offline(offline);
        if offline {
            for download in lock(&self.downloads).values() {
                download.cancel.store(true, Ordering::Relaxed);
            }
        }
        (self.tell)(Event::Models);
    }

    /// Starts to bring a model, or goes on with it.
    pub fn download(&self, id: &str) -> Result<()> {
        let model = find(id)?;
        if self.network.is_offline() {
            return Err(Problem::Offline);
        }
        let download = Download { cancel: Arc::default(), bytes: Arc::default(), problem: None };
        if let State::Partial { bytes } = self.folder.state(model) {
            download.bytes.store(bytes, Ordering::Relaxed);
        }
        {
            let mut downloads = lock(&self.downloads);
            if downloads.get(id).is_some_and(|download| download.problem.is_none()) {
                return Ok(());
            }
            downloads.insert(id.to_owned(), download.clone());
        }
        (self.tell)(Event::Models);
        let (folder, network, downloads) =
            (self.folder.clone(), Arc::clone(&self.network), Arc::clone(&self.downloads));
        let (turn, journal, tell) = (Arc::clone(&self.turn), Arc::clone(&self.journal), Arc::clone(&self.tell));
        thread::spawn(move || {
            let _turn = lock(&turn);
            let mut said = Instant::now();
            let answer = if download.cancel.load(Ordering::Relaxed) {
                Err(ModelError::Cancelled)
            } else {
                folder.download(model, &network, &download.cancel, |bytes| {
                    download.bytes.store(bytes, Ordering::Relaxed);
                    if said.elapsed() >= Duration::from_millis(250) {
                        said = Instant::now();
                        tell(Event::Arriving { model: model.id.clone(), bytes });
                    }
                })
            };
            let mut downloads = lock(&downloads);
            match answer {
                Ok(()) => {
                    downloads.remove(&model.id);
                    journal.write(Note::ModelArrived { model: model.id.clone().into() });
                }
                // Stopped by who asked: what arrived is in the folder, and the state says so.
                Err(ModelError::Cancelled) => drop(downloads.remove(&model.id)),
                Err(error) => {
                    let problem = Problem::from(error);
                    journal.write(Note::ModelNotArrived { model: model.id.clone().into(), code: problem.code() });
                    if let Some(download) = downloads.get_mut(&model.id) {
                        download.problem = Some(problem);
                    }
                }
            }
            drop(downloads);
            tell(Event::Models);
        });
        Ok(())
    }

    /// The folder of a full installation, when one is near: beside the app, in the downloads or in a disk that was plugged in. macOS asks the person
    /// before an app looks in the last two, and nobody should be asked without knowing why. There, the person points at it.
    pub fn near(&self, app: Option<&Path>) -> Option<Found> {
        let mut places: Vec<PathBuf> = app.map(Path::to_owned).into_iter().collect();
        if !cfg!(target_os = "macos") {
            places.extend(dirs::download_dir());
        }
        if cfg!(windows) {
            places.extend(('D'..='Z').map(|letter| PathBuf::from(format!("{letter}:\\"))));
        } else if cfg!(target_os = "linux") {
            let inside =
                |folder: PathBuf| fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.path());
            places.extend(["/media", "/run/media"].into_iter().flat_map(|place| inside(place.into())).flat_map(inside));
        }
        places.into_iter().map(|place| place.join(FULL)).find_map(|folder| self.found_in(&folder))
    }

    /// The models of the catalogue that are in a folder and are not here yet.
    pub fn found_in(&self, folder: &Path) -> Option<Found> {
        let missing = |model: &&Model| self.folder.state(model) != State::Installed && self.folder.is_in(model, folder);
        let models: Vec<_> = catalogue().iter().filter(missing).collect();
        let size = models.iter().map(|model| model.size).sum();
        let names = models.iter().map(|model| model.id.clone()).collect::<Vec<_>>();
        (!names.is_empty()).then(|| Found { folder: folder.to_owned(), models: names, size })
    }

    /// Copies what is in a folder. Each file is checked, as if it came from the internet.
    pub fn bring_from(&self, folder: &Path) -> Result<Vec<String>> {
        let found = self.found_in(folder).ok_or(Problem::ModelMissing)?;
        let _turn = lock(&self.turn);
        for id in &found.models {
            let mut said = Instant::now();
            self.folder.copy_from(find(id)?, folder, &AtomicBool::new(false), |bytes| {
                if said.elapsed() >= Duration::from_millis(250) {
                    said = Instant::now();
                    (self.tell)(Event::Arriving { model: id.clone(), bytes });
                }
            })?;
            self.journal.write(Note::ModelArrived { model: id.clone().into() });
            (self.tell)(Event::Models);
        }
        Ok(found.models)
    }

    pub fn stop(&self, id: &str) {
        if let Some(download) = lock(&self.downloads).get(id) {
            download.cancel.store(true, Ordering::Relaxed);
        }
    }

    pub fn remove(&self, id: &str) -> Result<()> {
        self.stop(id);
        // A download that is stopping still has the file open, and Windows does not remove an open file.
        for _ in 0..500 {
            if lock(&self.downloads).get(id).is_none_or(|download| download.problem.is_some()) {
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
        lock(&self.downloads).remove(id);
        self.folder.remove(find(id)?)?;
        (self.tell)(Event::Models);
        Ok(())
    }

    /// Reads the whole file and says whether it is the one that was published.
    pub fn verify(&self, id: &str) -> Result<bool> {
        Ok(self.folder.verify(find(id)?, &AtomicBool::new(false))?)
    }

    pub fn import(&self, source: &Path) -> Result<Installed> {
        let installed = self.folder.import(source)?;
        (self.tell)(Event::Models);
        Ok(installed)
    }

    /// The model that tells one voice from another is here.
    pub fn knows_voices(&self) -> bool {
        self.file(EARS).is_ok()
    }

    /// The model that says a text is here, and the languages that it speaks.
    pub fn speaks(&self) -> (bool, Vec<String>) {
        let languages = find(VOICE).ok().and_then(|model| model.languages.clone()).unwrap_or_default();
        (self.file(VOICE).is_ok(), languages)
    }

    /// The model that takes a voice out of everything else is here.
    pub fn separates_voices(&self) -> bool {
        self.file(STEMS).is_ok()
    }

    /// Every file of a model of the catalogue that is here whole.
    fn files(&self, id: &str) -> Result<Vec<PathBuf>> {
        self.file(id)?;
        Ok(self.folder.paths(find(id)?))
    }

    /// The file of an installed model, of the catalogue or of the user.
    fn file(&self, id: &str) -> Result<PathBuf> {
        if let Ok(model) = find(id) {
            return match self.folder.state(model) {
                State::Installed => Ok(self.folder.path(model)),
                State::Changed => Err(Problem::ModelDamaged),
                State::Absent | State::Partial { .. } => Err(Problem::ModelMissing),
            };
        }
        if id.starts_with(BROUGHT) {
            return self.brought().find(|(own, _)| own.file == id).map(|(_, path)| path).ok_or(Problem::ModelMissing);
        }
        // Compared with the list, so a name can never point outside the folder.
        let own = self.folder.others().into_iter().find(|own| own.file == id).ok_or(Problem::ModelMissing)?;
        Ok(self.dir.join(own.file))
    }
}

impl From<ModelError> for Problem {
    fn from(error: ModelError) -> Self {
        match error {
            ModelError::Offline => Self::Offline,
            ModelError::Network => Self::Network,
            ModelError::Refused(code) => Self::Unexpected(format!("download: status {code}")),
            ModelError::Cancelled => Self::Cancelled,
            ModelError::DiskFull { .. } => Self::DiskFull,
            ModelError::Corrupted => Self::ModelDamaged,
            ModelError::NotAModel => Self::NotAModel,
            ModelError::NotFound => Self::ModelMissing,
            ModelError::Io(error) => error.into(),
        }
    }
}

/// Whisper on this computer, with the models of the folder.
pub struct Local {
    pub models: Arc<Models>,
    pub program: PathBuf,
    pub voice: PathBuf,
    pub acceleration: Arc<Acceleration>,
}

impl Local {
    /// A model that translates or that writes what is asked.
    pub fn translator(&self, model: &str, threads: usize) -> Result<Box<dyn Translator>> {
        Ok(Box::new(self.language_model(model, threads)?))
    }

    pub(crate) fn language_model(&self, model: &str, threads: usize) -> Result<LocalTranslator> {
        let file = self.models.file(model)?;
        let family = catalogue().iter().find(|one| one.id == model).map(|one| one.family.as_str());
        let family = match family.unwrap_or_else(|| family_of(&file)) {
            "hy" => Family::Hy,
            "gemma" => Family::Gemma,
            "madlad" => Family::Madlad,
            _ => Family::ChatMl,
        };
        let program = self.program.with_file_name(format!("cuebrook-writer{}", std::env::consts::EXE_SUFFIX));
        if !program.is_file() {
            return Err(Problem::ToolsMissing);
        }
        let writer = self.acceleration.writer(program, model, &file, family, threads);
        Ok(LocalTranslator { writer, model: file, family, threads })
    }

    /// The program that knows voices, with the small models beside the detector of speech.
    fn voice_program(&self) -> Result<Voices> {
        let program = self.program.with_file_name(format!("cuebrook-voice{}", std::env::consts::EXE_SUFFIX));
        let shipped = |name: &str| self.voice.with_file_name(name);
        let voices = Voices {
            program,
            segments: shipped("voice-segments.onnx"),
            clean: shipped("voice-clean.onnx"),
            sounds: shipped("voice-sounds.onnx"),
            labels: shipped("voice-sounds.csv"),
        };
        let all = [&voices.program, &voices.segments, &voices.clean, &voices.sounds, &voices.labels];
        if all.iter().all(|path| path.is_file()) { Ok(voices) } else { Err(Problem::ToolsMissing) }
    }

    fn sure(&self) -> Result<Worker> {
        // Without the detector, the model writes sentences where nobody speaks. Better no text than invented text.
        if !self.voice.is_file() || !self.program.is_file() {
            return Err(Problem::ToolsMissing);
        }
        Ok(Worker { program: self.program.clone(), gpu: false })
    }

    /// Transcribes the sample as a task would, to see that a model works here and how fast.
    pub fn try_sample(&self, model: &str) -> Result<Trial> {
        let file = self.models.file(model)?;
        let engine = self.acceleration.engine(self.sure()?, model, &file);
        self.acceleration.listen(engine.as_ref(), &file, Duration::from_secs(10 * 60))
    }
}

impl Local {
    /// Measures a model with the sample, and keeps the numbers.
    pub fn measure(&self, model: &str) -> Result<Measure> {
        let trial = self.try_sample(model)?;
        self.acceleration.note(model, &trial)
    }
}

impl Engines for Local {
    fn choose(&self, options: &Options) -> Result<Chosen> {
        let model = self.models.file(&options.model)?;
        let engine = self.acceleration.engine(self.sure()?, &options.model, &model);
        Ok(Chosen { engine, model, voice: Some(self.voice.clone()) })
    }

    fn live_ear(&self, live: &LiveChoice, threads: usize, cancel: &AtomicBool) -> Result<Box<dyn LiveEar>> {
        let model = self.models.file(&live.model)?;
        let worker = self.acceleration.worker(self.sure()?, &live.model);
        Ok(Box::new(Listener::start(&worker, &ask_of(live, model, threads), cancel)?))
    }

    fn live_translator(&self, model: &str, threads: usize) -> Result<LiveTranslator> {
        Ok(self.language_model(model, threads)?.open()?)
    }

    fn voices(&self) -> Result<Voices> {
        self.voice_program()
    }

    fn stems(&self) -> Result<Vec<PathBuf>> {
        self.models.files(STEMS)
    }

    fn thinker(&self, mind: &Mind, threads: usize) -> Result<Box<dyn cuebrook_language::Thinker>> {
        // One that only translates cannot answer about a text.
        let known = catalogue().iter().find(|one| one.id == mind.model);
        if known.is_some_and(|one| one.kind != cuebrook_models::ModelKind::Language) {
            return Err(Problem::ModelMissing);
        }
        Ok(Box::new(self.language_model(&mind.model, threads)?))
    }

    fn sense(&self, threads: usize) -> Result<Sense> {
        let model = self.language_model(SENSE, threads)?;
        Ok(Sense { writer: model.writer, model: model.model, threads })
    }

    fn speaking(&self) -> Result<Vec<PathBuf>> {
        self.models.files(VOICE)
    }

    fn ears(&self) -> Result<Ears> {
        let voices = self.voice_program()?;
        Ok(Ears { voices, model: self.models.file(EARS)? })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GB: u64 = 1_000_000_000;

    #[test]
    fn the_suggestion_fits_the_computer() {
        for (memory, cores, expected) in [
            (32 * GB, 16, "whisper-large-v3-turbo-q5"),
            (8 * GB, 8, "whisper-large-v3-turbo-q5"),
            (8 * GB, 4, "whisper-small"),
            (GB, 8, "whisper-base"),
            (4 * GB, 2, "whisper-base"),
            (GB / 2, 1, "whisper-tiny"),
        ] {
            assert_eq!(suggest(memory, cores), expected, "{memory} bytes, {cores} cores");
        }
    }

    #[test]
    fn a_model_is_only_found_inside_the_folder() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("models");
        std::fs::create_dir(&folder).unwrap();
        let mark = 0x6767_6d6c_u32.to_le_bytes();
        std::fs::write(dir.path().join("outside.bin"), mark).unwrap();
        std::fs::write(folder.join("own.bin"), mark).unwrap();
        std::fs::write(folder.join(&catalogue()[0].file), mark).unwrap();
        let models = Models::new(&folder, Arc::new(Journal::open(dir.path(), "test")), |_| {});
        assert_eq!(models.file("own.bin"), Ok(folder.join("own.bin")));
        let models = Arc::new(models);
        let options = Options {
            model: "own.bin".into(),
            service: None,
            language: None,
            prompt: String::new(),
            beam: 5,
            captions: None,
            voices: None,
            many: None,
        };
        let own = folder.join("own.bin");
        let journal = Arc::new(Journal::open(dir.path(), "test"));
        let acceleration = Arc::new(Acceleration::new(dir.path(), None, PathBuf::new(), PathBuf::new(), journal));
        let local = |voice: PathBuf| {
            let (models, acceleration) = (Arc::clone(&models), Arc::clone(&acceleration));
            Local { models, program: own.clone(), voice, acceleration }.choose(&options)
        };
        assert!(local(own.clone()).is_ok());
        assert_eq!(
            local(dir.path().join("nowhere")).err(),
            Some(Problem::ToolsMissing),
            "it never works without the detector"
        );
        assert_eq!(models.file("../outside.bin"), Err(Problem::ModelMissing));
        assert_eq!(models.file(&catalogue()[0].id), Err(Problem::ModelDamaged), "it has another size");
        assert_eq!(models.file(&catalogue()[1].id), Err(Problem::ModelMissing));
        models.set_offline(true);
        assert_eq!(models.download(&catalogue()[1].id), Err(Problem::Offline));
        assert!(models.view().unwrap().models.iter().all(|model| model.arriving.is_none()));
    }
}
