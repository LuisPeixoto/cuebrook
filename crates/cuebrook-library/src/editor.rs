use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{BufWriter, Write as _};
use std::sync::atomic::AtomicBool;

use cuebrook_audio::Source;
use cuebrook_core::edit::realign;
use cuebrook_core::find::{Piece, Query, find_all, pieces, replace_all};
use cuebrook_core::{
    LayerId, MediaId, Millis, Origin, ProjectId, Role, Segment, SegmentId, Shelf, Speaker, SpeakerId, TaskId, Word,
    base_language,
};
use cuebrook_engine::{Heard, Request};
use cuebrook_storage::{Edit, Found, NewTask, Task, TaskKind};
use serde::{Deserialize, Serialize};

use crate::queue::Runner;
use crate::subtitles::language_of;
use crate::{Change, Event, Library, Options, Problem, Result, lock, now, work_dir};

/// A segment that has what was looked for.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Match {
    #[serde(flatten)]
    pub found: Found,
    pub pieces: Vec<Piece>,
}

/// A file, for who searches by its name.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Named {
    pub media: MediaId,
    pub name: String,
    pub project: ProjectId,
    pub project_name: String,
    pub duration: Option<Millis>,
}

/// Where to look.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase", tag = "in", content = "id")]
pub enum Place {
    Layer(LayerId),
    Project(ProjectId),
    Everything,
}

/// What a passage said at two moments.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Difference {
    pub id: SegmentId,
    pub from: u64,
    pub before: Option<String>,
    pub after: Option<String>,
}

/// What a task that hears a stretch again was asked.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Rehear {
    #[serde(flatten)]
    options: Options,
    from: u64,
    to: u64,
    ids: Vec<SegmentId>,
    /// The text stays, and only the time of its words is what was heard.
    #[serde(default)]
    align: bool,
}

/// Heard before and after a stretch, so its first and last words are whole.
const MARGIN: u64 = 200;
/// The colours of the design system. More people than this share them.
pub(crate) const TONES: u8 = 6;

impl Runner {
    pub(crate) fn rehear(&self, task: &Task, cancel: &AtomicBool) -> Result<()> {
        let layer = task.layer.ok_or(Problem::NotFound)?;
        let asked: Rehear =
            serde_json::from_str(&task.options).map_err(|_| Problem::Unexpected("task: options".into()))?;
        let entry = lock(&self.store).one_media(task.media)?;
        let chosen = self.engines.choose(&asked.options)?;
        let start = asked.from.saturating_sub(MARGIN);
        let audio = self.sound(task);
        let light = cuebrook_media::light_copy(&work_dir(&self.dir, entry.media.project, task.media));
        cut(&light, start, asked.to + MARGIN, &audio)?;
        let request = Request {
            many: None,
            model: chosen.model,
            audio,
            voice: chosen.voice,
            language: asked.options.language.clone(),
            prompt: asked.options.prompt.clone(),
            threads: self.threads(),
            beam: asked.options.beam,
            offset: 0,
        };
        let mut heard = Vec::new();
        chosen.engine.transcribe(&request, cancel, &mut |one| {
            if let Heard::Passage(passage) = one {
                heard.push(passage);
            }
        })?;
        if cancel.load(std::sync::atomic::Ordering::Relaxed) {
            return Err(Problem::Cancelled);
        }
        let mut store = lock(&self.store);
        let old: Vec<_> = store.segments(layer)?.into_iter().filter(|one| asked.ids.contains(&one.id)).collect();
        // Someone changed or removed them meanwhile, and what a person did is worth more.
        if old.len() != asked.ids.len() || old.iter().any(|one| one.locked) {
            return Err(Problem::NotFound);
        }
        let place = |at: u64| (at + start).clamp(asked.from, asked.to);
        if asked.align {
            let words: Vec<_> = heard
                .into_iter()
                .flat_map(|passage| passage.words)
                .map(|word| Word { from: place(word.from), to: place(word.to), ..word })
                .collect();
            let new: Vec<_> = old.iter().filter_map(|one| aligned(one, &words)).collect();
            if new.is_empty() {
                return Err(Problem::NoText);
            }
            let ids: Vec<_> = new.iter().map(|one| one.id).collect();
            store.change_text(layer, "align", &ids, &new, now())?;
            drop(store);
            (self.tell)(Event::Text { layer });
            return Ok(());
        }
        let new: Vec<_> = heard
            .into_iter()
            .filter(|passage| !passage.text.trim().is_empty())
            .map(|passage| {
                let (from, to) = (place(passage.from), place(passage.to));
                let speaker = old.iter().rev().find(|one| one.from <= from).or(old.first()).and_then(|one| one.speaker);
                let words = passage.words.into_iter().map(|mut word| {
                    (word.from, word.to) = (place(word.from), place(word.to));
                    word
                });
                Segment {
                    words: words.collect(),
                    speaker,
                    ..Segment::new(from, to.max(from + 1), &passage.text, Origin::Machine)
                }
            })
            .collect();
        if new.is_empty() {
            return Err(Problem::NoText);
        }
        store.change_text(layer, "rehear", &asked.ids, &new, now())?;
        drop(store);
        (self.tell)(Event::Text { layer });
        Ok(())
    }
}

