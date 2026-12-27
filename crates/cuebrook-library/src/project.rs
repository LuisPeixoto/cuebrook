use std::fs;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::time::UNIX_EPOCH;

use cuebrook_core::{MediaId, Millis, Moment, Name, Project, ProjectId, TrackId};
use cuebrook_media::{Peaks, prepared, signature};
use cuebrook_storage::{MediaEntry, StoredTrack};
use serde::Serialize;

use crate::{Library, Problem, Result, children, work_dir};

/// How the file of the user is now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Source {
    Here,
    Missing,
    /// It is in its place with another size: someone edited it or put another there.
    Changed,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaView {
    #[serde(flatten)]
    pub media: cuebrook_core::Media,
    pub tracks: Vec<StoredTrack>,
    pub source: Source,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectView {
    pub project: Project,
    pub media: Vec<MediaView>,
    /// What the original files take, and what the working files take.
    pub originals: u64,
    pub working: u64,
}

fn state(entry: &MediaEntry) -> Source {
    match fs::metadata(&entry.media.path) {
        Ok(details) if details.is_file() && details.len() == entry.media.size => Source::Here,
        Ok(details) if details.is_file() => Source::Changed,
        _ => Source::Missing,
    }
}

pub(crate) fn size_of(dir: &Path) -> u64 {
    let entries = fs::read_dir(dir).into_iter().flatten().flatten();
    entries
        .map(|entry| match entry.metadata() {
            Ok(details) if details.is_dir() => size_of(&entry.path()),
            Ok(details) => details.len(),
            Err(_) => 0,
        })
        .sum()
}

impl Library {
    /// A file alone, with its tracks and whether it is still in its place.
    pub fn media_view(&self, id: MediaId) -> Result<MediaView> {
        let entry = self.store().one_media(id)?;
        Ok(MediaView { source: state(&entry), media: entry.media, tracks: entry.tracks })
    }

    pub fn project_view(&self, id: ProjectId) -> Result<ProjectView> {
        let (project, entries) = {
            let store = self.store();
            (store.project(id)?, store.media(id)?)
        };
        // The disk is asked with the library free: a network drive that sleeps takes seconds to answer.
        let media: Vec<_> = entries
            .into_iter()
            .map(|entry| MediaView { source: state(&entry), media: entry.media, tracks: entry.tracks })
            .collect();
        Ok(ProjectView {
            project,
            originals: media.iter().map(|view| view.media.size).sum(),
            working: size_of(&self.dir.join("projects").join(id.to_string())),
            media,
        })
    }

    /// Removes a project of the bin for good, with its working files. The originals are never touched.
    pub fn remove_project(&self, id: ProjectId) -> Result<()> {
        // First the library, then the files. Files that cannot go now have no owner, and are swept at the next opening.
        self.change(|store, _| store.remove_project(id))?;
        let media: Vec<_> = children::<MediaId>(&self.dir.join("projects").join(id.to_string()))
            .into_iter()
            .map(|(id, _)| id)
            .collect();
        self.forget_files(id, &media);
        if self.store().vault(id)?.is_some() {
            self.store().forget_vault(id)?;
            self.drop_sealed(id);
        }
        Ok(())
    }

    /// The files that the app made for a project, and what was being done with them.
    pub(crate) fn forget_files(&self, id: ProjectId, media: &[MediaId]) {
        let dir = self.dir.join("projects").join(id.to_string());
        for one in media {
            self.drop_tasks_of(*one);
            self.worker.drop_media(*one);
            let _ = fs::remove_dir_all(dir.join(one.to_string()));
        }
        let _ = fs::remove_dir(dir);
    }

    pub fn remove_media(&self, id: MediaId) -> Result<()> {
        let project = self.store().one_media(id)?.media.project;
        self.change(|store, now| store.remove_media(id, now))?;
        self.drop_tasks_of(id);
        self.worker.drop_media(id);
        let _ = fs::remove_dir_all(work_dir(&self.dir, project, id));
        Ok(())
    }

    pub fn duplicate_project(&self, id: ProjectId, name: &Name) -> Result<ProjectId> {
        let copy = self.change(|store, now| store.duplicate_project(id, name, now))?;
        self.worker.wake();
        Ok(copy)
    }

    pub fn choose_track(&self, id: MediaId, track: TrackId) -> Result<()> {
        self.change(|store, now| store.choose_track(id, track, now))?;
        self.worker.drop_media(id);
        self.worker.wake();
        Ok(())
    }

    pub fn prepare_again(&self, id: MediaId) -> Result<()> {
        self.change(|store, _| store.prepare_again(id))?;
        self.worker.wake();
        Ok(())
    }

    /// Points a media to where its file is now. A file with other content is refused: the times of the text would not fit it.
    pub fn relink(&self, id: MediaId, path: &Path) -> Result<()> {
        let entry = self.store().one_media(id)?;
        let path = std::path::absolute(path)?;
        let mut file = fs::File::open(&path)?;
        let details = file.metadata()?;
        if details.len() != entry.media.size || signature(&mut file, details.len())? != entry.media.signature {
            return Err(Problem::DifferentFile);
        }
        let text = path.to_str().ok_or_else(|| Problem::Unexpected("file: name is not Unicode".into()))?;
        let since = details.modified()?.duration_since(UNIX_EPOCH).unwrap_or_default();
        let modified = Moment(i64::try_from(since.as_millis()).unwrap_or(i64::MAX));
        self.change(|store, _| store.relink(id, text, modified))?;
        self.worker.wake();
        Ok(())
    }

    /// The small picture of a video.
    pub fn picture(&self, id: MediaId) -> Result<Option<Vec<u8>>> {
        let project = self.store().one_media(id)?.media.project;
        Ok(cuebrook_media::picture(&work_dir(&self.dir, project, id)).ok())
    }

    /// The picture of the first video that has one, to show the project by it.
    pub fn cover(&self, id: ProjectId) -> Result<Option<Vec<u8>>> {
        let entries = self.store().media(id)?;
        let dirs = entries.iter().map(|entry| work_dir(&self.dir, id, entry.media.id));
        Ok(dirs.into_iter().find_map(|dir| cuebrook_media::picture(&dir).ok()))
    }

    /// The waveform between two moments. Working files that were lost are made again, and until then there is no waveform.
    pub fn waveform(&self, id: MediaId, from: Millis, to: Millis, width: usize) -> Result<Option<Vec<[i8; 2]>>> {
        let entry = self.store().one_media(id)?;
        let dir = work_dir(&self.dir, entry.media.project, id);
        if entry.media.chosen.is_none() || entry.media.preparation != cuebrook_core::Preparation::Done {
            return Ok(None);
        }
        if !prepared(&dir) {
            self.prepare_again(id)?;
            return Ok(None);
        }
        let columns = Peaks::read(&dir)?.columns(from, to, width.min(8_192));
        Ok(Some(columns.into_iter().map(|peak| [peak.low, peak.high]).collect()))
    }

    /// The waveform of the treated copy, in its own time.
    pub fn treated_waveform(&self, id: MediaId, from: Millis, to: Millis, width: usize) -> Result<Vec<[i8; 2]>> {
        let columns = Peaks::read(&self.treated_dir(id)?)?.columns(from, to, width.min(8_192));
        Ok(columns.into_iter().map(|peak| [peak.low, peak.high]).collect())
    }

    /// Examines a file again, for the screen that explains what is wrong with it.
    pub fn check_media(&self, id: MediaId) -> Result<cuebrook_core::Check> {
        let entry = self.store().one_media(id)?;
        let tools = self.tools.as_ref().ok_or(Problem::ToolsMissing)?;
        let never = AtomicBool::new(false);
        Ok(tools.examine(Path::new(&entry.media.path), entry.media.format, &never)?.check)
    }
}
