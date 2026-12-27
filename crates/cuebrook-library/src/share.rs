use std::fs::{self, File};
use std::io::{self, BufRead as _, BufReader, BufWriter, Read, Seek, Write};
use std::path::{Path, PathBuf};

use cuebrook_core::{MediaId, Moment, ProjectId};
use cuebrook_seal::{Lock, Opening, Reader, Writer};
use cuebrook_storage::{MediaEntry, Pack, Store};
use serde::{Deserialize, Serialize};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::export::{clean_name, date, save};
use crate::{Library, Note, Problem, Result, now, work_dir};

/// What goes in the file of a project.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Contents {
    /// Texts, times and glossaries. Who gets it points to its own copy of the media.
    Texts,
    /// With the light copy of the sound, so it can be heard without the original.
    Sound,
    /// With the original files.
    Everything,
}

/// How large the file of a project would be, before compression.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct Sizes {
    pub texts: u64,
    pub sound: u64,
    pub everything: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Arrived {
    pub project: ProjectId,
    pub name: String,
    pub media: usize,
    /// It was made by an older version, and is in the format of this one now.
    pub converted: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct BackupView {
    pub name: String,
    pub at: Moment,
    pub size: u64,
}

/// Where the backups go, and how many stay. The interface never sees the path as something it can change.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct BackupPlan {
    pub folder: Option<PathBuf>,
    pub daily: bool,
    pub keep: usize,
}

impl Default for BackupPlan {
    fn default() -> Self {
        Self { folder: None, daily: false, keep: 14 }
    }
}

pub(crate) const PROJECT: &str = "project.json";
const DATABASE: &str = "library.db";
/// The texts of a project of hundreds of hours. More than this is not a project.
pub(crate) const LARGEST_TEXT: u64 = 1 << 30;
const DAY: i64 = 86_400_000;

pub(crate) fn broken<E>(_: E) -> Problem {
    Problem::NotAProject
}

pub(crate) fn full(error: zip::result::ZipError) -> Problem {
    match error {
        zip::result::ZipError::Io(error) => error.into(),
        _ => Problem::Unexpected("share: not written".into()),
    }
}

/// Files that are already small are only stored: trying again takes minutes and gives nothing.
fn stored() -> SimpleFileOptions {
    SimpleFileOptions::default().compression_method(CompressionMethod::Stored).large_file(true)
}

pub(crate) fn packed() -> SimpleFileOptions {
    SimpleFileOptions::default().compression_method(CompressionMethod::Deflated).large_file(true)
}

impl Library {
    pub fn share_sizes(&self, project: ProjectId) -> Result<Sizes> {
        let pack = self.store().pack(project)?;
        let texts = serde_json::to_vec(&pack).map_err(broken)?.len() as u64;
        let view = self.project_view(project)?;
        Ok(Sizes { texts, sound: texts + view.working, everything: texts + view.working + view.originals })
    }

    /// Writes a project as one file. It only gets its name when it is whole. With a password, only who has it opens the file.
    pub fn share(&self, project: ProjectId, contents: Contents, path: &Path, password: Option<&str>) -> Result<()> {
        if password.is_some_and(|password| password.chars().count() < 8) {
            return Err(Problem::PasswordShort);
        }
        let (mut pack, media) = {
            let store = self.store();
            (store.pack(project)?, store.media(project)?)
        };
        // Where the files are says who the person is and how the computer is arranged. Only their names go.
        for row in pack.tables.get_mut("media").into_iter().flatten() {
            if let Some(path) = row.get_mut("path") {
                let name =
                    path.as_str().and_then(|path| path.rsplit(['/', '\\']).next()).unwrap_or_default().to_owned();
                *path = name.into();
            }
        }
        let fresh = path.with_extension("new");
        let written = (|| -> Result<()> {
            let file = BufWriter::new(File::create(&fresh)?);
            let file = match password {
                Some(password) => {
                    let mut out = ZipWriter::new_stream(Writer::new(file, &Lock::Password(password))?);
                    self.fill(&mut out, &pack, &media, contents)?;
                    out.finish().map_err(full)?.into_inner().finish()?
                }
                None => {
                    let mut out = ZipWriter::new(file);
                    self.fill(&mut out, &pack, &media, contents)?;
                    out.finish().map_err(full)?
                }
            };
            file.into_inner().map_err(|error| Problem::from(error.into_error()))?.sync_all()?;
            Ok(fs::rename(&fresh, path)?)
        })();
        if written.is_err() {
            let _ = fs::remove_file(&fresh);
        }
        written
    }

