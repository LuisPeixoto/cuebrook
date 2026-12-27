//! Recordings, with or without their text while people speak. A session is a folder that grows: the sound of each source, what was said and what
//! was marked. When it ends it becomes a file of the user in a project. When the app falls, the folder is still there, and it is offered again.

use std::fs::{self, File};
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use cuebrook_audio::{Beat, From, Order, Recorder, SoundError, Speech, Track, Wanted, tracks};
use cuebrook_core::{
    Format, LayerKind, MediaId, Moment, Name, Origin, Passage, ProjectId, Role, Segment, Speaker, SpeakerId,
};
use cuebrook_engine::{Cutter, EngineError, Listener, LiveAsk};
use cuebrook_language::{Job, LiveTranslator};
use cuebrook_media::Recorded;
use cuebrook_storage::{NewLayer, NewMedia, Store};
use cuebrook_voice::{Faces, Knower};
use serde::{Deserialize, Serialize};

use crate::editor::TONES;
use crate::export::clean_name;
use crate::share::free_name;
use crate::{Engines, Event, Library, Note, Options, Problem, Result, Tell, VoicesAsk, lock, now};

const FOLDER: &str = "recordings";
const SESSION: &str = "session.json";
const TEXT: &str = "text.jsonl";

/// Who hears pieces of speech while they are said. [`Listener`] is the one that runs a model.
pub trait LiveEar: Send {
    fn hear(
        &mut self,
        samples: &[i16],
        whole: bool,
        cancel: &AtomicBool,
    ) -> std::result::Result<(Vec<Passage>, String), EngineError>;
}

impl LiveEar for Listener {
    fn hear(
        &mut self,
        samples: &[i16],
        whole: bool,
        cancel: &AtomicBool,
    ) -> std::result::Result<(Vec<Passage>, String), EngineError> {
        Self::hear(self, samples, whole, cancel)
    }
}

/// How to write while people speak.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveChoice {
    pub model: String,
    /// Without one, the first sentence says it.
    #[serde(default)]
    pub language: Option<String>,
    #[serde(default)]
    pub prompt: String,
    /// How much has to be new before the sentence is heard again, in milliseconds.
    pub interval: u64,
    /// The language of the translation, and the model on this computer that makes it.
    #[serde(default)]
    pub to: Option<String>,
    #[serde(default)]
    pub translator: Option<String>,
    /// Tells who speaks, sentence by sentence.
    #[serde(default)]
    pub people: bool,
}

/// What the tracks and the people are called, in the language of who asks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Names {
    pub all: String,
    pub microphone: String,
    pub computer: String,
    /// A number comes after it.
    pub person: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordAsk {
    pub title: String,
    pub project: ProjectId,
    pub sources: Vec<Wanted>,
    #[serde(default)]
    pub stereo: bool,
    #[serde(default)]
    pub fine: bool,
    #[serde(default)]
    pub pause_after: Option<u64>,
    #[serde(default)]
    pub live: Option<LiveChoice>,
    /// What to transcribe with when it ends. With a live text, it is a second and better one, beside the first.
    #[serde(default)]
    pub after: Option<Options>,
    /// Reduces the noise in a copy before that.
    #[serde(default)]
    pub clean: bool,
    pub names: Names,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mark {
    pub at: u64,
    pub note: String,
}

/// What is written when a session begins, so it can be understood after a fall.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Session {
    ask: RecordAsk,
    started: Moment,
    tracks: Vec<Track>,
    marks: Vec<Mark>,
}

/// A sentence of a live text.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveLine {
    #[serde(flatten)]
    pub passage: Passage,
    /// By number, in the order in which they spoke. None is that nobody looked.
    #[serde(default)]
    pub who: Option<usize>,
    #[serde(default)]
    pub translation: Option<String>,
}

/// One line of the file of the text. The translation comes some moments later, and is another line.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Kept {
    Line(LiveLine),
    Translation { of: usize, text: String },
    Language(String),
}

/// What the screen shows of a recording.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordingView {
    pub title: String,
    pub project: ProjectId,
    pub sources: Vec<From>,
    pub live: Option<LiveChoice>,
    pub beat: Beat,
    pub marks: Vec<Mark>,
    /// The lines from the number that was asked on.
    pub lines: Vec<LiveLine>,
    pub count: usize,
    /// What is being said, and can still change.
    pub now: Option<LiveLine>,
    pub language: Option<String>,
    /// How far the text is from what is being said, in milliseconds.
    pub behind: u64,
    /// The text stopped. The recording goes on.
    pub text_problem: Option<Problem>,
}

