//! Looking for what was said without its words. The meanings are made and kept in this computer.

use std::sync::atomic::AtomicBool;

use cuebrook_core::{LayerId, MediaId, ProjectId, Segment, SegmentId, TaskId};
use cuebrook_language::{Ask, Reply, Room, Writer};
use cuebrook_storage::{Meaning, Study, Task, TaskKind};
use serde::Serialize;

use crate::queue::Runner;
use crate::review::stamp;
use crate::{Event, Library, Problem, Result, lock, now};

/// The program, the model of meaning and the cores to use.
pub struct Sense {
    pub writer: Writer,
    pub model: std::path::PathBuf,
    pub threads: usize,
}

pub(crate) const SENSE: &str = "embeddinggemma-2";
const PART: &str = "meanings";
/// Of the form of the text and of what the model understands. Another one is another index.
const MADE: &str = "embeddinggemma-2, 768";
/// Fewer letters say too little by themselves, and go with the ones that come after.
const SHORTEST: usize = 45;
/// Tokens. A longer passage is understood by its start.
const CONTEXT: usize = 1_024;
/// What this model gives to a question and a text that have nothing to do with each other, measured with recordings in two languages.
const USUAL: f64 = 0.64;
/// How much nearer than the others a stretch has to be.
const LEAST: f32 = 0.05;
const NEAR: f32 = 0.08;
const VERY: f32 = 0.12;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Nearness {
    Very,
    Near,
    Related,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NearView {
    pub layer: LayerId,
    pub segment: SegmentId,
    pub from: u64,
    pub to: u64,
    pub text: String,
    pub speaker: Option<cuebrook_core::SpeakerId>,
    pub language: String,
    pub reviewed: bool,
    pub media: MediaId,
    pub media_name: String,
    pub project: ProjectId,
    pub project_name: String,
    pub near: Nearness,
}

/// The state of the index.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IndexView {
    /// Texts of the library, and how many are in the index as they are now.
    pub texts: usize,
    pub ready: usize,
    pub bytes: u64,
}

impl Sense {
    /// The meaning of each text, with numbers small enough to keep many.
    fn read(&self, texts: &[String], cancel: &AtomicBool, told: &mut dyn FnMut(usize)) -> Result<Vec<Vec<i8>>> {
        let asks: Vec<_> = texts.iter().map(|text| Ask::Embed { text: text.clone() }).collect();
        let room = Room { threads: self.threads, context: CONTEXT, vectors: true };
        let mut out = vec![Vec::new(); texts.len()];
        self.writer.ask(&self.model, &asks, room, cancel, &mut |at, reply| {
            if let (Reply::Vector(vector), Some(place)) = (reply, out.get_mut(at)) {
                *place = small(&vector);
                told(at + 1);
            }
        })?;
        if out.iter().any(Vec::is_empty) { Err(Problem::EngineFailed) } else { Ok(out) }
    }
}

fn small(vector: &[f32]) -> Vec<i8> {
    let most = vector.iter().fold(1e-9_f32, |most, one| most.max(one.abs()));
    #[allow(clippy::cast_possible_truncation, reason = "it is between -127 and 127")]
    vector.iter().map(|one| (one / most * 127.0).round() as i8).collect()
}

/// Passages, with the short ones together with the next.
fn stretches(segments: &[Segment]) -> Vec<(SegmentId, u64, u64, String)> {
    let mut out: Vec<(SegmentId, u64, u64, String)> = Vec::new();
    let mut open: Option<(SegmentId, u64, u64, String)> = None;
    for one in segments.iter().filter(|one| !one.text.trim().is_empty()) {
        let next = match open.take() {
            Some((id, from, _, text)) => (id, from, one.to, format!("{text} {}", one.text.trim())),
            None => (one.id, one.from, one.to, one.text.trim().to_owned()),
        };
        if next.3.chars().count() >= SHORTEST { out.push(next) } else { open = Some(next) }
    }
    out.extend(open);
    out
}

impl Runner {
    pub(crate) fn index(&self, task: &Task, cancel: &AtomicBool) -> Result<()> {
        let layer = task.layer.ok_or(Problem::NotFound)?;
        let (segments, language) = {
            let mut store = lock(&self.store);
            store.begin_text(layer)?;
            (store.segments(layer)?, store.layer(layer)?.language)
        };
        let list = stretches(&segments);
        let texts: Vec<_> = list.iter().map(|(.., text)| format!("title: none | text: {text}")).collect();
        let vectors = self.engines.sense(self.threads())?.read(&texts, cancel, &mut |done| {
            if done % 8 == 0 {
                self.told(task, done, texts.len());
            }
        })?;
        let meanings: Vec<_> = list
            .into_iter()
            .zip(vectors)
            .map(|((segment, from, to, _), vector)| Meaning { segment, from, to, vector })
            .collect();
        let study = Study {
            part: PART.into(),
            body: "{}".into(),
            stamp: stamp(&segments),
            engine: MADE.into(),
            language,
            created: now(),
        };
        let mut store = lock(&self.store);
        store.set_meanings(layer, &meanings)?;
        store.save_study(layer, &study)?;
        drop(store);
        (self.tell)(Event::Text { layer });
        Ok(())
    }
}

