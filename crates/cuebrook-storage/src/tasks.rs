use cuebrook_core::{LayerId, LayerKind, MediaId, Moment, Passage, TaskId, TaskState};
use rusqlite::{OptionalExtension, Row, Transaction, params};

use crate::library::{from_word, one, parsed, parsed_or_none, word};
use crate::text::{NewLayer, add_layer};
use crate::{Result, StorageError, Store};

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TaskKind {
    Transcribe,
    Translate,
    /// Some passages of a transcript again, with another model.
    Rehear,
    /// A file of video or of sound.
    Render,
    /// Who speaks in a recording, over a text that is already there.
    Voices,
    /// Listening to what a sound is made of, treating it, or writing a part of it.
    Sound,
    /// A voice for each line of a translation.
    Dub,
    /// Suggestions about the writing of a text.
    Review,
    /// What a text is about, and what is in it.
    Study,
    /// The meaning of each stretch, to look for it.
    Index,
    /// A translation that is looked at again and graded.
    Cross,
}

/// A task to put in the queue. The layer it writes in is born with it.
#[derive(Debug, Clone)]
pub struct NewTask {
    pub kind: TaskKind,
    pub media: MediaId,
    pub layer: Option<NewLayer>,
    /// A layer that is already there, for who writes in it.
    pub into: Option<LayerId>,
    pub options: String,
    pub service: Option<String>,
    pub priority: i64,
    pub follows: Option<TaskId>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Task {
    pub id: TaskId,
    pub media: MediaId,
    pub kind: TaskKind,
    /// It waits for this one.
    pub follows: Option<TaskId>,
    /// Where its text goes. A task that makes a file has none.
    pub layer: Option<LayerId>,
    pub state: TaskState,
    pub priority: i64,
    /// What was asked, as who asked wrote it. The storage does not look inside.
    #[serde(skip)]
    pub options: String,
    /// What left this computer, in milliseconds of sound or in letters, and its price in millionths of a dollar.
    pub sent: u64,
    pub spent: u64,
    pub tries: u32,
    /// The code of the last problem.
    pub problem: Option<String>,
    /// The app was closed in the middle of it.
    pub interrupted: bool,
    /// It left the list of tasks, and not its media.
    pub hidden: bool,
    /// The user cleared the history. Only the transcript is left.
    pub forgotten: bool,
    pub created: Moment,
    pub started: Option<Moment>,
    pub finished: Option<Moment>,
    /// Up to where the text is saved, in milliseconds.
    pub saved: u64,
}

const TASK: &str =
    "SELECT t.*, max((SELECT coalesce(max(finish), 0) FROM passages WHERE layer = t.layer),
       (SELECT coalesce(max(finish), 0) FROM segments WHERE layer = t.layer AND t.kind = 'translate')) AS saved FROM tasks t";

fn read(row: &Row<'_>) -> rusqlite::Result<Task> {
    Ok(Task {
        id: parsed(row, "id")?,
        media: parsed(row, "media")?,
        kind: from_word(row, "kind")?,
        follows: parsed_or_none(row, "follows")?,
        layer: parsed_or_none(row, "layer")?,
        state: from_word(row, "state")?,
        priority: row.get("priority")?,
        options: row.get("options")?,
        sent: row.get::<_, i64>("sent")?.unsigned_abs(),
        spent: row.get::<_, i64>("spent")?.unsigned_abs(),
        tries: row.get("tries")?,
        problem: row.get("problem")?,
        interrupted: row.get("interrupted")?,
        hidden: row.get("hidden")?,
        forgotten: row.get("forgotten")?,
        created: Moment(row.get("created")?),
        started: row.get::<_, Option<i64>>("started")?.map(Moment),
        finished: row.get::<_, Option<i64>>("finished")?.map(Moment),
        saved: row.get::<_, i64>("saved")?.unsigned_abs(),
    })
}