/// A session that a fall left behind.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LeftView {
    pub id: String,
    pub title: String,
    pub started: Moment,
    pub length: u64,
    pub lines: usize,
    /// Its project may not exist any more.
    pub project: Option<ProjectId>,
}

#[derive(Default)]
struct Text {
    lines: Vec<LiveLine>,
    now: Option<LiveLine>,
    language: Option<String>,
    problem: Option<Problem>,
}

/// A recording that is happening.
pub(crate) struct Recording {
    dir: PathBuf,
    session: Session,
    recorder: Recorder,
    beat: Arc<Mutex<Beat>>,
    text: Arc<Mutex<Text>>,
    /// Until where the text is, in milliseconds.
    heard: Arc<AtomicU64>,
    cancel: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl std::convert::From<SoundError> for Problem {
    fn from(error: SoundError) -> Self {
        match error {
            SoundError::NoDevice => Self::NoDevice,
            SoundError::NotAllowed => Self::NotAllowed,
            SoundError::Missing => Self::DiskFull,
        }
    }
}

/// Sources that are heard and not recorded.
pub(crate) type Tried = Option<(Recorder, Arc<Mutex<Beat>>)>;

/// Writes what was said as it is said. Each line is on the disk when it is on the screen.
struct Paper(Option<File>);

impl Paper {
    fn write(&mut self, kept: &Kept) {
        let Some(file) = &mut self.0 else { return };
        let Ok(mut line) = serde_json::to_string(kept) else { return };
        line.push('\n');
        // The sound is there, and the text can be made again from it.
        let _ = file.write_all(line.as_bytes()).and_then(|()| file.sync_data());
    }
}

fn read_text(dir: &Path) -> (Vec<LiveLine>, Option<String>) {
    let (mut lines, mut language) = (Vec::<LiveLine>::new(), None);
    // The last line can be cut, and what is before it is good.
    for line in fs::read_to_string(dir.join(TEXT)).unwrap_or_default().lines() {
        match serde_json::from_str(line) {
            Ok(Kept::Line(line)) => lines.push(line),
            Ok(Kept::Translation { of, text }) => {
                if let Some(line) = lines.get_mut(of) {
                    line.translation = Some(text);
                }
            }
            Ok(Kept::Language(found)) => language = Some(found),
            Err(_) => {}
        }
    }
    (lines, language)
}

/// Everything that the text of a session needs while it happens.
struct Writing {
    engines: Arc<dyn Engines>,
    live: LiveChoice,
    sources: Vec<From>,
    text: Arc<Mutex<Text>>,
    heard: Arc<AtomicU64>,
    cancel: Arc<AtomicBool>,
    paper: Arc<Mutex<Paper>>,
    tell: Tell,
    threads: usize,
}

impl Writing {
    fn run(self, speech: &Receiver<Speech>) {
        let answer = self.write(speech);
        if let Err(problem) = answer
            && problem != Problem::Cancelled
        {
            lock(&self.text).problem = Some(problem);
            (self.tell)(Event::Said);
        }
        // Whoever records does not wait for who writes.
        while speech.recv().is_ok() {}
    }

    fn write(&self, speech: &Receiver<Speech>) -> Result<()> {
        let mut ear = self.engines.live_ear(&self.live, self.threads, &self.cancel)?;
        // Without the model of voices, the text still comes.
        let mut knower = self.live.people.then(|| self.engines.ears()).and_then(std::result::Result::ok);
        let mut knower: Option<Knower> = knower.take().and_then(|ears| ears.voices.know(&ears.model, 2).ok());
        let (to_translate, waiting) = channel();
        thread::scope(|scope| {
            if self.live.to.is_some() {
                scope.spawn(move || self.translate(&waiting));
            }
            let done = self.listen(speech, ear.as_mut(), knower.as_mut(), &to_translate);
            drop(to_translate);
            done
        })
    }

