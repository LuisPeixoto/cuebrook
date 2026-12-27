use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use cuebrook_core::{
    Glossary, Layer, LayerId, LayerKind, MediaId, Origin, ProjectId, Rule, Segment, SegmentId, TaskId, TaskState,
    base_language, language_name,
};
use cuebrook_language::{EngineError, Job, Missing, Pair, Tone, missing};
use cuebrook_storage::{NewLayer, NewTask, Task, TaskKind};
use serde::{Deserialize, Serialize};

use crate::queue::Runner;
use crate::{Amount, Event, Library, Note, Problem, Result, lock, now};

/// What a task of translation was asked.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Translation {
    pub model: String,
    #[serde(default)]
    pub service: Option<String>,
    pub to: String,
    pub source: LayerId,
    #[serde(default)]
    pub tone: Tone,
    #[serde(default = "middle")]
    pub literal: u8,
    /// These again, also when they are ready. Empty is what is missing or outdated.
    #[serde(default)]
    pub only: Vec<SegmentId>,
    /// A model of this computer that goes on when the service does not answer or its money is over.
    #[serde(default)]
    pub otherwise: Option<String>,
}

fn middle() -> u8 {
    2
}

/// What a person asks: some files, in some languages.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Ask {
    pub languages: Vec<String>,
    pub model: String,
    pub service: Option<String>,
    #[serde(default)]
    pub tone: Tone,
    #[serde(default = "middle")]
    pub literal: u8,
    #[serde(default)]
    pub otherwise: Option<String>,
    /// To tell this version from the others of the same language.
    #[serde(default)]
    pub name: String,
}

/// A layer in the list of a file.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LayerView {
    #[serde(flatten)]
    pub layer: Layer,
    pub segments: usize,
    pub reviewed: usize,
    /// Translated from a text that says something else now.
    pub outdated: usize,
    /// Of the original, how many have no translation here.
    pub missing: usize,
    /// The last task that wrote here.
    pub task: Option<TaskId>,
    pub state: Option<TaskState>,
}

/// A segment beside the one it translates.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Line {
    pub source: Option<Segment>,
    pub segment: Option<Segment>,
    pub outdated: bool,
    /// The terms of the glossary that did not come out as they should.
    pub terms: Vec<Missing>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TextView {
    pub layer: Layer,
    pub source: Option<Layer>,
    pub media_name: String,
    pub project: ProjectId,
    pub project_name: String,
    pub duration: u64,
    pub lines: Vec<Line>,
    /// How many changes can be undone, and done again.
    pub undo: u32,
    pub redo: u32,
}

/// What the glossaries of a project say for a language. A term can be said in any of the languages that the glossary has.
pub(crate) fn pairs(glossaries: &[Glossary], project: ProjectId, from: &str, to: &str) -> Vec<Pair> {
    let used = glossaries.iter().filter(|one| one.projects.is_empty() || one.projects.contains(&project));
    used.flat_map(|glossary| &glossary.terms)
        .flat_map(|term| {
            let written = |from: &String, to: &String| Pair { from: from.clone(), to: to.clone() };
            let said = in_language(term, from).unwrap_or(&term.text);
            match term.rule {
                Rule::Keep => vec![written(said, said)],
                Rule::Prefer => {
                    std::iter::once(&term.text).chain(&term.wrong).map(|from| written(from, &term.text)).collect()
                }
                Rule::Translate => {
                    let target = in_language(term, to).or_else(|| {
                        // The term itself is in English in the ready glossary, and that is what to write in English.
                        (term.category.is_some() && base_language(to) == "en").then_some(&term.text)
                    });
                    let mut out: Vec<_> = target.map(|text| written(said, text)).into_iter().collect();
                    if said != &term.text {
                        out.extend(target.map(|text| written(&term.text, text)));
                    }
                    out
                }
            }
        })
        .filter(|pair| !pair.from.trim().is_empty())
        .collect()
}

/// How a term is written in a language, when the glossary says it.
pub(crate) fn in_language<'a>(term: &'a cuebrook_core::Term, language: &str) -> Option<&'a String> {
    let base = base_language(language);
    let country = if base == "pt" { "pt-BR" } else { base };
    let found = [language, base, country].into_iter().find_map(|code| term.translations.get(code));
    found.filter(|text| !text.trim().is_empty())
}

fn outdated(segment: &Segment, source: &Segment) -> bool {
    segment.source_text.as_ref().is_some_and(|text| *text != source.text)
}