fn signed(value: u64) -> Result<i64> {
    i64::try_from(value).map_err(|_| StorageError::Unexpected(value.to_string()))
}

impl NewTask {
    /// The language is written when it is known.
    pub fn transcription(media: MediaId, options: &str, service: Option<&str>, priority: i64) -> Self {
        let layer = NewLayer {
            media,
            kind: LayerKind::Transcript,
            language: "und".into(),
            source: None,
            name: String::new(),
            engine: String::new(),
        };
        let (options, service) = (options.to_owned(), service.map(str::to_owned));
        Self {
            kind: TaskKind::Transcribe,
            media,
            layer: Some(layer),
            into: None,
            options,
            service,
            priority,
            follows: None,
        }
    }
}

fn insert(transaction: &Transaction<'_>, new: &NewTask, now: Moment) -> Result<TaskId> {
    let id = TaskId::new();
    let heard = "SELECT chosen IS NOT NULL FROM media WHERE id = ?1";
    let sound: Option<bool> = transaction.query_row(heard, [new.media.to_string()], |row| row.get(0)).optional()?;
    if sound.ok_or(StorageError::NotFound)? || new.kind != TaskKind::Transcribe {
        let layer = new.layer.as_ref().map(|layer| add_layer(transaction, layer, now)).transpose()?.or(new.into);
        transaction.execute(
            "INSERT INTO tasks (id, media, kind, layer, priority, options, created, service, follows)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                id.to_string(),
                new.media.to_string(),
                word(&new.kind)?,
                layer.map(|layer| layer.to_string()),
                new.priority,
                new.options,
                now.0,
                new.service,
                new.follows.map(|task| task.to_string())
            ],
        )?;
        return Ok(id);
    }
    Err(StorageError::NotFound)
}

impl Store {
    /// Puts a transcription in the queue, with an empty transcript of its own.
    pub fn add_task(&mut self, media: MediaId, options: &str, priority: i64, now: Moment) -> Result<TaskId> {
        Ok(self.add_tasks(&[NewTask::transcription(media, options, None, priority)], now)?[0])
    }

    /// All of them enter or none does.
    pub fn add_tasks(&mut self, tasks: &[NewTask], now: Moment) -> Result<Vec<TaskId>> {
        let transaction = self.connection.transaction()?;
        let ids = tasks.iter().map(|task| insert(&transaction, task, now)).collect::<Result<_>>()?;
        transaction.commit()?;
        Ok(ids)
    }

