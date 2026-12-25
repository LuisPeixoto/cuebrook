use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::project::size_of;
use crate::{Library, Line, Note, Result};

/// What the pages of diagnostics and of storage show.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Health {
    pub version: &'static str,
    pub system: &'static str,
    pub processor: &'static str,
    pub library_version: u32,
    pub has_tools: bool,
    pub projects: usize,
    pub media: usize,
    /// Bytes of the database, of the working files, of the copies made before migrations and of the log.
    pub database: u64,
    pub working: u64,
    pub models: u64,
    /// Sound of the tasks that run. Each one removes its own, and what a crash leaves goes away at the next opening.
    pub temporary: u64,
    pub backups: u64,
    pub logs: u64,
    pub home: PathBuf,
    /// The folders of the files in use. The app only reads them.
    pub folders: Vec<String>,
}

impl Library {
    pub fn health(&self) -> Result<Health> {
        let (library_version, projects, paths) = {
            let store = self.store();
            (store.version()?, store.projects()?.len(), store.media_paths()?)
        };
        let folders: BTreeSet<_> =
            paths.iter().filter_map(|path| Some(Path::new(path).parent()?.to_string_lossy().into_owned())).collect();
        let size = |name: &str| fs::metadata(self.dir.join(name)).map_or(0, |details| details.len());
        Ok(Health {
            version: env!("CARGO_PKG_VERSION"),
            system: std::env::consts::OS,
            processor: std::env::consts::ARCH,
            library_version,
            has_tools: self.has_tools(),
            projects,
            media: paths.len(),
            database: size("library.db") + size("library.db-wal") + size("library.db-shm"),
            working: size_of(&self.dir.join("projects")),
            models: size_of(&self.dir.join("models")),
            temporary: size_of(&self.dir.join("temporary")),
            backups: size_of(&self.dir.join("backups")),
            logs: size_of(self.journal.dir()),
            home: self.dir.clone(),
            folders: folders.into_iter().collect(),
        })
    }

    pub fn log(&self, most: usize) -> Vec<Line> {
        self.journal.read(most)
    }

    /// Looks for damage in the whole database. Says how many faults there are.
    pub fn check(&self) -> Result<usize> {
        let faults = self.store().check()?.len();
        self.journal.write(Note::CheckedLibrary { faults });
        Ok(faults)
    }

    /// The text for who helps. It has no folder, no path and no name: the user reads it before saving.
    pub fn report(&self) -> Result<String> {
        let health = self.health()?;
        let mut text = format!(
            "Cuebrook {}\n{} {}\nLibrary: version {}, {} projects, {} media\nFFmpeg: {}\nBytes: database {}, working files {}, backups {}, log {}\n\n",
            health.version,
            health.system,
            health.processor,
            health.library_version,
            health.projects,
            health.media,
            if health.has_tools { "present" } else { "missing" },
            health.database,
            health.working,
            health.backups,
            health.logs,
        );
        for line in self.log(500) {
            text.push_str(&serde_json::to_string(&line).unwrap_or_default());
            text.push('\n');
        }
        Ok(text)
    }
}
