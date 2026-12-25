use std::str::FromStr;

use cuebrook_core::{
    Folder, FolderId, Millis, Moment, Name, Project, ProjectId, Shelf, Tag, TagColor, TagId, check_move,
};
use rusqlite::types::Type;
use rusqlite::{Connection, OptionalExtension, Row, params};

use crate::{Result, StorageError, Store};

#[derive(Debug, Clone, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewProject {
    pub name: Name,
    pub folder: Option<FolderId>,
}

/// What the project settings can change. `tags` is the whole new list.
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectEdit {
    pub name: Name,
    pub folder: Option<FolderId>,
    pub description: String,
    pub language: Option<String>,
    pub tags: Vec<TagId>,
}

/// A line of the list of projects.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectSummary {
    #[serde(flatten)]
    pub project: Project,
    pub media: u32,
    pub duration: Millis,
}

/// Reads a value written as text: an id, a name, a word of an enum.
pub(crate) fn parsed<T: FromStr>(row: &Row<'_>, column: &str) -> rusqlite::Result<T>
where
    T::Err: std::error::Error + Send + Sync + 'static,
{
    let text: String = row.get(column)?;
    text.parse().map_err(|error| rusqlite::Error::FromSqlConversionFailure(0, Type::Text, Box::new(error)))
}

pub(crate) fn parsed_or_none<T: FromStr>(row: &Row<'_>, column: &str) -> rusqlite::Result<Option<T>>
where
    T::Err: std::error::Error + Send + Sync + 'static,
{
    match row.get_ref(column)? {
        rusqlite::types::ValueRef::Null => Ok(None),
        _ => parsed(row, column).map(Some),
    }
}

pub(crate) fn name(row: &Row<'_>) -> rusqlite::Result<Name> {
    let text: String = row.get("name")?;
    Name::new(&text).map_err(|error| rusqlite::Error::FromSqlConversionFailure(0, Type::Text, Box::new(error)))
}

/// The words of the enums are the ones serde writes, so there is one spelling of each.
pub(crate) fn word<T: serde::Serialize>(value: &T) -> Result<String> {
    match serde_json::to_value(value) {
        Ok(serde_json::Value::String(text)) => Ok(text),
        other => Err(StorageError::Unexpected(format!("{other:?}"))),
    }
}

pub(crate) fn from_word<T: serde::de::DeserializeOwned>(row: &Row<'_>, column: &str) -> rusqlite::Result<T> {
    let text: String = row.get(column)?;
    serde_json::from_value(serde_json::Value::String(text))
        .map_err(|error| rusqlite::Error::FromSqlConversionFailure(0, Type::Text, Box::new(error)))
}

/// A change that finds nothing to change is an error, not a silence.
pub(crate) fn one(changed: usize) -> Result<()> {
    if changed == 0 { Err(StorageError::NotFound) } else { Ok(()) }
}

pub(crate) fn touch(connection: &Connection, project: ProjectId, now: Moment) -> Result<()> {
    let sql = "UPDATE projects SET changed = ?2 WHERE id = ?1";
    one(connection.execute(sql, params![project.to_string(), now.0])?)
}

fn read_project(row: &Row<'_>) -> rusqlite::Result<Project> {
    let deleted: Option<i64> = row.get("deleted")?;
    let tags: Option<String> = row.get("tags")?;
    Ok(Project {
        id: parsed(row, "id")?,
        folder: parsed_or_none(row, "folder")?,
        name: name(row)?,
        description: row.get("description")?,
        language: row.get("language")?,
        favorite: row.get("favorite")?,
        shelf: match deleted {
            Some(since) => Shelf::Bin { since: Moment(since) },
            None if row.get("archived")? => Shelf::Archived,
            None => Shelf::Active,
        },
        created: Moment(row.get("created")?),
        changed: Moment(row.get("changed")?),
        tags: tags.iter().flat_map(|tags| tags.split(',')).filter_map(|id| id.parse().ok()).collect(),
    })
}

const PROJECT: &str = "SELECT p.*, (SELECT group_concat(tag) FROM project_tags WHERE project = p.id) AS tags,
  (SELECT count(*) FROM media WHERE project = p.id) AS media,
  (SELECT coalesce(sum(duration), 0) FROM media WHERE project = p.id) AS duration FROM projects p";

impl Store {
    pub fn create_project(&mut self, new: &NewProject, now: Moment) -> Result<ProjectId> {
        let id = ProjectId::new();
        self.connection.execute(
            "INSERT INTO projects (id, folder, name, created, changed) VALUES (?1, ?2, ?3, ?4, ?4)",
            params![id.to_string(), new.folder.map(|id| id.to_string()), new.name.as_str(), now.0],
        )?;
        Ok(id)
    }

    /// Every project, the bin included. The screens choose what to show, so a count is never different from its list.
    pub fn projects(&self) -> Result<Vec<ProjectSummary>> {
        let mut statement = self.connection.prepare(&format!("{PROJECT} ORDER BY p.changed DESC, p.id DESC"))?;
        let rows = statement.query_map([], |row| {
            Ok(ProjectSummary {
                project: read_project(row)?,
                media: row.get("media")?,
                duration: Millis(row.get::<_, i64>("duration")?.unsigned_abs()),
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn project(&self, id: ProjectId) -> Result<Project> {
        Ok(self.connection.query_row(&format!("{PROJECT} WHERE p.id = ?1"), [id.to_string()], read_project)?)
    }

    pub fn edit_project(&mut self, id: ProjectId, edit: &ProjectEdit, now: Moment) -> Result<()> {
        let transaction = self.connection.transaction()?;
        one(transaction.execute(
            "UPDATE projects SET name = ?2, folder = ?3, description = ?4, language = ?5, changed = ?6 WHERE id = ?1",
            params![
                id.to_string(),
                edit.name.as_str(),
                edit.folder.map(|id| id.to_string()),
                edit.description,
                edit.language,
                now.0
            ],
        )?)?;
        transaction.execute("DELETE FROM project_tags WHERE project = ?1", [id.to_string()])?;
        for tag in &edit.tags {
            transaction.execute(
                "INSERT OR IGNORE INTO project_tags (project, tag) VALUES (?1, ?2)",
                params![id.to_string(), tag.to_string()],
            )?;
        }
        transaction.commit()?;
        Ok(())
    }

    /// Moving, marking and archiving do not count as a change of the project: the list must not jump because of them.
    pub fn move_project(&mut self, id: ProjectId, folder: Option<FolderId>) -> Result<()> {
        let sql = "UPDATE projects SET folder = ?2 WHERE id = ?1";
        one(self.connection.execute(sql, params![id.to_string(), folder.map(|id| id.to_string())])?)
    }

    pub fn set_favorite(&mut self, id: ProjectId, favorite: bool) -> Result<()> {
        let sql = "UPDATE projects SET favorite = ?2 WHERE id = ?1";
        one(self.connection.execute(sql, params![id.to_string(), favorite])?)
    }

    pub fn set_archived(&mut self, id: ProjectId, archived: bool) -> Result<()> {
        let sql = "UPDATE projects SET archived = ?2 WHERE id = ?1";
        one(self.connection.execute(sql, params![id.to_string(), archived])?)
    }

    pub fn move_to_bin(&mut self, id: ProjectId, now: Moment) -> Result<()> {
        // A second time does not start the thirty days again.
        let sql = "UPDATE projects SET deleted = coalesce(deleted, ?2) WHERE id = ?1";
        one(self.connection.execute(sql, params![id.to_string(), now.0])?)
    }

    pub fn take_from_bin(&mut self, id: ProjectId) -> Result<()> {
        one(self.connection.execute("UPDATE projects SET deleted = NULL WHERE id = ?1", [id.to_string()])?)
    }

    /// Removes for good, and only from the bin. Working files are removed by who called; originals by nobody.
    pub fn remove_project(&mut self, id: ProjectId) -> Result<()> {
        let sql = "DELETE FROM projects WHERE id = ?1 AND deleted IS NOT NULL";
        one(self.connection.execute(sql, [id.to_string()])?)
    }

    /// The projects whose thirty days in the bin are over.
    pub fn expired(&self, now: Moment) -> Result<Vec<ProjectId>> {
        let mut statement = self.connection.prepare("SELECT id FROM projects WHERE deleted <= ?1")?;
        let rows = statement.query_map([now.bin_limit().0], |row| parsed(row, "id"))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn create_folder(&mut self, name: &Name, parent: Option<FolderId>) -> Result<FolderId> {
        let id = FolderId::new();
        self.connection.execute(
            "INSERT INTO folders (id, parent, name) VALUES (?1, ?2, ?3)",
            params![id.to_string(), parent.map(|id| id.to_string()), name.as_str()],
        )?;
        Ok(id)
    }

    pub fn folders(&self) -> Result<Vec<Folder>> {
        let mut statement = self.connection.prepare("SELECT * FROM folders ORDER BY id")?;
        let rows = statement.query_map([], |row| {
            Ok(Folder { id: parsed(row, "id")?, parent: parsed_or_none(row, "parent")?, name: name(row)? })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn rename_folder(&mut self, id: FolderId, name: &Name) -> Result<()> {
        let sql = "UPDATE folders SET name = ?2 WHERE id = ?1";
        one(self.connection.execute(sql, params![id.to_string(), name.as_str()])?)
    }

    pub fn move_folder(&mut self, id: FolderId, to: Option<FolderId>) -> Result<()> {
        check_move(&self.folders()?, id, to)?;
        let sql = "UPDATE folders SET parent = ?2 WHERE id = ?1";
        one(self.connection.execute(sql, params![id.to_string(), to.map(|id| id.to_string())])?)
    }

    /// Only the folder goes away. What was inside moves to the folder above, projects in the bin included.
    pub fn remove_folder(&mut self, id: FolderId) -> Result<()> {
        let transaction = self.connection.transaction()?;
        let parent: Option<String> = transaction
            .query_row("SELECT parent FROM folders WHERE id = ?1", [id.to_string()], |row| row.get(0))
            .optional()?
            .ok_or(StorageError::NotFound)?;
        transaction.execute("UPDATE projects SET folder = ?2 WHERE folder = ?1", params![id.to_string(), parent])?;
        transaction.execute("UPDATE folders SET parent = ?2 WHERE parent = ?1", params![id.to_string(), parent])?;
        transaction.execute("DELETE FROM folders WHERE id = ?1", [id.to_string()])?;
        transaction.commit()?;
        Ok(())
    }

    /// Gives back the tag that already has this name, whatever the case, or makes a new one.
    pub fn tag(&mut self, name: &Name, color: TagColor) -> Result<TagId> {
        // Compared here and not in SQL: SQLite only knows how to ignore the case of letters without accents.
        let wanted = name.as_str().to_lowercase();
        if let Some(tag) = self.tags()?.into_iter().find(|tag| tag.name.as_str().to_lowercase() == wanted) {
            return Ok(tag.id);
        }
        let id = TagId::new();
        self.connection.execute(
            "INSERT INTO tags (id, name, color) VALUES (?1, ?2, ?3)",
            params![id.to_string(), name.as_str(), word(&color)?],
        )?;
        Ok(id)
    }

    pub fn tags(&self) -> Result<Vec<Tag>> {
        let mut statement = self.connection.prepare("SELECT * FROM tags ORDER BY id")?;
        let rows = statement.query_map([], |row| {
            Ok(Tag { id: parsed(row, "id")?, name: name(row)?, color: from_word(row, "color")? })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn remove_tag(&mut self, id: TagId) -> Result<()> {
        one(self.connection.execute("DELETE FROM tags WHERE id = ?1", [id.to_string()])?)
    }
}