    pub fn tasks(&self) -> Result<Vec<Task>> {
        let mut statement = self.connection.prepare(&format!("{TASK} ORDER BY t.priority DESC, t.id"))?;
        let rows = statement.query_map([], read)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn task(&self, id: TaskId) -> Result<Task> {
        Ok(self.connection.query_row(&format!("{TASK} WHERE t.id = ?1"), [id.to_string()], read)?)
    }

    /// Takes the next one that can run: its sound is prepared and its project is not in the bin. Two who ask never get the same.
    pub fn take_task(&mut self, now: Moment) -> Result<Option<Task>> {
        let id: Option<String> = self
            .connection
            .query_row(
                "UPDATE tasks SET state = 'running', started = coalesce(started, ?1), problem = NULL, interrupted = 0
                 WHERE id = (SELECT t.id FROM tasks t JOIN media m ON m.id = t.media JOIN projects p ON p.id = m.project
                   WHERE t.state = 'waiting' AND p.deleted IS NULL
                     AND (t.kind NOT IN ('transcribe', 'rehear') OR m.preparation = 'done')
                     AND (t.follows IS NULL OR (SELECT state FROM tasks WHERE id = t.follows) = 'done')
                   ORDER BY t.priority DESC, t.id LIMIT 1)
                 RETURNING id",
                [now.0],
                |row| row.get(0),
            )
            .optional()?;
        id.map(|id| self.task(id.parse()?)).transpose()
    }

    /// Changes the state of a task that is in one of these. A task that moved on meanwhile is not changed, and that is an answer.
    pub fn move_task(&mut self, id: TaskId, from: &[TaskState], to: TaskState, now: Moment) -> Result<()> {
        let state = self.task(id)?.state;
        if !from.contains(&state) {
            return Err(StorageError::NotFound);
        }
        let finished = matches!(to, TaskState::Done | TaskState::Failed | TaskState::Cancelled).then_some(now.0);
        one(self.connection.execute(
            "UPDATE tasks SET state = ?2, finished = ?3 WHERE id = ?1 AND state = ?4",
            params![id.to_string(), word(&to)?, finished, word(&state)?],
        )?)
    }

    /// Writes how much of a task left this computer and what it costs, and adds what is new to the month of its service.
    pub fn set_sent(&mut self, id: TaskId, service: &str, month: Moment, sent: u64, spent: u64) -> Result<()> {
        let transaction = self.connection.transaction()?;
        let sql = "SELECT spent FROM tasks WHERE id = ?1";
        let before: i64 = transaction.query_row(sql, [id.to_string()], |row| row.get(0))?;
        let more = (signed(spent)? - before).max(0);
        let sql = "UPDATE tasks SET sent = max(sent, ?2), spent = spent + ?3 WHERE id = ?1";
        transaction.execute(sql, params![id.to_string(), signed(sent)?, more])?;
        if more > 0 {
            transaction.execute(
                "INSERT INTO usage (service, month, spent) VALUES (?1, ?2, ?3)
                 ON CONFLICT (service, month) DO UPDATE SET spent = spent + excluded.spent",
                params![service, month.0, more],
            )?;
        }
        transaction.commit()?;
        Ok(())
    }

    /// What was spent with a service in a month, in millionths of a dollar.
    pub fn spent(&self, service: &str, month: Moment) -> Result<u64> {
        let sql = "SELECT coalesce(sum(spent), 0) FROM usage WHERE service = ?1 AND month = ?2";
        let sum: i64 = self.connection.query_row(sql, params![service, month.0], |row| row.get(0))?;
        Ok(sum.unsigned_abs())
    }

    /// The steps that waited for this one, when it will not end well. Each one can have its own.
    pub fn drop_followers(&mut self, id: TaskId, now: Moment) -> Result<()> {
        let sql = "WITH RECURSIVE after(id) AS (SELECT id FROM tasks WHERE follows = ?1
             UNION SELECT t.id FROM tasks t JOIN after a ON t.follows = a.id)
           UPDATE tasks SET state = 'cancelled', finished = ?2, problem = 'step-before' WHERE state = 'waiting' AND id IN after";
        self.connection.execute(sql, params![id.to_string(), now.0])?;
        Ok(())
    }

    /// Writes why it did not work, and counts one more try.
    pub fn note_problem(&mut self, id: TaskId, code: &str) -> Result<()> {
        let sql = "UPDATE tasks SET problem = ?2, tries = tries + 1 WHERE id = ?1";
        one(self.connection.execute(sql, params![id.to_string(), code])?)
    }

    /// The tries of before do not count against who asks again by hand.
    pub fn retry_task(&mut self, id: TaskId) -> Result<()> {
        one(self.connection.execute(
            "UPDATE tasks SET state = 'waiting', tries = 0, problem = NULL, finished = NULL, hidden = 0, forgotten = 0
             WHERE id = ?1 AND state IN ('failed', 'cancelled')",
            [id.to_string()],
        )?)
    }

    /// The same task once more, with something new to do.
    pub fn ask_again(&mut self, id: TaskId, options: &str) -> Result<()> {
        one(self.connection.execute(
            "UPDATE tasks SET state = 'waiting', options = ?2, tries = 0, problem = NULL, finished = NULL, started = NULL, hidden = 0,
             forgotten = 0, follows = NULL WHERE id = ?1 AND state IN ('done', 'failed', 'cancelled')",
            params![id.to_string(), options],
        )?)
    }

