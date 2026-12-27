use std::collections::HashMap;

use cuebrook_core::compare::{Dispute, disputes, settle, words};
use cuebrook_core::{LayerId, LayerKind, MediaId, Passage, ProjectId, TaskId, TaskState};
use cuebrook_storage::{Task, TaskKind};
use serde::{Deserialize, Serialize};

use crate::{Library, Problem, Result};

/// A task as the lists show it.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskView {
    #[serde(flatten)]
    pub task: Task,
    pub name: String,
    pub project: ProjectId,
    pub project_name: String,
    pub duration: u64,
    pub model: String,
    /// The outside service that has the sound, when there is one.
    pub service: Option<String>,
    pub language: Option<String>,
}

/// Why a passage deserves a second look. It is shown and never corrected: the text is what the engine heard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Doubt {
    LowConfidence,
    Repeated,
}

#[derive(Debug, Clone, Serialize)]
pub struct Heard {
    #[serde(flatten)]
    pub passage: Passage,
    pub doubt: Option<Doubt>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Transcript {
    pub task: TaskView,
    pub passages: Vec<Heard>,
}

fn doubt(before: &[Passage], passage: &Passage) -> Option<Doubt> {
    let plain = |text: &str| -> Vec<String> {
        text.to_lowercase()
            .split(|c: char| !c.is_alphanumeric())
            .filter(|word| !word.is_empty())
            .map(str::to_owned)
            .collect()
    };
    let words = plain(&passage.text);
    // The same few words three times inside a passage, or the same passage for the third time in a row.
    let inside = (1..=6).any(|size| {
        words.len() >= size * 3
            && words.windows(size * 3).any(|run| run[..size] == run[size..size * 2] && run[..size] == run[size * 2..])
    });
    let again = before.len() >= 2
        && !words.is_empty()
        && before[before.len() - 2..].iter().all(|one| plain(&one.text) == words);
    if inside || again {
        return Some(Doubt::Repeated);
    }
    #[allow(clippy::cast_precision_loss, reason = "a passage has some dozens of words")]
    let sure = passage.words.iter().map(|word| word.confidence).sum::<f32>() / passage.words.len().max(1) as f32;
    (passage.silence > 0.6 || (!passage.words.is_empty() && sure < 0.5)).then_some(Doubt::LowConfidence)
}

/// One of the transcripts that are compared.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResultView {
    pub layer: LayerId,
    /// The outside service, when it was one.
    pub service: Option<String>,
    pub model: String,
    pub language: String,
    /// It is the text that the app uses.
    pub chosen: bool,
    /// How long the work took, in milliseconds, when it was a task.
    pub took: Option<u64>,
    /// The mean of what each word is worth, from 0 to 1. None when its engine does not say.
    pub sure: Option<f32>,
    /// Places where it says something else than most, or than another one when there are only two.
    pub alone: usize,
    /// How many of the names of the glossary that someone found are here.
    pub names: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Comparison {
    pub results: Vec<ResultView>,
    pub disputes: Vec<Dispute>,
    /// The names of the glossary that at least one of them found.
    pub names: usize,
}

/// More than this does not fit on the screen, and says nothing more.
const MOST_RESULTS: usize = 4;

impl Library {
    /// Compares transcripts of the same file. The first one is the text that the choices go to.
    pub fn compare_transcripts(&self, media: MediaId, layers: &[LayerId]) -> Result<Comparison> {
        let (texts, terms, tasks) = {
            let store = self.store();
            let all = store.layers(media)?;
            let mut texts = Vec::new();
            for id in layers.iter().take(MOST_RESULTS) {
                let layer = all.iter().find(|one| one.id == *id && one.kind == LayerKind::Transcript);
                texts.push((layer.ok_or(Problem::NotFound)?.clone(), store.segments(*id)?));
            }
            let project = store.one_media(media)?.media.project;
            let glossaries = store.glossaries()?;
            let mine = glossaries.into_iter().filter(|one| one.projects.is_empty() || one.projects.contains(&project));
            (texts, mine.flat_map(|one| one.terms).map(|term| term.text).collect::<Vec<_>>(), store.tasks()?)
        };
        if texts.len() < 2 {
            return Err(Problem::NoText);
        }
        let placed: Vec<_> = texts.iter().map(|(_, segments)| words(segments)).collect();
        let disputes = disputes(&placed, &terms);
        let found: Vec<Vec<&String>> = texts
            .iter()
            .map(|(_, segments)| {
                let whole = segments.iter().map(|one| one.text.as_str()).collect::<Vec<_>>().join(" ");
                terms.iter().filter(|term| cuebrook_language::find(&whole, term).is_some()).collect()
            })
            .collect();
        let anyone = terms.iter().filter(|term| found.iter().any(|one| one.contains(term))).count();
        let results = texts
            .iter()
            .enumerate()
            .map(|(at, (layer, segments))| {
                let task = tasks.iter().find(|task| task.layer == Some(layer.id) && task.kind == TaskKind::Transcribe);
                let asked: Option<Asked> = task.and_then(|task| serde_json::from_str(&task.options).ok());
                let sure: Vec<f32> = segments.iter().flat_map(|one| &one.words).map(|word| word.confidence).collect();
                #[allow(clippy::cast_precision_loss, reason = "a mean")]
                let mean = (!sure.is_empty()).then(|| sure.iter().sum::<f32>() / sure.len() as f32);
                let alone = disputes.iter().filter(|one| match one.most {
                    Some(most) => one.said[at] != one.said[most],
                    None => true,
                });
                Ok(ResultView {
                    layer: layer.id,
                    service: asked.as_ref().and_then(|one| one.service.clone()),
                    model: asked.map_or_else(|| layer.engine.clone(), |one| one.model),
                    language: layer.language.clone(),
                    chosen: layer.chosen,
                    took: task.and_then(|task| Some(task.finished?.0.abs_diff(task.started?.0))),
                    sure: mean,
                    alone: alone.count(),
                    names: found[at].len(),
                })
            })
            .collect::<Result<_>>()?;
        Ok(Comparison { results, disputes, names: anyone })
    }

