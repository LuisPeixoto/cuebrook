//! Projects that open with a password (docs/adr/0016-encryption.md). While one is open it is as any other. When it closes, all that the app has of it goes to a
//! file that only the password opens, and leaves the database and the folders. The original media are never touched.

use std::fs::{self, File};
use std::io::{self, BufReader, BufWriter, Read as _, Write};
use std::path::{Path, PathBuf};

use cuebrook_core::{Moment, ProjectId};
use cuebrook_seal::{Lock, Opening, Private, Public, Reader, SealError, Writer};
use cuebrook_storage::{Pack, Vault};
use serde::Serialize;
use sha2::{Digest as _, Sha256};
use zip::{ZipArchive, ZipWriter};

use crate::share::{LARGEST_TEXT, PROJECT, broken, copy_work, full, packed};
use crate::{Library, Note, Problem, Result, work_dir};

/// A password with less than this is found by trying.
const SHORTEST: usize = 8;

/// The name of a file inside a backup, and where it is now.
type Packed = (String, PathBuf);

/// A project with a password, for the lists.
#[derive(Debug, Clone, Serialize)]
pub struct VaultView {
    #[serde(flatten)]
    pub vault: Vault,
    pub size: u64,
}

impl From<SealError> for Problem {
    fn from(error: SealError) -> Self {
        match error {
            SealError::Wrong => Self::WrongPassword,
            SealError::Damaged => Self::NotAProject,
            SealError::Io(error) => error.into(),
        }
    }
}

/// Adds up what passes, to compare with what the disk has.
struct Sum<W> {
    out: W,
    hash: Sha256,
}

impl<W: Write> Write for Sum<W> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let size = self.out.write(bytes)?;
        self.hash.update(&bytes[..size]);
        Ok(size)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.out.flush()
    }
}

/// Writes a small file and puts it in the place of the old one.
fn swap(path: &Path, write: impl FnOnce(&mut File) -> Result<()>) -> Result<()> {
    let fresh = path.with_extension("new");
    let written = (|| {
        let mut file = File::create(&fresh)?;
        write(&mut file)?;
        file.sync_all()?;
        Ok(fs::rename(&fresh, path)?)
    })();
    if written.is_err() {
        let _ = fs::remove_file(fresh);
    }
    written
}

fn write_key(path: &Path, key: &Private, password: &str) -> Result<()> {
    if password.chars().count() < SHORTEST {
        return Err(Problem::PasswordShort);
    }
    swap(path, |file| {
        let mut out = Writer::new(file, &Lock::Password(password))?;
        // As age writes a key, so its own program opens it too.
        writeln!(out, "# Cuebrook\n{}", key.to_text())?;
        out.finish()?;
        Ok(())
    })
}

fn read_key(path: &Path, password: &str) -> Result<Private> {
    let mut text = String::new();
    let file = File::open(path)?;
    Reader::new(BufReader::new(file), &Opening::Password(password))?.take(4_096).read_to_string(&mut text)?;
    let line = text.lines().find(|line| !line.starts_with('#')).ok_or(Problem::NotAProject)?;
    Ok(Private::from_text(line)?)
}

impl Library {
    fn sealed(&self, project: ProjectId, end: &str) -> PathBuf {
        self.dir.join("sealed").join(format!("{project}.{end}"))
    }

    pub fn vaults(&self) -> Result<Vec<VaultView>> {
        let all = self.store().vaults()?;
        let size = |vault: &Vault| fs::metadata(self.sealed(vault.project, "age")).map_or(0, |file| file.len());
        Ok(all.into_iter().map(|vault| VaultView { size: size(&vault), vault }).collect())
    }