impl Runner {
    pub(crate) fn translate(&self, task: &Task, cancel: &AtomicBool) -> Result<()> {
        let layer = task.layer.ok_or(Problem::NotFound)?;
        let options: Translation =
            serde_json::from_str(&task.options).map_err(|_| Problem::Unexpected("task: options".into()))?;
        let (from, segments, there, pairs) = {
            let mut store = lock(&self.store);
            store.begin_text(options.source)?;
            let source = store.layer(options.source)?;
            let project = store.one_media(task.media)?.media.project;
            let pairs = pairs(&store.glossaries()?, project, &source.language, &options.to);
            let there: HashMap<_, _> =
                store.segments(layer)?.into_iter().filter_map(|one| Some((one.source?, one))).collect();
            (source.language, store.segments(options.source)?, there, pairs)
        };
        if segments.is_empty() {
            return Err(Problem::NoText);
        }
        let only: HashSet<_> = options.only.iter().collect();
        let done: Vec<_> = segments
            .iter()
            .map(|one| match there.get(&one.id) {
                Some(ready) if ready.locked => Some(ready.text.clone()),
                Some(_) if only.contains(&one.id) => None,
                Some(ready) if !only.is_empty() || !outdated(ready, one) => Some(ready.text.clone()),
                None if !only.is_empty() && !only.contains(&one.id) => Some(String::new()),
                _ if one.text.trim().is_empty() => Some(String::new()),
                _ => None,
            })
            .collect();
        let mut job = Job {
            // In a text with more than one language, the engine sees the one of each passage.
            from: (from != "und" && segments.iter().all(|one| one.language.is_none())).then_some(from),
            to: options.to.clone(),
            lines: segments.iter().map(|one| one.text.clone()).collect(),
            done,
            pairs,
            tone: options.tone,
            literal: options.literal,
        };
        // What was already said in this language is not translated: it stays as it was said.
        for (at, one) in segments.iter().enumerate() {
            let same = one.language.as_deref().is_some_and(|language| language == base_language(&options.to));
            if same && job.done[at].is_none() {
                self.write_line(layer, one, there.get(&one.id), &one.text)?;
                job.done[at] = Some(one.text.clone());
            }
        }
        let letters = |job: &Job| -> u64 {
            let missing = job.lines.iter().zip(&job.done).filter(|(_, done)| done.is_none());
            missing.map(|(line, _)| line.chars().count() as u64).sum()
        };
        let total = segments.last().map_or(0, |one| one.to);
        let (start, before) = (Instant::now(), letters(&job));
        let mut lines = 0;
        let mut turn = |service: Option<&String>, model: &str, job: &mut Job| -> Result<()> {
            let asked = Translation { service: service.cloned(), model: model.to_owned(), ..options.clone() };
            if let Some(service) = service {
                let spent = lock(&self.store).spent(service, self.engines.month_start())?;
                self.engines.allow(service, spent, self.engines.cost(service, Amount::Letters(letters(job))))?;
            }
            let translator = self.engines.translator(&asked, self.threads())?;
            let mut lost = None;
            let mut made = Vec::new();
            let mut sent = 0;
            let answer = translator.translate(job, cancel, &mut |at, text| {
                let Some(source) = segments.get(at) else { return };
                if lost.is_some() || cancel.load(Ordering::Relaxed) {
                    return;
                }
                sent += source.text.chars().count() as u64;
                lost = self.write_line(layer, source, there.get(&source.id), &text).err();
                if let (Some(service), None) = (service, &lost) {
                    let spent = self.engines.cost(service, Amount::Letters(sent));
                    let month = self.engines.month_start();
                    let noted = lock(&self.store).set_sent(task.id, service, month, sent, task.spent + spent);
                    lost = noted.err().map(Problem::from);
                }
                if lost.is_some() {
                    cancel.store(true, Ordering::Relaxed);
                }
                lines += 1;
                made.push((at, text));
                (self.tell)(Event::Transcribing { task: task.id, done: source.to, total });
                (self.tell)(Event::Passage { task: task.id });
            });
            for (at, text) in made {
                job.done[at] = Some(text);
            }
            if let Some(problem) = lost {
                cancel.store(false, Ordering::Relaxed);
                return Err(problem);
            }
            answer?;
            // An engine can leave a line without an answer. It is said, and what came is kept.
            if job.done.iter().any(Option::is_none) { Err(EngineError::Crashed.into()) } else { Ok(()) }
        };
        let mut answer = turn(options.service.as_ref(), &options.model, &mut job);
        if let (Err(problem), Some(model)) = (&answer, &options.otherwise) {
            let away = matches!(
                problem,
                Problem::Network | Problem::ServiceBusy | Problem::NoCredit | Problem::LimitReached | Problem::Offline
            );
            if away && !cancel.load(Ordering::Relaxed) {
                answer = turn(None, model, &mut job);
            }
        }
        answer?;
        if before > 0 {
            self.journal.write(Note::Translated { lines, took: start.elapsed().as_secs() });
        }
        Ok(())
    }

