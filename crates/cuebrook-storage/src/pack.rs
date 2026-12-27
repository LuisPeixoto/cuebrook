//! A project as data, to go to another computer. It is what the tables have, row by row, so nothing is forgotten when they grow.

use std::collections::{BTreeMap, HashMap};

use cuebrook_core::{Moment, ProjectId};
use rusqlite::types::{Value, ValueRef};
use rusqlite::{Connection, params_from_iter};
use serde::{Deserialize, Serialize};
use serde_json::Value as Json;
use uuid::Uuid;

use crate::{Result, StorageError, Store};

/// The tables of a project, in the order they have to come in, and how to find its rows.
const TABLES: &[(&str, &str)] = &[
    ("projects", "id = ?1"),
    ("media", "project = ?1"),
    ("audio_tracks", "media IN (SELECT id FROM media WHERE project = ?1)"),
    ("speakers", "media IN (SELECT id FROM media WHERE project = ?1)"),
    // The signatures of the voices are not here, and never will be: they stay in the computer where they were made.
    ("marks", "media IN (SELECT id FROM media WHERE project = ?1)"),
    ("turns", "media IN (SELECT id FROM media WHERE project = ?1)"),
    ("layers", "media IN (SELECT id FROM media WHERE project = ?1)"),
    ("passages", "layer IN (SELECT id FROM layers WHERE media IN (SELECT id FROM media WHERE project = ?1))"),
    ("segments", "layer IN (SELECT id FROM layers WHERE media IN (SELECT id FROM media WHERE project = ?1))"),
    ("suggestions", "layer IN (SELECT id FROM layers WHERE media IN (SELECT id FROM media WHERE project = ?1))"),
    // The meanings are not here: they are made again where they are used.
    (
        "studies",
        "part <> 'meanings' AND layer IN (SELECT id FROM layers WHERE media IN (SELECT id FROM media WHERE project = ?1))",
    ),
    ("kept_names", "project = ?1"),
    ("edits", "layer IN (SELECT id FROM layers WHERE media IN (SELECT id FROM media WHERE project = ?1))"),
    // What made a file knows the folder where it went, that is nobody else's business.
    ("tasks", "kind NOT IN ('render', 'sound', 'dub', 'index') AND media IN (SELECT id FROM media WHERE project = ?1)"),
    ("glossaries", "id IN (SELECT glossary FROM glossary_projects WHERE project = ?1)"),
    ("glossary_projects", "project = ?1"),
    ("terms", "glossary IN (SELECT glossary FROM glossary_projects WHERE project = ?1)"),
];

pub(crate) type Row = BTreeMap<String, Json>;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Pack {
    /// The version of the library that made it.
    pub version: u32,
    pub tables: BTreeMap<String, Vec<Row>>,
}

pub(crate) fn columns(connection: &Connection, table: &str) -> Result<Vec<String>> {
    let mut statement = connection.prepare("SELECT name FROM pragma_table_info(?1)")?;
    let names = statement.query_map([table], |row| row.get(0))?;
    Ok(names.collect::<rusqlite::Result<_>>()?)
}

