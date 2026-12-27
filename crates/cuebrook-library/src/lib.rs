//! What the app does with projects and files, with no window: the desktop app calls it today, the command line in phase 10.
//!
//! Paths stay on this side. The interface chooses files by their number in an import and never names a path, so nothing that
//! runs in the webview can point the core at another file.

mod acceleration;
mod automation;
mod captions;
mod cross;
mod dub;
mod editor;
mod export;
mod fetch;
mod film;
mod hardware;
mod health;
mod import;
mod journal;
mod leave;
mod meaning;
mod models;
mod plugins;
mod problem;
mod project;
mod protect;
mod providers;
mod queue;
mod ready;
mod recordings;
mod review;
mod share;
mod shop;
mod sound;
mod speakers;
mod study;
mod subtitles;
mod text;
mod transcript;
mod translation;
mod updates;
mod video;
mod worker;

use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use cuebrook_core::{LayerId, MediaId, Millis, Moment, ProjectId, TaskId};
use cuebrook_media::Tools;
use cuebrook_storage::Store;
use serde::Serialize;

pub use acceleration::{Acceleration, AccelerationView, MOST_TASKS, Measure, Proof, Trial};
pub use automation::{Usual, WatchPlan, Watched};
pub use captions::{CaptionState, CaptionView, Solution, StyleView, WarningView};
pub use cross::{CrossAsk, CrossView, Looked};
pub use cuebrook_audio::{Device, From as SoundFrom, Wanted, devices, pretend_with};
pub use cuebrook_media::SoundFile;
pub use cuebrook_network::Connection;
pub use cuebrook_providers::Vault;
pub use cuebrook_subtitles::SubtitleFormat;
pub use dub::{Accepted, DubChoice, DubLine, DubState, DubView};
pub use editor::{Difference, Match, Named, Place};
pub use export::{Batch, Export, FileFormat};
pub use fetch::Promise;
pub use hardware::{Hardware, hardware};
pub use health::Health;
pub use import::{ImportFile, ImportView, Pick};
pub use journal::{Journal, Level, Line, Module, Note};
pub use leave::{Keep, Parts, leave};
pub use meaning::{IndexView, NearView, Nearness, Sense};
pub use models::{Found, Local, ModelView, Models, ModelsView};
pub use plugins::{Extensions, PluginView};
pub use problem::{Problem, Result};
pub use project::{MediaView, ProjectView, Source};
pub use protect::VaultView;
pub use providers::{Motors, ProviderView, Providers};
pub use queue::{Amount, Chosen, Engines, Options};
pub use ready::ReadyView;
pub use recordings::{LeftView, LiveChoice, LiveEar, LiveLine, Mark, Names, RecordAsk, RecordingView};
pub use review::{Mind, ReviewAsk, ReviewView, SuggestionView};
pub use share::free_name;
pub use share::{Arrived, BackupPlan, BackupView, Contents, Sizes};
pub use shop::{LIST as PLUGIN_LIST, Offer};
pub use sound::{SoundChoice, SoundView};
pub use speakers::{Ears, VoicesAsk, VoicesView};
pub use study::{
    AnalysisView, Bit, ChapterView, ContextView, Doubt as NameDoubt, IdiomView, Linked, Minutes, NameView, Part,
    StudyAsk, Summary,
};
pub use subtitles::{Kept, OpenedView};
pub use text::Change;
pub use transcript::{Comparison, Doubt, Heard, ResultView, TaskView, Transcript};
pub use translation::{Ask as TranslateAsk, LayerView, Line as TranslatedLine, TextView, Translation};
pub use updates::{Channel, ComponentView, NewApp, UpdatePlan, Updates, UpdatesView};
pub use video::{ExtraView, How, Quality, RenderAsk, Said, Sample, SoundAsk, VideoView};

/// What the interface is told while it does something else.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case", tag = "kind")]
pub enum Event {
    /// Projects, folders, tags or media changed: read again what is on screen.
    Library,
    /// The import found or examined something more.
    Import,
    Preparing {
        media: MediaId,
        done: Millis,
    },
    /// A model arrived, left, stopped or failed.
    Models,
    Arriving {
        model: String,
        bytes: u64,
    },
    /// A task entered, left or changed its state.
    Tasks,
    /// How far a task is, in milliseconds of sound.
    Transcribing {
        task: TaskId,
        done: u64,
        total: u64,
    },
    /// A person changed a text, or undid a change.
    Text {
        layer: LayerId,
    },
    /// A recording started, moved, ended or was found.
    Recording,
    /// Something new was said in the recording.
    Said,
    /// A passage was saved.
    Passage {
        task: TaskId,
    },
}

type Tell = Arc<dyn Fn(Event) + Send + Sync>;

/// The folder where the app keeps everything. `CUEBROOK_HOME` replaces it in tests and demonstrations.
pub fn data_dir() -> Option<PathBuf> {
    match std::env::var_os("CUEBROOK_HOME") {
        Some(home) if !home.is_empty() => Some(PathBuf::from(home)),
        _ => dirs::data_dir().map(|dir| dir.join("Cuebrook")),
    }
}

