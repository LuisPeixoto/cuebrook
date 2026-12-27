//! The local database (docs/adr/0005-storage.md). One file for the whole library, one writer, no text for people.

mod context;
mod error;
mod library;
mod media;
mod pack;
mod schema;
mod tasks;
mod text;
mod vaults;
mod voices;

use std::path::{Path, PathBuf};
use std::time::Duration;

use rusqlite::Connection;

pub use context::{Meaning, Near, Study};
pub use error::{Result, StorageError};
pub use library::{NewProject, ProjectEdit, ProjectSummary};
pub use media::{MediaEntry, NewMedia, StoredTrack};
pub use pack::Pack;
pub use tasks::{NewTask, Task, TaskKind};
pub use text::{Edit, Found, NewLayer};
pub use vaults::Vault;
pub use voices::Known;

pub struct Store {
    connection: Connection,
    path: PathBuf,
    found: u32,
}

impl Store {
    pub const FILE: &str = "library.db";

    /// Opens the library inside `dir`, creating it or bringing it to the current version.
    pub fn open(dir: &Path) -> Result<Self> {
        std::fs::create_dir_all(dir)?;
        let path = dir.join(Self::FILE);
        let mut connection = Connection::open(&path)?;
        connection.busy_timeout(Duration::from_secs(5))?;
        connection.pragma_update(None, "foreign_keys", true)?;
        let found = schema::bring_up_to_date(&mut connection, &path)?;
        // Only after the version is known to be ours: these two write to the file.
        connection.pragma_update(None, "journal_mode", "WAL")?;
        connection.pragma_update(None, "synchronous", "FULL")?;
        // What is erased is written over with zeros. It costs little, and a closed project counts on it.
        connection.pragma_update(None, "secure_delete", true)?;
        Ok(Self { connection, path, found })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The version the file had before it was opened, or zero when it was created now.
    pub fn found_version(&self) -> u32 {
        self.found
    }

    pub fn version(&self) -> Result<u32> {
        schema::version(&self.connection)
    }

    /// Reads the whole file looking for damage. Slow on a large library, so it runs only when asked.
    pub fn check(&self) -> Result<Vec<String>> {
        let mut statement = self.connection.prepare("PRAGMA integrity_check")?;
        let lines = statement.query_map([], |row| row.get(0))?.collect::<rusqlite::Result<Vec<String>>>()?;
        Ok(lines.into_iter().filter(|line| line != "ok").collect())
    }

    /// Keeps a copy of a library that is closed, as before each migration. There can be no library yet.
    pub fn keep_copy(dir: &Path) -> Result<()> {
        let path = dir.join(Self::FILE);
        if !path.is_file() {
            return Ok(());
        }
        let connection = Connection::open(&path)?;
        schema::back_up(&connection, &path, schema::version(&connection)?)
    }

    /// The copies made before each migration, newest first.
    pub fn backups(dir: &Path) -> Result<Vec<PathBuf>> {
        schema::backups(&dir.join(Self::FILE))
    }

    /// Puts a backup in the place of the library. The file that was there is kept beside it, with another name.
    pub fn restore(dir: &Path, backup: &Path) -> Result<Self> {
        schema::restore(&dir.join(Self::FILE), backup)?;
        Self::open(dir)
    }
}
