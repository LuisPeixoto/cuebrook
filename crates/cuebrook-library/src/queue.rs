use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
use std::{fs, io};

use cuebrook_core::{LayerId, MediaId, Moment, Passage, TaskId, TaskState, TimeMap};
use cuebrook_engine::{Engine, EngineError, Heard, Request};
use cuebrook_language::{LiveTranslator, Thinker, Translator};
use cuebrook_media::Tools;
use cuebrook_storage::{NewTask, Store, Task, TaskKind};
use cuebrook_voice::{VoiceError, Voices};
use serde::{Deserialize, Serialize};

use crate::meaning::Sense;
use crate::plugins::Extensions;
use crate::recordings::{LiveChoice, LiveEar};
use crate::review::Mind;
use crate::speakers::Ears;
use crate::{Event, Journal, Library, Note, Problem, Result, Tell, Translation, VoicesAsk, lock, now};

/// What a person chooses for a transcription.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Options {
    pub model: String,
    /// An outside service, by its id. Without one, everything stays in this computer.
    #[serde(default)]
    pub service: Option<String>,
    /// Without one, the engine finds it.
    pub language: Option<String>,
    /// Names and terms to expect.
    #[serde(default)]
    pub prompt: String,
    #[serde(default = "careful")]
    pub beam: usize,
    /// Makes the subtitles too, in this look, when the text is ready.
    #[serde(default)]
    pub captions: Option<cuebrook_subtitles::Style>,
    /// Finds who speaks too.
    #[serde(default)]
    pub voices: Option<VoicesAsk>,
    /// The file has more than one language: these, or any when there are none.
    #[serde(default)]
    pub many: Option<Vec<String>>,
}

fn careful() -> usize {
    5
}

/// An engine ready for a task, and what it needs beside the sound.
pub struct Chosen {
    pub engine: Box<dyn Engine>,
    pub model: PathBuf,
    pub voice: Option<PathBuf>,
}

/// What goes to an outside service.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Amount {
    /// In milliseconds.
    Sound(u64),
    Letters(u64),
}

/// Who knows which engine and which file answer to the choice of a person.
pub trait Engines: Send + Sync {
    fn choose(&self, options: &Options) -> Result<Chosen>;

    fn translator(&self, _options: &Translation, _threads: usize) -> Result<Box<dyn Translator>> {
        Err(Problem::ModelMissing)
    }

    /// A model that reads a text and answers about it.
    fn thinker(&self, _mind: &Mind, _threads: usize) -> Result<Box<dyn Thinker>> {
        Err(Problem::ModelMissing)
    }

    /// The model that knows what a text means.
    fn sense(&self, _threads: usize) -> Result<Sense> {
        Err(Problem::ModelMissing)
    }

    /// The plugins of the person.
    fn extensions(&self) -> Result<Arc<Extensions>> {
        Err(Problem::PluginMissing)
    }

    /// The program that knows voices.
    fn voices(&self) -> Result<Voices> {
        Err(Problem::ToolsMissing)
    }

    /// The two files of the model that takes a voice out of everything else.
    fn stems(&self) -> Result<Vec<PathBuf>> {
        Err(Problem::ModelMissing)
    }

    /// The files of the model that says a text, in the order of the catalogue.
    fn speaking(&self) -> Result<Vec<PathBuf>> {
        Err(Problem::ModelMissing)
    }

    /// The same program, and the model that tells one voice from another.
    fn ears(&self) -> Result<Ears> {
        Err(Problem::ToolsMissing)
    }

    /// A model that stays open and hears while people speak.
    fn live_ear(&self, _live: &LiveChoice, _threads: usize, _cancel: &AtomicBool) -> Result<Box<dyn LiveEar>> {
        Err(Problem::ModelMissing)
    }

    /// A translator that stays open.
    fn live_translator(&self, _model: &str, _threads: usize) -> Result<LiveTranslator> {
        Err(Problem::ModelMissing)
    }

    /// What a service asks for this, by its published price, in millionths of a dollar.
    fn cost(&self, _service: &str, _what: Amount) -> u64 {
        0
    }

