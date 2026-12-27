use std::collections::BTreeMap;
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use cuebrook_core::Moment;
use cuebrook_engine::{Careful, Device, Engine, EngineError, Heard, Request, Worker, proves, word_errors};
use cuebrook_language::{Family, Job, LocalTranslator, Translator, Writer};
use serde::{Deserialize, Serialize};

use crate::hardware::hardware;
use crate::queue::threads_for;
use crate::{Journal, Note, Problem, Result, lock, now};

/// Eleven seconds of the inaugural address of John F. Kennedy, of 1961, in the public domain.
const SAID: &str =
    "And so, my fellow Americans, ask not what your country can do for you, ask what you can do for your country.";

/// What the sample said about an engine and a model on this computer.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Trial {
    pub text: String,
    /// The sound of the sample and the time it took after the model was ready, in milliseconds.
    pub sound: u64,
    pub took: u64,
    /// Whether the text is the one that was said.
    pub right: bool,
    /// Words wrong, missing or extra, for each word that was said.
    pub errors: f64,
}

/// What a model did with the sample on this computer, the last time the user measured it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Measure {
    pub model: String,
    pub at: Moment,
    pub took: u64,
    pub sound: u64,
    pub errors: f64,
    /// Whether the video card did it.
    pub card: bool,
}

/// How a video card did with a model. Kept, and asked again when the card, the model or the version changes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Proof {
    pub device: String,
    pub model: String,
    pub right: bool,
    /// When it gave up in the middle of a task. The processor finished it, and does the next ones.
    #[serde(default)]
    pub fell: Option<Moment>,
    /// Milliseconds for the sample. Without a time, the card did not finish.
    pub card: Option<u64>,
    pub processor: u64,
}

