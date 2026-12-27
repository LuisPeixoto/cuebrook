use cuebrook_core::{MediaId, Passage, ProjectId, TaskId, TaskState};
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

impl Library {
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
}

fn view(store: &cuebrook_storage::Store, task: Task) -> Result<TaskView> {
    let media = store.one_media(task.media)?.media;
    let project = store.project(media.project)?;
    let asked: Asked = serde_json::from_str(&task.options).map_err(|_| Problem::Unexpected("task: options".into()))?;
    let written = task.layer.map(|layer| store.layer_language(layer)).transpose()?.flatten();
    let language = written.filter(|language| language != "und").or(asked.to).or(asked.language);
    Ok(TaskView {
        name: media.name.into(),
        project: project.id,
        project_name: project.name.into(),
        duration: media.probe.duration.map_or(0, |duration| duration.0),
        model: if task.kind == TaskKind::Voices { crate::speakers::EARS.to_owned() } else { asked.model },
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
        Passage { from, to: from + 2_500, text: text.into(), silence: 0.0, words }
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