    fn fill<W: Write + Seek>(
        &self,
        out: &mut ZipWriter<W>,
        pack: &Pack,
        media: &[MediaEntry],
        contents: Contents,
    ) -> Result<()> {
        out.start_file(PROJECT, packed()).map_err(full)?;
        serde_json::to_writer(&mut *out, pack).map_err(|_| Problem::Unexpected("share: not written".into()))?;
        for entry in media {
            let id = entry.media.id;
            if contents != Contents::Texts {
                copy_work(out, &work_dir(&self.dir, entry.media.project, id), id)?;
            }
            if contents == Contents::Everything {
                let source = Path::new(&entry.media.path);
                let name = source.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
                out.start_file(format!("originals/{id}/{name}"), stored()).map_err(full)?;
                io::copy(&mut File::open(source)?, out)?;
            }
        }
        Ok(())
    }

    /// Brings in the file of a project, as a new one. The file is not changed. The original media, when they came inside, go to a folder
    /// that the user chose.
    pub fn bring(&self, path: &Path, originals: Option<&Path>, password: Option<&str>) -> Result<Arrived> {
        let mut file = open(path, password)?;
        let pack: Pack = {
            let inside = file.by_name(PROJECT).map_err(broken)?;
            serde_json::from_reader(inside.take(LARGEST_TEXT)).map_err(broken)?
        };
        let known = self.store().version()?;
        let (project, names) = self.change(|store, now| store.unpack(&pack, now))?;
        let copied = (|| -> Result<()> {
            for at in 0..file.len() {
                let mut one = file.by_index(at).map_err(broken)?;
                let Ok(whole) = one.name().map(|name| name.into_owned()) else { continue };
                // The names are only read as what this app writes: a place, an id that is in the project, and a name with no folder.
                let parts: Vec<_> = whole.split('/').collect();
                let [place, id, name] = parts[..] else { continue };
                let Some(media) = names.get(id).and_then(|id| id.parse::<MediaId>().ok()) else { continue };
                if name.is_empty() || name == ".." || name.contains(['\\', ':']) {
                    continue;
                }
                match (place, originals) {
                    ("work", _) => {
                        let dir = work_dir(&self.dir, project, media);
                        fs::create_dir_all(&dir)?;
                        io::copy(&mut one, &mut File::create(dir.join(name))?)?;
                    }
                    ("originals", Some(folder)) => {
                        let target = free_name(&folder.join(clean_name(name)));
                        io::copy(&mut one, &mut File::create_new(&target)?)?;
                        // Nobody else has it, so it is the same by construction. The check is the one of a file that moved.
                        self.relink(media, &target)?;
                    }
                    _ => {}
                }
            }
            Ok(())
        })();
        if let Err(problem) = copied {
            // Half of a project is worse than none.
            let _ = self.remove_project(project);
            return Err(problem);
        }
        // What came without its sound is prepared here, when the original is found.
        // The library is let go before the loop, that asks for it again.
        let entries = self.store().media(project)?;
        for entry in entries {
            if entry.media.chosen.is_some() && !cuebrook_media::prepared(&work_dir(&self.dir, project, entry.media.id))
            {
                self.store().prepare_again(entry.media.id)?;
            }
        }
        self.wake_preparation();
        let view = self.store().project(project)?;
        Ok(Arrived {
            project,
            name: view.name.into(),
            media: pack.tables.get("media").map_or(0, Vec::len),
            converted: pack.version < known,
        })
    }