impl Proof {
    /// Right, and worth it.
    pub fn trusted(&self) -> bool {
        self.right && self.fell.is_none() && self.card.is_some_and(|card| card < self.processor)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
struct Kept {
    allowed: bool,
    /// What the user allows a task to take. None follows the computer.
    cores: Option<usize>,
    tasks: usize,
    proofs: BTreeMap<String, Proof>,
    measures: BTreeMap<String, Measure>,
}

impl Default for Kept {
    fn default() -> Self {
        Self { allowed: true, cores: None, tasks: 1, proofs: BTreeMap::new(), measures: BTreeMap::new() }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccelerationView {
    pub allowed: bool,
    pub cores: Option<usize>,
    /// What a task takes when nobody chooses, and the most it can.
    pub automatic_cores: usize,
    pub most_cores: usize,
    /// How many transcriptions run at once, and the most that can.
    pub tasks: usize,
    pub most_tasks: usize,
    pub device: Option<Device>,
    pub proofs: Vec<Proof>,
    pub measures: Vec<Measure>,
}

/// Decides between the processor and the video card. Success of a program proves nothing: a Radeon in a Mac ended well and gave
/// symbols without meaning (docs/adr/0006-engine-process.md).
pub struct Acceleration {
    path: PathBuf,
    /// The program that can use a card. None where there is none to use.
    program: Option<PathBuf>,
    sample: PathBuf,
    scratch: PathBuf,
    voice: PathBuf,
    kept: Mutex<Kept>,
    device: OnceLock<Option<Device>>,
    journal: Arc<Journal>,
}

/// Each one has the whole model in memory. One is the best for the processor: two share the same cores, and none ends sooner.
pub const MOST_TASKS: usize = 4;

/// Another version of the app has another engine, and is proved again.
fn proof_key(device: &Device, model: &str) -> String {
    format!("{} | {} | {model}", env!("CARGO_PKG_VERSION"), device.name)
}

/// The engine takes no more than sixteen.
fn most_cores() -> usize {
    hardware().cores.min(16)
}

/// The sound of the sample as an engine reads it, removed at the end.
struct Sample(PathBuf);

impl Drop for Sample {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

impl Acceleration {
    pub fn new(dir: &Path, program: Option<PathBuf>, sample: PathBuf, voice: PathBuf, journal: Arc<Journal>) -> Self {
        let path = dir.join("acceleration.json");
        let kept = fs::read_to_string(&path).ok().and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default();
        Self {
            path,
            program: program.filter(|program| program.is_file()),
            sample,
            scratch: dir.join("temporary"),
            voice,
            kept: Mutex::new(kept),
            device: OnceLock::new(),
            journal,
        }
    }

    /// The card with the most memory. Asked once, because waking a driver up takes a moment.
    pub fn device(&self) -> Option<Device> {
        let find = || {
            let devices = Worker { program: self.program.clone()?, gpu: true }.devices().ok()?;
            devices.into_iter().max_by_key(|device| device.memory)
        };
        self.device.get_or_init(find).clone()
    }

    pub fn view(&self) -> AccelerationView {
        let kept = lock(&self.kept).clone();
        AccelerationView {
            allowed: kept.allowed,
            cores: kept.cores,
            automatic_cores: threads_for(hardware().cores, 1),
            most_cores: most_cores(),
            tasks: kept.tasks.clamp(1, MOST_TASKS),
            most_tasks: MOST_TASKS,
            device: self.device(),
            proofs: kept.proofs.into_values().collect(),
            measures: kept.measures.into_values().collect(),
        }
    }

    /// It counts from the next task: the one that runs goes on as it started.
    pub fn set(&self, allowed: bool, cores: Option<usize>) -> Result<()> {
        self.change(|kept| (kept.allowed, kept.cores) = (allowed, cores.map(|cores| cores.clamp(1, most_cores()))))
    }

    /// It counts from the next task. The ones that run go on.
    pub fn set_tasks(&self, tasks: usize) -> Result<()> {
        self.change(|kept| kept.tasks = tasks.clamp(1, MOST_TASKS))
    }

    pub(crate) fn tasks(&self) -> usize {
        lock(&self.kept).tasks.clamp(1, MOST_TASKS)
    }

    /// The cores of a task: what the user allows, or what is best here.
    pub(crate) fn threads(&self, automatic: usize) -> usize {
        // The file can come from another computer, with more cores than this one.
        lock(&self.kept).cores.map_or(automatic, |cores| cores.clamp(1, most_cores()))
    }

    /// Forgets what was proved, so the next task asks again. It is for after a new driver.
    pub fn forget(&self) -> Result<()> {
        self.change(|kept| kept.proofs.clear())
    }

    fn change(&self, work: impl FnOnce(&mut Kept)) -> Result<()> {
        let mut kept = lock(&self.kept);
        work(&mut kept);
        let text =
            serde_json::to_string_pretty(&*kept).map_err(|_| Problem::Unexpected("proofs: not written".into()))?;
        let fresh = self.path.with_extension("new");
        let mut file = fs::File::create(&fresh)?;
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        drop(file);
        Ok(fs::rename(fresh, &self.path)?)
    }

    /// Transcribes the sample with an engine, for this long at most. It leaves nothing in the library.
    pub fn listen(&self, engine: &dyn Engine, model: &Path, patience: Duration) -> Result<Trial> {
        // The header of the file is not sound.
        let bytes = fs::read(&self.sample)?;
        let sound = bytes.get(44..).ok_or_else(|| Problem::Unexpected("sample: too short".into()))?;
        fs::create_dir_all(&self.scratch)?;
        let audio = Sample(self.scratch.join(format!("sample-{:?}.raw", std::thread::current().id())));
        fs::write(&audio.0, sound)?;
        let request = Request {
            many: None,
            model: model.to_owned(),
            audio: audio.0.clone(),
            voice: Some(self.voice.clone()),
            language: Some("en".into()),
            prompt: String::new(),
            threads: self.threads(threads_for(hardware().cores, 1)),
            beam: 5,
            offset: 0,
        };
        let (cancel, over) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)));
        let (stop, done) = (Arc::clone(&cancel), Arc::clone(&over));
        let watch = std::thread::spawn(move || {
            let start = Instant::now();
            while !done.load(Ordering::Relaxed) && start.elapsed() < patience {
                std::thread::sleep(Duration::from_millis(20));
            }
            stop.store(true, Ordering::Relaxed);
        });
        let (mut text, mut start) = (String::new(), Instant::now());
        let answer = engine.transcribe(&request, &cancel, &mut |heard| match heard {
            // Loading is paid once for each task, and the work is what a long recording waits for.
            Heard::Ready => start = Instant::now(),
            Heard::Passage(passage) => text.push_str(&passage.text),
            Heard::Progress(_) => {}
        });
        let took = u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX);
        over.store(true, Ordering::Relaxed);
        let _ = watch.join();
        answer.map_err(|error| if error == EngineError::Cancelled { EngineError::TimedOut } else { error })?;
        Ok(Trial {
            right: proves(SAID, &text),
            errors: word_errors(SAID, &text),
            text: text.trim().to_owned(),
            sound: sound.len() as u64 / 32,
            took,
        })
    }

    /// Keeps how a model did, in the place of the last time.
    pub(crate) fn note(&self, model: &str, trial: &Trial) -> Result<Measure> {
        let trusted = self.device().is_some_and(|device| {
            let kept = lock(&self.kept);
            kept.allowed && kept.proofs.get(&proof_key(&device, model)).is_some_and(Proof::trusted)
        });
        let Trial { took, sound, errors, .. } = *trial;
        let measure = Measure { model: model.to_owned(), at: now(), took, sound, errors, card: trusted };
        self.change(|kept| drop(kept.measures.insert(model.to_owned(), measure.clone())))?;
        Ok(measure)
    }

    /// The program to stay open with. The card is only used when it already proved itself: nobody waits for a proof while people speak.
    pub(crate) fn worker(&self, sure: Worker, name: &str) -> Worker {
        let (Some(program), Some(device)) = (self.program.clone(), self.device()) else { return sure };
        let kept = lock(&self.kept);
        let trusted = kept.proofs.get(&proof_key(&device, name)).is_some_and(Proof::trusted);
        if kept.allowed && trusted { Worker { program, gpu: true } } else { sure }
    }

    /// The engine for a model: the card when it proved itself with it, and the processor for everything else.
    pub fn engine(self: &Arc<Self>, sure: Worker, name: &str, model: &Path) -> Box<dyn Engine> {
        let (Some(program), true) = (self.program.clone(), lock(&self.kept).allowed) else { return Box::new(sure) };
        let Some(device) = self.device() else { return Box::new(sure) };
        let key = proof_key(&device, name);
        let fast = Worker { program, gpu: true };
        let known = lock(&self.kept).proofs.get(&key).cloned();
        let proof = match known {
            Some(proof) => proof,
            None => match self.prove(&fast, &sure, &device, name, model) {
                Ok(proof) => {
                    // When it cannot be written, it is only asked again.
                    let _ = self.change(|kept| drop(kept.proofs.insert(key.clone(), proof.clone())));
                    proof
                }
                // The processor did not do it either, so the card is not what is wrong. The task will say what is.
                Err(_) => return Box::new(sure),
            },
        };
        if !proof.trusted() {
            return Box::new(sure);
        }
        let this = Arc::clone(self);
        let fell = move || {
            this.journal.write(Note::CardFell);
            let _ = this.change(|kept| {
                if let Some(proof) = kept.proofs.get_mut(&key) {
                    proof.fell = Some(now());
                }
            });
        };
        Box::new(Careful { fast: Box::new(fast), sure: Box::new(sure), fell: Box::new(fell) })
    }

    /// The program that writes, with the card when it proved itself with this model. The proof is a sentence with a number and a
    /// negation: a driver that computes wrong writes neither.
    pub(crate) fn writer(&self, program: PathBuf, name: &str, model: &Path, family: Family, threads: usize) -> Writer {
        let sure = Writer { program: program.clone(), gpu: false, scratch: self.scratch.clone() };
        // The program for cards has the same name of the one for speech, and is where that one is.
        let card = self.program.as_ref().map(|speech| {
            let name = speech.file_name().unwrap_or_default().to_string_lossy().replace("worker", "writer");
            speech.with_file_name(name)
        });
        let (Some(card), true) = (card.filter(|card| card.is_file()), lock(&self.kept).allowed) else { return sure };
        let Some(device) = self.device() else { return sure };
        let fast = Writer { program: card, gpu: true, ..sure.clone() };
        let key = proof_key(&device, name);
        let known = lock(&self.kept).proofs.get(&key).cloned();
        let proof = known.or_else(|| {
            let job = Job {
                from: Some("en".into()),
                to: "pt-BR".into(),
                lines: vec!["The river is 320 kilometres long, and nobody owns it.".into()],
                ..Job::default()
            };
            let run = |writer: &Writer, patience: Duration| {
                let (mut text, start) = (String::new(), Instant::now());
                let cancel = Arc::new(AtomicBool::new(false));
                let (stop, over) = (Arc::clone(&cancel), Arc::new(AtomicBool::new(false)));
                let done = Arc::clone(&over);
                let watch = std::thread::spawn(move || {
                    while !done.load(Ordering::Relaxed) && start.elapsed() < patience {
                        std::thread::sleep(Duration::from_millis(20));
                    }
                    stop.store(true, Ordering::Relaxed);
                });
                let translator = LocalTranslator { writer: writer.clone(), model: model.to_owned(), family, threads };
                let answer = translator.translate(&job, &cancel, &mut |_, line| text = line);
                let took = u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX);
                over.store(true, Ordering::Relaxed);
                let _ = watch.join();
                let plain = text.to_lowercase();
                let right =
                    plain.contains("320") && ["ninguém", "não", "nenhum"].iter().any(|word| plain.contains(word));
                answer.ok().map(|()| (right, took))
            };
            let (_, processor) = run(&sure, Duration::from_secs(10 * 60))?;
            let card = run(&fast, Duration::from_millis(processor) + Duration::from_secs(60));
            let proof = Proof {
                device: device.name.clone(),
                model: name.to_owned(),
                right: card.is_some_and(|(right, _)| right),
                fell: None,
                card: card.map(|(_, took)| took),
                processor,
            };
            self.journal.write(Note::CardTried { right: proof.right, card: proof.card.unwrap_or(0), processor });
            let _ = self.change(|kept| drop(kept.proofs.insert(key, proof.clone())));
            Some(proof)
        });
        if proof.is_some_and(|proof| proof.trusted()) { fast } else { sure }
    }