    /// Whether a service can still cost this much, after what was spent since the start of the month.
    fn allow(&self, _service: &str, _spent: u64, _more: u64) -> Result<()> {
        Ok(())
    }

    /// How many tasks run at once, from the most there can be. Asked before each one, so a new choice counts at once.
    fn tasks(&self, most: usize) -> usize {
        most
    }

    /// The cores of a task, from what is best in this computer.
    fn threads(&self, automatic: usize) -> usize {
        automatic
    }

    fn month_start(&self) -> Moment {
        Moment(0)
    }
}

/// After this many problems in a row, a person decides.
const TRIES: u32 = 2;

/// Runs the tasks of the library. As the preparation does, it keeps nothing here: what is next and where it stopped is read from
/// the library, so being killed is the same as being paused.
pub(crate) struct Queue {
    wake: Vec<Sender<()>>,
    running: Running,
    closing: Arc<AtomicBool>,
    threads: Vec<JoinHandle<()>>,
    /// How many threads of the processor each task may use.
    share: Box<dyn Fn() -> usize + Send + Sync>,
    engines: Arc<dyn Engines>,
    /// Nothing starts while this is on.
    held: Arc<AtomicBool>,
}

type Running = Arc<Mutex<HashMap<TaskId, (MediaId, Arc<AtomicBool>)>>>;

pub(crate) struct Runner {
    pub(crate) dir: PathBuf,
    pub(crate) store: Arc<Mutex<Store>>,
    pub(crate) tools: Tools,
    pub(crate) studio: Arc<Mutex<crate::video::Studio>>,
    pub(crate) engines: Arc<dyn Engines>,
    pub(crate) journal: Arc<Journal>,
    pub(crate) tell: Tell,
    running: Running,
    closing: Arc<AtomicBool>,
    held: Arc<AtomicBool>,
    most: usize,
    cores: usize,
}

/// The cores for each task. More than there are makes all of them slower, by tens of times: the threads wait for each other
/// awake. Above four, half are taken for the second face of the same core, that adds nothing here.
pub(crate) fn threads_for(cores: usize, tasks: usize) -> usize {
    let real = if cores > 4 { (cores / 2).max(4) } else { cores };
    (real / tasks.max(1)).clamp(1, 16)
}

impl Queue {
    pub(crate) fn start(library: &Library, tools: &Tools, engines: Arc<dyn Engines>, tasks: usize) -> Self {
        let (running, closing, held) = (Running::default(), Arc::<AtomicBool>::default(), Arc::<AtomicBool>::default());
        let tasks = tasks.clamp(1, 8);
        let cores = thread::available_parallelism().map_or(1, usize::from);
        let (wake, threads) = (0..tasks)
            .map(|_| {
                let runner = Runner {
                    dir: library.dir.clone(),
                    store: Arc::clone(&library.store),
                    tools: tools.clone(),
                    studio: Arc::clone(&library.studio),
                    engines: Arc::clone(&engines),
                    journal: Arc::clone(&library.journal),
                    tell: Arc::clone(&library.tell),
                    running: Arc::clone(&running),
                    closing: Arc::clone(&closing),
                    held: Arc::clone(&held),
                    most: tasks,
                    cores,
                };
                let (wake, asleep) = channel();
                let thread = thread::spawn(move || {
                    // It also looks by itself: a task can be waiting for a sound whose preparation ends without telling anyone.
                    while !matches!(asleep.recv_timeout(Duration::from_secs(1)), Err(RecvTimeoutError::Disconnected)) {
                        while runner.next() {}
                    }
                });
                (wake, thread)
            })
            .unzip();
        let kept = Arc::clone(&engines);
        let share = Box::new(move || engines.threads(threads_for(cores, engines.tasks(tasks))));
        Self { wake, running, closing, threads, share, engines: kept, held }
    }

    pub(crate) fn threads(&self) -> usize {
        (self.share)()
    }

