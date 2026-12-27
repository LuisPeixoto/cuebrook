use cuebrook_core::{
    Glossary, GlossaryId, Layer, LayerId, LayerKind, MediaId, Moment, Origin, ProjectId, Segment, SegmentId, Speaker,
    SpeakerId, Term,
};
use rusqlite::types::Type;
use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::Serialize;

use crate::library::{from_word, one, parsed, parsed_or_none, word};
use crate::{Result, StorageError, Store};

#[derive(Debug, Clone)]
pub struct NewLayer {
    pub media: MediaId,
    pub kind: LayerKind,
    pub language: String,
    pub source: Option<LayerId>,
    pub name: String,
    pub engine: String,
}

/// A change of a text, for the history.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Edit {
    pub id: i64,
    pub at: Moment,
    /// The name of what was done, that the interface puts in words.
    pub what: String,
    pub before: Vec<Segment>,
    pub after: Vec<Segment>,
    pub undone: bool,
}

/// A segment that has what was searched, and where it is.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Found {
    pub segment: Segment,
    pub layer: LayerId,
    pub kind: LayerKind,
    pub language: String,
    pub media: MediaId,
    pub media_name: String,
    pub project: ProjectId,
    pub project_name: String,
}

/// How many changes of a layer can be undone. The older ones are forgotten first.
const EDITS_KEPT: i64 = 5_000;

pub(crate) fn json<T: Serialize>(value: &T) -> Result<String> {
    serde_json::to_string(value).map_err(|error| StorageError::Unexpected(error.to_string()))
}

pub(crate) fn from_json<T: serde::de::DeserializeOwned>(row: &Row<'_>, column: &str) -> rusqlite::Result<T> {
    serde_json::from_str(&row.get::<_, String>(column)?)
        .map_err(|error| rusqlite::Error::FromSqlConversionFailure(0, Type::Text, Box::new(error)))
}

pub(crate) fn signed(value: u64) -> Result<i64> {
    i64::try_from(value).map_err(|_| StorageError::Unexpected(value.to_string()))
}

fn read_layer(row: &Row<'_>) -> rusqlite::Result<Layer> {
    Ok(Layer {
        id: parsed(row, "id")?,
        media: parsed(row, "media")?,
        kind: from_word(row, "kind")?,
        language: row.get("language")?,
        source: parsed_or_none(row, "source")?,
        name: row.get("name")?,
        engine: row.get("engine")?,
        chosen: row.get("chosen")?,
        created: Moment(row.get("created")?),
    })
}

fn read_segment(row: &Row<'_>) -> rusqlite::Result<Segment> {
    Ok(Segment {
        id: parsed(row, "id")?,
        from: row.get::<_, i64>("start")?.unsigned_abs(),
        to: row.get::<_, i64>("finish")?.unsigned_abs(),
        text: row.get("text")?,
        words: from_json(row, "words")?,
        source: parsed_or_none(row, "source")?,
        source_text: row.get("source_text")?,
        speaker: parsed_or_none(row, "speaker")?,
        reviewed: row.get("reviewed")?,
        locked: row.get("locked")?,
        favorite: row.get("favorite")?,
        note: row.get("note")?,
        origin: from_word(row, "origin")?,
        language: row.get("language")?,
        paragraph: row.get("paragraph")?,
    })
}

pub(crate) fn put(connection: &Connection, layer: LayerId, segments: &[Segment]) -> Result<()> {
    let mut statement = connection.prepare_cached(
        "INSERT INTO segments (id, layer, start, finish, text, words, source, source_text, speaker, reviewed, locked, favorite,
           note, origin, language, paragraph)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)",
    )?;
    for one in segments {
        statement.execute(params![
            one.id.to_string(),
            layer.to_string(),
            signed(one.from)?,
            signed(one.to)?,
            one.text,
            json(&one.words)?,
            one.source.map(|id| id.to_string()),
            one.source_text,
            one.speaker.map(|id| id.to_string()),
            one.reviewed,
            one.locked,
            one.favorite,
            one.note,
            word(&one.origin)?,
            one.language,
            one.paragraph,
        ])?;
    }
    Ok(())
}