    /// Gives a password to a project. It stays open.
    pub fn protect(&self, project: ProjectId, password: &str) -> Result<()> {
        if self.store().vault(project)?.is_some() {
            return Err(Problem::NotFound);
        }
        fs::create_dir_all(self.dir.join("sealed"))?;
        let key = Private::new()?;
        // The key first: a project that could close and never open again would be the worst that this can do.
        let path = self.sealed(project, "key");
        write_key(&path, &key, password)?;
        read_key(&path, password)?;
        self.change(|store, _| {
            store.protect(project, &key.public().map_err(|_| cuebrook_storage::StorageError::Damaged)?.to_text())
        })
    }

    /// The same key, that opens with another password. What is closed does not need to be written again.
    pub fn change_password(&self, project: ProjectId, old: &str, new: &str) -> Result<()> {
        let path = self.sealed(project, "key");
        let key = read_key(&path, old)?;
        write_key(&path, &key, new)
    }

    /// Takes the password away from an open project.
    pub fn unprotect(&self, project: ProjectId, password: &str) -> Result<()> {
        read_key(&self.sealed(project, "key"), password)?;
        if self.store().vault(project)?.is_none_or(|vault| vault.closed.is_some()) {
            return Err(Problem::NotFound);
        }
        self.change(|store, _| store.forget_vault(project))?;
        self.drop_sealed(project);
        Ok(())
    }

    pub(crate) fn drop_sealed(&self, project: ProjectId) {
        for end in ["age", "key"] {
            let _ = fs::remove_file(self.sealed(project, end));
        }
    }

    /// Erases a closed project for ever.
    pub fn remove_closed(&self, project: ProjectId) -> Result<()> {
        if self.store().vault(project)?.is_none_or(|vault| vault.closed.is_none()) {
            return Err(Problem::NotFound);
        }
        self.change(|store, _| store.forget_vault(project))?;
        self.drop_sealed(project);
        Ok(())
    }

    /// Writes all that the app has of a project in a file that only its key opens, and checks that the disk has it.
    fn seal(&self, vault: &Vault, path: &Path) -> Result<()> {
        let public = Public::from_text(&vault.public)?;
        let pack = self.store().pack_whole(vault.project)?;
        let media = self.store().media_of(vault.project)?;
        let mut sum = String::new();
        swap(path, |file| {
            let under = Sum { out: BufWriter::new(file), hash: Sha256::new() };
            let mut out = ZipWriter::new_stream(Writer::new(under, &Lock::Key(&public))?);
            out.start_file(PROJECT, packed()).map_err(full)?;
            serde_json::to_writer(&mut out, &pack).map_err(|_| Problem::Unexpected("vault: not written".into()))?;
            for id in media {
                copy_work(&mut out, &work_dir(&self.dir, vault.project, id), id)?;
            }
            let mut under = out.finish().map_err(full)?.into_inner().finish()?;
            under.flush()?;
            sum = hex(under.hash);
            Ok(())
        })?;
        if crate::fetch::checksum(path)? == sum {
            Ok(())
        } else {
            Err(Problem::Unexpected("vault: the disk has something else".into()))
        }
    }

    /// Closes a project. From here on, only the password brings it back.
    pub fn close_project(&self, project: ProjectId) -> Result<()> {
        let vault = self.store().vault(project)?.filter(|vault| vault.closed.is_none()).ok_or(Problem::NotFound)?;
        if self.is_recording() || self.store().is_busy(project)? {
            return Err(Problem::ProjectBusy);
        }
        self.close(&vault)
    }

    fn close(&self, vault: &Vault) -> Result<()> {
        let project = vault.project;
        self.seal(vault, &self.sealed(project, "age"))?;
        let media = self.store().media_of(project)?;
        self.change(|store, now| store.close_project(project, now))?;
        self.forget_files(project, &media);
        self.journal.write(Note::ProjectClosed);
        Ok(())
    }

    fn open_vaults(&self) -> Result<Vec<Vault>> {
        let mut all = self.store().vaults()?;
        all.retain(|vault| vault.closed.is_none());
        Ok(all)
    }

