//! Projects with a password. While one is closed, nothing of it is in the database but its name.

use std::collections::BTreeMap;
use std::path::Path;

use cuebrook_core::{MediaId, Moment, ProjectId};
use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::Serialize;

use crate::library::parsed;
use crate::pack::{Pack, columns, insert, rows_of};
use crate::{Result, StorageError, Store};

/// A project with a password.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Vault {
    pub project: ProjectId,
    #[serde(skip)]
    pub public: String,
    pub name: String,
    pub media: u32,
    pub closed: Option<Moment>,
}

const OF_PROJECT: &str = "media IN (SELECT id FROM media WHERE project = ?1)";
const OF_LAYER: &str = "layer IN (SELECT id FROM layers WHERE media IN (SELECT id FROM media WHERE project = ?1))";
/// The glossaries that only this project uses. The ones of others too stay, because the others need them.
const OWN: &str = "SELECT glossary FROM glossary_projects GROUP BY glossary HAVING count(*) = 1 AND max(project) = ?1";

/// Everything of a project, in the order that it comes back. What is not here is made again: what a text means, to be searched.
fn tables() -> Vec<(&'static str, String)> {
    let mut out = vec![("projects", "id = ?1".to_owned()), ("project_tags", "project = ?1".into())];
    out.push(("media", "project = ?1".into()));
    out.extend(["audio_tracks", "speakers", "marks", "turns", "layers"].map(|table| (table, OF_PROJECT.to_owned())));
    out.push(("signatures", format!("speaker IN (SELECT id FROM speakers WHERE {OF_PROJECT})")));
    out.extend(["passages", "segments", "suggestions", "edits"].map(|table| (table, OF_LAYER.to_owned())));
    out.push(("studies", format!("part <> 'meanings' AND {OF_LAYER}")));
    out.push(("kept_names", "project = ?1".into()));
    out.push(("tasks", OF_PROJECT.into()));
    out.push(("glossaries", format!("id IN ({OWN})")));
    out.push(("terms", format!("glossary IN ({OWN})")));
    out.push(("glossary_projects", "project = ?1".into()));
    out
}

fn read(row: &Row<'_>) -> rusqlite::Result<Vault> {
    Ok(Vault {
        project: parsed(row, "project")?,
        public: row.get("public")?,
        name: row.get("name")?,
        media: row.get("media")?,
        closed: row.get::<_, Option<i64>>("closed")?.map(Moment),
    })
}

fn forget(connection: &mut Connection, project: ProjectId, now: Moment) -> Result<()> {
    let id = project.to_string();
    let transaction = connection.transaction()?;
    let changed = transaction.execute(
        "UPDATE vaults SET closed = ?2, name = (SELECT name FROM projects WHERE id = ?1),
           media = (SELECT count(*) FROM media WHERE project = ?1)
         WHERE project = ?1 AND closed IS NULL AND EXISTS (SELECT 1 FROM projects WHERE id = ?1)",
        params![id, now.0],
    )?;
    if changed != 1 {
        return Err(StorageError::NotFound);
    }
    transaction.execute(&format!("DELETE FROM glossaries WHERE id IN ({OWN})"), [&id])?;
    transaction.execute("DELETE FROM projects WHERE id = ?1", [&id])?;
    transaction.commit()?;
    Ok(())
}