/// The text of a segment over the times that were heard. None when nothing was heard there.
fn aligned(one: &Segment, heard: &[Word]) -> Option<Segment> {
    let inside = |word: &&Word| (one.from..one.to).contains(&word.from.midpoint(word.to));
    let words: Vec<_> = heard.iter().filter(inside).cloned().collect();
    if words.is_empty() {
        return None;
    }
    let text = words.iter().map(|word| word.text.as_str()).collect();
    let over = Segment { text, words, ..one.clone() };
    Some(Segment { words: realign(&over, &one.text), ..one.clone() })
}

/// A stretch of the light copy as an engine reads it.
fn cut(light: &std::path::Path, from: u64, to: u64, out: &std::path::Path) -> Result<()> {
    let missing = |_| Problem::Unexpected("sound: not read".into());
    let mut source = Source::open(light).map_err(missing)?;
    source.seek(from);
    let mut file = BufWriter::new(File::create(out)?);
    let mut left = usize::try_from((to - from) * 16).unwrap_or(usize::MAX);
    while let Some(block) = source.block().filter(|_| left > 0) {
        for sample in block.iter().take(left) {
            #[allow(clippy::cast_possible_truncation, reason = "it is clamped to the size")]
            let value = (sample * 32_768.0).round().clamp(-32_768.0, 32_767.0) as i16;
            file.write_all(&value.to_le_bytes())?;
        }
        left = left.saturating_sub(block.len());
    }
    Ok(file.flush()?)
}

impl Library {
    /// Where a text is, in a file, in a project or in everything.
    pub fn find(&self, place: Place, query: &Query) -> Result<Vec<Match>> {
        const MOST: usize = 2_000;
        let store = self.store();
        let layers: Vec<_> = match place {
            Place::Layer(layer) => vec![layer],
            Place::Project(project) => {
                let media = store.media(project)?;
                let layers = media
                    .iter()
                    .map(|entry| store.layers(entry.media.id))
                    .collect::<std::result::Result<Vec<_>, _>>()?;
                // What was said, and not its translations: those have words of their own.
                layers
                    .into_iter()
                    .flatten()
                    .filter(|one| one.chosen && one.source.is_none())
                    .map(|one| one.id)
                    .collect()
            }
            Place::Everything => {
                let found = store.search(&query.text, None, 200)?;
                let shown = |found: Found| {
                    let pieces = pieces(&found.segment.text, &Query { whole: false, case: false, ..query.clone() });
                    let whole = vec![Piece { text: found.segment.text.clone(), hit: false }];
                    Match { pieces: pieces.unwrap_or(whole), found }
                };
                return Ok(found.into_iter().map(shown).collect());
            }
        };
        let mut out = Vec::new();
        for id in layers {
            let layer = store.layer(id)?;
            let media = store.one_media(layer.media)?.media;
            let project = store.project(media.project)?;
            for segment in store.segments(id)? {
                if let Some(pieces) = pieces(&segment.text, query) {
                    let found = Found {
                        segment,
                        layer: id,
                        kind: layer.kind,
                        language: layer.language.clone(),
                        media: media.id,
                        media_name: media.name.clone().into(),
                        project: project.id,
                        project_name: project.name.clone().into(),
                    };
                    out.push(Match { found, pieces });
                    if out.len() == MOST {
                        return Ok(out);
                    }
                }
            }
        }
        Ok(out)
    }

