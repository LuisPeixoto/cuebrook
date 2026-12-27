use cuebrook_core::review::{Suggestion, Verdict};
use cuebrook_core::{LayerId, MediaId, Moment, ProjectId, SegmentId, SuggestionId};
use rusqlite::{OptionalExtension, Row, params};

use crate::library::{from_word, one, parsed, word};
use crate::text::{from_json, json, signed};
use crate::{Result, Store};

/// A part of what was understood of a text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Study {
    pub part: String,
    /// As who asked wrote it. The storage does not look inside.
    pub body: String,
    /// Of which text it is.
    pub stamp: String,
    pub engine: String,
    pub language: String,
    pub created: Moment,
}

/// The meaning of a stretch of a text.
#[derive(Debug, Clone, PartialEq)]
pub struct Meaning {
    pub segment: SegmentId,
    pub from: u64,
    pub to: u64,
    /// Each number from -127 to 127. The length of the whole does not matter, only where it points.
    pub vector: Vec<i8>,
}

/// A stretch of any text of the library, and how much nearer it is than the others.
#[derive(Debug, Clone, PartialEq)]
pub struct Near {
    pub layer: LayerId,
    pub segment: SegmentId,
    pub from: u64,
    pub to: u64,
    pub near: f32,
}

fn read_suggestion(row: &Row<'_>) -> rusqlite::Result<Suggestion> {
    Ok(Suggestion {
        id: parsed(row, "id")?,
        segment: parsed(row, "segment")?,
        fix: from_word(row, "fix")?,
        pieces: from_json(row, "pieces")?,
        before: row.get("before")?,
        detail: row.get("detail")?,
        verdict: from_word(row, "verdict")?,
    })
}

fn read_study(row: &Row<'_>) -> rusqlite::Result<Study> {
    Ok(Study {
        part: row.get("part")?,
        body: row.get("body")?,
        stamp: row.get("stamp")?,
        engine: row.get("engine")?,
        language: row.get("language")?,
        created: Moment(row.get("created")?),
    })
}

/// How many stretches the usual nearness is worth.
const FEW: u32 = 20;

/// How near two meanings point, from -1 to 1.
fn cosine(a: &[i8], b: &[u8]) -> f32 {
    let (mut both, mut one, mut other) = (0_i32, 0_i32, 0_i32);
    for (a, b) in a.iter().zip(b) {
        let (a, b) = (i32::from(*a), i32::from(b.cast_signed()));
        both += a * b;
        one += a * a;
        other += b * b;
    }
    #[allow(clippy::cast_precision_loss, reason = "a share is enough")]
    let (both, one, other) = (both as f32, one as f32, other as f32);
    if one == 0.0 || other == 0.0 { 0.0 } else { both / (one.sqrt() * other.sqrt()) }
}

impl Store {
    pub fn suggestions(&self, layer: LayerId) -> Result<Vec<Suggestion>> {
        let sql = "SELECT * FROM suggestions WHERE layer = ?1 ORDER BY place, rowid";
        let mut statement = self.connection.prepare_cached(sql)?;
        let rows = statement.query_map([layer.to_string()], read_suggestion)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn suggestion(&self, id: SuggestionId) -> Result<(LayerId, Suggestion)> {
        let sql = "SELECT * FROM suggestions WHERE id = ?1";
        let read = |row: &Row<'_>| Ok((parsed(row, "layer")?, read_suggestion(row)?));
        Ok(self.connection.query_row(sql, [id.to_string()], read)?)
    }

    /// What nobody decided about gives its place to these. Each one comes with its place in the text.
    pub fn suggest(&mut self, layer: LayerId, new: &[(usize, Suggestion)]) -> Result<()> {
        self.put_suggestions(layer, new, true)
    }

    /// These come in beside the ones that are there.
    pub fn add_suggestions(&mut self, layer: LayerId, new: &[(usize, Suggestion)]) -> Result<()> {
        self.put_suggestions(layer, new, false)
    }

    fn put_suggestions(&mut self, layer: LayerId, new: &[(usize, Suggestion)], clear: bool) -> Result<()> {
        let transaction = self.connection.transaction()?;
        if clear {
            transaction
                .execute("DELETE FROM suggestions WHERE layer = ?1 AND verdict = 'open'", [layer.to_string()])?;
        }
        for (place, one) in new {
            transaction.execute(
                "INSERT INTO suggestions (id, layer, segment, place, fix, pieces, before, detail, verdict)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    one.id.to_string(),
                    layer.to_string(),
                    one.segment.to_string(),
                    signed(*place as u64)?,
                    word(&one.fix)?,
                    json(&one.pieces)?,
                    one.before,
                    one.detail,
                    word(&one.verdict)?
                ],
            )?;
        }
        transaction.commit()?;
        Ok(())
    }