/// Takes these out and gives them back as they were. One that is not there is a mistake of who asks, and nothing changes.
fn take(connection: &Connection, layer: LayerId, ids: &[SegmentId]) -> Result<Vec<Segment>> {
    let mut statement = connection.prepare_cached("DELETE FROM segments WHERE id = ?1 AND layer = ?2 RETURNING *")?;
    ids.iter()
        .map(|id| {
            let found = statement.query_row(params![id.to_string(), layer.to_string()], read_segment).optional()?;
            found.ok_or(StorageError::NotFound)
        })
        .collect()
}

pub(crate) fn segments(connection: &Connection, layer: LayerId) -> Result<Vec<Segment>> {
    let sql = "SELECT * FROM segments WHERE layer = ?1 ORDER BY start, finish, id";
    let mut statement = connection.prepare_cached(sql)?;
    let rows = statement.query_map([layer.to_string()], read_segment)?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub(crate) fn speakers(connection: &Connection, media: MediaId) -> Result<Vec<(Speaker, Moment)>> {
    let mut statement = connection.prepare_cached("SELECT * FROM speakers WHERE media = ?1 ORDER BY created, id")?;
    let rows = statement.query_map([media.to_string()], |row| {
        let speaker = Speaker {
            id: parsed(row, "id")?,
            name: row.get("name")?,
            role: from_word(row, "role")?,
            tone: row.get("tone")?,
        };
        Ok((speaker, Moment(row.get("created")?)))
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub(crate) fn save_speaker(connection: &Connection, media: MediaId, speaker: &Speaker, now: Moment) -> Result<()> {
    connection.execute(
        "INSERT INTO speakers (id, media, name, role, tone, created) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT (id) DO UPDATE SET name = excluded.name, role = excluded.role, tone = excluded.tone",
        params![speaker.id.to_string(), media.to_string(), speaker.name, word(&speaker.role)?, speaker.tone, now.0],
    )?;
    Ok(())
}

pub(crate) fn add_layer(connection: &Connection, new: &NewLayer, now: Moment) -> Result<LayerId> {
    let id = LayerId::new();
    // The newest version of a language is the one in use. There is one transcript in use, whatever its language.
    connection.execute(
        "UPDATE layers SET chosen = 0 WHERE media = ?1 AND kind = ?2 AND (language = ?3 OR kind = 'transcript')",
        params![new.media.to_string(), word(&new.kind)?, new.language],
    )?;
    connection.execute(
        "INSERT INTO layers (id, media, kind, language, source, name, engine, chosen, created) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 1, ?8)",
        params![
            id.to_string(),
            new.media.to_string(),
            word(&new.kind)?,
            new.language,
            new.source.map(|id| id.to_string()),
            new.name,
            new.engine,
            now.0
        ],
    )?;
    Ok(id)
}

impl Store {
    pub fn add_layer(&mut self, new: &NewLayer, now: Moment) -> Result<LayerId> {
        let transaction = self.connection.transaction()?;
        let id = add_layer(&transaction, new, now)?;
        transaction.commit()?;
        Ok(id)
    }

    pub fn layer(&self, id: LayerId) -> Result<Layer> {
        Ok(self.connection.query_row("SELECT * FROM layers WHERE id = ?1", [id.to_string()], read_layer)?)
    }

    pub fn layers(&self, media: MediaId) -> Result<Vec<Layer>> {
        let mut statement = self.connection.prepare("SELECT * FROM layers WHERE media = ?1 ORDER BY id")?;
        let rows = statement.query_map([media.to_string()], read_layer)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Puts a version in use, in the place of the others of its language.
    pub fn choose_layer(&mut self, id: LayerId) -> Result<()> {
        let sql = "UPDATE layers SET chosen = (id = ?1) FROM (SELECT media AS m, kind AS k, language AS l FROM layers WHERE id = ?1)
          WHERE media = m AND kind = k AND (language = l OR kind = 'transcript')";
        one(self.connection.execute(sql, [id.to_string()])?)
    }

    pub fn rename_layer(&mut self, id: LayerId, name: &str) -> Result<()> {
        let sql = "UPDATE layers SET name = ?2 WHERE id = ?1";
        one(self.connection.execute(sql, params![id.to_string(), name])?)
    }

    pub fn remove_layer(&mut self, id: LayerId) -> Result<()> {
        one(self.connection.execute("DELETE FROM layers WHERE id = ?1", [id.to_string()])?)
    }

    pub fn segments(&self, layer: LayerId) -> Result<Vec<Segment>> {
        segments(&self.connection, layer)
    }

    /// Gives a transcript the text that people change, made of what was heard. It happens once.
    pub fn begin_text(&mut self, layer: LayerId) -> Result<()> {
        let started =
            "SELECT EXISTS (SELECT 1 FROM segments WHERE layer = ?1) OR EXISTS (SELECT 1 FROM edits WHERE layer = ?1)";
        if self.connection.query_row(started, [layer.to_string()], |row| row.get(0))? {
            return Ok(());
        }
        let main = self.layer(layer)?.language;
        let segments: Vec<_> = self
            .passages(layer)?
            .into_iter()
            .map(|passage| Segment {
                words: passage.words,
                language: passage.language.filter(|language| *language != main),
                ..Segment::new(passage.from, passage.to, &passage.text, Origin::Machine)
            })
            .collect();
        let transaction = self.connection.transaction()?;
        put(&transaction, layer, &segments)?;
        transaction.commit()?;
        Ok(())
    }

    /// Adds text that a machine or a file wrote. It is not a change to undo.
    pub fn add_segments(&mut self, layer: LayerId, segments: &[Segment]) -> Result<()> {
        let transaction = self.connection.transaction()?;
        put(&transaction, layer, segments)?;
        transaction.commit()?;
        Ok(())
    }

    /// Puts segments in the place of others, as one change that can be undone. What was undone before can no longer be redone.
    pub fn change_text(
        &mut self,
        layer: LayerId,
        what: &str,
        before: &[SegmentId],
        after: &[Segment],
        now: Moment,
    ) -> Result<()> {
        let transaction = self.connection.transaction()?;
        let left = take(&transaction, layer, before)?;
        put(&transaction, layer, after)?;
        transaction.execute("DELETE FROM edits WHERE layer = ?1 AND undone = 1", [layer.to_string()])?;
        transaction.execute(
            "INSERT INTO edits (layer, at, what, before, after) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![layer.to_string(), now.0, what, json(&left)?, json(&after)?],
        )?;
        transaction.execute(
            "DELETE FROM edits WHERE layer = ?1 AND id <= (SELECT max(id) FROM edits WHERE layer = ?1) - ?2",
            params![layer.to_string(), EDITS_KEPT],
        )?;
        transaction.commit()?;
        Ok(())
    }

    /// The newest change is undone, or the oldest undone is done again. Says what it was, or that there is none.
    pub fn undo_text(&mut self, layer: LayerId, redo: bool) -> Result<Option<String>> {
        let sql = if redo {
            "SELECT * FROM edits WHERE layer = ?1 AND undone = 1 ORDER BY id LIMIT 1"
        } else {
            "SELECT * FROM edits WHERE layer = ?1 AND undone = 0 ORDER BY id DESC LIMIT 1"
        };
        let Some(edit) = self.connection.query_row(sql, [layer.to_string()], read_edit).optional()? else {
            return Ok(None);
        };
        let (out, back) = if redo { (&edit.before, &edit.after) } else { (&edit.after, &edit.before) };
        let transaction = self.connection.transaction()?;
        take(&transaction, layer, &out.iter().map(|one| one.id).collect::<Vec<_>>())?;
        put(&transaction, layer, back)?;
        transaction.execute("UPDATE edits SET undone = ?2 WHERE id = ?1", params![edit.id, !redo])?;
        transaction.commit()?;
        Ok(Some(edit.what))
    }

    /// The changes of a layer, newest first.
    pub fn edits(&self, layer: LayerId, most: u32) -> Result<Vec<Edit>> {
        let sql = "SELECT * FROM edits WHERE layer = ?1 ORDER BY id DESC LIMIT ?2";
        let mut statement = self.connection.prepare(sql)?;
        let rows = statement.query_map(params![layer.to_string(), most], read_edit)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// How many changes can be undone and redone.
    pub fn edit_counts(&self, layer: LayerId) -> Result<(u32, u32)> {
        let sql = "SELECT coalesce(sum(undone = 0), 0), coalesce(sum(undone), 0) FROM edits WHERE layer = ?1";
        Ok(self.connection.query_row(sql, [layer.to_string()], |row| Ok((row.get(0)?, row.get(1)?)))?)
    }

    pub fn speakers(&self, media: MediaId) -> Result<Vec<Speaker>> {
        Ok(speakers(&self.connection, media)?.into_iter().map(|(speaker, _)| speaker).collect())
    }

    /// Writes a speaker: a new one, or in the place of the one with its id.
    pub fn save_speaker(&mut self, media: MediaId, speaker: &Speaker, now: Moment) -> Result<()> {
        save_speaker(&self.connection, media, speaker, now)
    }

    pub fn remove_speaker(&mut self, id: SpeakerId) -> Result<()> {
        one(self.connection.execute("DELETE FROM speakers WHERE id = ?1", [id.to_string()])?)
    }

    /// Looks for words in every text of every project that is not in the bin. The last word can be only the start of one. Accents and
    /// capitals make no difference.
    pub fn search(&self, text: &str, project: Option<ProjectId>, most: u32) -> Result<Vec<Found>> {
        let words: Vec<_> =
            text.split(|c: char| !c.is_alphanumeric()).filter(|word| !word.is_empty()).take(12).collect();
        if words.is_empty() {
            return Ok(Vec::new());
        }
        // Languages without spaces are one long word for the index, so the text itself is read.
        let joined = text.chars().any(|c| matches!(u32::from(c), 0x0E00..=0x0EFF | 0x3040..=0x30FF | 0x3400..=0x9FFF));
        let (find, asked) = if joined {
            ("instr(s.text, ?1) > 0", text.trim().to_owned())
        } else {
            let list: Vec<_> = words.iter().map(|word| format!("\"{word}\"")).collect();
            ("s.rowid IN (SELECT rowid FROM words WHERE words MATCH ?1)", format!("{}*", list.join(" ")))
        };
        // A passage has a language of its own too, so the one of the text needs another name.
        let sql = format!(
            "SELECT s.*, l.id AS layer_id, l.kind, l.language AS layer_language, m.id AS media_id, m.name AS media_name, p.id AS project_id,
               p.name AS project_name
             FROM segments s JOIN layers l ON l.id = s.layer JOIN media m ON m.id = l.media JOIN projects p ON p.id = m.project
             WHERE {find} AND p.deleted IS NULL AND l.chosen = 1 AND l.kind <> 'subtitles' AND (?2 IS NULL OR p.id = ?2)
             ORDER BY l.kind = 'transcript' DESC, p.changed DESC, m.id, s.start LIMIT ?3"
        );
        let mut statement = self.connection.prepare(&sql)?;
        let rows = statement.query_map(params![asked, project.map(|id| id.to_string()), most], |row| {
            Ok(Found {
                segment: read_segment(row)?,
                layer: parsed(row, "layer_id")?,
                kind: from_word(row, "kind")?,
                language: row.get("layer_language")?,
                media: parsed(row, "media_id")?,
                media_name: row.get("media_name")?,
                project: parsed(row, "project_id")?,
                project_name: row.get("project_name")?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn glossaries(&self) -> Result<Vec<Glossary>> {
        let mut statement =
            self.connection.prepare("SELECT id, name FROM glossaries ORDER BY name COLLATE NOCASE, id")?;
        let rows = statement.query_map([], |row| Ok((parsed(row, "id")?, row.get("name")?)))?;
        let list = rows.collect::<rusqlite::Result<Vec<(GlossaryId, String)>>>()?;
        list.into_iter()
            .map(|(id, name)| {
                let key = id.to_string();
                let mut projects =
                    self.connection.prepare_cached("SELECT project FROM glossary_projects WHERE glossary = ?1")?;
                let mut terms = self
                    .connection
                    .prepare_cached("SELECT * FROM terms WHERE glossary = ?1 ORDER BY text COLLATE NOCASE, id")?;
                let projects =
                    projects.query_map([&key], |row| parsed(row, "project"))?.collect::<rusqlite::Result<_>>()?;
                let terms = terms
                    .query_map([&key], |row| {
                        Ok(Term {
                            id: parsed(row, "id")?,
                            text: row.get("text")?,
                            rule: from_word(row, "rule")?,
                            translations: from_json(row, "translations")?,
                            wrong: from_json(row, "wrong")?,
                            note: row.get("note")?,
                            category: row
                                .get::<_, Option<String>>("category")?
                                .map(|_| from_word(row, "category"))
                                .transpose()?,
                            office: row
                                .get::<_, Option<String>>("office")?
                                .map(|_| from_json(row, "office"))
                                .transpose()?,
                        })
                    })?
                    .collect::<rusqlite::Result<_>>()?;
                Ok(Glossary { id, name, projects, terms })
            })
            .collect()
    }

    /// Writes a glossary whole: a new one, or in the place of the one with its id.
    pub fn save_glossary(&mut self, glossary: &Glossary, now: Moment) -> Result<()> {
        let id = glossary.id.to_string();
        let transaction = self.connection.transaction()?;
        transaction.execute(
            "INSERT INTO glossaries (id, name, created) VALUES (?1, ?2, ?3) ON CONFLICT (id) DO UPDATE SET name = excluded.name",
            params![id, glossary.name, now.0],
        )?;
        transaction.execute("DELETE FROM glossary_projects WHERE glossary = ?1", [&id])?;
        transaction.execute("DELETE FROM terms WHERE glossary = ?1", [&id])?;
        for project in &glossary.projects {
            transaction.execute(
                "INSERT OR IGNORE INTO glossary_projects (glossary, project) VALUES (?1, ?2)",
                params![id, project.to_string()],
            )?;
        }
        for term in &glossary.terms {
            transaction.execute(
                "INSERT INTO terms (id, glossary, text, rule, translations, wrong, note, category, office)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    term.id.to_string(),
                    id,
                    term.text,
                    word(&term.rule)?,
                    json(&term.translations)?,
                    json(&term.wrong)?,
                    term.note,
                    term.category.as_ref().map(word).transpose()?,
                    term.office.as_ref().map(json).transpose()?
                ],
            )?;
        }
        transaction.commit()?;
        Ok(())
    }

    pub fn remove_glossary(&mut self, id: GlossaryId) -> Result<()> {
        one(self.connection.execute("DELETE FROM glossaries WHERE id = ?1", [id.to_string()])?)
    }

    /// What a project chose for its steps, as who asked wrote it.
    /// What a text chose for itself, as the ones above wrote it.
    pub fn layer_options(&self, layer: LayerId) -> Result<String> {
        let sql = "SELECT options FROM layers WHERE id = ?1";
        Ok(self.connection.query_row(sql, [layer.to_string()], |row| row.get(0))?)
    }

    pub fn set_layer_options(&mut self, layer: LayerId, options: &str) -> Result<()> {
        let sql = "UPDATE layers SET options = ?2 WHERE id = ?1";
        one(self.connection.execute(sql, params![layer.to_string(), options])?)
    }

    /// The saved looks: id, name and style.
    pub fn styles(&self) -> Result<Vec<(String, String, String)>> {
        let mut statement =
            self.connection.prepare("SELECT id, name, style FROM styles ORDER BY name COLLATE NOCASE")?;
        let rows = statement.query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn save_style(&mut self, id: &str, name: &str, style: &str, now: Moment) -> Result<()> {
        let sql = "INSERT INTO styles (id, name, style, changed) VALUES (?1, ?2, ?3, ?4)
          ON CONFLICT (id) DO UPDATE SET name = ?2, style = ?3, changed = ?4";
        self.connection.execute(sql, params![id, name, style, now.0])?;
        Ok(())
    }

    pub fn remove_style(&mut self, id: &str) -> Result<()> {
        one(self.connection.execute("DELETE FROM styles WHERE id = ?1", [id])?)
    }

    pub fn choices(&self, project: ProjectId) -> Result<String> {
        let sql = "SELECT choices FROM projects WHERE id = ?1";
        Ok(self.connection.query_row(sql, [project.to_string()], |row| row.get(0))?)
    }

    pub fn set_choices(&mut self, project: ProjectId, choices: &str) -> Result<()> {
        let sql = "UPDATE projects SET choices = ?2 WHERE id = ?1";
        one(self.connection.execute(sql, params![project.to_string(), choices])?)
    }
}

fn read_edit(row: &Row<'_>) -> rusqlite::Result<Edit> {
    Ok(Edit {
        id: row.get("id")?,
        at: Moment(row.get("at")?),
        what: row.get("what")?,
        before: from_json(row, "before")?,
        after: from_json(row, "after")?,
        undone: row.get("undone")?,
    })
}
