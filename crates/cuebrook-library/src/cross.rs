//! A translation that another model looks at again, and that a third one grades. Nothing here changes it.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::AtomicBool;
use std::time::Instant;

use cuebrook_core::context::{Uneven, uneven};
use cuebrook_core::review::{Fix, changes};
use cuebrook_core::{LayerId, LayerKind, ProjectId, SegmentId, TaskId};
use cuebrook_language::think::{Grade, Said, ask_grades, ask_second, cut, read_grades, read_writing};
use cuebrook_storage::{Study, Task, TaskKind};
use serde::{Deserialize, Serialize};

use crate::queue::Runner;
use crate::review::Mind;
use crate::{Event, Library, Note, Problem, Result, lock, now};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CrossAsk {
    /// Looks at the translation again.
    pub second: Mind,
    /// Grades it.
    pub third: Mind,
    /// The language of the notes, that is the one of who reads them.
    pub language: String,
}

/// What was said of a passage.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Looked {
    /// The translation that was looked at. When the text is another one now, this is about nothing.
    pub text: String,
    /// How the second model would write it. None when it is the same.
    pub better: Option<String>,
    /// Marks and endings of words that the second model would change.
    pub writing: usize,
    pub grade: Option<Grade>,
    pub note: String,
    /// The grade of what the second one wrote.
    pub better_grade: Option<Grade>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CrossView {
    pub second: String,
    pub third: String,
    pub lines: HashMap<SegmentId, Looked>,
}

const PART: &str = "cross";
/// Letters of the originals in each question. There are three texts for each one.
const LINES: usize = 2_400;

impl Runner {
    pub(crate) fn cross(&self, task: &Task, cancel: &AtomicBool) -> Result<()> {
        let layer = task.layer.ok_or(Problem::NotFound)?;
        let ask: CrossAsk =
            serde_json::from_str(&task.options).map_err(|_| Problem::Unexpected("task: options".into()))?;
        let start = Instant::now();
        let (from, to, pairs, mut view) = {
            let store = lock(&self.store);
            let of = store.layer(layer)?;
            let source = store.layer(of.source.ok_or(Problem::NoText)?)?;
            let originals: HashMap<_, _> =
                store.segments(source.id)?.into_iter().map(|one| (one.id, one.text)).collect();
            let pairs: Vec<_> = store
                .segments(layer)?
                .into_iter()
                .filter(|one| !one.text.trim().is_empty())
                .filter_map(|one| Some((originals.get(&one.source?)?.clone(), one)))
                .collect();
            let old = store.study(layer, PART)?.and_then(|study| serde_json::from_str::<CrossView>(&study.body).ok());
            let fresh = CrossView { second: ask.second.name(), third: ask.third.name(), lines: HashMap::new() };
            // Only what the same two models said goes on being true.
            let view = old.filter(|old| old.second == fresh.second && old.third == fresh.third).unwrap_or(fresh);
            (source.language, of.language, pairs, view)
        };
        if pairs.is_empty() {
            return Err(Problem::NoText);
        }
        view.lines.retain(|id, seen| pairs.iter().any(|(_, one)| one.id == *id && one.text == seen.text));
        let missing: Vec<_> = pairs.iter().filter(|(_, one)| !view.lines.contains_key(&one.id)).collect();
        let sizes: Vec<_> =
            missing.iter().map(|(original, _)| Said { who: String::new(), text: original.clone() }).collect();
        let blocks = cut(&sizes, LINES);
        let asked: HashSet<_> = [Fix::Grammar, Fix::Punctuation, Fix::Word].into();
        for (at, block) in blocks.iter().enumerate() {
            let these = &missing[block.clone()];
            let both: Vec<_> = these.iter().map(|(original, one)| (original.as_str(), one.text.as_str())).collect();
            let mut second = String::new();
            self.think(task, &ask.second, &[ask_second(&both, &from, &to)], cancel, &mut |_, text| {
                second = text;
                Ok(())
            })?;
            let better: Vec<_> = read_writing(&second, these.len())
                .into_iter()
                .zip(these)
                .map(|(new, (_, one))| new.filter(|new| *new != one.text))
                .collect();
            let others: Vec<_> =
                both.iter().zip(&better).filter_map(|((a, _), new)| Some((*a, new.as_deref()?))).collect();
            let mut questions = vec![ask_grades(&both, &from, &to, &ask.language)];
            if !others.is_empty() {
                questions.push(ask_grades(&others, &from, &to, &ask.language));
            }
            let mut said = vec![String::new(); 2];
            self.think(task, &ask.third, &questions, cancel, &mut |at, text| {
                said[at] = text;
                Ok(())
            })?;
            let grades = read_grades(&said[0], these.len());
            let mut later = read_grades(&said[1], others.len()).into_iter();
            for (((_, one), new), grade) in these.iter().zip(better).zip(grades) {
                let better_grade = new.as_ref().and_then(|_| later.next().flatten()).map(|(grade, _)| grade);
                let writing = new.as_ref().map_or(0, |new| changes(one, new, &asked).len());
                let (grade, note) = grade.map_or((None, String::new()), |(grade, note)| (Some(grade), note));
                let note = if grade == Some(Grade::High) { String::new() } else { note };
                view.lines
                    .insert(one.id, Looked { text: one.text.clone(), better: new, writing, grade, note, better_grade });
            }
            let study = Study {
                part: PART.into(),
                body: serde_json::to_string(&view).map_err(|_| Problem::Unexpected("cross: not written".into()))?,
                stamp: String::new(),
                engine: format!("{}, {}", view.second, view.third),
                language: ask.language.clone(),
                created: now(),
            };
            lock(&self.store).save_study(layer, &study)?;
            self.told(task, at + 1, blocks.len());
            (self.tell)(Event::Text { layer });
        }
        self.journal.write(Note::Compared { passages: missing.len(), took: start.elapsed().as_secs() });
        Ok(())
    }
}