    pub(crate) fn engines(&self) -> Arc<dyn Engines> {
        Arc::clone(&self.engines)
    }

    pub(crate) fn wake(&self) {
        for wake in &self.wake {
            let _ = wake.send(());
        }
    }

    /// Stops these tasks now. The library already says what became of them.
    fn stop(&self, which: impl Fn(TaskId, MediaId) -> bool) {
        for (task, (media, cancel)) in lock(&self.running).iter() {
            if which(*task, *media) {
                cancel.store(true, Ordering::Relaxed);
            }
        }
    }
}

impl Drop for Queue {
    fn drop(&mut self) {
        self.closing.store(true, Ordering::Relaxed);
        self.stop(|_, _| true);
        self.wake.clear();
        for thread in self.threads.drain(..) {
            let _ = thread.join();
        }
    }
}

impl Runner {
    fn next(&self) -> bool {
        if self.closing.load(Ordering::Relaxed) || self.held.load(Ordering::Relaxed) {
            return false;
        }
        let cancel = Arc::new(AtomicBool::new(false));
        let task = {
            // Taken and written as running together, so an order to stop always finds it.
            let mut running = lock(&self.running);
            if running.len() >= self.engines.tasks(self.most) {
                return false;
            }
            let Ok(Some(task)) = lock(&self.store).take_task(now()) else { return false };
            running.insert(task.id, (task.media, Arc::clone(&cancel)));
            task
        };
        if self.closing.load(Ordering::Relaxed) {
            cancel.store(true, Ordering::Relaxed);
        }
        (self.tell)(Event::Tasks);
        let answer = self.run(&task, &cancel);
        lock(&self.running).remove(&task.id);
        let _ = fs::remove_file(self.sound(&task));
        let closing = self.closing.load(Ordering::Relaxed);
        self.settle(&task, answer, cancel.load(Ordering::Relaxed));
        (self.tell)(Event::Tasks);
        !closing
    }

    fn settle(&self, task: &Task, answer: Result<()>, stopped: bool) {
        let mut store = lock(&self.store);
        let mut go = |to| store.move_task(task.id, &[TaskState::Running], to, now());
        let mut over = false;
        let written = match answer {
            Ok(()) => go(TaskState::Done),
            // Paused or cancelled by a person: the state is already there, and nothing is running to change. Closing the app
            // leaves it as running, and that is what the next opening looks for.
            Err(_) if stopped => Ok(()),
            Err(problem) => {
                let again = task.tries + 1 < TRIES
                    && matches!(
                        problem,
                        Problem::OutOfMemory
                            | Problem::EngineFailed
                            | Problem::ServiceBusy
                            | Problem::Network
                            | Problem::Unexpected(_)
                    );
                over = !again;
                let to = if again { TaskState::Waiting } else { TaskState::Failed };
                let moved = go(to);
                let noted = store.note_problem(task.id, &problem.code());
                self.journal.write(Note::NotTranscribed { code: problem.code(), again });
                moved.and(noted)
            }
        };
        if over {
            let _ = store.drop_followers(task.id, now());
        }
        // Its media was removed while it ran. There is nobody left to tell.
        let _ = written;
    }

    pub(crate) fn sound(&self, task: &Task) -> PathBuf {
        self.dir.join("temporary").join(format!("{}.raw", task.id))
    }

    pub(crate) fn threads(&self) -> usize {
        self.engines.threads(threads_for(self.cores, self.engines.tasks(self.most)))
    }

    fn run(&self, task: &Task, cancel: &AtomicBool) -> Result<()> {
        match task.kind {
            TaskKind::Transcribe => self.transcribe(task, cancel),
            TaskKind::Translate => self.translate(task, cancel),
            TaskKind::Rehear => self.rehear(task, cancel),
            TaskKind::Render => self.render(task, cancel),
            TaskKind::Voices => self.voices(task, cancel),
            TaskKind::Sound => self.sound_task(task, cancel),
            TaskKind::Dub => self.dub(task, cancel),
            TaskKind::Review => self.review(task, cancel),
            TaskKind::Study => self.study(task, cancel),
            TaskKind::Index => self.index(task, cancel),
            TaskKind::Cross => self.cross(task, cancel),
        }
    }