impl Library {
    /// The texts of the library that are not in the index as they are now, and all of them.
    fn unread(&self) -> Result<(Vec<LayerId>, usize)> {
        let projects: Vec<_> = {
            let store = self.store();
            let all = store.projects()?;
            all.into_iter()
                .filter(|one| {
                    one.project.shelf == cuebrook_core::Shelf::Active
                        || one.project.shelf == cuebrook_core::Shelf::Archived
                })
                .map(|one| one.project.id)
                .collect()
        };
        let (mut out, mut all) = (Vec::new(), 0);
        for project in projects {
            let media: Vec<_> = self.store().media(project)?.into_iter().map(|one| one.media.id).collect();
            for media in media {
                let Some(layer) = self.main_layer(media)? else { continue };
                let store = self.store();
                let now = stamp(&store.segments(layer)?);
                all += 1;
                if store.study(layer, PART)?.is_none_or(|study| study.stamp != now || study.engine != MADE) {
                    out.push(layer);
                }
            }
        }
        Ok((out, all))
    }

    pub fn index_view(&self) -> Result<IndexView> {
        let (missing, texts) = self.unread()?;
        Ok(IndexView { texts, ready: texts - missing.len(), bytes: self.store().meanings_size()?.1 })
    }

    /// Puts what is missing in the index, one task for each text. They wait for everything else.
    pub fn update_index(&self) -> Result<Vec<TaskId>> {
        let (missing, _) = self.unread()?;
        let ids = missing
            .into_iter()
            .map(|layer| {
                let id = self.think_about(TaskKind::Index, layer, &serde_json::json!({}), None)?;
                self.store().set_priority(id, -1)?;
                Ok(id)
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(ids)
    }

    /// What is near in meaning to a question, in any language.
    pub fn find_meaning(&self, text: &str) -> Result<Vec<NearView>> {
        let text: String = text.trim().chars().take(500).collect();
        if text.is_empty() {
            return Ok(Vec::new());
        }
        let queue = self.queue.as_ref().ok_or(Problem::ToolsMissing)?;
        let sense = queue.engines().sense(queue.threads())?;
        let asked = format!("task: search result | query: {text}");
        let vector = sense.read(&[asked], &AtomicBool::new(false), &mut |_| {})?.pop().unwrap_or_default();
        let found = self.store().nearest(&vector, USUAL, 40, LEAST)?;
        let store = self.store();
        let mut texts: std::collections::HashMap<LayerId, Vec<Segment>> = std::collections::HashMap::new();
        let mut out = Vec::new();
        for one in found {
            if let std::collections::hash_map::Entry::Vacant(place) = texts.entry(one.layer) {
                place.insert(store.segments(one.layer)?);
            }
            // A text that changed can have lost the passage. The next index forgets it.
            let list = &texts[&one.layer];
            let Some(at) = list.iter().position(|segment| segment.id == one.segment) else { continue };
            let these: Vec<_> =
                list[at..].iter().take_while(|segment| segment.from < one.to.max(one.from + 1)).collect();
            let layer = store.layer(one.layer)?;
            let media = store.one_media(layer.media)?.media;
            let project = store.project(media.project)?;
            out.push(NearView {
                layer: one.layer,
                segment: one.segment,
                from: one.from,
                to: one.to,
                text: these.iter().map(|segment| segment.text.trim()).collect::<Vec<_>>().join(" "),
                speaker: list[at].speaker,
                language: layer.language,
                reviewed: these.iter().all(|segment| segment.reviewed),
                media: media.id,
                media_name: media.name.into(),
                project: project.id,
                project_name: project.name.into(),
                near: match one.near {
                    near if near >= VERY => Nearness::Very,
                    near if near >= NEAR => Nearness::Near,
                    _ => Nearness::Related,
                },
            });
        }
        Ok(out)
    }

    pub fn searches(&self) -> Result<Vec<String>> {
        Ok(self.store().searches()?)
    }

    pub fn save_search(&self, text: &str) -> Result<()> {
        let text: String = text.trim().chars().take(200).collect();
        if text.is_empty() {
            return Err(Problem::Unexpected("search: empty".into()));
        }
        self.change(|store, now| store.save_search(&text, now))
    }

    pub fn remove_search(&self, text: &str) -> Result<()> {
        self.change(|store, _| store.remove_search(text))
    }
}

#[cfg(test)]
mod tests {
    use cuebrook_core::Origin;

    use super::*;

    #[test]
    fn a_short_answer_goes_with_what_comes_after_it() {
        let say = |from, text: &str| Segment::new(from, from + 10, text, Origin::Machine);
        let long = "A comporta foi aberta duas vezes naquela noite, às duas e às quatro.";
        let list = stretches(&[say(0, "Quando?"), say(10, long), say(20, ""), say(30, "Sim.")]);
        let list: Vec<_> = list.iter().map(|(_, from, to, text)| (*from, *to, text.as_str())).collect();
        assert_eq!(list, [(0, 20, format!("Quando? {long}").as_str()), (30, 40, "Sim.")]);
        assert_eq!(small(&[0.5, -1.0, 0.0]), [64, -127, 0]);
    }
}
