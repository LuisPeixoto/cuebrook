//! The voices of a recording: who speaks when, and what tells one from another.

use cuebrook_core::{MediaId, ProjectId, Speaker, SpeakerId, Turn};
use rusqlite::{Connection, params};

use crate::library::{from_word, parsed};
use crate::{Result, StorageError, Store};

/// A voice that is known in a project: whose it is, in which file, and its signature.
#[derive(Debug, Clone, PartialEq)]
pub struct Known {
    pub speaker: Speaker,
    pub media: MediaId,
    pub signature: Vec<f32>,
}

fn time(value: u64) -> Result<i64> {
    i64::try_from(value).map_err(|_| StorageError::Unexpected(value.to_string()))
}

pub(crate) fn turns(connection: &Connection, media: MediaId) -> Result<Vec<Turn>> {
    let sql = "SELECT * FROM turns WHERE media = ?1 ORDER BY start, finish, rowid";
    let mut statement = connection.prepare_cached(sql)?;
    let rows = statement.query_map([media.to_string()], |row| {
        Ok(Turn {
            from: row.get::<_, i64>("start")?.unsigned_abs(),
            to: row.get::<_, i64>("finish")?.unsigned_abs(),
            speaker: parsed(row, "speaker")?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub(crate) fn put_turns(connection: &Connection, media: MediaId, turns: &[Turn]) -> Result<()> {
    let sql = "INSERT INTO turns (media, start, finish, speaker) VALUES (?1, ?2, ?3, ?4)";
    let mut statement = connection.prepare_cached(sql)?;
    for turn in turns {
        statement.execute(params![media.to_string(), time(turn.from)?, time(turn.to)?, turn.speaker.to_string()])?;
    }
    Ok(())
}

impl Store {
    pub fn turns(&self, media: MediaId) -> Result<Vec<Turn>> {
        turns(&self.connection, media)
    }

    /// Writes who speaks when, in the place of what was heard before.
    pub fn set_turns(&mut self, media: MediaId, turns: &[Turn]) -> Result<()> {
        let transaction = self.connection.transaction()?;
        transaction.execute("DELETE FROM turns WHERE media = ?1", [media.to_string()])?;
        put_turns(&transaction, media, turns)?;
        transaction.commit()?;
        Ok(())
    }

    /// What one said becomes of the other, before the first one leaves.
    pub fn move_turns(&mut self, from: SpeakerId, into: SpeakerId) -> Result<()> {
        self.connection
            .execute("UPDATE turns SET speaker = ?2 WHERE speaker = ?1", [from.to_string(), into.to_string()])?;
        Ok(())
    }

    pub fn set_signature(&mut self, speaker: SpeakerId, signature: &[f32]) -> Result<()> {
        let text = serde_json::to_string(signature).map_err(|error| StorageError::Unexpected(error.to_string()))?;
        self.connection.execute(
            "INSERT INTO signatures (speaker, signature) VALUES (?1, ?2)
             ON CONFLICT (speaker) DO UPDATE SET signature = excluded.signature",
            [speaker.to_string(), text],
        )?;
        Ok(())
    }

    /// The voices that are known in a project.
    pub fn signatures(&self, project: ProjectId) -> Result<Vec<Known>> {
        let mut statement = self.connection.prepare_cached(
            "SELECT s.*, g.signature FROM signatures g JOIN speakers s ON s.id = g.speaker JOIN media m ON m.id = s.media
             WHERE m.project = ?1 ORDER BY s.created, s.id",
        )?;
        let rows = statement.query_map([project.to_string()], |row| {
            let speaker = Speaker {
                id: parsed(row, "id")?,
                name: row.get("name")?,
                role: from_word(row, "role")?,
                tone: row.get("tone")?,
            };
            Ok((speaker, parsed(row, "media")?, row.get::<_, String>("signature")?))
        })?;
        rows.map(|row| {
            let (speaker, media, text) = row?;
            let signature = serde_json::from_str(&text).map_err(|_| StorageError::Damaged)?;
            Ok(Known { speaker, media, signature })
        })
        .collect()
    }

    /// Forgets every voice of a project. Says how many there were.
    pub fn forget_signatures(&mut self, project: ProjectId) -> Result<usize> {
        let sql = "DELETE FROM signatures WHERE speaker IN
             (SELECT s.id FROM speakers s JOIN media m ON m.id = s.media WHERE m.project = ?1)";
        Ok(self.connection.execute(sql, [project.to_string()])?)
    }
}