    fn transcribe(&self, task: &Task, cancel: &AtomicBool) -> Result<()> {
        let layer = task.layer.ok_or(Problem::NotFound)?;
        let entry = lock(&self.store).one_media(task.media)?;
        let options: Options =
            serde_json::from_str(&task.options).map_err(|_| Problem::Unexpected("task: options".into()))?;
        let chosen = self.engines.choose(&options)?;
        // Asked before the long work, so a model that is missing is said now and not at the end.
        let ears =
            options.voices.as_ref().filter(|ask| ask.plugin.is_none()).map(|_| self.engines.ears()).transpose()?;
        // What the glossaries of the project say is expected too.
        let prompt = {
            let glossaries = lock(&self.store).glossaries()?;
            crate::ready::expected(&glossaries, entry.media.project, options.language.as_deref(), &options.prompt)
        };
        let audio = self.sound(task);
        let start = Instant::now();
        let (heard, map) = self.sound_of(task.id, &entry, cancel)?;
        self.tools.raw_sound(&heard, &audio, cancel)?;
        let total = fs::metadata(&audio)?.len() / 32;
        let request = Request {
            model: chosen.model,
            audio: audio.clone(),
            voice: chosen.voice,
            language: options.language.filter(|_| options.many.is_none()),
            many: options.many,
            prompt,
            threads: self.threads(),
            beam: options.beam,
            // Right after the last passage that is saved. Zero is the start, and everything else is going on.
            offset: map.as_ref().map_or(task.saved, |map| map.treated(task.saved)).min(total),
        };
        if let Some(service) = &options.service {
            let spent = lock(&self.store).spent(service, self.engines.month_start())?;
            self.engines.allow(service, spent, self.engines.cost(service, Amount::Sound(total - request.offset)))?;
        }
        // What is left of the way is for the voices.
        let share = if options.voices.is_some() { 85 } else { 100 };
        let mut lost = None;
        let language = chosen.engine.transcribe(&request, cancel, &mut |heard| match heard {
            Heard::Ready => {}
            Heard::Progress(percent) => {
                let done = request.offset + (total - request.offset) * u64::from(percent) / 100;
                if let (Some(service), None) = (&options.service, &lost) {
                    // Written as it goes: what was sent was sent, also when the rest fails.
                    let sent = task.sent + done - request.offset;
                    let month = self.engines.month_start();
                    let spent = self.engines.cost(service, Amount::Sound(sent));
                    lost = lock(&self.store).set_sent(task.id, service, month, sent, spent).err().map(Problem::from);
                }
                (self.tell)(Event::Transcribing { task: task.id, done: done * share / 100, total });
            }
            Heard::Passage(passage) => {
                if lost.is_none() && !cancel.load(Ordering::Relaxed) {
                    lost = self.save(task.id, layer, &in_original(passage, map.as_ref())).err();
                    if lost.is_some() {
                        // Without a place to write, every minute more is lost work.
                        cancel.store(true, Ordering::Relaxed);
                    }
                }
            }
        });
        if let Some(problem) = lost {
            cancel.store(false, Ordering::Relaxed);
            return Err(problem);
        }
        if let Some(language) = language? {
            lock(&self.store).set_language(layer, &language)?;
        }
        // From here on people can change the text. What was heard stays as it is.
        {
            let mut store = lock(&self.store);
            store.begin_text(layer)?;
            crate::recordings::note_marks(&mut store, task.media, layer)?;
        }
        if let Some(ask) = &options.voices {
            let mut told = |percent: u8| {
                let done = total * (share + (100 - share) * u64::from(percent) / 100) / 100;
                (self.tell)(Event::Transcribing { task: task.id, done, total });
            };
            self.find_voices(ears.as_ref(), layer, (&audio, map.as_ref()), ask, cancel, &mut told)?;
        }
        if let Some(style) = &options.captions {
            match crate::captions::make(&self.store, layer, Some(style)) {
                // A recording where nobody speaks has no subtitles, and that is not a failure.
                Ok(_) | Err(Problem::NoText) => {}
                Err(problem) => return Err(problem),
            }
        }
        self.journal
            .write(Note::Transcribed { seconds: (total - request.offset) / 1000, took: start.elapsed().as_secs() });
        Ok(())
    }

