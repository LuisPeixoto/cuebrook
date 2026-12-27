//! Suggestions about the writing of a text. A task makes them, and only a person puts them in the text (docs/adr/0013-understanding.md).

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use cuebrook_core::review::{Fix, Known, Names, Suggestion, Verdict, apply, changes, reviewed, seen, without_overlaps};
use cuebrook_core::{Glossary, LayerId, ProjectId, Rule, Segment, SegmentId, SuggestionId, TaskId};
use cuebrook_language::Question;
use cuebrook_language::think::{Said, Thinker, ask_better, ask_writing, cut, is_better, read_writing};
use cuebrook_storage::{NewTask, Store, Study, Task, TaskKind};
use serde::{Deserialize, Serialize};

use crate::queue::Runner;
use crate::translation::in_language;
use crate::{Amount, Event, Library, Note, Problem, Result, lock, now};

/// Which model reads a text: one of this computer, or a service.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Mind {
    pub model: String,
    #[serde(default)]
    pub service: Option<String>,
}

impl Mind {
    pub(crate) fn name(&self) -> String {
        self.service.clone().unwrap_or_else(|| self.model.clone())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewAsk {
    pub fixes: Vec<Fix>,
    /// Without one, only what the rules see is suggested.
    #[serde(default)]
    pub mind: Option<Mind>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SuggestionView {
    #[serde(flatten)]
    pub suggestion: Suggestion,
    pub from: u64,
    pub to: u64,
    /// The passage cut where it would change. The interface counts letters in another way, so it gets the pieces.
    pub parts: Vec<Cut>,
}

/// A piece of a passage, and what would enter in its place.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Cut {
    pub text: String,
    pub after: Option<String>,
}

fn parts(one: &Suggestion) -> Vec<Cut> {
    let (mut out, mut at) = (Vec::new(), 0);
    for piece in &one.pieces {
        let (Some(before), Some(text)) = (one.before.get(at..piece.from), one.before.get(piece.from..piece.to)) else {
            continue;
        };
        out.push(Cut { text: before.to_owned(), after: None });
        out.push(Cut { text: text.to_owned(), after: Some(piece.text.clone()) });
        at = piece.to;
    }
    out.push(Cut { text: one.before[at..].to_owned(), after: None });
    out.retain(|cut| !cut.text.is_empty() || cut.after.is_some());
    out
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewView {
    pub suggestions: Vec<SuggestionView>,
    /// What was asked the last time. None when it never was.
    pub asked: Option<ReviewAsk>,
    /// The text of each passage before what was accepted, for the ones that changed.
    pub before: HashMap<SegmentId, String>,
}

/// Letters in each question of writing. The answer is as long as what is asked.
const LINES: usize = 3_000;
const DRAFT: &str = "review-draft";
pub(crate) const ASKED: &str = "review";

/// The names of the glossaries of a project, as they are written in the language of a text.
pub(crate) fn known(glossaries: &[Glossary], project: ProjectId, language: &str) -> Vec<Known> {
    use cuebrook_core::Category::{Diplomacy, Economy, Military, Other};
    glossaries
        .iter()
        .filter(|one| one.projects.is_empty() || one.projects.contains(&project))
        .flat_map(|glossary| {
            glossary.terms.iter().filter_map(|term| {
                let name = in_language(term, language).filter(|_| term.rule == Rule::Translate).unwrap_or(&term.text);
                // A common word that is almost another one is not a name that was missed.
                let common = matches!(term.category, Some(Military | Diplomacy | Economy | Other));
                let tall = name.chars().find(|c| c.is_alphabetic()).is_some_and(char::is_uppercase);
                (tall && (!common || !term.wrong.is_empty())).then(|| Known {
                    name: name.clone(),
                    wrong: term.wrong.clone(),
                    glossary: glossary.name.clone(),
                })
            })
        })
        .collect()
}

/// The same change that a person already refused.
fn refused(old: &[Suggestion], new: &Suggestion) -> bool {
    old.iter().any(|one| {
        one.verdict != Verdict::Open
            && one.segment == new.segment
            && one.fix == new.fix
            && one.before == new.before
            && one.pieces == new.pieces
    })
}

/// What each suggestion of a passage really is now. A person can undo a change in the editor, and then it is open again; or write another text,
/// and then the suggestion is about nothing.
fn standing(segment: &Segment, list: &[Suggestion]) -> Option<Vec<Verdict>> {
    let before = &list.first()?.before;
    if list.iter().any(|one| one.before != *before) {
        return None;
    }
    let accepted: Vec<_> = list.iter().filter(|one| one.verdict == Verdict::Accepted).collect();
    if apply(before, accepted.iter().copied()) == segment.text || (accepted.is_empty() && *before == segment.text) {
        return Some(list.iter().map(|one| one.verdict).collect());
    }
    let undone = |one: &Suggestion| if one.verdict == Verdict::Accepted { Verdict::Open } else { one.verdict };
    (*before == segment.text).then(|| list.iter().map(undone).collect())
}

type BySegment = HashMap<SegmentId, Vec<Suggestion>>;

/// The suggestions that are still about the text, passage by passage, with their real verdicts. And the ones that are not.
fn sorted(segments: &[Segment], all: Vec<Suggestion>) -> (BySegment, Vec<SuggestionId>) {
    let mut by = BySegment::new();
    for one in all {
        by.entry(one.segment).or_default().push(one);
    }
    let there: HashMap<_, _> = segments.iter().map(|one| (one.id, one)).collect();
    let mut lost = Vec::new();
    by.retain(|id, list| {
        let state = there.get(id).and_then(|segment| standing(segment, list));
        if let Some(state) = state {
            list.iter_mut().zip(state).for_each(|(one, verdict)| one.verdict = verdict);
            return true;
        }
        lost.extend(list.iter().map(|one| one.id));
        false
    });
    (by, lost)
}

impl Runner {
    /// Puts questions to a model or to a service, with the limit of the month and a record of what was sent.
    pub(crate) fn think(
        &self,
        task: &Task,
        mind: &Mind,
        questions: &[Question],
        cancel: &AtomicBool,
        hear: &mut dyn FnMut(usize, String) -> Result<()>,
    ) -> Result<()> {
        if questions.is_empty() {
            return Ok(());
        }
        let size = |one: &Question| one.text.chars().count() as u64;
        if let Some(service) = &mind.service {
            let spent = lock(&self.store).spent(service, self.engines.month_start())?;
            let letters = questions.iter().map(size).sum();
            self.engines.allow(service, spent, self.engines.cost(service, Amount::Letters(letters)))?;
        }
        let thinker: Box<dyn Thinker> = self.engines.thinker(mind, self.threads())?;
        let (mut lost, mut sent) = (None, 0);
        let already = lock(&self.store).task(task.id).map(|task| (task.sent, task.spent)).unwrap_or_default();
        let answer = thinker.think(questions, cancel, &mut |at, text| {
            if lost.is_some() || cancel.load(Ordering::Relaxed) {
                return;
            }
            sent += questions.get(at).map_or(0, size);
            if let Some(service) = &mind.service {
                let spent = self.engines.cost(service, Amount::Letters(sent));
                let month = self.engines.month_start();
                let noted = lock(&self.store).set_sent(task.id, service, month, already.0 + sent, already.1 + spent);
                lost = noted.err().map(Problem::from);
            }
            if lost.is_none() {
                lost = hear(at, text).err();
            }
            if lost.is_some() {
                cancel.store(true, Ordering::Relaxed);
            }
        });
        if let Some(problem) = lost {
            cancel.store(false, Ordering::Relaxed);
            return Err(problem);
        }
        answer?;
        if cancel.load(Ordering::Relaxed) { Err(Problem::Cancelled) } else { Ok(()) }
    }

    pub(crate) fn told(&self, task: &Task, done: usize, total: usize) {
        (self.tell)(Event::Transcribing { task: task.id, done: done as u64, total: total.max(1) as u64 });
    }

    pub(crate) fn review(&self, task: &Task, cancel: &AtomicBool) -> Result<()> {
        let layer = task.layer.ok_or(Problem::NotFound)?;
        let ask: ReviewAsk =
            serde_json::from_str(&task.options).map_err(|_| Problem::Unexpected("task: options".into()))?;
        let start = Instant::now();
        let asked: HashSet<_> = ask.fixes.iter().copied().collect();
        let (segments, language, known, kept, old) = {
            let mut store = lock(&self.store);
            store.begin_text(layer)?;
            let of = store.layer(layer)?;
            let project = store.one_media(of.media)?.media.project;
            let known = known(&store.glossaries()?, project, &of.language);
            (store.segments(layer)?, of.language, known, store.kept_names(project)?, store.suggestions(layer)?)
        };
        // What a person approved or locked is not looked at again.
        let open: Vec<_> = segments.iter().filter(|one| !one.locked && !one.text.trim().is_empty()).cloned().collect();
        if open.is_empty() {
            return Err(Problem::NoText);
        }
        let mut names = if asked.contains(&Fix::Name) { Names::new(known).suggest(&open) } else { Vec::new() };
        names.retain(|one| one.pieces.iter().all(|piece| !kept.contains(&one.before[piece.from..piece.to].to_owned())));
        let locked: HashSet<_> = segments.iter().filter(|one| one.locked).map(|one| one.id).collect();
        let mut plain = seen(&segments, &language, &asked);
        plain.retain(|one| !locked.contains(&one.segment));
        let mut written = Vec::new();
        let wants = [Fix::Grammar, Fix::Punctuation, Fix::Word].iter().any(|fix| asked.contains(fix));
        if let (Some(mind), true) = (&ask.mind, wants) {
            written = self.write_better(task, mind, layer, &open, &language, &asked, cancel)?;
        }
        let place: HashMap<_, _> = segments.iter().enumerate().map(|(at, one)| (one.id, at)).collect();
        let mut all: Vec<_> = without_overlaps([names, plain, written])
            .into_iter()
            .filter(|one| !refused(&old, one))
            .filter_map(|one| Some((*place.get(&one.segment)?, one)))
            .collect();
        all.sort_by_key(|(at, one)| (*at, one.pieces.first().map_or(0, |piece| piece.from)));
        let study = Study {
            part: ASKED.into(),
            body: task.options.clone(),
            stamp: stamp(&segments),
            engine: ask.mind.as_ref().map_or_else(String::new, Mind::name),
            language,
            created: now(),
        };
        let mut store = lock(&self.store);
        // What was decided about a text that is not there any more is only in the way.
        let (_, lost) = sorted(&store.segments(layer)?, old);
        store.drop_suggestions(&lost)?;
        store.suggest(layer, &all)?;
        store.save_study(layer, &study)?;
        store.save_study(layer, &Study { part: DRAFT.into(), body: "{}".into(), ..study })?;
        drop(store);
        self.journal.write(Note::Reviewed { suggestions: all.len(), took: start.elapsed().as_secs() });
        (self.tell)(Event::Text { layer });
        Ok(())
    }

    /// What the model would write, that is saved as it comes, and then the second look at each word that changed.
    #[allow(clippy::too_many_arguments, reason = "they are all of one step")]
    fn write_better(
        &self,
        task: &Task,
        mind: &Mind,
        layer: LayerId,
        open: &[Segment],
        language: &str,
        asked: &HashSet<Fix>,
        cancel: &AtomicBool,
    ) -> Result<Vec<Suggestion>> {
        // By the text, so a passage that changed since is asked again.
        let mut draft: HashMap<String, String> = lock(&self.store)
            .study(layer, DRAFT)?
            .filter(|study| study.engine == mind.name())
            .and_then(|study| serde_json::from_str(&study.body).ok())
            .unwrap_or_default();
        let mut missing: Vec<&str> = Vec::new();
        for one in open {
            if !draft.contains_key(&one.text) && !missing.contains(&one.text.as_str()) {
                missing.push(&one.text);
            }
        }
        let said: Vec<_> = missing.iter().map(|text| Said { who: String::new(), text: (*text).to_owned() }).collect();
        let blocks = cut(&said, LINES);
        let questions: Vec<_> = blocks.iter().map(|block| ask_writing(&missing[block.clone()], language)).collect();
        // The second look is short, and takes the last tenth.
        let total = questions.len() * 10 + 10;
        self.think(task, mind, &questions, cancel, &mut |at, text| {
            let Some(block) = blocks.get(at) else { return Ok(()) };
            let lines = read_writing(&text, block.len());
            for (line, new) in missing[block.clone()].iter().zip(lines) {
                draft.insert((*line).to_owned(), new.unwrap_or_else(|| (*line).to_owned()));
            }
            let body = serde_json::to_string(&draft).map_err(|_| Problem::Unexpected("review: draft".into()))?;
            let study = Study {
                part: DRAFT.into(),
                body,
                stamp: String::new(),
                engine: mind.name(),
                language: language.to_owned(),
                created: now(),
            };
            lock(&self.store).save_study(layer, &study)?;
            self.told(task, (at + 1) * 9, total);
            Ok(())
        })?;
        let mut list: Vec<_> =
            open.iter().filter_map(|one| Some(changes(one, draft.get(&one.text)?, asked))).flatten().collect();
        let doubts: Vec<_> = list.iter().filter(|one| one.fix != Fix::Punctuation).cloned().collect();
        let questions: Vec<_> =
            doubts.iter().flat_map(|one| ask_better(&one.before, &apply(&one.before, [one]))).collect();
        let mut answers = vec![String::new(); questions.len()];
        self.think(task, mind, &questions, cancel, &mut |at, text| {
            if let Some(place) = answers.get_mut(at) {
                *place = text;
            }
            Ok(())
        })?;
        let worse: HashSet<_> = doubts
            .iter()
            .zip(answers.chunks(2))
            .filter(|(_, two)| !matches!(two, [a, b] if is_better([a, b])))
            .map(|(one, _)| one.id)
            .collect();
        list.retain(|one| !worse.contains(&one.id));
        Ok(list)
    }
}

/// Says which text something was made from, so it is known when it is old.
pub(crate) fn stamp(segments: &[Segment]) -> String {
    // FNV-1a: it only has to change when a letter does.
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for one in segments {
        for byte in one.text.bytes().chain([0]) {
            hash = (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
        }
    }
    format!("{hash:016x}")
}

impl Library {
    /// Puts a task that is about a text in the queue. The one that is already waiting for the same is not doubled.
    pub(crate) fn think_about<T: Serialize>(
        &self,
        kind: TaskKind,
        layer: LayerId,
        ask: &T,
        service: Option<String>,
    ) -> Result<TaskId> {
        let media = self.store().layer(layer)?.media;
        let going = self.store().tasks()?.into_iter().find(|task| {
            task.layer == Some(layer)
                && task.kind == kind
                && matches!(task.state, cuebrook_core::TaskState::Waiting | cuebrook_core::TaskState::Running)
        });
        if let Some(task) = going {
            return Ok(task.id);
        }
        let task = NewTask {
            kind,
            media,
            layer: None,
            into: Some(layer),
            options: serde_json::to_string(ask).map_err(|_| Problem::Unexpected("task: options".into()))?,
            service,
            priority: 0,
            follows: None,
        };
        let id = self.store().add_tasks(&[task], now())?.first().copied().ok_or(Problem::NotFound)?;
        self.tasks_changed();
        Ok(id)
    }

    pub fn review_text(&self, layer: LayerId, ask: &ReviewAsk) -> Result<TaskId> {
        let service = ask.mind.as_ref().and_then(|mind| mind.service.clone());
        self.think_about(TaskKind::Review, layer, ask, service)
    }

    pub fn review_view(&self, layer: LayerId) -> Result<ReviewView> {
        let store = self.store();
        let segments = store.segments(layer)?;
        let (by, _) = sorted(&segments, store.suggestions(layer)?);
        let asked = store.study(layer, ASKED)?.and_then(|study| serde_json::from_str(&study.body).ok());
        let mut view = ReviewView { asked, ..ReviewView::default() };
        for segment in &segments {
            let Some(list) = by.get(&segment.id) else { continue };
            if list.iter().any(|one| one.verdict == Verdict::Accepted) {
                view.before.insert(segment.id, list[0].before.clone());
            }
            view.suggestions.extend(list.iter().map(|one| SuggestionView {
                suggestion: one.clone(),
                from: segment.from,
                to: segment.to,
                parts: parts(one),
            }));
        }
        Ok(view)
    }

    /// Accepts or refuses suggestions, all in one step that can be undone. Says how many were about a text that is not there any more.
    pub fn judge_suggestions(&self, layer: LayerId, ids: &[SuggestionId], verdict: Verdict) -> Result<usize> {
        let mut store = self.store();
        let done = judge(&mut store, layer, ids, verdict)?;
        drop(store);
        (self.tell)(Event::Text { layer });
        Ok(done)
    }
}

pub(crate) fn judge(store: &mut Store, layer: LayerId, ids: &[SuggestionId], verdict: Verdict) -> Result<usize> {
    let segments = store.segments(layer)?;
    let (mut by, lost) = sorted(&segments, store.suggestions(layer)?);
    let wanted: HashSet<_> = ids.iter().collect();
    let (mut before, mut after) = (Vec::new(), Vec::new());
    let mut verdicts: HashMap<_, Vec<_>> = HashMap::new();
    for segment in &segments {
        let Some(list) = by.get_mut(&segment.id) else { continue };
        if !list.iter().any(|one| wanted.contains(&one.id)) {
            continue;
        }
        // A person locked it after it was suggested.
        if segment.locked && verdict == Verdict::Accepted {
            continue;
        }
        let was = list.iter().any(|one| one.fix == Fix::Paragraph && one.verdict == Verdict::Accepted);
        for one in list.iter_mut().filter(|one| wanted.contains(&one.id)) {
            one.verdict = verdict;
        }
        for one in list.iter() {
            verdicts.entry(one.verdict).or_default().push(one.id);
        }
        let accepted: Vec<_> = list.iter().filter(|one| one.verdict == Verdict::Accepted).collect();
        let text = Segment { paragraph: segment.paragraph && !was, ..segment.clone() };
        let new = reviewed(&text, &accepted).unwrap_or_else(|| {
            let back = cuebrook_core::write(&text, &list[0].before);
            Segment { origin: if back.text == segment.text { segment.origin } else { back.origin }, ..back }
        });
        if new != *segment {
            before.push(segment.id);
            after.push(new);
        }
    }
    if !before.is_empty() {
        store.change_text(layer, "review", &before, &after, now())?;
    }
    for (verdict, ids) in verdicts {
        store.judge(&ids, verdict)?;
    }
    store.drop_suggestions(&lost)?;
    Ok(lost.iter().filter(|id| wanted.contains(id)).count())
}
