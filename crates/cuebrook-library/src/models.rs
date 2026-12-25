use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use cuebrook_engine::{Heard, Request, Worker, proves};
use cuebrook_models::{Folder, Installed, Model, ModelError, Network, State, catalogue};
use serde::Serialize;

use crate::hardware::{Hardware, hardware};
use crate::{Chosen, Engines, Event, Journal, Note, Options, Problem, Result, Tell, lock};

/// The models of this computer: what is here, what is arriving, and what fits.
pub struct Models {
    folder: Folder,
    dir: PathBuf,
    network: Arc<Network>,
    downloads: Arc<Mutex<HashMap<String, Download>>>,
    /// One file at a time: two would only share the same connection.
    turn: Arc<Mutex<()>>,
    journal: Arc<Journal>,
    tell: Tell,
}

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
    pub offline: bool,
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
            journal,
            tell: Arc::new(tell),
        }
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
            own: self.folder.others(),
            folder: self.dir.clone(),
            free: self.folder.free_space()?,
            suggested: suggest(hardware.memory, hardware.cores).to_owned(),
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

    /// The file of an installed model, of the catalogue or of the user.
    fn file(&self, id: &str) -> Result<PathBuf> {
        if let Ok(model) = find(id) {
            return match self.folder.state(model) {
                State::Installed => Ok(self.folder.path(model)),
                State::Changed => Err(Problem::ModelDamaged),
                State::Absent | State::Partial { .. } => Err(Problem::ModelMissing),
            };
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
}

impl Engines for Local {
    fn choose(&self, options: &Options) -> Result<Chosen> {
        let model = self.models.file(&options.model)?;
        // Without the detector, the model writes sentences where nobody speaks. Better no text than invented text.
        if !self.voice.is_file() || !self.program.is_file() {
            return Err(Problem::ToolsMissing);
        }
        let engine = Worker { program: self.program.clone(), gpu: false };
        Ok(Chosen { engine: Box::new(engine), model, voice: Some(self.voice.clone()) })
    }
}

/// What the sample said about a model on this computer.
#[derive(Debug, Clone, Serialize)]
pub struct Trial {
    pub text: String,
    /// The sound of the sample and the time it took, in milliseconds.
    pub sound: u64,
    pub took: u64,
    /// Whether the text is the one that was said.
    pub right: bool,
}

/// Eleven seconds of the inaugural address of John F. Kennedy, of 1961, in the public domain.
const SAID: &str =
    "And so, my fellow Americans, ask not what your country can do for you, ask what you can do for your country.";

impl Local {
    /// Transcribes the sample. It leaves nothing in the library.
    pub fn try_sample(&self, sample: &Path, model: &str, scratch: &Path) -> Result<Trial> {
        let options = Options {
            model: model.to_owned(),
            service: None,
            language: Some("en".into()),
            prompt: String::new(),
            beam: 5,
        };
        let chosen = self.choose(&options)?;
        // The header of the file is not sound.
        let bytes = fs::read(sample)?;
        let sound = bytes.get(44..).ok_or_else(|| Problem::Unexpected("sample: too short".into()))?;
        fs::create_dir_all(scratch)?;
        let audio = scratch.join("sample.raw");
        fs::write(&audio, sound)?;
        let request = Request {
            model: chosen.model,
            audio: audio.clone(),
            voice: chosen.voice,
            language: options.language,
            prompt: String::new(),
            threads: crate::queue::threads_for(hardware().cores, 1),
            beam: options.beam,
            offset: 0,
        };
        let (mut text, start) = (String::new(), Instant::now());
        let answer = chosen.engine.transcribe(&request, &AtomicBool::new(false), &mut |heard| {
            if let Heard::Passage(passage) = heard {
                text.push_str(&passage.text);
            }
        });
        let took = start.elapsed();
        let _ = fs::remove_file(audio);
        answer?;
        Ok(Trial {
            right: proves(SAID, &text),
            text: text.trim().to_owned(),
            sound: sound.len() as u64 / 32,
            took: u64::try_from(took.as_millis()).unwrap_or(u64::MAX),
        })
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
        let options =
            Options { model: "own.bin".into(), service: None, language: None, prompt: String::new(), beam: 5 };
        let own = folder.join("own.bin");
        let local =
            |voice: PathBuf| Local { models: Arc::clone(&models), program: own.clone(), voice }.choose(&options);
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