    fn listen(
        &self,
        speech: &Receiver<Speech>,
        ear: &mut dyn LiveEar,
        mut knower: Option<&mut Knower>,
        to_translate: &Sender<usize>,
    ) -> Result<()> {
        let mut cutter = Cutter::new(Duration::from_millis(self.live.interval));
        // How loud each source was in each tenth of a second.
        let mut loud: Vec<Vec<f32>> = Vec::new();
        let mut people = People::new(&self.sources);
        let mut over = false;
        while !over {
            match speech.recv_timeout(Duration::from_millis(200)) {
                Ok(piece) => {
                    take(&mut cutter, &mut loud, &piece);
                    // What waited while the model worked comes at once.
                    speech.try_iter().for_each(|piece| take(&mut cutter, &mut loud, &piece));
                }
                Err(RecvTimeoutError::Timeout) => continue,
                Err(RecvTimeoutError::Disconnected) => over = true,
            }
            while let Some(piece) = cutter.next(over) {
                let (passages, language) = ear.hear(&piece.samples, piece.whole, &self.cancel)?;
                self.heard.store(piece.from + piece.samples.len() as u64 / 16, Ordering::Relaxed);
                let mut said = Vec::new();
                for mut passage in passages.into_iter().filter(|one| !one.text.trim().is_empty() && one.silence < 0.8) {
                    let (from, to) = (passage.from, passage.to);
                    passage.from += piece.from;
                    passage.to += piece.from;
                    for word in &mut passage.words {
                        word.from += piece.from;
                        word.to += piece.from;
                    }
                    let who = piece.whole.then(|| {
                        let source = loudest(&loud, passage.from, passage.to);
                        let voice = knower.as_mut().and_then(|knower| {
                            let place = |time: u64| (usize::try_from(time).unwrap_or(0) * 16).min(piece.samples.len());
                            let part = &piece.samples[place(from)..place(to)];
                            // Less than a second says little of a voice.
                            (part.len() > 16_000).then(|| knower.signature(part).ok().flatten())?
                        });
                        people.who(source, voice.as_deref())
                    });
                    said.push(LiveLine { passage, who: who.flatten(), translation: None });
                }
                self.keep(piece.whole, said, language, to_translate);
                // Something newer may be waiting, and what can still change is not worth more than it.
                speech.try_iter().for_each(|piece| take(&mut cutter, &mut loud, &piece));
            }
            if self.cancel.load(Ordering::Relaxed) {
                return Err(Problem::Cancelled);
            }
        }
        Ok(())
    }

    fn keep(&self, whole: bool, said: Vec<LiveLine>, language: String, to_translate: &Sender<usize>) {
        let mut text = lock(&self.text);
        if whole {
            text.now = None;
            let mut paper = lock(&self.paper);
            if !said.is_empty() && text.language.as_ref() != Some(&language) {
                paper.write(&Kept::Language(language.clone()));
                text.language = Some(language);
            }
            for line in said {
                paper.write(&Kept::Line(line.clone()));
                text.lines.push(line);
                let _ = to_translate.send(text.lines.len() - 1);
            }
        } else if !said.is_empty() {
            // What is being said is one line, however many the model sees in it.
            let text_of = said.iter().map(|one| one.passage.text.as_str()).collect::<String>();
            let (from, to) = (said[0].passage.from, said[said.len() - 1].passage.to);
            let passage = Passage { from, to, text: text_of, silence: 0.0, words: Vec::new(), language: None };
            text.now = Some(LiveLine { passage, who: None, translation: None });
        }
        drop(text);
        (self.tell)(Event::Said);
    }