    fn save(&self, task: TaskId, layer: LayerId, passage: &Passage) -> Result<()> {
        lock(&self.store).save_passage(layer, passage)?;
        (self.tell)(Event::Passage { task });
        Ok(())
    }
}

/// What was heard in a treated sound, in the time of the original.
fn in_original(mut passage: Passage, map: Option<&TimeMap>) -> Passage {
    if let Some(map) = map {
        let place = |from: &mut u64, to: &mut u64| {
            (*from, *to) = (map.original(*from), map.original_end(*to).max(map.original(*from)))
        };
        place(&mut passage.from, &mut passage.to);
        passage.words.iter_mut().for_each(|word| place(&mut word.from, &mut word.to));
    }
    passage
}

impl From<VoiceError> for Problem {
    fn from(error: VoiceError) -> Self {
        match error {
            VoiceError::ProgramMissing => Self::ToolsMissing,
            VoiceError::Cancelled => Self::Cancelled,
            VoiceError::Model => Self::ModelDamaged,
            VoiceError::Memory => Self::OutOfMemory,
            VoiceError::Disk => Self::DiskFull,
            VoiceError::Crashed => Self::EngineFailed,
            VoiceError::TimedOut => Self::Unexpected("voices: too long".into()),
            VoiceError::Audio => Self::Unexpected("voices: audio".into()),
            VoiceError::Unexpected(what) => Self::Unexpected(format!("voices: {what}")),
        }
    }
}

impl From<EngineError> for Problem {
    fn from(error: EngineError) -> Self {
        match error {
            EngineError::ProgramMissing => Self::ToolsMissing,
            EngineError::Cancelled => Self::Cancelled,
            EngineError::Model => Self::ModelDamaged,
            EngineError::Memory => Self::OutOfMemory,
            EngineError::Crashed => Self::EngineFailed,
            EngineError::TimedOut => Self::Unexpected("engine: too long".into()),
            EngineError::Audio => Self::Unexpected("engine: audio".into()),
            EngineError::Voice => Self::Unexpected("engine: voice".into()),
            EngineError::Language => Self::Unexpected("engine: language".into()),
            EngineError::Offline => Self::Offline,
            EngineError::NoAnswer => Self::Network,
            EngineError::Key => Self::KeyRefused,
            EngineError::NoCredit => Self::NoCredit,
            EngineError::Busy => Self::ServiceBusy,
            EngineError::Refused => Self::ServiceRefused,
            EngineError::Unexpected(what) => Self::Unexpected(format!("engine: {what}")),
        }
    }
}