impl Library {
    pub fn cross_review(&self, layer: LayerId, ask: &CrossAsk) -> Result<TaskId> {
        if !self.is_translation(layer)? {
            return Err(Problem::NoText);
        }
        let service = ask.second.service.clone().or_else(|| ask.third.service.clone());
        self.think_about(TaskKind::Cross, layer, ask, service)
    }

    /// What was said of the passages that are still as they were.
    pub fn cross_view(&self, layer: LayerId) -> Result<Option<CrossView>> {
        let store = self.store();
        let Some(study) = store.study(layer, PART)? else { return Ok(None) };
        let Ok(mut view) = serde_json::from_str::<CrossView>(&study.body) else { return Ok(None) };
        let now: HashMap<_, _> = store.segments(layer)?.into_iter().map(|one| (one.id, one.text)).collect();
        view.lines.retain(|id, seen| now.get(id) == Some(&seen.text));
        Ok(Some(view))
    }

    /// Words that a project translates in more than one way, in a language.
    pub fn uneven_words(&self, project: ProjectId, language: &str) -> Result<Vec<Uneven>> {
        let store = self.store();
        let mut lines = Vec::new();
        for entry in store.media(project)? {
            for layer in store.layers(entry.media.id)? {
                if layer.kind != LayerKind::Translation || !layer.chosen || layer.language != language {
                    continue;
                }
                let Some(source) = layer.source else { continue };
                let originals: HashMap<_, _> =
                    store.segments(source)?.into_iter().map(|one| (one.id, one.text)).collect();
                lines.extend(
                    store
                        .segments(layer.id)?
                        .into_iter()
                        .filter_map(|one| Some((originals.get(&one.source?)?.clone(), one.text))),
                );
            }
        }
        drop(store);
        let pairs: Vec<_> = lines.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
        Ok(uneven(&pairs))
    }
}