    /// Translates each line that is over. A slow model gets behind, and never holds the text.
    fn translate(&self, waiting: &Receiver<usize>) {
        let (Some(to), Some(model)) = (&self.live.to, &self.live.translator) else { return };
        let mut translator: Option<LiveTranslator> = None;
        while let Ok(first) = waiting.recv() {
            let mut places = vec![first];
            places.extend(waiting.try_iter());
            if translator.is_none() {
                match self.engines.live_translator(model, self.threads) {
                    Ok(one) => translator = Some(one),
                    Err(problem) => {
                        lock(&self.text).problem = Some(problem);
                        return;
                    }
                }
            }
            let Some(translator) = &mut translator else { return };
            let job = {
                let text = lock(&self.text);
                if text.language.as_deref().is_some_and(|from| cuebrook_core::base_language(to) == from) {
                    continue;
                }
                // The lines before help this one to agree with them.
                let start = first.saturating_sub(4);
                let lines = &text.lines[start..=places[places.len() - 1]];
                let job = Job {
                    from: text.language.clone(),
                    to: to.clone(),
                    lines: lines.iter().map(|line| line.passage.text.trim().to_owned()).collect(),
                    done: lines.iter().map(|line| line.translation.clone()).collect(),
                    literal: 2,
                    ..Job::default()
                };
                (start, job)
            };
            let done = translator.translate(&job.1, &self.cancel, &mut |at, translated| {
                let of = job.0 + at;
                let mut text = lock(&self.text);
                if let Some(line) = text.lines.get_mut(of) {
                    line.translation = Some(translated.clone());
                    lock(&self.paper).write(&Kept::Translation { of, text: translated });
                }
                drop(text);
                (self.tell)(Event::Said);
            });
            if let Err(error) = done {
                // The text goes on without its translation, and the screen says so.
                if !self.cancel.load(Ordering::Relaxed) {
                    lock(&self.text).problem = Some(error.into());
                    (self.tell)(Event::Said);
                }
                return;
            }
        }
    }
}

fn take(cutter: &mut Cutter, loud: &mut Vec<Vec<f32>>, piece: &Speech) {
    cutter.add(&piece.samples);
    let steps = usize::try_from(cutter.end() / 100).unwrap_or(0);
    while loud.len() < steps {
        loud.push(piece.loud.clone());
    }
}

/// The source that gave most of a stretch, when there is more than one.
fn loudest(loud: &[Vec<f32>], from: u64, to: u64) -> usize {
    let place = |time: u64| usize::try_from(time / 100).unwrap_or(0).min(loud.len());
    let part = &loud[place(from)..place(to).max(place(from))];
    let sources = part.first().map_or(0, Vec::len);
    let power = |source: usize| part.iter().filter_map(|step| step.get(source)).sum::<f32>();
    (0..sources).max_by(|a, b| power(*a).total_cmp(&power(*b))).unwrap_or(0)
}

/// Who spoke until now: each source has its people, because a microphone and a call are not the same room.
struct People {
    faces: Vec<Faces>,
    met: Vec<(usize, usize)>,
}

impl People {
    fn new(sources: &[From]) -> Self {
        Self { faces: sources.iter().map(|_| Faces::default()).collect(), met: Vec::new() }
    }

    fn who(&mut self, source: usize, voice: Option<&[f32]>) -> Option<usize> {
        let face = match voice {
            Some(voice) => self.faces.get_mut(source)?.who(voice),
            // Too short to know: with one source, it is better to say nothing.
            None if self.faces.len() == 1 => return None,
            None => 0,
        };
        let one = (source, face);
        Some(self.met.iter().position(|met| *met == one).unwrap_or_else(|| {
            self.met.push(one);
            self.met.len() - 1
        }))
    }
}

impl Library {
    /// Starts to record. There is one recording at a time.
    pub fn start_recording(&self, ask: RecordAsk) -> Result<()> {
        self.try_sources(&[])?;
        let mut place = lock(&self.recording);
        if place.is_some() {
            return Err(Problem::AlreadyRecording);
        }
        let title = Name::new(&ask.title).map_err(Problem::Refused)?;
        let project = self.store().project(ask.project)?;
        let sources = ask.sources.clone();
        let order = Order { sources, stereo: ask.stereo, fine: ask.fine, pause_after: ask.pause_after };
        // Ten minutes at least, or it would end before the first subject.
        if cuebrook_models::free_space(&self.dir).is_some_and(|free| free < 1_000_000_000) {
            return Err(Problem::DiskFull);
        }
        let id = MediaId::new();
        let dir = self.dir.join(FOLDER).join(id.to_string());
        fs::create_dir_all(&dir)?;
        let ask = RecordAsk { title: title.as_str().to_owned(), project: project.id, ..ask };
        let session = Session { tracks: tracks(&order), ask, started: now(), marks: Vec::new() };
        write_session(&dir, &session)?;

        let beat: Arc<Mutex<Beat>> = Arc::default();
        let (kept, tell) = (Arc::clone(&beat), Arc::clone(&self.tell));
        let hear = move |now: Beat| {
            lock(&kept).clone_from(&now);
            tell(Event::Recording);
        };
        let text: Arc<Mutex<Text>> = Arc::default();
        let (heard, cancel) = (Arc::<AtomicU64>::default(), Arc::<AtomicBool>::default());
        let engines = self.queue.as_ref().map(crate::queue::Queue::engines);
        let writes = session.ask.live.clone().zip(engines);
        let (speech, received) = channel();
        let recorder = match Recorder::start(Some(&dir), &order, hear, writes.is_some().then_some(speech)) {
            Ok(recorder) => recorder,
            Err(error) => {
                let _ = fs::remove_dir_all(&dir);
                return Err(error.into());
            }
        };
        let thread = writes.map(|(live, engines)| {
            let writing = Writing {
                engines,
                live,
                sources: order.sources.iter().map(|one| one.from).collect(),
                text: Arc::clone(&text),
                heard: Arc::clone(&heard),
                cancel: Arc::clone(&cancel),
                paper: Arc::new(Mutex::new(Paper(File::create(dir.join(TEXT)).ok()))),
                tell: Arc::clone(&self.tell),
                threads: self.queue.as_ref().map_or(4, crate::queue::Queue::threads),
            };
            // The text comes first, and the tasks that wait go on waiting until the end.
            self.hold_queue(true);
            thread::spawn(move || writing.run(&received))
        });
        *place = Some(Recording { dir, session, recorder, beat, text, heard, cancel, thread });
        drop(place);
        (self.tell)(Event::Recording);
        Ok(())
    }