    pub fn judge(&mut self, ids: &[SuggestionId], verdict: Verdict) -> Result<()> {
        let transaction = self.connection.transaction()?;
        for id in ids {
            one(transaction.execute(
                "UPDATE suggestions SET verdict = ?2 WHERE id = ?1",
                params![id.to_string(), word(&verdict)?],
            )?)?;
        }
        transaction.commit()?;
        Ok(())
    }

    pub fn drop_suggestions(&mut self, ids: &[SuggestionId]) -> Result<()> {
        let transaction = self.connection.transaction()?;
        for id in ids {
            transaction.execute("DELETE FROM suggestions WHERE id = ?1", [id.to_string()])?;
        }
        transaction.commit()?;
        Ok(())
    }

    pub fn studies(&self, layer: LayerId) -> Result<Vec<Study>> {
        let mut statement = self.connection.prepare_cached("SELECT * FROM studies WHERE layer = ?1 ORDER BY part")?;
        let rows = statement.query_map([layer.to_string()], read_study)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn study(&self, layer: LayerId, part: &str) -> Result<Option<Study>> {
        let sql = "SELECT * FROM studies WHERE layer = ?1 AND part = ?2";
        Ok(self.connection.query_row(sql, [layer.to_string(), part.to_owned()], read_study).optional()?)
    }

    pub fn save_study(&mut self, layer: LayerId, study: &Study) -> Result<()> {
        self.connection.execute(
            "INSERT INTO studies (layer, part, body, stamp, engine, language, created) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
             ON CONFLICT (layer, part) DO UPDATE SET body = excluded.body, stamp = excluded.stamp, engine = excluded.engine,
               language = excluded.language, created = excluded.created",
            params![
                layer.to_string(),
                study.part,
                study.body,
                study.stamp,
                study.engine,
                study.language,
                study.created.0
            ],
        )?;
        Ok(())
    }

    /// The same part of every text in use of the library that is not in the bin, with the length of its file.
    pub fn every_study(&self, part: &str) -> Result<Vec<(LayerId, MediaId, u64, Study)>> {
        let mut statement = self.connection.prepare_cached(
            "SELECT t.*, m.id AS media_id, coalesce(m.duration, 0) AS length FROM studies t JOIN layers l ON l.id = t.layer
             JOIN media m ON m.id = l.media JOIN projects p ON p.id = m.project
             WHERE t.part = ?1 AND l.chosen = 1 AND p.deleted IS NULL ORDER BY t.created DESC",
        )?;
        let rows = statement.query_map([part], |row| {
            let length: i64 = row.get("length")?;
            Ok((parsed(row, "layer")?, parsed(row, "media_id")?, length.unsigned_abs(), read_study(row)?))
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn kept_names(&self, project: ProjectId) -> Result<Vec<String>> {
        let mut statement = self.connection.prepare_cached("SELECT heard FROM kept_names WHERE project = ?1")?;
        let rows = statement.query_map([project.to_string()], |row| row.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn keep_name(&mut self, project: ProjectId, heard: &str) -> Result<()> {
        let sql = "INSERT OR IGNORE INTO kept_names (project, heard) VALUES (?1, ?2)";
        self.connection.execute(sql, [project.to_string(), heard.to_owned()])?;
        Ok(())
    }

    /// Puts the meanings of a text in the place of the ones it had.
    pub fn set_meanings(&mut self, layer: LayerId, meanings: &[Meaning]) -> Result<()> {
        let transaction = self.connection.transaction()?;
        transaction.execute("DELETE FROM meanings WHERE layer = ?1", [layer.to_string()])?;
        for one in meanings {
            let bytes: Vec<u8> = one.vector.iter().map(|number| number.cast_unsigned()).collect();
            transaction.execute(
                "INSERT INTO meanings (layer, segment, start, finish, vector) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![layer.to_string(), one.segment.to_string(), signed(one.from)?, signed(one.to)?, bytes],
            )?;
        }
        transaction.commit()?;
        Ok(())
    }

    /// How many stretches have a meaning, and how much they take in the disk.
    pub fn meanings_size(&self) -> Result<(usize, u64)> {
        let sql = "SELECT count(*), coalesce(sum(length(vector) + 100), 0) FROM meanings";
        let size: (i64, i64) = self.connection.query_row(sql, [], |row| Ok((row.get(0)?, row.get(1)?)))?;
        Ok((usize::try_from(size.0).unwrap_or(0), size.1.unsigned_abs()))
    }

    /// The stretches nearest to a meaning, in the texts in use of every project that is not in the bin. How near is counted from the middle of
    /// all of them: a question is a little like every text, and only what stands out answers it.
    ///
    /// With few of them, all can be the answer, and their middle says nothing. `usual` is how near two texts are that have nothing in common, and it
    /// counts as some stretches more.
    pub fn nearest(&self, vector: &[i8], usual: f64, most: usize, least: f32) -> Result<Vec<Near>> {
        let mut statement = self.connection.prepare_cached(
            "SELECT v.* FROM meanings v JOIN layers l ON l.id = v.layer JOIN media m ON m.id = l.media
             JOIN projects p ON p.id = m.project WHERE p.deleted IS NULL AND l.chosen = 1",
        )?;
        let mut rows = statement.query([])?;
        let mut best: Vec<Near> = Vec::new();
        let (mut sum, mut count) = (0.0_f64, 0_u32);
        while let Some(row) = rows.next()? {
            let near = cosine(vector, row.get_ref("vector")?.as_blob().unwrap_or_default());
            sum += f64::from(near);
            count += 1;
            if best.len() >= most * 4 {
                best.sort_by(|a, b| b.near.total_cmp(&a.near));
                best.truncate(most);
            }
            if best.len() >= most && best[..most].iter().all(|one| one.near >= near) {
                continue;
            }
            best.push(Near {
                layer: parsed(row, "layer")?,
                segment: parsed(row, "segment")?,
                from: row.get::<_, i64>("start")?.unsigned_abs(),
                to: row.get::<_, i64>("finish")?.unsigned_abs(),
                near,
            });
        }
        #[allow(clippy::cast_possible_truncation, reason = "a share is enough")]
        let middle = ((sum + usual * f64::from(FEW)) / f64::from(count + FEW)) as f32;
        best.sort_by(|a, b| b.near.total_cmp(&a.near));
        best.truncate(most);
        best.iter_mut().for_each(|one| one.near -= middle);
        best.retain(|one| one.near >= least);
        Ok(best)
    }

    /// The searches that were saved, the newest first.
    pub fn searches(&self) -> Result<Vec<String>> {
        let mut statement = self.connection.prepare_cached("SELECT text FROM searches ORDER BY created DESC, text")?;
        let rows = statement.query_map([], |row| row.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn save_search(&mut self, text: &str, now: Moment) -> Result<()> {
        self.connection
            .execute("INSERT OR IGNORE INTO searches (text, created) VALUES (?1, ?2)", params![text, now.0])?;
        Ok(())
    }

    pub fn remove_search(&mut self, text: &str) -> Result<()> {
        self.connection.execute("DELETE FROM searches WHERE text = ?1", [text])?;
        Ok(())
    }
}