    /// Writes in the first transcript what was chosen in each place, as one change that can be undone. `choices` are the number of the place and
    /// the number of the result that is right there.
    pub fn settle_transcripts(&self, media: MediaId, layers: &[LayerId], choices: &[(usize, usize)]) -> Result<usize> {
        let first = *layers.first().ok_or(Problem::NoText)?;
        let texts = {
            let store = self.store();
            if store.layer(first)?.media != media {
                return Err(Problem::NotFound);
            }
            layers.iter().take(MOST_RESULTS).map(|id| Ok(store.segments(*id)?)).collect::<Result<Vec<_>>>()?
        };
        let placed: Vec<_> = texts.iter().map(|segments| words(segments)).collect();
        let places = disputes(&placed, &[]);
        let locked: HashMap<_, _> = texts[0].iter().map(|one| (one.id, one.locked)).collect();
        let mut changed = settle(&texts[0], &placed, &places, choices);
        changed.retain(|(id, _)| !locked.get(id).copied().unwrap_or(true));
        let count = changed.len();
        if count > 0 {
            self.change_text(first, &crate::Change::WriteAll { texts: changed })?;
        }
        Ok(count)
    }

    pub fn task_views(&self) -> Result<Vec<TaskView>> {
        let store = self.store();
        store.tasks()?.into_iter().map(|task| view(&store, task)).collect()
    }

    pub fn transcript(&self, id: TaskId) -> Result<Transcript> {
        let store = self.store();
        let task = store.task(id)?;
        let passages = store.passages(task.layer.ok_or(Problem::NotFound)?)?;
        let passages = (0..passages.len())
            .map(|at| Heard { doubt: doubt(&passages[..at], &passages[at]), passage: passages[at].clone() })
            .collect();
        Ok(Transcript { task: view(&store, task)?, passages })
    }

    /// The last transcript of each media, for the page of the project.
    pub fn latest_task(&self, media: MediaId) -> Result<Option<TaskId>> {
        let tasks = self.store().tasks()?;
        let mut mine: Vec<_> =
            tasks.into_iter().filter(|task| task.media == media && task.kind == TaskKind::Transcribe).collect();
        mine.sort_by_key(|task| (task.state != TaskState::Cancelled, task.id));
        Ok(mine.last().map(|task| task.id))
    }
}

/// What every kind of task says in its options.
#[derive(Default, Deserialize)]
#[serde(default)]
struct Asked {
    model: String,
    service: Option<String>,
    language: Option<String>,
    to: Option<String>,
    /// Who reads a text. Of a cross review, the first of the two.
    #[serde(alias = "second")]
    mind: Option<crate::Mind>,
}

fn view(store: &cuebrook_storage::Store, task: Task) -> Result<TaskView> {
    let media = store.one_media(task.media)?.media;
    let project = store.project(media.project)?;
    let mut asked: Asked =
        serde_json::from_str(&task.options).map_err(|_| Problem::Unexpected("task: options".into()))?;
    if let Some(mind) = asked.mind.take() {
        (asked.model, asked.service) = (mind.model, mind.service);
    }
    let written = task.layer.map(|layer| store.layer_language(layer)).transpose()?.flatten();
    let language = written.filter(|language| language != "und").or(asked.to).or(asked.language);
    Ok(TaskView {
        name: media.name.into(),
        project: project.id,
        project_name: project.name.into(),
        duration: media.probe.duration.map_or(0, |duration| duration.0),
        model: match task.kind {
            TaskKind::Voices => crate::speakers::EARS.to_owned(),
            TaskKind::Dub => crate::dub::VOICE.to_owned(),
            TaskKind::Index => crate::meaning::SENSE.to_owned(),
            _ => asked.model,
        },
        service: asked.service,
        language,
        task,
    })
}

#[cfg(test)]
mod tests {
    use cuebrook_core::Word;

    use super::*;

    fn passage(from: u64, text: &str, confidence: f32) -> Passage {
        let words =
            text.split_inclusive(' ').map(|text| Word { text: text.into(), from, to: from, confidence }).collect();
        Passage { from, to: from + 2_500, text: text.into(), silence: 0.0, words, language: None }
    }

    #[test]
    fn loops_and_weak_words_are_pointed_out() {
        let good = passage(0, " We heard the water before we heard the news.", 0.9);
        assert_eq!(doubt(&[], &good), None);
        assert_eq!(doubt(&[], &passage(0, " Thank you. Thank you. Thank you. Thank you.", 0.9)), Some(Doubt::Repeated));
        assert_eq!(doubt(&[], &passage(0, " não, não, não!", 0.9)), Some(Doubt::Repeated));
        assert_eq!(doubt(&[good.clone(), good.clone()], &good), Some(Doubt::Repeated));
        assert_eq!(doubt(std::slice::from_ref(&good), &good), None, "a sentence can be said twice");
        assert_eq!(doubt(&[], &passage(0, " We heard", 0.3)), Some(Doubt::LowConfidence));
        assert_eq!(doubt(&[], &Passage { silence: 0.8, ..good }), Some(Doubt::LowConfidence));
    }
}