    /// Listens to these sources without keeping anything, to see that the sound arrives. With none, it stops.
    pub fn try_sources(&self, sources: &[Wanted]) -> Result<()> {
        let mut place = lock(&self.tried);
        // The old ones are let go first: some devices are only of one at a time.
        *place = None;
        if sources.is_empty() || self.is_recording() {
            return Ok(());
        }
        let beat: Arc<Mutex<Beat>> = Arc::default();
        let (kept, tell) = (Arc::clone(&beat), Arc::clone(&self.tell));
        let hear = move |now: Beat| {
            *lock(&kept) = now;
            tell(Event::Recording);
        };
        let order = Order { sources: sources.to_vec(), stereo: false, fine: false, pause_after: None };
        *place = Some((Recorder::start(None, &order, hear, None)?, beat));
        Ok(())
    }

    /// How loud each source that is being tried is.
    pub fn tried_levels(&self) -> Vec<Vec<f32>> {
        lock(&self.tried).as_ref().map(|(_, beat)| lock(beat).levels.clone()).unwrap_or_default()
    }

    /// How the recording is. `after` is how many lines who asks already has.
    pub fn recording_view(&self, after: usize) -> Option<RecordingView> {
        let place = lock(&self.recording);
        let one = place.as_ref()?;
        let beat = lock(&one.beat).clone();
        let text = lock(&one.text);
        let (ask, heard) = (&one.session.ask, one.heard.load(Ordering::Relaxed));
        Some(RecordingView {
            title: ask.title.clone(),
            project: ask.project,
            sources: ask.sources.iter().map(|source| source.from).collect(),
            live: ask.live.clone(),
            marks: one.session.marks.clone(),
            lines: text.lines.iter().skip(after).cloned().collect(),
            count: text.lines.len(),
            now: text.now.clone(),
            language: text.language.clone(),
            // Only while someone speaks: in a silence there is nothing to hear.
            behind: if text.now.is_some() { beat.at.saturating_sub(heard) } else { 0 },
            text_problem: text.problem.clone(),
            beat,
        })
    }

    pub fn is_recording(&self) -> bool {
        lock(&self.recording).is_some()
    }

    pub fn pause_recording(&self, paused: bool) {
        if let Some(one) = lock(&self.recording).as_ref() {
            one.recorder.pause(paused);
        }
    }

    pub fn set_recording_gain(&self, source: usize, gain: i32) {
        if let Some(one) = lock(&self.recording).as_ref() {
            one.recorder.set_gain(source, gain);
        }
    }

    /// Marks this moment, or writes in a mark that is already there.
    pub fn mark_recording(&self, at: Option<u64>, note: &str) -> Result<()> {
        let mut place = lock(&self.recording);
        let one = place.as_mut().ok_or(Problem::NotFound)?;
        let at = at.unwrap_or_else(|| lock(&one.beat).at);
        let note: String = note.trim().chars().filter(|c| !c.is_control()).take(300).collect();
        let marks = &mut one.session.marks;
        match marks.iter_mut().find(|mark| mark.at == at) {
            Some(mark) => mark.note = note,
            None => marks.push(Mark { at, note }),
        }
        marks.sort_by_key(|mark| mark.at);
        write_session(&one.dir, &one.session)?;
        drop(place);
        (self.tell)(Event::Said);
        Ok(())
    }

    /// Ends the recording and puts it in its project. `folder` is where the files of the user go.
    pub fn finish_recording(&self, folder: &Path) -> Result<MediaId> {
        let one = lock(&self.recording).take().ok_or(Problem::NotFound)?;
        let Recording { dir, recorder, thread, .. } = one;
        let length = recorder.stop();
        if let Some(thread) = thread {
            // The last sentence is still being heard.
            let _ = thread.join();
            self.hold_queue(false);
        }
        self.journal.write(Note::Recorded { seconds: length / 1_000 });
        (self.tell)(Event::Recording);
        self.keep_session(&dir, None, folder)
    }