pub struct Library {
    dir: PathBuf,
    store: Arc<Mutex<Store>>,
    tools: Option<Tools>,
    tell: Tell,
    import: Arc<import::Desk>,
    tray: subtitles::Tray,
    /// The letters of the computer, found the first time a document needs them.
    pages: std::sync::LazyLock<Mutex<cuebrook_documents::Pages>>,
    reel: film::Reel,
    studio: Arc<Mutex<video::Studio>>,
    /// What the preview of the subtitles draws, and the one of the styles.
    stage: Mutex<Option<captions::Stage>>,
    samples: Mutex<Option<(String, cuebrook_draw::Drawer)>>,
    /// Goes up each time something that the preview shows can have changed.
    moves: Arc<std::sync::atomic::AtomicU64>,
    /// Before the queue, that gives it its engines.
    recording: Mutex<Option<recordings::Recording>>,
    tried: Mutex<recordings::Tried>,
    worker: worker::Worker,
    /// Before the store and the lock, so it stops while both are still there.
    queue: Option<queue::Queue>,
    journal: Arc<Journal>,
    /// Held while the library is open, so two windows of the app never work on the same files.
    _lock: File,
}

impl Library {
    /// Opens the library, empties what is due in the bin and goes back to what an interrupted import left to prepare.
    pub fn open(
        dir: &Path,
        tools: Option<Tools>,
        journal: Arc<Journal>,
        tell: impl Fn(Event) + Send + Sync + 'static,
    ) -> Result<Self> {
        fs::create_dir_all(dir)?;
        let lock = File::options().create(true).truncate(false).write(true).open(dir.join("library.lock"))?;
        take(&lock)?;
        let store = Store::open(dir)?;
        let (from, to) = (store.found_version(), store.version()?);
        if from > 0 && from != to {
            journal.write(Note::Migrated { from, to });
        }
        if tools.is_none() {
            journal.write(Note::NoTools);
        }
        let store = Arc::new(Mutex::new(store));
        let moves = Arc::new(std::sync::atomic::AtomicU64::new(0));
        let tell: Tell = {
            let moves = Arc::clone(&moves);
            Arc::new(move |event| {
                if matches!(event, Event::Library | Event::Text { .. }) {
                    moves.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                }
                tell(event);
            })
        };
        let worker = worker::Worker::start(dir, &store, tools.clone(), &journal, &tell);
        let library = Self {
            dir: dir.to_owned(),
            store,
            tools,
            tell,
            import: Arc::default(),
            tray: subtitles::Tray::default(),
            pages: std::sync::LazyLock::new(Mutex::default),
            reel: film::Reel::default(),
            studio: Arc::default(),
            stage: Mutex::default(),
            samples: Mutex::default(),
            moves,
            recording: Mutex::default(),
            tried: Mutex::default(),
            worker,
            queue: None,
            journal,
            _lock: lock,
        };
        library.sweep(now())?;
        // The last time, the app did not close by itself, or something was still running.
        if let Err(problem) = library.close_all() {
            library.journal.write(Note::CommandFailed { command: "close".into(), code: problem.code() });
        }
        library.worker.wake();
        Ok(library)
    }

    pub fn has_tools(&self) -> bool {
        self.tools.is_some()
    }

    pub(crate) fn wake_preparation(&self) {
        self.worker.wake();
    }

    /// Simple reads and changes go straight to the store.
    pub fn store(&self) -> MutexGuard<'_, Store> {
        lock(&self.store)
    }

    /// Runs a change and tells the interface to read again.
    pub fn change<T>(&self, work: impl FnOnce(&mut Store, Moment) -> cuebrook_storage::Result<T>) -> Result<T> {
        let answer = work(&mut lock(&self.store), now())?;
        (self.tell)(Event::Library);
        Ok(answer)
    }

    fn sweep(&self, now: Moment) -> Result<()> {
        let expired = self.store().expired(now)?;
        for project in &expired {
            self.store().remove_project(*project)?;
            if self.store().vault(*project)?.is_some() {
                self.store().forget_vault(*project)?;
                self.drop_sealed(*project);
            }
        }
        if !expired.is_empty() {
            self.journal.write(Note::BinEmptied { projects: expired.len() });
        }
        // Folders that belong to nobody: what was removed above, or just before the app was closed by force.
        let known = self.store().media_ids()?;
        for (project, path) in children::<ProjectId>(&self.dir.join("projects")) {
            for (media, path) in children::<MediaId>(&path) {
                if !known.contains(&(project, media)) {
                    let _ = fs::remove_dir_all(path);
                }
            }
            if !known.iter().any(|(owner, _)| *owner == project) {
                // Only an empty folder goes: something else in it was not put there by the app.
                let _ = fs::remove_dir(path);
            }
        }
        Ok(())
    }
}

/// Insists for half a second: someone who closes the app and opens it again finds the first one still leaving.
fn take(lock: &File) -> Result<()> {
    for _ in 0..10 {
        match lock.try_lock() {
            Ok(()) => return Ok(()),
            Err(fs::TryLockError::WouldBlock) => std::thread::sleep(Duration::from_millis(50)),
            Err(fs::TryLockError::Error(error)) => return Err(error.into()),
        }
    }
    Err(Problem::AlreadyOpen)
}

/// The folders whose names are ids. Any other is not ours to touch.
fn children<T: std::str::FromStr>(dir: &Path) -> Vec<(T, PathBuf)> {
    let entries = fs::read_dir(dir).into_iter().flatten().flatten();
    entries
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .filter_map(|entry| Some((entry.file_name().to_str()?.parse().ok()?, entry.path())))
        .collect()
}

pub(crate) fn work_dir(dir: &Path, project: ProjectId, media: MediaId) -> PathBuf {
    dir.join("projects").join(project.to_string()).join(media.to_string())
}

/// A panic in one command does not take the library away from the others: the store undoes its own transactions.
pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

pub(crate) fn now() -> Moment {
    let since = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    Moment(i64::try_from(since.as_millis()).unwrap_or(i64::MAX))
}