    /// A translation that is there gives its place, and that can be undone. A new one only comes in.
    fn write_line(&self, layer: LayerId, source: &Segment, old: Option<&Segment>, text: &str) -> Result<()> {
        let mut new = Segment {
            source: Some(source.id),
            source_text: Some(source.text.clone()),
            speaker: source.speaker,
            ..Segment::new(source.from, source.to, text, Origin::Machine)
        };
        let mut store = lock(&self.store);
        match old {
            Some(old) => {
                new.id = old.id;
                new.note.clone_from(&old.note);
                new.favorite = old.favorite;
                store.change_text(layer, "translate", &[old.id], &[new], now())?;
            }
            None => store.add_segments(layer, &[new])?,
        }
        Ok(())
    }
}

impl Library {
    /// The text of a file: the transcript in use, or the subtitles that came in its place.
    pub fn main_layer(&self, media: MediaId) -> Result<Option<LayerId>> {
        let mut store = self.store();
        let mut layers = store.layers(media)?;
        layers.retain(|one| one.source.is_none() && one.kind != LayerKind::Translation);
        // The one in use first, and then the newest. A transcript that has nothing yet is not a text.
        layers.sort_by_key(|one| (one.chosen, one.id));
        for layer in layers.iter().rev() {
            let running = store.tasks()?.iter().any(|task| {
                task.layer == Some(layer.id)
                    && task.kind == TaskKind::Transcribe
                    && !matches!(task.state, TaskState::Done | TaskState::Failed | TaskState::Cancelled)
            });
            if running {
                continue;
            }
            store.begin_text(layer.id)?;
            if !store.segments(layer.id)?.is_empty() {
                return Ok(Some(layer.id));
            }
        }
        Ok(None)
    }

    /// Puts each file in each language, one task for each. What was already translated into a language with the same name goes on there.
    pub fn translate(&self, media: &[MediaId], ask: &Ask) -> Result<Vec<TaskId>> {
        let mut tasks = Vec::new();
        for media in media {
            let source = self.main_layer(*media)?.ok_or(Problem::NoText)?;
            tasks.extend(self.steps(*media, source, ask, None)?);
        }
        let ids = self.store().add_tasks(&tasks, now())?;
        self.tasks_changed();
        Ok(ids)
    }

    /// Translations that start when a transcription ends.
    pub fn translate_after(&self, transcription: TaskId, ask: &Ask) -> Result<Vec<TaskId>> {
        let task = self.store().task(transcription)?;
        let source = task.layer.ok_or(Problem::NotFound)?;
        let tasks = self.steps(task.media, source, ask, Some(transcription))?;
        let ids = self.store().add_tasks(&tasks, now())?;
        self.tasks_changed();
        Ok(ids)
    }

    fn steps(&self, media: MediaId, source: LayerId, ask: &Ask, follows: Option<TaskId>) -> Result<Vec<NewTask>> {
        let from = self.store().layer(source)?.language;
        ask.languages
            .iter()
            .map(|to| {
                language_name(to).ok_or_else(|| Problem::Unexpected("translation: language".into()))?;
                // From Portuguese to the Portuguese of a country there is something to do. From one to itself there is not.
                if from == *to || (from == base_language(&from) && from == base_language(to) && !to.contains('-')) {
                    return Err(Problem::SameLanguage);
                }
                let options = Translation {
                    model: ask.model.clone(),
                    service: ask.service.clone(),
                    to: to.clone(),
                    source,
                    tone: ask.tone,
                    literal: ask.literal.min(4),
                    only: Vec::new(),
                    otherwise: ask.otherwise.clone(),
                };
                let layer = NewLayer {
                    media,
                    kind: LayerKind::Translation,
                    language: to.clone(),
                    source: Some(source),
                    name: ask.name.trim().chars().take(120).collect(),
                    engine: ask.service.clone().unwrap_or_else(|| ask.model.clone()),
                };
                Ok(NewTask {
                    kind: TaskKind::Translate,
                    media,
                    layer: Some(layer),
                    into: None,
                    options: serde_json::to_string(&options)
                        .map_err(|_| Problem::Unexpected("task: options".into()))?,
                    service: ask.service.clone(),
                    priority: 0,
                    follows,
                })
            })
            .collect()
    }