/// The rows of a table that belong to a project, by the name of each column.
pub(crate) fn rows_of(connection: &Connection, table: &str, find: &str, project: ProjectId) -> Result<Vec<Row>> {
    let names: Vec<_> = columns(connection, table)?;
    // The numbers that the database gives are only for it. They still say what came first.
    let mut statement = connection
        .prepare(&format!("SELECT {} FROM {table} WHERE {find} ORDER BY rowid", names.join(", ")))
        .or_else(|_| connection.prepare(&format!("SELECT {} FROM {table} WHERE {find}", names.join(", "))))?;
    let rows = statement.query_map([project.to_string()], |row| {
        names
            .iter()
            .enumerate()
            .map(|(at, name)| {
                let value = match row.get_ref(at)? {
                    ValueRef::Null => Json::Null,
                    ValueRef::Integer(number) => number.into(),
                    ValueRef::Real(number) => number.into(),
                    ValueRef::Text(text) => String::from_utf8_lossy(text).into_owned().into(),
                    ValueRef::Blob(_) => Json::Null,
                };
                Ok((name.clone(), value))
            })
            .collect::<rusqlite::Result<Row>>()
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Writes a row back. `rename` sees every text.
pub(crate) fn insert(
    connection: &Connection,
    table: &str,
    there: &[String],
    row: Row,
    rename: &dyn Fn(&str) -> String,
) -> Result<()> {
    // Only the columns that this version has. The ones that are new here take what they have by default.
    let fields: Vec<_> = row.into_iter().filter(|(name, _)| there.contains(name)).collect();
    let values = fields.iter().map(|(_, value)| match value {
        Json::Null => Ok(Value::Null),
        Json::Bool(yes) => Ok(Value::Integer(i64::from(*yes))),
        Json::Number(number) => match (number.as_i64(), number.as_f64()) {
            (Some(number), _) => Ok(Value::Integer(number)),
            (None, Some(number)) => Ok(Value::Real(number)),
            _ => Err(StorageError::Damaged),
        },
        Json::String(text) => Ok(Value::Text(rename(text))),
        _ => Err(StorageError::Damaged),
    });
    let values = values.collect::<Result<Vec<_>>>()?;
    let list: Vec<_> = fields.iter().map(|(name, _)| name.as_str()).collect();
    let marks = vec!["?"; list.len()].join(", ");
    let sql = format!("INSERT INTO {table} ({}) VALUES ({marks})", list.join(", "));
    connection.execute(&sql, params_from_iter(values)).map_err(|_| StorageError::Damaged)?;
    Ok(())
}

impl Store {
    pub fn pack(&self, project: ProjectId) -> Result<Pack> {
        self.project(project)?;
        let mut tables = BTreeMap::new();
        for (table, find) in TABLES {
            tables.insert((*table).to_owned(), rows_of(&self.connection, table, find, project)?);
        }
        Ok(Pack { version: self.version()?, tables })
    }

    /// Brings a project in as a new one: everything in it gets another id, so the same file can come twice. Says the id of the project,
    /// and the new id of each thing.
    pub fn unpack(&mut self, pack: &Pack, now: Moment) -> Result<(ProjectId, HashMap<String, String>)> {
        let known = self.version()?;
        if pack.version > known {
            return Err(StorageError::Newer { found: pack.version, known });
        }
        let mut names = HashMap::new();
        for (table, _) in TABLES {
            for row in pack.tables.get(*table).into_iter().flatten() {
                if let Some(Json::String(id)) =
                    row.get("id").filter(|id| id.as_str().is_some_and(|id| Uuid::try_parse(id).is_ok()))
                {
                    names.insert(id.clone(), Uuid::now_v7().hyphenated().to_string());
                }
            }
        }
        let project = pack.tables.get("projects").and_then(|rows| rows.first()).and_then(|row| row.get("id")?.as_str());
        let project = project.and_then(|id| names.get(id)).ok_or(StorageError::Damaged)?.clone();
        // The history of the changes has ids inside a text.
        let renamed = |text: &str| -> String {
            let mut out = String::with_capacity(text.len());
            let mut rest = text;
            while let Some(at) = rest.find('-').filter(|at| *at >= 8) {
                let start = at - 8;
                match rest.get(start..start + 36).and_then(|id| names.get(id)) {
                    Some(new) => {
                        out.push_str(&rest[..start]);
                        out.push_str(new);
                        rest = &rest[start + 36..];
                    }
                    None => {
                        out.push_str(&rest[..=at]);
                        rest = &rest[at + 1..];
                    }
                }
            }
            out + rest
        };
        let transaction = self.connection.transaction()?;
        for (table, _) in TABLES {
            let there = columns(&transaction, table)?;
            for row in pack.tables.get(*table).into_iter().flatten() {
                let mut row = row.clone();
                if *table == "projects" {
                    row.extend([
                        ("folder".to_owned(), Json::Null),
                        ("deleted".to_owned(), Json::Null),
                        ("changed".to_owned(), now.0.into()),
                    ]);
                }
                if *table == "edits" {
                    row.remove("id");
                }
                // What was running there does not run here.
                if *table == "tasks"
                    && !matches!(row.get("state").and_then(Json::as_str), Some("done" | "failed" | "cancelled"))
                {
                    row.insert("state".to_owned(), "cancelled".into());
                }
                insert(&transaction, table, &there, row, &renamed)?;
            }
        }
        transaction.commit()?;
        Ok((project.parse().map_err(|_| StorageError::Damaged)?, names))
    }

    /// A copy of the whole library, while it is open.
    pub fn copy_to(&self, path: &std::path::Path) -> Result<()> {
        self.connection.backup("main", path, None::<fn(rusqlite::backup::Progress)>)?;
        Ok(())
    }
}