    /// The files that have these letters in their name, in the projects that are open to work.
    pub fn named(&self, text: &str) -> Result<Vec<Named>> {
        let query = Query { text: text.to_owned(), case: false, whole: false, similar: false };
        let store = self.store();
        let mut out = Vec::new();
        for summary in store.projects()? {
            let project = summary.project;
            if project.shelf != Shelf::Active {
                continue;
            }
            for media in store.media(project.id)?.into_iter().map(|entry| entry.media) {
                if !find_all(media.name.as_str(), &query).is_empty() {
                    out.push(Named {
                        media: media.id,
                        name: media.name.into(),
                        project: project.id,
                        project_name: project.name.as_str().to_owned(),
                        duration: media.probe.duration,
                    });
                }
            }
        }
        Ok(out)
    }

    /// Puts another text in every place of these segments. In each file it is one change, that is undone at once. Says how many segments
    /// changed. The ones that are locked stay.
    pub fn replace(&self, query: &Query, with: &str, segments: &[(LayerId, SegmentId)]) -> Result<usize> {
        let mut layers: HashMap<LayerId, HashSet<SegmentId>> = HashMap::new();
        for (layer, id) in segments {
            layers.entry(*layer).or_default().insert(*id);
        }
        let mut count = 0;
        for (layer, ids) in layers {
            let texts: Vec<_> = self
                .store()
                .segments(layer)?
                .into_iter()
                .filter(|one| ids.contains(&one.id) && !one.locked)
                .map(|one| (one.id, replace_all(&one.text, query, with), one.text))
                .filter(|(_, new, old)| new != old)
                .map(|(id, new, _)| (id, new))
                .collect();
            if !texts.is_empty() {
                count += texts.len();
                self.change_text(layer, &Change::WriteAll { texts })?;
            }
        }
        Ok(count)
    }

    /// The passages that are in another language than the one of the text. A short one says too little to be sure, and is not here.
    pub fn other_languages(&self, layer: LayerId) -> Result<Vec<(SegmentId, String)>> {
        let store = self.store();
        let main = store.layer(layer)?.language;
        let list = store.segments(layer)?;
        drop(store);
        let long = list.iter().filter(|one| one.text.chars().count() >= 24);
        let found = long.filter_map(|one| Some((one.id, language_of(std::iter::once(one.text.as_str()))?)));
        Ok(found.filter(|(_, language)| base_language(language) != base_language(&main)).collect())
    }

    pub fn edits(&self, layer: LayerId) -> Result<Vec<Edit>> {
        Ok(self.store().edits(layer, 500)?)
    }

    /// How a text was right after a change, or before all of them.
    fn text_at(&self, layer: LayerId, edit: Option<i64>) -> Result<Vec<Segment>> {
        let store = self.store();
        let mut now: HashMap<_, _> = store.segments(layer)?.into_iter().map(|one| (one.id, one)).collect();
        for one in store.edits(layer, u32::MAX)? {
            if one.undone {
                continue;
            }
            if edit.is_some_and(|edit| one.id <= edit) {
                break;
            }
            one.after.iter().for_each(|new| drop(now.remove(&new.id)));
            now.extend(one.before.into_iter().map(|old| (old.id, old)));
        }
        let mut list: Vec<_> = now.into_values().collect();
        list.sort_by_key(|one| (one.from, one.to, one.id));
        Ok(list)
    }