    /// Whether the file of a project has the media inside.
    pub fn has_originals(path: &Path, password: Option<&str>) -> Result<bool> {
        let file = open(path, password)?;
        Ok(file.file_names().any(|name| name.is_ok_and(|name| name.starts_with("originals/"))))
    }

    pub fn backup_plan(&self) -> BackupPlan {
        let text = fs::read_to_string(self.dir.join("backup.json")).unwrap_or_default();
        serde_json::from_str(&text).unwrap_or_default()
    }

    pub fn set_backup_plan(&self, plan: &BackupPlan) -> Result<()> {
        let plan = BackupPlan { keep: plan.keep.clamp(1, 365), ..plan.clone() };
        let text = serde_json::to_vec_pretty(&plan).map_err(|_| Problem::Unexpected("backup: not written".into()))?;
        save(&self.dir.join("backup.json"), &text)
    }

    /// The backups in the chosen folder, the newest first.
    pub fn backups(&self) -> Vec<BackupView> {
        let Some(folder) = self.backup_plan().folder else { return Vec::new() };
        let mut found: Vec<_> = fs::read_dir(folder)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|entry| {
                let name = entry.file_name().into_string().ok()?;
                let details = entry.metadata().ok()?;
                let since = details.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?;
                let ours = name.starts_with("Cuebrook ") && name.ends_with(".cuebackup");
                ours.then(|| BackupView {
                    name,
                    at: Moment(i64::try_from(since.as_millis()).unwrap_or(0)),
                    size: details.len(),
                })
            })
            .collect();
        found.sort_by_key(|one| std::cmp::Reverse((one.at, one.name.clone())));
        found
    }

    /// Copies every project, text and glossary to the chosen folder. The media stay where they are, and the light copies are made again
    /// from them.
    pub fn back_up(&self) -> Result<String> {
        let plan = self.backup_plan();
        let folder = plan.folder.ok_or(Problem::NotFound)?;
        fs::create_dir_all(&folder)?;
        let copy = self.dir.join("temporary").join("backup.db");
        fs::create_dir_all(copy.parent().ok_or(Problem::NoPermission)?)?;
        let _ = fs::remove_file(&copy);
        let around = tempfile_dir(&self.dir)?;
        // The projects with a password go closed, also the ones that are open here.
        let (open, sealed) = self.sealed_for_backup(&around)?;
        self.store().copy_without(&copy, &open, now())?;
        let seconds = now().0.rem_euclid(DAY) / 1_000;
        let stamp = format!("{} {:02}.{:02}.{:02}", date(now()), seconds / 3_600, seconds / 60 % 60, seconds % 60);
        let path = free_name(&folder.join(format!("Cuebrook {stamp}.cuebackup")));
        let fresh = path.with_extension("new");
        let written = (|| -> Result<()> {
            let mut out = ZipWriter::new(BufWriter::new(File::create(&fresh)?));
            out.start_file(DATABASE, packed()).map_err(full)?;
            io::copy(&mut File::open(&copy)?, &mut out)?;
            for (name, path) in &sealed {
                out.start_file(name.as_str(), stored()).map_err(full)?;
                io::copy(&mut File::open(path)?, &mut out)?;
            }
            out.finish().map_err(full)?.flush()?;
            Ok(fs::rename(&fresh, &path)?)
        })();
        let _ = fs::remove_file(&copy);
        let _ = fs::remove_dir_all(&around);
        if let Err(problem) = written {
            let _ = fs::remove_file(&fresh);
            return Err(problem);
        }
        for old in self.backups().into_iter().skip(plan.keep) {
            let _ = fs::remove_file(folder.join(old.name));
        }
        self.journal.write(Note::BackedUp);
        Ok(path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default())
    }

    /// Makes the backup of the day, when it is asked for and there is none yet.
    pub fn back_up_today(&self) -> Result<bool> {
        if !self.backup_plan().daily || self.backups().first().is_some_and(|last| now().0 - last.at.0 < DAY) {
            return Ok(false);
        }
        self.back_up().map(|_| true)
    }

    /// Takes the database out of a backup and says where it is. Who opens the library puts it in the place of the one that is there.
    pub fn unpack_backup(&self, name: &str) -> Result<PathBuf> {
        // It is one of the list, so it is never another file.
        let folder = self.backup_plan().folder.ok_or(Problem::NotFound)?;
        let one = self.backups().into_iter().find(|one| one.name == name).ok_or(Problem::NotFound)?;
        let mut file = ZipArchive::new(BufReader::new(File::open(folder.join(one.name))?)).map_err(broken)?;
        let place = self.dir.join("temporary").join("restore.db");
        fs::create_dir_all(place.parent().ok_or(Problem::NoPermission)?)?;
        io::copy(&mut file.by_name(DATABASE).map_err(broken)?, &mut File::create(&place)?)?;
        let folder = place.with_file_name(SEALED);
        let _ = fs::remove_dir_all(&folder);
        for at in 0..file.len() {
            let mut one = file.by_index(at).map_err(broken)?;
            let Ok(whole) = one.name().map(|name| name.into_owned()) else { continue };
            let Some((id, end)) = whole.strip_prefix("sealed/").and_then(|name| name.split_once('.')) else { continue };
            // The name is made again from what it says, so it is never another place.
            if let (Ok(id), "age" | "key") = (id.parse::<ProjectId>(), end) {
                fs::create_dir_all(&folder)?;
                io::copy(&mut one, &mut File::create(folder.join(format!("{id}.{end}")))?)?;
            }
        }
        Ok(place)
    }

    /// Puts a library in the place of another. The one that was there stays beside it.
    pub fn restore(dir: &Path, database: &Path) -> Result<()> {
        drop(Store::restore(dir, database)?);
        let (arrived, here) = (database.with_file_name(SEALED), dir.join(SEALED));
        if here.is_dir() {
            fs::rename(&here, free_name(&dir.join("sealed-before")))?;
        }
        if arrived.is_dir() {
            fs::rename(arrived, here)?;
        }
        let _ = fs::remove_file(database);
        Ok(())
    }
}