impl Store {
    /// The projects with a password, by name.
    pub fn vaults(&self) -> Result<Vec<Vault>> {
        let mut statement = self.connection.prepare("SELECT * FROM vaults ORDER BY name, project")?;
        let rows = statement.query_map([], read)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn vault(&self, project: ProjectId) -> Result<Option<Vault>> {
        let sql = "SELECT * FROM vaults WHERE project = ?1";
        Ok(self.connection.query_row(sql, [project.to_string()], read).optional()?)
    }

    /// From now on this project closes with this key.
    pub fn protect(&mut self, project: ProjectId, public: &str) -> Result<()> {
        self.project(project)?;
        let sql = "INSERT INTO vaults (project, public) VALUES (?1, ?2)";
        self.connection.execute(sql, params![project.to_string(), public])?;
        Ok(())
    }

    /// It has no password any more, or it is not here any more.
    pub fn forget_vault(&mut self, project: ProjectId) -> Result<()> {
        self.connection.execute("DELETE FROM vaults WHERE project = ?1", [project.to_string()])?;
        Ok(())
    }

    /// Everything of a project, with the ids that it has.
    pub fn pack_whole(&self, project: ProjectId) -> Result<Pack> {
        self.project(project)?;
        let mut out = BTreeMap::new();
        for (table, find) in tables() {
            out.insert(table.to_owned(), rows_of(&self.connection, table, &find, project)?);
        }
        Ok(Pack { version: self.version()?, tables: out })
    }

    /// Erases a project that is already safe in a file, and leaves its name in the list.
    pub fn close_project(&mut self, project: ProjectId, now: Moment) -> Result<()> {
        forget(&mut self.connection, project, now)?;
        // The last pages that had the text are in the journal. It is emptied.
        self.connection.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))?;
        Ok(())
    }

    /// Puts a closed project back as it was.
    pub fn open_project(&mut self, project: ProjectId, pack: &Pack) -> Result<()> {
        let known = self.version()?;
        if pack.version > known {
            return Err(StorageError::Newer { found: pack.version, known });
        }
        let id = project.to_string();
        let its = |row: &&crate::pack::Row| row.get("id").and_then(|id| id.as_str()) == Some(&id);
        if pack.tables.get("projects").is_none_or(|rows| rows.len() != 1 || rows.iter().filter(its).count() != 1) {
            return Err(StorageError::Damaged);
        }
        let transaction = self.connection.transaction()?;
        let exists = |table: &str, id: Option<&str>| -> Result<bool> {
            let sql = format!("SELECT EXISTS (SELECT 1 FROM {table} WHERE id = ?1)");
            Ok(transaction.query_row(&sql, [id.unwrap_or_default()], |row| row.get(0))?)
        };
        for (table, _) in tables() {
            let there = columns(&transaction, table)?;
            for row in pack.tables.get(table).into_iter().flatten() {
                let mut row = row.clone();
                let text =
                    |row: &crate::pack::Row, name: &str| row.get(name).and_then(|id| id.as_str()).map(str::to_owned);
                match table {
                    // A folder or a tag can have left while it was closed.
                    "projects" if !exists("folders", text(&row, "folder").as_deref())? => {
                        row.insert("folder".into(), serde_json::Value::Null);
                    }
                    "project_tags" if !exists("tags", text(&row, "tag").as_deref())? => continue,
                    "glossary_projects" if !exists("glossaries", text(&row, "glossary").as_deref())? => continue,
                    // The number of a change can belong to another one now. Their order stays.
                    "edits" => drop(row.remove("id")),
                    "tasks" if text(&row, "state").as_deref() == Some("running") => {
                        row.insert("state".into(), "waiting".into());
                    }
                    _ => {}
                }
                insert(&transaction, table, &there, row, &str::to_owned)?;
            }
        }
        let opened =
            transaction.execute("UPDATE vaults SET closed = NULL WHERE project = ?1 AND closed IS NOT NULL", [&id])?;
        if opened != 1 {
            return Err(StorageError::NotFound);
        }
        transaction.commit()?;
        Ok(())
    }

    /// A copy of the whole library, where some projects are already closed.
    pub fn copy_without(&self, path: &Path, closed: &[ProjectId], now: Moment) -> Result<()> {
        self.copy_to(path)?;
        if closed.is_empty() {
            return Ok(());
        }
        let mut copy = Connection::open(path)?;
        copy.pragma_update(None, "foreign_keys", true)?;
        copy.pragma_update(None, "secure_delete", true)?;
        for project in closed {
            forget(&mut copy, *project, now)?;
        }
        // One file, that does not need another one beside it.
        copy.pragma_update(None, "journal_mode", "DELETE")?;
        copy.execute_batch("VACUUM")?;
        Ok(())
    }

    /// The app leaves, and only one part stays: the projects, or what they share, such as glossaries and styles.
    pub fn leave_only(&mut self, projects: bool) -> Result<()> {
        let transaction = self.connection.transaction()?;
        let tables: &[&str] = if projects {
            &["glossaries", "styles", "treatments", "searches"]
        } else {
            &["projects", "vaults", "folders", "tags", "usage", "searches"]
        };
        // A folder can be inside another one that leaves before it.
        transaction.pragma_update(None, "defer_foreign_keys", true)?;
        for table in tables {
            transaction.execute(&format!("DELETE FROM {table}"), [])?;
        }
        transaction.commit()?;
        self.connection.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))?;
        Ok(())
    }

    /// Something of this project is waiting or running.
    pub fn is_busy(&self, project: ProjectId) -> Result<bool> {
        let sql = "SELECT EXISTS (SELECT 1 FROM tasks WHERE state IN ('waiting', 'running') AND media IN (SELECT id FROM media WHERE project = ?1))";
        Ok(self.connection.query_row(sql, [project.to_string()], |row| row.get(0))?)
    }

    /// The files of a project, that are also the names of their folders.
    pub fn media_of(&self, project: ProjectId) -> Result<Vec<MediaId>> {
        let mut statement = self.connection.prepare("SELECT id FROM media WHERE project = ?1")?;
        let rows = statement.query_map([project.to_string()], |row| parsed(row, "id"))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Tables that are not of a project, or that are made again.
    const LEFT: [&str; 11] = [
        "folders",
        "tags",
        "usage",
        "styles",
        "treatments",
        "meanings",
        "searches",
        "vaults",
        "words",
        "sqlite_sequence",
        "sqlite_stat1",
    ];

    #[test]
    fn no_table_is_forgotten() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path()).unwrap();
        let mut statement = store.connection.prepare("SELECT name FROM sqlite_schema WHERE type = 'table'").unwrap();
        let names: Vec<String> = statement.query_map([], |row| row.get(0)).unwrap().map(|name| name.unwrap()).collect();
        let known: Vec<_> = tables().into_iter().map(|(table, _)| table).chain(LEFT).collect();
        for name in names.iter().filter(|name| !name.starts_with("words_")) {
            assert!(known.contains(&name.as_str()), "{name}: does a closed project take it?");
        }
    }
}
