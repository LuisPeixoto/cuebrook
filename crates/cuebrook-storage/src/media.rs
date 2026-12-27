use std::collections::HashMap;

use cuebrook_core::{
    AudioTrack, Format, LayerId, Media, MediaId, Millis, Moment, Name, Preparation, Probe, ProjectId, SegmentId,
    Signature, Speaker, SpeakerId, TrackId, Turn, VideoTrack,
};
use rusqlite::types::Type;
use rusqlite::{Row, Transaction, params};

use crate::library::{from_word, name, one, parsed, parsed_or_none, touch, word};
use crate::{Result, StorageError, Store};

/// A file that was examined and accepted.
#[derive(Debug, Clone)]
pub struct NewMedia {
    pub name: Name,
    pub path: String,
    pub size: u64,
    pub modified: Moment,
    pub signature: Signature,
    pub format: Format,
    pub probe: Probe,
    /// The stream picked for transcription; the first one when nobody chose.
    pub stream: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct StoredTrack {
    pub id: TrackId,
    #[serde(flatten)]
    pub track: AudioTrack,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaEntry {
    pub media: Media,
    pub tracks: Vec<StoredTrack>,
}

fn json<T: serde::Serialize>(value: &T) -> Result<String> {
    serde_json::to_string(value).map_err(|error| StorageError::Unexpected(error.to_string()))
}

fn from_json<T: serde::de::DeserializeOwned>(text: &str) -> rusqlite::Result<T> {
    serde_json::from_str(text)
        .map_err(|error| rusqlite::Error::FromSqlConversionFailure(0, Type::Text, Box::new(error)))
}

/// SQLite only has signed numbers. A file larger than 8 million terabytes can wait.
fn signed(value: u64) -> Result<i64> {
    i64::try_from(value).map_err(|_| StorageError::Unexpected(value.to_string()))
}

fn read_media(row: &Row<'_>) -> rusqlite::Result<Media> {
    let video: Option<String> = row.get("video")?;
    let duration: Option<i64> = row.get("duration")?;
    Ok(Media {
        id: parsed(row, "id")?,
        project: parsed(row, "project")?,
        name: name(row)?,
        path: row.get("path")?,
        size: row.get::<_, i64>("size")?.unsigned_abs(),
        modified: Moment(row.get("modified")?),
        signature: Signature(row.get("signature")?),
        format: from_word(row, "format")?,
        probe: Probe {
            container: row.get("container")?,
            duration: duration.map(|value| Millis(value.unsigned_abs())),
            audio: Vec::new(),
            video: video.as_deref().map(from_json::<VideoTrack>).transpose()?,
            // A protected file is never accepted, so one that is here is not.
            protected: false,
        },
        chosen: parsed_or_none(row, "chosen")?,
        preparation: from_word(row, "preparation")?,
        created: Moment(row.get("created")?),
    })
}

fn insert(transaction: &Transaction<'_>, project: ProjectId, new: &NewMedia, now: Moment) -> Result<MediaId> {
    let id = MediaId::new();
    let tracks: Vec<_> = new.probe.audio.iter().map(|track| (TrackId::new(), track)).collect();
    let chosen = match new.stream {
        Some(stream) => {
            tracks.iter().find(|(_, track)| track.stream == stream).ok_or(StorageError::NotFound).map(Some)?
        }
        None => tracks.first(),
    };
    transaction.execute(
        "INSERT INTO media (id, project, name, path, size, modified, signature, format, container, duration, video,
           chosen, created) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
        params![
            id.to_string(),
            project.to_string(),
            new.name.as_str(),
            new.path,
            signed(new.size)?,
            new.modified.0,
            new.signature.0,
            word(&new.format)?,
            new.probe.container,
            new.probe.duration.map(|value| signed(value.0)).transpose()?,
            new.probe.video.as_ref().map(json).transpose()?,
            chosen.map(|(id, _)| id.to_string()),
            now.0
        ],
    )?;
    for (track, details) in &tracks {
        transaction.execute(
            "INSERT INTO audio_tracks (id, media, stream, details) VALUES (?1, ?2, ?3, ?4)",
            params![track.to_string(), id.to_string(), details.stream, json(details)?],
        )?;
    }
    Ok(id)
}

impl Store {
    /// All the files enter or none does.
    pub fn add_media(&mut self, project: ProjectId, files: &[NewMedia], now: Moment) -> Result<Vec<MediaId>> {
        let transaction = self.connection.transaction()?;
        touch(&transaction, project, now)?;
        let ids = files.iter().map(|file| insert(&transaction, project, file, now)).collect::<Result<_>>()?;
        transaction.commit()?;
        Ok(ids)
    }