    /// What is different between two moments of a text. None is what the engine heard, and the last one is now.
    pub fn differences(&self, layer: LayerId, before: Option<i64>, after: Option<i64>) -> Result<Vec<Difference>> {
        let old = self.text_at(layer, before)?;
        let new = match after {
            Some(edit) => self.text_at(layer, Some(edit))?,
            None => self.store().segments(layer)?,
        };
        let text = |list: &[Segment]| -> HashMap<_, _> {
            list.iter().map(|one| (one.id, (one.from, one.text.clone()))).collect()
        };
        let (old, new) = (text(&old), text(&new));
        let mut out: Vec<_> = old
            .keys()
            .chain(new.keys().filter(|id| !old.contains_key(id)))
            .filter_map(|id| {
                let (before, after) = (old.get(id), new.get(id));
                let same = before.map(|(_, text)| text) == after.map(|(_, text)| text);
                let from = after.or(before)?.0;
                let text = |one: Option<&(u64, String)>| one.map(|(_, text)| text.clone());
                (!same).then(|| Difference { id: *id, from, before: text(before), after: text(after) })
            })
            .collect();
        out.sort_by_key(|one| one.from);
        Ok(out)
    }

    /// Brings back a text as it was, or only one stretch of it. It is one more change, so it can be undone too.
    pub fn restore_text(&self, layer: LayerId, edit: Option<i64>, only: Option<SegmentId>) -> Result<()> {
        let old = self.text_at(layer, edit)?;
        let mut store = self.store();
        let now_there = store.segments(layer)?;
        let there: HashMap<_, _> = now_there.iter().map(|one| (one.id, one)).collect();
        let back: HashMap<_, _> = old.iter().map(|one| (one.id, one)).collect();
        let mut out: Vec<_> = now_there.iter().filter(|one| back.get(&one.id) != Some(one)).collect();
        let mut into: Vec<_> = old.iter().filter(|one| there.get(&one.id) != Some(one)).collect();
        if let Some(id) = only {
            let mut stretch = out
                .iter()
                .chain(&into)
                .filter(|one| one.id == id)
                .map(|one| (one.from, one.to))
                .reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)))
                .ok_or(Problem::NotFound)?;
            // A passage that was cut or joined comes back with everything it touched, or its words would be there twice.
            loop {
                let wider = out
                    .iter()
                    .chain(&into)
                    .filter(|one| one.from < stretch.1 && one.to > stretch.0)
                    .fold(stretch, |all, one| (all.0.min(one.from), all.1.max(one.to)));
                if wider == stretch {
                    break;
                }
                stretch = wider;
            }
            let inside = |one: &&Segment| one.id == id || (one.from < stretch.1 && one.to > stretch.0);
            out.retain(inside);
            into.retain(inside);
        }
        let out: Vec<_> = out.into_iter().map(|one| one.id).collect();
        let into: Vec<_> = into.into_iter().cloned().collect();
        if !out.is_empty() || !into.is_empty() {
            store.change_text(layer, "restore", &out, &into, now())?;
            drop(store);
            (self.tell)(Event::Text { layer });
        }
        Ok(())
    }

    /// The light copy of a file, to be heard. When it was lost, it is made again.
    pub fn light_sound(&self, media: MediaId) -> Result<std::path::PathBuf> {
        let entry = self.store().one_media(media)?;
        let dir = work_dir(&self.dir, entry.media.project, media);
        if entry.media.chosen.is_none() || entry.media.preparation != cuebrook_core::Preparation::Done {
            return Err(Problem::SoundNotReady);
        }
        if !cuebrook_media::prepared(&dir) {
            self.prepare_again(media)?;
            return Err(Problem::SoundNotReady);
        }
        Ok(cuebrook_media::light_copy(&dir))
    }

    /// Hears these passages again, with another model or in another language. What comes takes their place, and can be undone.
    pub fn hear_again(&self, layer: LayerId, ids: &[SegmentId], options: &Options) -> Result<TaskId> {
        self.hear(layer, ids, options, false)
    }

    /// Hears these passages again only to know when each word of their text is said.
    pub fn align(&self, layer: LayerId, ids: &[SegmentId], options: &Options) -> Result<TaskId> {
        self.hear(layer, ids, options, true)
    }

    fn hear(&self, layer: LayerId, ids: &[SegmentId], options: &Options, align: bool) -> Result<TaskId> {
        let (media, list) = {
            let store = self.store();
            let found = store.layer(layer)?;
            let ids: HashSet<_> = ids.iter().collect();
            let list: Vec<_> = store.segments(layer)?.into_iter().filter(|one| ids.contains(&one.id)).collect();
            (found.media, list)
        };
        let (Some(first), Some(to)) = (list.first(), list.iter().map(|one| one.to).max()) else {
            return Err(Problem::NotFound);
        };
        if list.iter().any(|one| one.locked) {
            return Err(Problem::Locked);
        }
        let asked = Rehear {
            options: options.clone(),
            from: first.from,
            to,
            ids: list.iter().map(|one| one.id).collect(),
            align,
        };
        let task = NewTask {
            kind: TaskKind::Rehear,
            layer: None,
            into: Some(layer),
            options: serde_json::to_string(&asked).map_err(|_| Problem::Unexpected("task: options".into()))?,
            // Someone is waiting for it, looking at the screen.
            priority: 1_000,
            ..NewTask::transcription(media, "", options.service.as_deref(), 0)
        };
        let id = self.store().add_tasks(&[task], now())?[0];
        self.tasks_changed();
        Ok(id)
    }

    pub fn speakers(&self, media: MediaId) -> Result<Vec<Speaker>> {
        Ok(self.store().speakers(media)?)
    }

    pub fn save_speaker(&self, media: MediaId, speaker: &Speaker) -> Result<()> {
        let name: String = speaker.name.trim().chars().take(120).collect();
        if name.is_empty() || name.chars().any(char::is_control) {
            return Err(Problem::Refused(cuebrook_core::Refusal::NameEmpty));
        }
        let speaker = Speaker { name, tone: speaker.tone.clamp(1, TONES), ..speaker.clone() };
        self.change(|store, now| store.save_speaker(media, &speaker, now))
    }

    /// A new speaker, in the first colour that nobody has.
    pub fn new_speaker(&self, media: MediaId, name: &str) -> Result<SpeakerId> {
        let used: HashSet<_> = self.speakers(media)?.into_iter().map(|one| one.tone).collect();
        let tone = (1..=TONES).find(|tone| !used.contains(tone)).unwrap_or(1);
        let speaker = Speaker { id: SpeakerId::new(), name: name.to_owned(), role: Role::Guest, tone };
        self.save_speaker(media, &speaker)?;
        Ok(speaker.id)
    }

    /// Everything that one said becomes of the other, in every text of the file, and the first one leaves.
    pub fn merge_speakers(&self, media: MediaId, from: SpeakerId, into: SpeakerId) -> Result<()> {
        if from == into {
            return Ok(());
        }
        let layers = self.store().layers(media)?;
        for layer in layers {
            let said: Vec<_> = self
                .store()
                .segments(layer.id)?
                .into_iter()
                .filter(|one| one.speaker == Some(from))
                .map(|one| one.id)
                .collect();
            if !said.is_empty() {
                self.change_text(layer.id, &Change::Speaker { ids: said, speaker: Some(into) })?;
            }
        }
        self.change(|store, _| {
            store.move_turns(from, into)?;
            store.remove_speaker(from)
        })
    }
}