    /// Takes a recording out of its project, and its file out of the disk. Only a file that the app made, in its folder: any other is of the
    /// user, and is never touched.
    pub fn erase_recording(&self, media: MediaId, folder: &Path) -> Result<()> {
        let path = PathBuf::from(self.store().one_media(media)?.media.path);
        if path.parent() != Some(folder)
            || !matches!(path.extension().and_then(|end| end.to_str()), Some("wav" | "mka"))
        {
            return Err(Problem::NoPermission);
        }
        self.remove_media(media)?;
        match fs::remove_file(path) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error.into()),
            _ => Ok(()),
        }
    }

    /// Ends it, and nothing of it stays.
    pub fn drop_recording(&self) -> Result<()> {
        let one = lock(&self.recording).take().ok_or(Problem::NotFound)?;
        one.cancel.store(true, Ordering::Relaxed);
        one.recorder.stop();
        if let Some(thread) = one.thread {
            let _ = thread.join();
            self.hold_queue(false);
        }
        fs::remove_dir_all(one.dir)?;
        (self.tell)(Event::Recording);
        Ok(())
    }

    /// The sessions that a fall left behind, the newest first.
    pub fn left_recordings(&self) -> Vec<LeftView> {
        let mine = lock(&self.recording).as_ref().map(|one| one.dir.clone());
        let mut found: Vec<_> = crate::children::<MediaId>(&self.dir.join(FOLDER))
            .into_iter()
            .filter(|(_, dir)| mine.as_ref() != Some(dir))
            .filter_map(|(id, dir)| {
                let session = read_session(&dir)?;
                let length = session.tracks.iter().map(|track| length_of(&dir, track)).max().unwrap_or(0);
                let project = session.ask.project;
                Some(LeftView {
                    id: id.to_string(),
                    title: session.ask.title,
                    started: session.started,
                    length,
                    lines: read_text(&dir).0.len(),
                    project: self.store().project(project).ok().map(|project| project.id),
                })
            })
            .collect();
        found.sort_by_key(|one| std::cmp::Reverse(one.started));
        found
    }

    pub fn recover_recording(&self, id: MediaId, project: ProjectId, folder: &Path) -> Result<MediaId> {
        self.keep_session(&self.left(id)?, Some(project), folder)
    }

    pub fn forget_recording(&self, id: MediaId) -> Result<()> {
        fs::remove_dir_all(self.left(id)?)?;
        (self.tell)(Event::Recording);
        Ok(())
    }

    fn left(&self, id: MediaId) -> Result<PathBuf> {
        let dir = self.dir.join(FOLDER).join(id.to_string());
        let mine = lock(&self.recording).as_ref().is_some_and(|one| one.dir == dir);
        if mine || !dir.join(SESSION).is_file() { Err(Problem::NotFound) } else { Ok(dir) }
    }

    /// Makes the file of a session, puts it in a project with its text, and only then takes the session away.
    fn keep_session(&self, dir: &Path, project: Option<ProjectId>, folder: &Path) -> Result<MediaId> {
        let session = read_session(dir).ok_or(Problem::NotFound)?;
        let tools = self.tools.as_ref().ok_or(Problem::ToolsMissing)?;
        let ask = &session.ask;
        let project = project.unwrap_or(ask.project);
        let title = |from: From| match from {
            From::Microphone => ask.names.microphone.clone(),
            From::Computer => ask.names.computer.clone(),
        };
        let sources: Vec<_> = session
            .tracks
            .iter()
            .filter(|track| length_of(dir, track) > 0)
            .map(|track| Recorded {
                file: dir.join(&track.file),
                channels: track.channels,
                fine: track.fine,
                title: title(track.from),
            })
            .collect();
        if sources.is_empty() {
            return Err(Problem::NothingToMake);
        }
        fs::create_dir_all(folder)?;
        let (end, format) = if sources.len() == 1 { ("wav", Format::Wav) } else { ("mka", Format::Mkv) };
        let file = free_name(&folder.join(format!("{}.{end}", clean_name(&ask.title))));
        let never = AtomicBool::new(false);
        tools.write_recording(&sources, &ask.names.all, &file, &never)?;
        let found = tools.examine(&file, format, &never)?;
        // The recording is the only one there is. It leaves its first place only when it was seen whole in the other.
        let length = session.tracks.iter().map(|track| length_of(dir, track)).max().unwrap_or(0);
        if found.probe.duration.is_none_or(|made| made.0 + 1_000 < length) {
            return Err(Problem::Unexpected("recording: not whole".into()));
        }
        let stream = found.probe.audio.first().map(|track| track.stream);
        let new = NewMedia {
            name: Name::new(&ask.title).map_err(Problem::Refused)?,
            path: file.to_string_lossy().into_owned(),
            size: found.size,
            modified: found.modified,
            signature: found.signature,
            format,
            probe: found.probe,
            stream,
        };
        let media = {
            let mut store = self.store();
            let media = store.add_media(project, &[new], now())?.first().copied().ok_or(Problem::NotFound)?;
            put_text(&mut store, media, dir, &session)?;
            media
        };
        fs::remove_dir_all(dir)?;
        (self.tell)(Event::Library);
        (self.tell)(Event::Recording);
        self.worker.wake();
        if ask.clean {
            let treatment = cuebrook_core::Treatment { noise: Some(55), ..Default::default() };
            self.choose_sound(media, crate::SoundChoice { treatment, before_text: true })?;
        }
        if let Some(options) = &ask.after {
            let live = ask.live.as_ref().is_some_and(|live| live.people);
            let voices = options.voices.clone().or_else(|| {
                live.then(|| VoicesAsk {
                    people: None,
                    name: ask.names.person.clone(),
                    roles: true,
                    remember: false,
                    plugin: None,
                })
            });
            // The text that was made live is already there, and this one goes beside it. Without the model of voices, it goes without people.
            let voices = voices.filter(|_| self.queue.as_ref().is_some_and(|queue| queue.engines().ears().is_ok()));
            self.transcribe(&[media], &Options { voices, ..options.clone() }, 0)?;
        }
        Ok(media)
    }
}