    pub fn set_priority(&mut self, id: TaskId, priority: i64) -> Result<()> {
        let sql = "UPDATE tasks SET priority = ?2 WHERE id = ?1";
        one(self.connection.execute(sql, params![id.to_string(), priority])?)
    }

    /// At the opening nobody is running yet, so what says it is was cut. It goes back to the queue with all it had saved.
    pub fn recover_tasks(&mut self) -> Result<usize> {
        let sql = "UPDATE tasks SET state = 'waiting', interrupted = 1 WHERE state = 'running'";
        Ok(self.connection.execute(sql, [])?)
    }

    /// Saves what was heard at once: this is what a power cut does not take away.
    pub fn save_passage(&mut self, layer: LayerId, passage: &Passage) -> Result<()> {
        let words =
            serde_json::to_string(&passage.words).map_err(|error| StorageError::Unexpected(error.to_string()))?;
        self.connection.execute(
            "INSERT INTO passages (layer, start, finish, text, silence, words, language) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                layer.to_string(),
                signed(passage.from)?,
                signed(passage.to)?,
                passage.text,
                f64::from(passage.silence),
                words,
                passage.language,
            ],
        )?;
        Ok(())
    }

    pub fn passages(&self, layer: LayerId) -> Result<Vec<Passage>> {
        let mut statement = self.connection.prepare("SELECT * FROM passages WHERE layer = ?1 ORDER BY start, rowid")?;
        let rows = statement.query_map([layer.to_string()], |row| {
            let words: String = row.get("words")?;
            #[allow(clippy::cast_possible_truncation, reason = "it was written from a number of this size")]
            Ok(Passage {
                from: row.get::<_, i64>("start")?.unsigned_abs(),
                to: row.get::<_, i64>("finish")?.unsigned_abs(),
                text: row.get("text")?,
                silence: row.get::<_, f64>("silence")? as f32,
                words: serde_json::from_str(&words).unwrap_or_default(),
                language: row.get("language")?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn layer_language(&self, layer: LayerId) -> Result<Option<String>> {
        let sql = "SELECT language FROM layers WHERE id = ?1";
        Ok(self.connection.query_row(sql, [layer.to_string()], |row| row.get(0)).optional()?)
    }

    /// Takes the finished tasks out of the list. They and what they heard stay with their media.
    pub fn hide_finished(&mut self) -> Result<usize> {
        Ok(self.connection.execute("UPDATE tasks SET hidden = 1 WHERE state IN ('done', 'cancelled')", [])?)
    }

    /// Clears the history. A run that left no text goes away whole. One that did stays as the address of its transcript, without what
    /// was asked for by name nor when it worked.
    pub fn forget_finished(&mut self) -> Result<()> {
        const OVER: &str = "state IN ('done', 'cancelled', 'failed')";
        let transaction = self.connection.transaction()?;
        let empty = "NOT EXISTS (SELECT 1 FROM passages WHERE layer = tasks.layer)
          AND NOT EXISTS (SELECT 1 FROM segments WHERE layer = tasks.layer)";
        // The task goes with its layer, that has nothing.
        transaction.execute(
            &format!("DELETE FROM layers WHERE id IN (SELECT layer FROM tasks WHERE {OVER} AND {empty})"),
            [],
        )?;
        transaction.execute(
            &format!(
                "UPDATE tasks SET hidden = 1, forgotten = 1, started = NULL, finished = NULL, interrupted = 0,
                 options = json_set(options, '$.prompt', '') WHERE {OVER}"
            ),
            [],
        )?;
        transaction.commit()?;
        Ok(())
    }

    pub fn set_language(&mut self, layer: LayerId, language: &str) -> Result<()> {
        let sql = "UPDATE layers SET language = ?2 WHERE id = ?1";
        one(self.connection.execute(sql, params![layer.to_string(), language])?)
    }
}