    /// Closes every project with a password that is not in use. Says how many are still open.
    pub fn close_protected(&self) -> Result<usize> {
        let mut open = 0;
        for vault in self.open_vaults()? {
            match self.close_project(vault.project) {
                Ok(()) => {}
                Err(Problem::ProjectBusy) => open += 1,
                // It was erased with its password still here.
                Err(Problem::NotFound) => self.store().forget_vault(vault.project)?,
                Err(problem) => return Err(problem),
            }
        }
        Ok(open)
    }

    /// The app is leaving, or it was closed by force before: nothing runs, so what was waiting goes inside and goes on when the project opens.
    pub(crate) fn close_all(&self) -> Result<()> {
        for vault in self.open_vaults()? {
            if self.store().project(vault.project).is_ok() {
                self.close(&vault)?;
            }
        }
        Ok(())
    }

    /// Brings a closed project back.
    pub fn open_project(&self, project: ProjectId, password: &str) -> Result<()> {
        if self.store().vault(project)?.is_none_or(|vault| vault.closed.is_none()) {
            return Err(Problem::NotFound);
        }
        let key = read_key(&self.sealed(project, "key"), password)?;
        let file = BufReader::new(File::open(self.sealed(project, "age"))?);
        let mut zip = ZipArchive::new(Reader::new(file, &Opening::Key(&key))?).map_err(broken)?;
        let pack: Pack =
            serde_json::from_reader(zip.by_name(PROJECT).map_err(broken)?.take(LARGEST_TEXT)).map_err(broken)?;
        let folder = self.dir.join("projects").join(project.to_string());
        let opened = (|| -> Result<()> {
            for at in 0..zip.len() {
                let mut one = zip.by_index(at).map_err(broken)?;
                let Ok(whole) = one.name().map(|name| name.into_owned()) else { continue };
                let parts: Vec<_> = whole.split('/').collect();
                let ["work", id, name] = parts[..] else { continue };
                let Ok(id) = id.parse() else { continue };
                if name.is_empty() || name == ".." || name.contains(['\\', ':']) {
                    continue;
                }
                let dir = work_dir(&self.dir, project, id);
                fs::create_dir_all(&dir)?;
                io::copy(&mut one, &mut File::create(dir.join(name))?)?;
            }
            self.change(|store, _| store.open_project(project, &pack))
        })();
        if opened.is_err() {
            let _ = fs::remove_dir_all(folder);
            return opened;
        }
        self.wake_preparation();
        self.wake_queue();
        self.journal.write(Note::ProjectOpened);
        Ok(())
    }

    /// What a backup takes of the projects with a password: the ones that are open are closed in the copy, and here they stay as they are.
    pub(crate) fn sealed_for_backup(&self, dir: &Path) -> Result<(Vec<ProjectId>, Vec<Packed>)> {
        let (mut open, mut files) = (Vec::new(), Vec::new());
        // Read before the loop, that asks for the library again.
        let all = self.store().vaults()?;
        for vault in all {
            let id = vault.project;
            let mut sealed = self.sealed(id, "age");
            if vault.closed.is_none() {
                if self.store().project(id).is_err() {
                    continue;
                }
                sealed = dir.join(format!("{id}.age"));
                self.seal(&vault, &sealed)?;
                open.push(id);
            }
            files.push((format!("sealed/{id}.age"), sealed));
            files.push((format!("sealed/{id}.key"), self.sealed(id, "key")));
        }
        Ok((open, files))
    }

    /// When a project was closed, for the page that asks for its password.
    pub fn closed(&self, project: ProjectId) -> Result<Option<Moment>> {
        Ok(self.store().vault(project)?.and_then(|vault| vault.closed))
    }

    /// Stops the work and closes what has a password. The next opening does it when this one could not.
    pub fn shut(mut self) {
        self.stop_queue();
        if let Err(problem) = self.close_all() {
            self.journal.write(Note::CommandFailed { command: "close".into(), code: problem.code() });
        }
    }
}

fn hex(hash: Sha256) -> String {
    hash.finalize().iter().map(|byte| format!("{byte:02x}")).collect()
}