    fn prove(&self, fast: &Worker, sure: &Worker, device: &Device, name: &str, model: &Path) -> Result<Proof> {
        let processor = self.listen(sure, model, Duration::from_secs(10 * 60))?.took;
        // A card that takes longer than the processor is of no use, so it is not waited for. The first time it can have programs to build.
        let patience = Duration::from_millis(processor) + Duration::from_secs(60);
        let card = self.listen(fast, model, patience).ok();
        let proof = Proof {
            device: device.name.clone(),
            model: name.to_owned(),
            fell: None,
            right: card.as_ref().is_some_and(|trial| trial.right),
            card: card.map(|trial| trial.took),
            processor,
        };
        self.journal.write(Note::CardTried { right: proof.right, card: proof.card.unwrap_or(0), processor });
        Ok(proof)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_card_that_is_right_and_faster_is_trusted() {
        let proof =
            |right, card| Proof { device: "a".into(), model: "b".into(), right, fell: None, card, processor: 1_000 };
        assert!(proof(true, Some(400)).trusted());
        assert!(!Proof { fell: Some(Moment(1)), ..proof(true, Some(400)) }.trusted(), "it fell once");
        for bad in [proof(false, Some(400)), proof(true, Some(1_500)), proof(true, None)] {
            assert!(!bad.trusted(), "{bad:?}");
        }
    }

    #[test]
    fn the_choice_is_kept_and_a_broken_file_is_not_a_proof() {
        let dir = tempfile::tempdir().unwrap();
        let open = || {
            let journal = Arc::new(Journal::open(dir.path(), "test"));
            Acceleration::new(dir.path(), None, PathBuf::new(), PathBuf::new(), journal)
        };
        assert!(open().view().allowed && open().view().device.is_none());
        assert_eq!((open().threads(3), open().tasks()), (3, 1));
        open().set_tasks(90).unwrap();
        assert_eq!(open().tasks(), MOST_TASKS);
        open().set(false, Some(1)).unwrap();
        assert!(!open().view().allowed);
        assert_eq!(open().threads(3), 1);
        open().set(true, Some(5_000)).unwrap();
        assert_eq!(open().threads(3), most_cores(), "never more than there are");
        fs::write(dir.path().join("acceleration.json"), "{\"proofs\": 3}").unwrap();
        assert!(open().view().proofs.is_empty());
    }

    /// `CUEBROOK_TEST_CARD` is a worker that can use a card, and `CUEBROOK_TEST_MODEL` a model. Whatever the card does, right or not,
    /// what the user gets is the text that was said.
    #[test]
    #[ignore = "needs a worker for cards and a model"]
    fn whatever_the_card_does_the_text_is_right() {
        let variable =
            |name: &str| PathBuf::from(std::env::var_os(name).unwrap_or_else(|| panic!("{name} is missing")));
        let (card, model) = (variable("CUEBROOK_TEST_CARD"), variable("CUEBROOK_TEST_MODEL"));
        let shell = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../apps/desktop/src-tauri");
        let program = fs::read_dir(shell.join("binaries")).unwrap().flatten().map(|entry| entry.path()).find(|path| {
            path.file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with(&format!("cuebrook-worker-{}-", std::env::consts::ARCH))
        });
        let sure = || Worker { program: program.clone().unwrap(), gpu: false };
        let dir = tempfile::tempdir().unwrap();
        let open = || {
            let journal = Arc::new(Journal::open(dir.path(), "test"));
            let (sample, voice) = (shell.join("resources/address.wav"), shell.join("binaries/voice.bin"));
            Arc::new(Acceleration::new(dir.path(), Some(card.clone()), sample, voice, journal))
        };
        let acceleration = open();
        let engine = acceleration.engine(sure(), "test", &model);
        let trial = acceleration.listen(engine.as_ref(), &model, Duration::from_secs(120)).unwrap();
        let view = acceleration.view();
        println!("{:?} {:?} {trial:?}", view.device, view.proofs);
        let measure = acceleration.note("test", &trial).unwrap();
        assert_eq!(measure.card, view.proofs.iter().any(Proof::trusted));
        assert_eq!(open().view().measures, [measure]);
        assert!(trial.right, "{trial:?}");
        assert_eq!(view.proofs.len(), usize::from(view.device.is_some()), "a card is tried once");
        // The answer is kept: opening again does not try again.
        let start = Instant::now();
        let again = open();
        let _ = again.engine(sure(), "test", &model);
        assert_eq!(again.view().proofs, view.proofs);
        println!("again in {:?}", start.elapsed());
    }
}