/// The closed projects.
const SEALED: &str = "sealed";

trait Whole: Read + Seek {}
impl<T: Read + Seek> Whole for T {}

/// The file of a project, with or without a password.
fn open(path: &Path, password: Option<&str>) -> Result<ZipArchive<Box<dyn Whole>>> {
    let mut file = BufReader::new(File::open(path)?);
    let closed = cuebrook_seal::is_sealed(file.fill_buf()?);
    let inside: Box<dyn Whole> = match (closed, password) {
        (true, Some(password)) => Box::new(Reader::new(file, &Opening::Password(password))?),
        (true, None) => return Err(Problem::PasswordNeeded),
        (false, _) => Box::new(file),
    };
    ZipArchive::new(inside).map_err(broken)
}

/// The files that the app made for a media.
pub(crate) fn copy_work<W: Write + Seek>(out: &mut ZipWriter<W>, dir: &Path, id: MediaId) -> Result<()> {
    for file in fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = file.file_name().to_string_lossy().into_owned();
        out.start_file(format!("work/{id}/{name}"), stored()).map_err(full)?;
        io::copy(&mut File::open(file.path())?, out)?;
    }
    Ok(())
}

/// A folder for what only lasts as long as a backup.
fn tempfile_dir(dir: &Path) -> Result<PathBuf> {
    let folder = dir.join("temporary").join("backup-sealed");
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder)?;
    Ok(folder)
}

/// The same name, with a number when it is taken. Nothing is ever written over.
pub fn free_name(path: &Path) -> PathBuf {
    if !path.exists() {
        return path.to_owned();
    }
    let stem = path.file_stem().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    let end = path.extension().map(|end| format!(".{}", end.to_string_lossy())).unwrap_or_default();
    (2..)
        .map(|turn| path.with_file_name(format!("{stem} {turn}{end}")))
        .find(|path| !path.exists())
        .expect("the numbers do not end")
}
