use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use cuebrook_core::{MediaId, Preparation};
use cuebrook_media::Tools;
use cuebrook_storage::Store;

use crate::{Event, Journal, Note, Result, Tell, lock, work_dir};

/// Prepares one media at a time, in the order they entered. What to do is always read from the library, never kept here, so
/// closing the app in the middle loses nothing.
pub(crate) struct Worker {
    wake: Option<Sender<()>>,
    current: Arc<Mutex<Option<MediaId>>>,
    cancel: Arc<AtomicBool>,
    closing: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

struct Job {
    dir: PathBuf,
    store: Arc<Mutex<Store>>,
    tools: Tools,
    journal: Arc<Journal>,
    tell: Tell,
    current: Arc<Mutex<Option<MediaId>>>,
    cancel: Arc<AtomicBool>,
    closing: Arc<AtomicBool>,
}

impl Worker {
    pub(crate) fn start(
        dir: &Path,
        store: &Arc<Mutex<Store>>,
        tools: Option<Tools>,
        journal: &Arc<Journal>,
        tell: &Tell,
    ) -> Self {
        let (current, cancel, closing) = (Arc::default(), Arc::default(), Arc::default());
        let mut worker = Self {
            wake: None,
            current: Arc::clone(&current),
            cancel: Arc::clone(&cancel),
            closing: Arc::clone(&closing),
            thread: None,
        };
        // Without FFmpeg nothing is prepared, and everything keeps waiting for a whole installation.
        let Some(tools) = tools else { return worker };
        let job = Job {
            dir: dir.to_owned(),
            store: Arc::clone(store),
            tools,
            journal: Arc::clone(journal),
            tell: Arc::clone(tell),
            current,
            cancel,
            closing,
        };
        let (wake, asleep) = channel();
        worker.wake = Some(wake);
        worker.thread = Some(thread::spawn(move || {
            // It also looks by itself, so a library that could not be written for a moment does not leave files waiting for ever.
            while !matches!(asleep.recv_timeout(Duration::from_secs(2)), Err(RecvTimeoutError::Disconnected)) {
                while job.next() {}
            }
        }));
        worker
    }

    pub(crate) fn wake(&self) {
        if let Some(wake) = &self.wake {
            let _ = wake.send(());
        }
    }

    /// Stops the preparation of this media, when it is the one being prepared, and waits a moment for its files to be closed.
    /// It is called after the library changed, so the media is not picked again as it was.
    pub(crate) fn drop_media(&self, media: MediaId) {
        for _ in 0..300 {
            {
                let current = lock(&self.current);
                if *current != Some(media) {
                    return;
                }
                self.cancel.store(true, Ordering::Relaxed);
            }
            thread::sleep(Duration::from_millis(10));
        }
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.closing.store(true, Ordering::Relaxed);
        self.cancel.store(true, Ordering::Relaxed);
        self.wake = None;
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl Job {
    /// Prepares the first that waits. Says whether there was one.
    fn next(&self) -> bool {
        if self.closing.load(Ordering::Relaxed) {
            return false;
        }
        let waiting = lock(&self.store).waiting();
        let Some(media) = waiting.ok().and_then(|list| list.first().copied()) else { return false };
        {
            // Together, so an order to stop this media is never erased by the start of it.
            let mut current = lock(&self.current);
            self.cancel.store(self.closing.load(Ordering::Relaxed), Ordering::Relaxed);
            *current = Some(media);
        }
        let Ok(track) = lock(&self.store).one_media(media).map(|entry| entry.media.chosen) else {
            *lock(&self.current) = None;
            return true;
        };
        let answer = self.prepare(media);
        *lock(&self.current) = None;
        if self.closing.load(Ordering::Relaxed) {
            return false;
        }
        // Cancelled by who removed it or changed its track: the library already says what comes next.
        if !self.cancel.load(Ordering::Relaxed) {
            if let Err(problem) = &answer {
                self.journal.write(Note::NotPrepared { code: problem.code() });
            }
            let state = if answer.is_ok() { Preparation::Done } else { Preparation::Failed };
            // When not even this can be written, the disk is full or gone. Stopping is better than trying for ever.
            if lock(&self.store).finish_preparation(media, track, state).is_err() {
                return false;
            }
        }
        (self.tell)(Event::Library);
        true
    }

    fn prepare(&self, id: MediaId) -> Result<()> {
        let entry = lock(&self.store).one_media(id)?;
        let dir = work_dir(&self.dir, entry.media.project, id);
        let source = Path::new(&entry.media.path);
        if let Some(video) = &entry.media.probe.video {
            // A list without one picture is still a list, so a video that gives none is not a failure.
            let _ = self.tools.take_picture(source, video.stream, entry.media.probe.duration, &dir, &self.cancel);
        }
        let chosen = entry.tracks.iter().find(|track| Some(track.id) == entry.media.chosen);
        // A video without sound has nothing to prepare in this phase.
        let Some(chosen) = chosen else { return Ok(()) };
        let start = Instant::now();
        let mut said = start;
        let done = self.tools.prepare(source, chosen.track.stream, &dir, &self.cancel, |done| {
            // Four times in a second is enough for a bar to walk.
            if said.elapsed() >= Duration::from_millis(250) {
                said = Instant::now();
                (self.tell)(Event::Preparing { media: id, done });
            }
        })?;
        self.journal.write(Note::Prepared { seconds: done.duration.0 / 1000, took: start.elapsed().as_secs() });
        Ok(())
    }
}