/// Gives a media the text that was made live, with its people, its translation and its marks.
fn put_text(store: &mut Store, media: MediaId, dir: &Path, session: &Session) -> Result<()> {
    let (lines, language) = read_text(dir);
    store.set_marks(media, &session.marks.iter().map(|mark| (mark.at, mark.note.clone())).collect::<Vec<_>>())?;
    let Some(live) = session.ask.live.as_ref().filter(|_| !lines.is_empty()) else { return Ok(()) };
    let layer = |kind, language: String, source, engine: &str| NewLayer {
        media,
        kind,
        language,
        source,
        name: String::new(),
        engine: engine.to_owned(),
    };
    let spoken = live.language.clone().or(language).unwrap_or_else(|| "und".into());
    let heard = store.add_layer(&layer(LayerKind::Transcript, spoken, None, &live.model), now())?;
    for line in &lines {
        store.save_passage(heard, &line.passage)?;
    }
    let count = lines.iter().filter_map(|line| line.who).max().map_or(0, |most| most + 1);
    let mut people = Vec::new();
    for who in 0..count {
        let tone = u8::try_from(who % usize::from(TONES)).unwrap_or(0) + 1;
        let name = format!("{} {}", session.ask.names.person, who + 1);
        let one = Speaker { id: SpeakerId::new(), name, role: Role::Participant, tone };
        store.save_speaker(media, &one, now())?;
        people.push(one.id);
    }
    let segments: Vec<_> = lines
        .iter()
        .map(|line| {
            let passage = &line.passage;
            Segment {
                words: passage.words.clone(),
                speaker: line.who.and_then(|who| people.get(who).copied()),
                ..Segment::new(passage.from, passage.to, &passage.text, Origin::Machine)
            }
        })
        .collect();
    store.add_segments(heard, &segments)?;
    note_marks(store, media, heard)?;
    if let Some(to) = live.to.as_ref().filter(|_| lines.iter().any(|line| line.translation.is_some())) {
        let engine = live.translator.as_deref().unwrap_or_default();
        let into = store.add_layer(&layer(LayerKind::Translation, to.clone(), Some(heard), engine), now())?;
        let translated = lines.iter().zip(&segments).filter_map(|(line, of)| {
            Some(Segment {
                source: Some(of.id),
                source_text: Some(of.text.clone()),
                speaker: of.speaker,
                ..Segment::new(of.from, of.to, line.translation.as_ref()?, Origin::Machine)
            })
        });
        store.add_segments(into, &translated.collect::<Vec<_>>())?;
    }
    Ok(())
}