    pub fn media(&self, project: ProjectId) -> Result<Vec<MediaEntry>> {
        let mut statement = self.connection.prepare("SELECT * FROM media WHERE project = ?1 ORDER BY id")?;
        let found = statement.query_map([project.to_string()], read_media)?.collect::<rusqlite::Result<Vec<_>>>()?;
        found.into_iter().map(|media| self.with_tracks(media)).collect()
    }

    pub fn one_media(&self, id: MediaId) -> Result<MediaEntry> {
        let media = self.connection.query_row("SELECT * FROM media WHERE id = ?1", [id.to_string()], read_media)?;
        self.with_tracks(media)
    }

    /// What an interrupted import left to prepare, in every project.
    pub fn waiting(&self) -> Result<Vec<MediaId>> {
        let sql = "SELECT m.id FROM media m JOIN projects p ON p.id = m.project
          WHERE m.preparation = 'waiting' AND p.deleted IS NULL ORDER BY m.id";
        let mut statement = self.connection.prepare(sql)?;
        let rows = statement.query_map([], |row| parsed(row, "id"))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn with_tracks(&self, mut media: Media) -> Result<MediaEntry> {
        let sql = "SELECT id, details FROM audio_tracks WHERE media = ?1 ORDER BY stream";
        let mut statement = self.connection.prepare_cached(sql)?;
        let tracks = statement
            .query_map([media.id.to_string()], |row| {
                Ok(StoredTrack { id: parsed(row, "id")?, track: from_json(&row.get::<_, String>("details")?)? })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        media.probe.audio = tracks.iter().map(|stored| stored.track.clone()).collect();
        Ok(MediaEntry { media, tracks })
    }

    /// Asks for the working files again, in the ones that are not being prepared already.
    pub fn prepare_again(&mut self, id: MediaId) -> Result<()> {
        self.set_preparation(id, Preparation::Waiting)
    }

    /// Says how the preparation of a track ended. When another track was chosen meanwhile, the answer is about the old one and
    /// changes nothing.
    pub fn finish_preparation(&mut self, id: MediaId, track: Option<TrackId>, state: Preparation) -> Result<()> {
        self.connection.execute(
            "UPDATE media SET preparation = ?3 WHERE id = ?1 AND chosen IS ?2",
            params![id.to_string(), track.map(|track| track.to_string()), word(&state)?],
        )?;
        Ok(())
    }

    /// Every media, to know which working files belong to someone.
    pub fn media_ids(&self) -> Result<Vec<(ProjectId, MediaId)>> {
        let mut statement = self.connection.prepare("SELECT id, project FROM media")?;
        let rows = statement.query_map([], |row| Ok((parsed(row, "project")?, parsed(row, "id")?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn media_paths(&self) -> Result<Vec<String>> {
        let mut statement = self.connection.prepare("SELECT path FROM media")?;
        let rows = statement.query_map([], |row| row.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn set_preparation(&mut self, id: MediaId, preparation: Preparation) -> Result<()> {
        let sql = "UPDATE media SET preparation = ?2 WHERE id = ?1";
        one(self.connection.execute(sql, params![id.to_string(), word(&preparation)?])?)
    }

    /// The working files belong to one track, so another choice means preparing again.
    pub fn choose_track(&mut self, id: MediaId, track: TrackId, now: Moment) -> Result<()> {
        let project = self.one_media(id)?.media.project;
        let transaction = self.connection.transaction()?;
        one(transaction.execute(
            "UPDATE media SET chosen = ?2, preparation = 'waiting'
             WHERE id = ?1 AND EXISTS (SELECT 1 FROM audio_tracks WHERE id = ?2 AND media = ?1)",
            params![id.to_string(), track.to_string()],
        )?)?;
        touch(&transaction, project, now)?;
        transaction.commit()?;
        Ok(())
    }

    /// The same file in another place. Who calls has already compared the signature.
    pub fn relink(&mut self, id: MediaId, path: &str, modified: Moment) -> Result<()> {
        // What failed because the file was away is tried again; what was ready stays ready.
        let sql = "UPDATE media SET path = ?2, modified = ?3,
          preparation = CASE preparation WHEN 'failed' THEN 'waiting' ELSE preparation END WHERE id = ?1";
        one(self.connection.execute(sql, params![id.to_string(), path, modified.0])?)
    }

    pub fn remove_media(&mut self, id: MediaId, now: Moment) -> Result<()> {
        let project = self.one_media(id)?.media.project;
        let transaction = self.connection.transaction()?;
        transaction.execute("DELETE FROM media WHERE id = ?1", [id.to_string()])?;
        touch(&transaction, project, now)?;
        transaction.commit()?;
        Ok(())
    }

    /// The name in the project. The file of the person keeps its own.
    pub fn rename_media(&mut self, id: MediaId, name: &Name) -> Result<()> {
        let sql = "UPDATE media SET name = ?2 WHERE id = ?1";
        one(self.connection.execute(sql, params![id.to_string(), name.as_str()])?)
    }

    /// A copy with its own ids, active and out of the bin. Working files are prepared again for it.
    pub fn duplicate_project(&mut self, id: ProjectId, name: &Name, now: Moment) -> Result<ProjectId> {
        let entries = self.media(id)?;
        let copy = ProjectId::new();
        let transaction = self.connection.transaction()?;
        one(transaction.execute(
            "INSERT INTO projects (id, folder, name, description, language, created, changed)
             SELECT ?2, folder, ?3, description, language, ?4, ?4 FROM projects WHERE id = ?1",
            params![id.to_string(), copy.to_string(), name.as_str(), now.0],
        )?)?;
        transaction.execute(
            "INSERT INTO project_tags (project, tag) SELECT ?2, tag FROM project_tags WHERE project = ?1",
            params![id.to_string(), copy.to_string()],
        )?;
        for MediaEntry { media, tracks } in entries {
            let stream = tracks.iter().find(|track| Some(track.id) == media.chosen).map(|track| track.track.stream);
            let old = media.id;
            let new = NewMedia {
                name: media.name,
                path: media.path,
                size: media.size,
                modified: media.modified,
                signature: media.signature,
                format: media.format,
                probe: media.probe,
                stream,
            };
            let media = insert(&transaction, copy, &new, now)?;
            copy_layers(&transaction, old, media)?;
        }
        transaction.commit()?;
        Ok(copy)
    }
}

fn copy_layers(transaction: &Transaction<'_>, from: MediaId, to: MediaId) -> Result<()> {
    let mut statement = transaction.prepare("SELECT id, source FROM layers WHERE media = ?1 ORDER BY id")?;
    let layers = statement
        .query_map([from.to_string()], |row| {
            Ok((parsed::<LayerId>(row, "id")?, parsed_or_none::<LayerId>(row, "source")?, LayerId::new()))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let copy_of =
        |old: Option<LayerId>| layers.iter().find(|(id, ..)| Some(*id) == old).map(|(.., new)| new.to_string());
    for (old, _, new) in &layers {
        transaction.execute(
            "INSERT INTO layers (id, media, kind, language, name, engine, chosen, created)
             SELECT ?2, ?3, kind, language, name, engine, chosen, created FROM layers WHERE id = ?1",
            params![old.to_string(), new.to_string(), to.to_string()],
        )?;
        transaction.execute(
            "INSERT INTO passages (layer, start, finish, text, silence, words, language)
             SELECT ?2, start, finish, text, silence, words, language FROM passages WHERE layer = ?1 ORDER BY rowid",
            params![old.to_string(), new.to_string()],
        )?;
    }
    // The segments get ids of their own too, and a translation goes on pointing to the copy of what it translates.
    let mut names = HashMap::new();
    let mut texts = Vec::new();
    for (old, _, new) in &layers {
        let segments = crate::text::segments(transaction, *old)?;
        names.extend(segments.iter().map(|one| (one.id, SegmentId::new())));
        texts.push((*new, segments));
    }
    let mut faces = HashMap::new();
    for (speaker, created) in crate::text::speakers(transaction, from)? {
        let copy = Speaker { id: SpeakerId::new(), ..speaker.clone() };
        faces.insert(speaker.id, copy.id);
        crate::text::save_speaker(transaction, to, &copy, created)?;
    }
    transaction.execute(
        "UPDATE media SET sound = (SELECT sound FROM media WHERE id = ?1) WHERE id = ?2",
        [from.to_string(), to.to_string()],
    )?;
    let turns = crate::voices::turns(transaction, from)?;
    let turns: Vec<_> =
        turns.into_iter().filter_map(|turn| Some(Turn { speaker: *faces.get(&turn.speaker)?, ..turn })).collect();
    crate::voices::put_turns(transaction, to, &turns)?;
    for (new, mut segments) in texts {
        for one in &mut segments {
            one.id = names[&one.id];
            one.speaker = one.speaker.and_then(|id| faces.get(&id).copied());
            one.source = one.source.and_then(|id| names.get(&id).copied());
        }
        crate::text::put(transaction, new, &segments)?;
    }
    for (_, source, new) in &layers {
        let sql = "UPDATE layers SET source = ?2 WHERE id = ?1";
        transaction.execute(sql, params![new.to_string(), copy_of(*source)])?;
    }
    Ok(())
}