impl Library {
    /// Starts to work on the queue, with this many tasks at the same time. What was cut at the last closing goes on by itself.
    pub fn start_queue(&mut self, engines: Arc<dyn Engines>, tasks: usize) -> Result<()> {
        let tools = self.tools.clone().ok_or(Problem::ToolsMissing)?;
        self.queue = None;
        // The sound of tasks that were killed. It is made again from the light copy when one of them goes on.
        match fs::remove_dir_all(self.dir.join("temporary")) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error.into()),
            _ => {}
        }
        fs::create_dir_all(self.dir.join("temporary"))?;
        let cut = self.store().recover_tasks()?;
        if cut > 0 {
            self.journal.write(Note::TasksRecovered { tasks: cut });
        }
        let queue = Queue::start(self, &tools, engines, tasks);
        queue.wake();
        self.queue = Some(queue);
        Ok(())
    }

    /// Waits for what is running to stop. It goes on at the next opening.
    pub(crate) fn stop_queue(&mut self) {
        self.queue = None;
    }

    pub(crate) fn tasks_changed(&self) {
        (self.tell)(Event::Tasks);
        self.wake_queue();
    }

    /// While something is live, what waits goes on waiting, so the text does not get behind.
    pub(crate) fn hold_queue(&self, on: bool) {
        if let Some(queue) = &self.queue {
            queue.held.store(on, Ordering::Relaxed);
        }
        self.wake_queue();
    }

    pub(crate) fn wake_queue(&self) {
        if let Some(queue) = &self.queue {
            queue.wake();
        }
    }

    /// Puts files in the queue. All of them enter or none does.
    pub fn transcribe(&self, media: &[MediaId], options: &Options, priority: i64) -> Result<Vec<TaskId>> {
        let text = serde_json::to_string(options).map_err(|_| Problem::Unexpected("task: options".into()))?;
        let new = |media: &MediaId| NewTask::transcription(*media, &text, options.service.as_deref(), priority);
        let ids = self.store().add_tasks(&media.iter().map(new).collect::<Vec<_>>(), now())?;
        self.tasks_changed();
        Ok(ids)
    }

    pub fn pause_task(&self, id: TaskId) -> Result<()> {
        self.leave(id, &[TaskState::Waiting, TaskState::Running], TaskState::Paused)
    }

    pub fn cancel_task(&self, id: TaskId) -> Result<()> {
        self.leave(id, &[TaskState::Waiting, TaskState::Running, TaskState::Paused], TaskState::Cancelled)
    }

    /// First the library and then the engine: what stops finds its new state already written.
    fn leave(&self, id: TaskId, from: &[TaskState], to: TaskState) -> Result<()> {
        self.store().move_task(id, from, to, now())?;
        if to == TaskState::Cancelled {
            self.store().drop_followers(id, now())?;
        }
        if let Some(queue) = &self.queue {
            queue.stop(|task, _| task == id);
        }
        self.tasks_changed();
        Ok(())
    }

    pub fn resume_task(&self, id: TaskId) -> Result<()> {
        self.wait_for(id);
        self.store().move_task(id, &[TaskState::Paused], TaskState::Waiting, now())?;
        self.tasks_changed();
        Ok(())
    }

    /// Runs a failed or cancelled task again, from where it had stopped.
    pub fn retry_task(&self, id: TaskId) -> Result<()> {
        self.wait_for(id);
        self.store().retry_task(id)?;
        self.tasks_changed();
        Ok(())
    }

    pub fn prioritize_task(&self, id: TaskId, priority: i64) -> Result<()> {
        self.store().set_priority(id, priority)?;
        (self.tell)(Event::Tasks);
        Ok(())
    }

    pub fn hide_finished(&self) -> Result<()> {
        self.store().hide_finished()?;
        (self.tell)(Event::Tasks);
        Ok(())
    }

    /// Clears the history of what ended. The transcripts stay with their media.
    pub fn forget_finished(&self) -> Result<()> {
        self.store().forget_finished()?;
        (self.tell)(Event::Tasks);
        Ok(())
    }

    /// An engine that was told to stop takes a moment. Going on before it leaves would have two of them on the same text.
    fn wait_for(&self, id: TaskId) {
        let Some(queue) = &self.queue else { return };
        for _ in 0..500 {
            if !lock(&queue.running).contains_key(&id) {
                return;
            }
            thread::sleep(Duration::from_millis(10));
        }
    }

    pub(crate) fn drop_tasks_of(&self, media: MediaId) {
        if let Some(queue) = &self.queue {
            queue.stop(|_, of| of == media);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::threads_for;

    #[test]
    fn nobody_asks_for_more_cores_than_there_are() {
        for (cores, tasks, expected) in
            [(1, 1, 1), (2, 4, 1), (4, 1, 4), (8, 1, 4), (16, 1, 8), (16, 2, 4), (64, 1, 16)]
        {
            assert_eq!(threads_for(cores, tasks), expected, "{cores} cores, {tasks} tasks");
            assert!(threads_for(cores, tasks) * tasks <= cores.max(tasks));
        }
    }
}