    /// Translates again inside a translation: these segments, or everything that is missing or outdated.
    pub fn translate_again(&self, layer: LayerId, only: &[SegmentId]) -> Result<TaskId> {
        let last = self
            .store()
            .tasks()?
            .into_iter()
            .filter(|task| task.layer == Some(layer) && task.kind == TaskKind::Translate)
            .max_by_key(|task| task.id);
        let last = last.ok_or(Problem::NotFound)?;
        if matches!(last.state, TaskState::Running | TaskState::Waiting | TaskState::Paused) {
            return Ok(last.id);
        }
        let mut options: Translation =
            serde_json::from_str(&last.options).map_err(|_| Problem::Unexpected("task: options".into()))?;
        options.only = only.to_vec();
        let options = serde_json::to_string(&options).map_err(|_| Problem::Unexpected("task: options".into()))?;
        self.store().ask_again(last.id, &options)?;
        self.tasks_changed();
        Ok(last.id)
    }

    pub fn layer_views(&self, media: MediaId) -> Result<Vec<LayerView>> {
        let store = self.store();
        let tasks = store.tasks()?;
        let layers = store.layers(media)?;
        let texts = layers.iter().map(|one| store.segments(one.id)).collect::<std::result::Result<Vec<_>, _>>()?;
        let text_of = |id: Option<LayerId>| layers.iter().position(|one| Some(one.id) == id).map(|at| &texts[at]);
        Ok(layers
            .iter()
            .zip(&texts)
            .map(|(layer, segments)| {
                let source: HashMap<_, _> =
                    text_of(layer.source).into_iter().flatten().map(|one| (one.id, one)).collect();
                let old = |one: &&Segment| {
                    one.source.and_then(|id| source.get(&id)).is_some_and(|source| outdated(one, source))
                };
                let have: HashSet<_> = segments.iter().filter_map(|one| one.source).collect();
                let task = tasks.iter().filter(|task| task.layer == Some(layer.id)).max_by_key(|task| task.id);
                LayerView {
                    layer: layer.clone(),
                    segments: segments.len(),
                    reviewed: segments.iter().filter(|one| one.reviewed).count(),
                    outdated: segments.iter().filter(old).count(),
                    // Subtitles are cut in other places, so a passage has not always one of its own.
                    missing: if layer.kind == LayerKind::Subtitles {
                        0
                    } else {
                        source.keys().filter(|id| !have.contains(id)).count()
                    },
                    task: task.map(|task| task.id),
                    state: task.map(|task| task.state),
                }
            })
            .collect())
    }

    /// A text, and beside it the one it was made from.
    pub fn text_view(&self, id: LayerId) -> Result<TextView> {
        let mut store = self.store();
        let layer = store.layer(id)?;
        if layer.kind == LayerKind::Transcript {
            store.begin_text(id)?;
        }
        let media = store.one_media(layer.media)?.media;
        let project = store.project(media.project)?;
        let segments = store.segments(id)?;
        let source = layer.source.map(|source| store.layer(source)).transpose()?;
        let lines = match &source {
            None => segments
                .into_iter()
                .map(|one| Line { source: None, segment: Some(one), outdated: false, terms: Vec::new() })
                .collect(),
            Some(source) => {
                let pairs = pairs(&store.glossaries()?, media.project, &source.language, &layer.language);
                let mut there: HashMap<_, Vec<_>> = HashMap::new();
                for one in segments {
                    there.entry(one.source).or_default().push(one);
                }
                let mut lines = Vec::new();
                for one in store.segments(source.id)? {
                    for (at, segment) in there.remove(&Some(one.id)).unwrap_or_default().into_iter().enumerate() {
                        let terms = if at == 0 { missing(&one.text, &segment.text, &pairs) } else { Vec::new() };
                        let source = (at == 0).then(|| one.clone());
                        lines.push(Line { outdated: outdated(&segment, &one), terms, source, segment: Some(segment) });
                    }
                    if lines.last().is_none_or(|last| {
                        last.source.as_ref().map(|source| source.id) != Some(one.id)
                            && last.segment.as_ref().and_then(|segment| segment.source) != Some(one.id)
                    }) {
                        lines.push(Line { source: Some(one), segment: None, outdated: false, terms: Vec::new() });
                    }
                }
                // What it translated is gone from the original. It is shown, and a person decides.
                let alone = there.into_values().flatten();
                lines.extend(alone.map(|one| Line {
                    source: None,
                    segment: Some(one),
                    outdated: true,
                    terms: Vec::new(),
                }));
                lines.sort_by_key(|line| line.source.as_ref().or(line.segment.as_ref()).map_or(0, |one| one.from));
                lines
            }
        };
        let (undo, redo) = store.edit_counts(id)?;
        Ok(TextView {
            layer,
            source,
            media_name: media.name.into(),
            duration: media.probe.duration.map_or(0, |duration| duration.0),
            project: project.id,
            project_name: project.name.into(),
            lines,
            undo,
            redo,
        })
    }
}