/// Puts what was noted while it was recorded in the passages of a text that was just made.
pub(crate) fn note_marks(store: &mut Store, media: MediaId, layer: cuebrook_core::LayerId) -> Result<()> {
    let marks = store.marks(media)?;
    if marks.iter().all(|(_, note)| note.is_empty()) {
        return Ok(());
    }
    let mut after: Vec<Segment> = Vec::new();
    let segments = store.segments(layer)?;
    for (at, note) in marks.into_iter().filter(|(_, note)| !note.is_empty()) {
        // Who marks presses the button a moment after it was said.
        let Some(one) = segments.iter().rev().find(|one| one.from <= at).or(segments.first()) else { continue };
        match after.iter_mut().find(|other| other.id == one.id) {
            Some(other) => other.note = format!("{}\n{note}", other.note),
            None => after.push(Segment { note, ..one.clone() }),
        }
    }
    let before: Vec<_> = after.iter().map(|one| one.id).collect();
    if !before.is_empty() {
        store.change_text(layer, "note", &before, &after, now())?;
    }
    Ok(())
}

fn length_of(dir: &Path, track: &Track) -> u64 {
    let size = if track.fine { 4 } else { 2 } * track.channels.max(1) as u64;
    fs::metadata(dir.join(&track.file)).map_or(0, |details| details.len() / size / 48)
}

fn write_session(dir: &Path, session: &Session) -> Result<()> {
    let bytes = serde_json::to_vec(session).map_err(|_| Problem::Unexpected("recording: session".into()))?;
    let fresh = dir.join("session.new");
    let mut file = File::create(&fresh)?;
    file.write_all(&bytes)?;
    file.sync_all()?;
    drop(file);
    Ok(fs::rename(fresh, dir.join(SESSION))?)
}

fn read_session(dir: &Path) -> Option<Session> {
    let mut session: Session = serde_json::from_slice(&fs::read(dir.join(SESSION)).ok()?).ok()?;
    // The names of the files are ours, and never lead out of the folder.
    session
        .tracks
        .retain(|track| track.file.len() == 5 && track.file.ends_with(".raw") && !track.file.contains(['/', '\\']));
    Some(session)
}

/// What a listener of the catalogue needs to start.
pub(crate) fn ask_of(live: &LiveChoice, model: PathBuf, threads: usize) -> LiveAsk {
    LiveAsk { model, language: live.language.clone(), prompt: live.prompt.clone(), threads, beam: 3 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn who_speaks_is_known_by_the_source_and_by_the_voice() {
        let mut people = People::new(&[From::Microphone, From::Computer]);
        assert_eq!(people.who(1, None), Some(0));
        assert_eq!(people.who(0, None), Some(1));
        assert_eq!(people.who(1, Some(&[1.0, 0.0])), Some(0));
        assert_eq!(people.who(1, Some(&[0.0, 1.0])), Some(2));
        assert_eq!(people.who(1, Some(&[0.9, 0.1])), Some(0));
        let mut alone = People::new(&[From::Microphone]);
        assert_eq!((alone.who(0, None), alone.who(0, Some(&[1.0, 0.0]))), (None, Some(0)));
    }

    #[test]
    fn the_source_of_a_sentence_is_the_loudest_while_it_was_said() {
        let loud: Vec<_> = (0..30).map(|at| if at < 10 { vec![0.5, 0.1] } else { vec![0.01, 0.2] }).collect();
        assert_eq!((loudest(&loud, 0, 900), loudest(&loud, 1_200, 2_500), loudest(&loud, 9_000, 9_500)), (0, 1, 0));
        assert_eq!(loudest(&[], 0, 100), 0);
    }

    #[test]
    fn a_text_that_was_cut_keeps_what_is_before_the_cut() {
        let dir = tempfile::tempdir().unwrap();
        let mut paper = Paper(File::create(dir.path().join(TEXT)).ok());
        let passage = |text: &str| Passage {
            from: 0,
            to: 900,
            text: text.into(),
            silence: 0.0,
            words: Vec::new(),
            language: None,
        };
        paper.write(&Kept::Language("en".into()));
        for text in ["one", "two"] {
            paper.write(&Kept::Line(LiveLine { passage: passage(text), who: Some(1), translation: None }));
        }
        paper.write(&Kept::Translation { of: 1, text: "dois".into() });
        let path = dir.path().join(TEXT);
        let mut bytes = fs::read(&path).unwrap();
        bytes.extend(br#"{"line":{"from":0,"to":"#);
        fs::write(&path, bytes).unwrap();
        let (lines, language) = read_text(dir.path());
        assert_eq!((lines.len(), language.as_deref()), (2, Some("en")));
        assert_eq!((lines[0].translation.as_deref(), lines[1].translation.as_deref()), (None, Some("dois")));
        assert_eq!(read_text(Path::new("nowhere")).0.len(), 0);
    }
}
