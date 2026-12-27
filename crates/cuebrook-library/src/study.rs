//! What a text is about: a summary, chapters, quotes, names and the minutes of a meeting. Each sentence knows the passage it comes from.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::atomic::AtomicBool;
use std::time::Instant;

use cuebrook_core::context::{Speech, questions, speech};
use cuebrook_core::review::{Fix, Names, Suggestion, Verdict, plain};
use cuebrook_core::{Category, LayerId, LayerKind, MediaId, Role, Segment, SegmentId, SpeakerId, TaskId};
use cuebrook_language::think::{
    BLOCK, Fact, Said, ask_best, ask_chapters, ask_duties, ask_facts, ask_idioms, ask_names, ask_quotes, ask_speech,
    ask_titles, ask_topics, cut, read_chapters, read_duties, read_facts, read_idioms, read_list, read_names,
    read_numbers, read_speech,
};
use cuebrook_language::{Looked, Question};
use cuebrook_storage::{Store, Study, Task, TaskKind};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::queue::Runner;
use crate::review::{Mind, judge, known, stamp};
use crate::translation::in_language;
use crate::{Event, Library, Note, Problem, Result, lock, now};

/// What to look for in a text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Part {
    /// The summary, with titles, chapters, quotes and topics.
    Summary,
    /// Names, and what kind of speech each passage is.
    Context,
    /// Decisions, and what is still to do.
    Minutes,
    /// Groups of words that a translation has to adapt. Only for a translation.
    Idioms,
}

impl Part {
    fn name(self) -> &'static str {
        match self {
            Self::Summary => "summary",
            Self::Context => "context",
            Self::Minutes => "minutes",
            Self::Idioms => "idioms",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StudyAsk {
    pub parts: Vec<Part>,
    pub mind: Mind,
    /// The language to write in. Quotes and names stay in the one of the recording.
    pub language: String,
}

/// A sentence, and where it comes from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Linked {
    pub text: String,
    pub segment: SegmentId,
    pub from: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChapterView {
    pub title: String,
    pub about: String,
    pub segment: SegmentId,
    pub from: u64,
    /// Where the next one starts, or the text ends.
    pub to: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Summary {
    /// The long summary. The short ones are some of these sentences.
    pub facts: Vec<Linked>,
    pub short: Vec<usize>,
    pub medium: Vec<usize>,
    pub titles: Vec<String>,
    pub chapters: Vec<ChapterView>,
    pub quotes: Vec<SegmentId>,
    /// A word and in how many passages it is said.
    pub topics: Vec<(String, usize)>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Minutes {
    pub decisions: Vec<Linked>,
    pub next: Vec<Linked>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Context {
    names: Vec<(String, Category)>,
    speech: HashMap<SegmentId, Speech>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IdiomView {
    pub segment: SegmentId,
    pub said: String,
    pub literal: String,
    pub meaning: String,
}

/// A part, and what is known about how it was made.
#[derive(Debug, Clone, Serialize)]
pub struct Made<T> {
    #[serde(flatten)]
    pub what: T,
    pub engine: String,
    pub language: String,
    /// The text changed after it.
    pub old: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct Pair {
    pub question: SegmentId,
    pub answer: SegmentId,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AnalysisView {
    pub layer: LayerId,
    pub language: String,
    pub summary: Option<Made<Summary>>,
    pub minutes: Option<Made<Minutes>>,
    /// Found by reading, with no model.
    pub pairs: Vec<Pair>,
    pub lines: Vec<LineView>,
}

#[derive(Debug, Clone, Serialize)]
pub struct LineView {
    pub segment: SegmentId,
    pub from: u64,
    pub to: u64,
    pub speaker: Option<SpeakerId>,
    pub text: String,
    pub note: String,
}

/// A name or a term that is said, from a glossary or found by the model.
#[derive(Debug, Clone, Serialize)]
pub struct NameView {
    pub name: String,
    pub category: Category,
    /// In how many passages.
    pub times: usize,
    /// The glossary that has it. A name with none was found in the text.
    pub glossary: Option<String>,
    pub office: Option<cuebrook_core::Office>,
}

/// A piece of a passage, and what it is when it is a name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Bit {
    pub text: String,
    pub category: Option<Category>,
}

#[derive(Debug, Clone, Serialize)]
pub struct MarkedLine {
    pub segment: SegmentId,
    pub from: u64,
    pub speech: Option<Speech>,
    pub bits: Vec<Bit>,
}

/// A name that was heard almost as one of the glossary.
#[derive(Debug, Clone, Serialize)]
pub struct Doubt {
    pub heard: String,
    pub name: String,
    pub glossary: String,
    pub segments: Vec<SegmentId>,
    /// The first time, to hear it.
    pub from: u64,
    pub to: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct ContextView {
    pub layer: LayerId,
    pub language: String,
    pub names: Vec<NameView>,
    pub lines: Vec<MarkedLine>,
    pub doubts: Vec<Doubt>,
    /// What a model found, and when it was not asked yet, nothing.
    pub engine: Option<String>,
    pub old: bool,
}

/// Sentences of the medium summary, and of the short one.
const MEDIUM: usize = 6;
const SHORT: usize = 3;

fn body<T: Serialize>(what: &T) -> Result<String> {
    serde_json::to_string(what).map_err(|_| Problem::Unexpected("study: not written".into()))
}

fn made<T: DeserializeOwned>(store: &Store, layer: LayerId, part: Part, now: &str) -> Result<Option<Made<T>>> {
    let Some(study) = store.study(layer, part.name())? else { return Ok(None) };
    // One that an older version wrote in another form is as if it was not there.
    let Ok(what) = serde_json::from_str(&study.body) else { return Ok(None) };
    Ok(Some(Made { what, engine: study.engine, language: study.language, old: study.stamp != now }))
}

/// The passages of a text with who says each one, for a model.
fn said(store: &Store, media: MediaId, segments: &[Segment]) -> Result<Vec<Said>> {
    let names: HashMap<_, _> = store.speakers(media)?.into_iter().map(|one| (one.id, one.name)).collect();
    Ok(segments
        .iter()
        .map(|one| Said {
            who: one.speaker.and_then(|id| names.get(&id)).cloned().unwrap_or_default(),
            text: one.text.clone(),
        })
        .collect())
}

/// Everything that a part asks about a text that was cut in blocks.
struct Reader<'a> {
    segments: &'a [Segment],
    said: &'a [Said],
    language: &'a str,
}

impl Reader<'_> {
    fn link(&self, fact: &Fact, start: usize) -> Linked {
        let of = &self.segments[start + fact.passage];
        Linked { text: fact.text.clone(), segment: of.id, from: of.from }
    }
}

/// Where a block starts, its passages, and the answer to each question.
type Answered<const N: usize> = (usize, Vec<Said>, [String; N]);

impl Runner {
    pub(crate) fn study(&self, task: &Task, cancel: &AtomicBool) -> Result<()> {
        let layer = task.layer.ok_or(Problem::NotFound)?;
        let ask: StudyAsk =
            serde_json::from_str(&task.options).map_err(|_| Problem::Unexpected("task: options".into()))?;
        let start = Instant::now();
        let (segments, said) = {
            let mut store = lock(&self.store);
            let of = store.layer(layer)?;
            // The idioms are in the original, and are kept with the translation that needs them.
            let text = of.source.filter(|_| ask.parts == [Part::Idioms]).unwrap_or(layer);
            store.begin_text(text)?;
            let mut segments = store.segments(text)?;
            segments.retain(|one| !one.text.trim().is_empty());
            let said = said(&store, of.media, &segments)?;
            (segments, said)
        };
        if segments.is_empty() {
            return Err(Problem::NoText);
        }
        let reader = Reader { segments: &segments, said: &said, language: &ask.language };
        let stamp = stamp(&segments);
        for (at, part) in ask.parts.iter().enumerate() {
            let ready = lock(&self.store).study(layer, part.name())?;
            // Made before the app was closed, by this same task.
            let same = |one: &Study| {
                one.stamp == stamp
                    && one.engine == ask.mind.name()
                    && one.language == ask.language
                    && one.created.0 >= task.created.0
            };
            if ready.as_ref().is_some_and(same) {
                continue;
            }
            let share = |done: usize, total: usize| {
                self.told(task, at * 1_000 + done * 1_000 / total.max(1), ask.parts.len() * 1_000);
            };
            let body = match part {
                Part::Summary => body(&self.summary(task, &ask.mind, &reader, cancel, &share)?)?,
                Part::Context => body(&self.context(task, &ask.mind, &reader, cancel, &share)?)?,
                Part::Minutes => body(&self.minutes(task, &ask.mind, &reader, cancel, &share)?)?,
                Part::Idioms => body(&self.idioms(task, &ask.mind, &reader, cancel, &share)?)?,
            };
            let study = Study {
                part: part.name().into(),
                body,
                stamp: stamp.clone(),
                engine: ask.mind.name(),
                language: ask.language.clone(),
                created: now(),
            };
            lock(&self.store).save_study(layer, &study)?;
            (self.tell)(Event::Text { layer });
        }
        self.journal.write(Note::Understood { passages: segments.len(), took: start.elapsed().as_secs() });
        Ok(())
    }

    /// Asks the same of each block, and gives back the answers block by block.
    #[allow(clippy::too_many_arguments, reason = "they are all of one step")]
    fn each<const N: usize>(
        &self,
        task: &Task,
        mind: &Mind,
        reader: &Reader<'_>,
        cancel: &AtomicBool,
        share: &dyn Fn(usize, usize),
        ask: impl Fn(&[Said]) -> [Question; N],
    ) -> Result<Vec<Answered<N>>> {
        let blocks = cut(reader.said, BLOCK);
        let questions: Vec<_> = blocks.iter().flat_map(|block| ask(&reader.said[block.clone()])).collect();
        let mut answers = vec![String::new(); questions.len()];
        self.think(task, mind, &questions, cancel, &mut |at, text| {
            answers[at] = text;
            share(at + 1, questions.len() + 1);
            Ok(())
        })?;
        let mut answers = answers.into_iter();
        Ok(blocks
            .into_iter()
            .map(|block| {
                let these = std::array::from_fn(|_| answers.next().unwrap_or_default());
                (block.start, reader.said[block].to_vec(), these)
            })
            .collect())
    }

    fn summary(
        &self,
        task: &Task,
        mind: &Mind,
        reader: &Reader<'_>,
        cancel: &AtomicBool,
        share: &dyn Fn(usize, usize),
    ) -> Result<Summary> {
        let to = reader.language;
        let answers = self.each(task, mind, reader, cancel, share, |block| {
            [ask_facts(block, to), ask_chapters(block, to), ask_quotes(block), ask_topics(block)]
        })?;
        let mut out = Summary::default();
        let mut words: Vec<String> = Vec::new();
        for (start, block, [facts, chapters, quotes, topics]) in &answers {
            out.facts.extend(read_facts(facts, block).iter().map(|fact| reader.link(fact, *start)));
            for chapter in read_chapters(chapters, block.len()) {
                let of = &reader.segments[start + chapter.passage];
                out.chapters.push(ChapterView {
                    title: chapter.title,
                    about: chapter.about,
                    segment: of.id,
                    from: of.from,
                    to: 0,
                });
            }
            out.quotes.extend(read_numbers(quotes, block.len()).iter().map(|at| reader.segments[start + at].id));
            words.extend(read_list(topics));
        }
        let end = reader.segments.iter().map(|one| one.to).max().unwrap_or(0);
        for at in 0..out.chapters.len() {
            out.chapters[at].to = out.chapters.get(at + 1).map_or(end, |next| next.from);
        }
        out.topics = topics(&words, reader.segments);
        let facts: Vec<_> = out.facts.iter().map(|one| Fact { text: one.text.clone(), passage: 0 }).collect();
        if facts.is_empty() {
            return Ok(out);
        }
        // Many hours have more sentences than fit in a question. The first of each block is the one that says most.
        let few: Vec<_> = (0..facts.len()).step_by(facts.len().div_ceil(60)).collect();
        let list: Vec<_> = few.iter().map(|at| facts[*at].clone()).collect();
        let mut last = vec![ask_titles(&list, to)];
        let sizes = [SHORT, MEDIUM].map(|size| size.min(list.len()));
        last.extend(sizes.iter().filter(|size| **size < list.len()).map(|size| ask_best(&list, *size)));
        let mut answers = vec![String::new(); last.len()];
        self.think(task, mind, &last, cancel, &mut |at, text| {
            answers[at] = text;
            Ok(())
        })?;
        out.titles = read_list(&answers[0]);
        let mut chosen = answers[1..].iter();
        for (size, place) in sizes.into_iter().zip([&mut out.short, &mut out.medium]) {
            *place = if size < list.len() {
                let answer = chosen.next().map(|text| read_numbers(text, list.len())).unwrap_or_default();
                answer.into_iter().map(|at| few[at]).collect()
            } else {
                Vec::new()
            };
            if place.is_empty() {
                *place = few.iter().take(size).copied().collect();
            }
        }
        Ok(out)
    }

    fn context(
        &self,
        task: &Task,
        mind: &Mind,
        reader: &Reader<'_>,
        cancel: &AtomicBool,
        share: &dyn Fn(usize, usize),
    ) -> Result<Context> {
        let answers = self.each(task, mind, reader, cancel, share, |block| {
            let [opinions, others] = ask_speech(block);
            [ask_names(block), opinions, others]
        })?;
        let mut out = Context::default();
        for (start, block, [names, opinions, others]) in &answers {
            for (name, category) in read_names(names, block) {
                if !out.names.iter().any(|(one, _)| plain(one) == plain(&name)) {
                    out.names.push((name, category));
                }
            }
            let kinds = read_speech([opinions, others], block.len());
            out.speech.extend(kinds.into_iter().enumerate().map(|(at, kind)| (reader.segments[start + at].id, kind)));
        }
        Ok(out)
    }

    fn minutes(
        &self,
        task: &Task,
        mind: &Mind,
        reader: &Reader<'_>,
        cancel: &AtomicBool,
        share: &dyn Fn(usize, usize),
    ) -> Result<Minutes> {
        let answers = self.each(task, mind, reader, cancel, share, |block| ask_duties(block, reader.language))?;
        let mut out = Minutes::default();
        for (start, block, [decided, next]) in &answers {
            for duty in read_duties([decided, next], block) {
                let linked = reader.link(&Fact { text: duty.text, passage: duty.passage }, *start);
                if duty.next { &mut out.next } else { &mut out.decisions }.push(linked);
            }
        }
        Ok(out)
    }

    fn idioms(
        &self,
        task: &Task,
        mind: &Mind,
        reader: &Reader<'_>,
        cancel: &AtomicBool,
        share: &dyn Fn(usize, usize),
    ) -> Result<Vec<IdiomView>> {
        let answers = self.each(task, mind, reader, cancel, share, |block| [ask_idioms(block, reader.language)])?;
        let mut out = Vec::new();
        for (start, block, [text]) in &answers {
            out.extend(read_idioms(text, block).into_iter().map(|one| IdiomView {
                segment: reader.segments[start + one.passage].id,
                said: one.said,
                literal: one.literal,
                meaning: one.meaning,
            }));
        }
        Ok(out)
    }
}

/// Words that are in every text and are the subject of none. A model asked about a short text gives them.
const EMPTY: &[&str] = &[
    "que", "para", "por", "com", "uma", "como", "mas", "foi", "ele", "ela", "eles", "isso", "esse", "essa", "este",
    "esta", "nao", "sim", "muito", "mais", "quando", "onde", "quem", "porque", "fazer", "faz", "tem", "ser", "voce",
    "seu", "sua", "meu", "minha", "gente", "coisa", "what", "that", "this", "with", "for", "from", "have", "has",
    "you", "your", "can", "will", "would", "they", "them", "there", "when", "where", "who", "which", "and", "but",
    "not", "are", "was", "were", "been", "very", "just", "about", "ask", "say", "said", "does", "did", "one", "the",
    "his", "her", "our", "los", "las", "una", "como", "pero", "cuando", "donde", "quien", "porque", "hacer", "les",
    "des", "une", "pour", "avec", "mais", "quand", "qui", "est", "dans", "der", "die", "das", "und", "mit", "ist",
    "nicht", "che", "per", "con", "sono", "non",
];

/// The subjects that are really said, with how many passages say them. A plural counts with its word.
fn topics(words: &[String], segments: &[Segment]) -> Vec<(String, usize)> {
    let root = |word: &str| -> String {
        let letters: Vec<_> = plain(word).chars().collect();
        letters[..if letters.len() > 5 { letters.len() - 1 } else { letters.len() }].iter().collect()
    };
    let texts: Vec<Vec<String>> = segments
        .iter()
        .map(|one| {
            one.text.split(|c: char| !c.is_alphanumeric()).filter(|word| word.chars().count() > 2).map(plain).collect()
        })
        .collect();
    let mut out: BTreeMap<String, (String, usize)> = BTreeMap::new();
    for word in words {
        let root = root(word);
        let known = out.keys().any(|one| one.starts_with(&root) || root.starts_with(one.as_str()));
        if root.chars().count() < 3 || known || EMPTY.contains(&plain(word).as_str()) {
            continue;
        }
        let times = texts.iter().filter(|text| text.iter().any(|one| one.starts_with(&root))).count();
        if times > 1 {
            out.insert(root, (word.to_lowercase(), times));
        }
    }
    let mut out: Vec<_> = out.into_values().collect();
    out.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    out.truncate(12);
    out
}

impl Library {
    pub fn study_text(&self, layer: LayerId, ask: &StudyAsk) -> Result<TaskId> {
        if ask.parts.is_empty() {
            return Err(Problem::Unexpected("study: nothing asked".into()));
        }
        self.think_about(TaskKind::Study, layer, ask, ask.mind.service.clone())
    }

    pub fn analysis_view(&self, media: MediaId) -> Result<Option<AnalysisView>> {
        let Some(layer) = self.main_layer(media)? else { return Ok(None) };
        let store = self.store();
        let mut segments = store.segments(layer)?;
        segments.retain(|one| !one.text.trim().is_empty());
        let stamp = stamp(&segments);
        let id = |at: usize| segments[at].id;
        Ok(Some(AnalysisView {
            layer,
            language: store.layer(layer)?.language,
            summary: made(&store, layer, Part::Summary, &stamp)?,
            minutes: made(&store, layer, Part::Minutes, &stamp)?,
            pairs: questions(&segments).into_iter().map(|(a, b)| Pair { question: id(a), answer: id(b) }).collect(),
            lines: segments
                .iter()
                .map(|one| LineView {
                    segment: one.id,
                    from: one.from,
                    to: one.to,
                    speaker: one.speaker,
                    text: one.text.clone(),
                    note: one.note.clone(),
                })
                .collect(),
        }))
    }

    /// The idioms of the original of a translation.
    pub fn idioms(&self, layer: LayerId) -> Result<Option<Vec<IdiomView>>> {
        let study = self.store().study(layer, Part::Idioms.name())?;
        Ok(study.and_then(|study| serde_json::from_str(&study.body).ok()))
    }

    pub fn context_view(&self, media: MediaId) -> Result<Option<ContextView>> {
        let Some(layer) = self.main_layer(media)? else { return Ok(None) };
        let (language, mut segments, found, glossaries, kept, speakers, project) = {
            let store = self.store();
            let segments = store.segments(layer)?;
            let whole: Vec<_> = segments.iter().filter(|one| !one.text.trim().is_empty()).cloned().collect();
            let project = store.one_media(media)?.media.project;
            let language = store.layer(layer)?.language;
            let found: Option<Made<Context>> = made(&store, layer, Part::Context, &stamp(&whole))?;
            (language, whole, found, store.glossaries()?, store.kept_names(project)?, store.speakers(media)?, project)
        };
        segments.sort_by_key(|one| (one.from, one.to));
        let texts: Vec<_> = segments.iter().map(|one| Looked::new(&one.text)).collect();
        // Only the terms whose first word is somewhere are looked for: a ready glossary has a thousand of them.
        let words: HashSet<String> =
            segments.iter().flat_map(|one| one.text.split(|c: char| !c.is_alphanumeric())).map(plain).collect();
        let there = |name: &str| {
            let first = name.split(|c: char| !c.is_alphanumeric()).find(|word| !word.is_empty());
            first.is_some_and(|word| words.contains(&plain(word)) || !word.is_ascii())
        };
        let mut names: Vec<(NameView, Vec<String>)> = Vec::new();
        let mut add = |view: NameView, forms: Vec<String>| {
            if !names.iter().any(|(one, _)| plain(&one.name) == plain(&view.name)) {
                names.push((view, forms));
            }
        };
        for glossary in glossaries.iter().filter(|one| one.projects.is_empty() || one.projects.contains(&project)) {
            for term in &glossary.terms {
                let name = in_language(term, &language).unwrap_or(&term.text);
                let forms: Vec<_> = [name, &term.text].into_iter().filter(|one| there(one)).cloned().collect();
                if !forms.is_empty() {
                    let view = NameView {
                        name: name.clone(),
                        category: term.category.unwrap_or(Category::Name),
                        times: 0,
                        glossary: Some(glossary.name.clone()),
                        office: term.office.clone(),
                    };
                    add(view, forms);
                }
            }
        }
        for (name, category) in found.iter().flat_map(|one| &one.what.names) {
            let view = NameView { name: name.clone(), category: *category, times: 0, glossary: None, office: None };
            add(view, vec![name.clone()]);
        }
        // Where each name is, the longest first, so a name inside another is not counted twice.
        names.sort_by_key(|(one, _)| std::cmp::Reverse(one.name.len()));
        let mut places: Vec<Vec<(usize, usize, Category)>> = vec![Vec::new(); segments.len()];
        for (view, forms) in &mut names {
            for (text, taken) in texts.iter().zip(&mut places) {
                let before = taken.len();
                for (from, to) in forms.iter().flat_map(|form| text.all(form)) {
                    if !taken.iter().any(|(a, b, _)| from < *b && *a < to) {
                        taken.push((from, to, view.category));
                    }
                }
                view.times += usize::from(taken.len() > before);
            }
        }
        let narrators: Vec<_> = speakers.iter().filter(|one| one.role == Role::Narrator).map(|one| one.id).collect();
        let kinds = speech(&segments, &narrators);
        let lines = segments
            .iter()
            .zip(places)
            .zip(kinds)
            .map(|((one, places), kind)| MarkedLine {
                segment: one.id,
                from: one.from,
                speech: kind.or_else(|| found.as_ref()?.what.speech.get(&one.id).copied()),
                bits: bits(&one.text, places),
            })
            .collect();
        let doubts = doubts(&Names::new(known(&glossaries, project, &language)), &segments, &kept);
        let mut names: Vec<_> = names.into_iter().map(|(one, _)| one).filter(|one| one.times > 0).collect();
        names.sort_by(|a, b| b.times.cmp(&a.times).then_with(|| a.name.cmp(&b.name)));
        Ok(Some(ContextView {
            layer,
            language,
            names,
            lines,
            doubts,
            old: found.as_ref().is_some_and(|one| one.old),
            engine: found.map(|one| one.engine),
        }))
    }

    /// Puts the name of the glossary where it was heard in another way, in every passage, as one change that can be undone. What was heard stays
    /// in the list of suggestions.
    pub fn use_name(&self, layer: LayerId, heard: &str, name: &str) -> Result<usize> {
        let mut store = self.store();
        let of = store.layer(layer)?;
        let project = store.one_media(of.media)?.media.project;
        let known = known(&store.glossaries()?, project, &of.language);
        let segments = store.segments(layer)?;
        let mine = |one: &Suggestion| {
            one.fix == Fix::Name
                && one.pieces.iter().all(|piece| &one.before[piece.from..piece.to] == heard && piece.text == name)
        };
        let new: Vec<_> = Names::new(known).suggest(&segments).into_iter().filter(mine).collect();
        let there = store.suggestions(layer)?;
        let ids: Vec<_> = new
            .iter()
            .map(|one| {
                let same = there
                    .iter()
                    .find(|old| old.segment == one.segment && old.pieces == one.pieces && old.before == one.before);
                same.map_or(one.id, |old| old.id)
            })
            .collect();
        let place: HashMap<_, _> = segments.iter().enumerate().map(|(at, one)| (one.id, at)).collect();
        let missing: Vec<_> = new
            .into_iter()
            .filter(|one| ids.contains(&one.id))
            .filter_map(|one| Some((*place.get(&one.segment)?, one)))
            .collect();
        store.add_suggestions(layer, &missing)?;
        judge(&mut store, layer, &ids, Verdict::Accepted)?;
        drop(store);
        (self.tell)(Event::Text { layer });
        Ok(ids.len())
    }

    /// It was heard right. It is not asked again in this project.
    pub fn keep_name(&self, layer: LayerId, heard: &str) -> Result<()> {
        let mut store = self.store();
        let media = store.layer(layer)?.media;
        let project = store.one_media(media)?.media.project;
        let heard: String = heard.trim().chars().take(200).collect();
        store.keep_name(project, &heard)?;
        let about = |one: &Suggestion| {
            one.fix == Fix::Name
                && one.verdict == Verdict::Open
                && one.pieces.iter().any(|piece| one.before.get(piece.from..piece.to) == Some(&heard))
        };
        let ids: Vec<_> = store.suggestions(layer)?.into_iter().filter(about).map(|one| one.id).collect();
        store.judge(&ids, Verdict::Rejected)?;
        drop(store);
        (self.tell)(Event::Text { layer });
        Ok(())
    }

    /// The length of what was said about each subject, in the whole library.
    pub fn themes(&self) -> Result<Vec<(String, u64)>> {
        let mut out: BTreeMap<String, (String, u64)> = BTreeMap::new();
        for (_, _, length, study) in self.store().every_study(Part::Summary.name())? {
            let Ok(summary) = serde_json::from_str::<Summary>(&study.body) else { continue };
            for (word, _) in summary.topics.iter().take(5) {
                out.entry(plain(word)).or_insert_with(|| (word.clone(), 0)).1 += length;
            }
        }
        let mut out: Vec<_> = out.into_values().collect();
        out.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        out.truncate(8);
        Ok(out)
    }

    /// The kind of a layer that can be studied: a transcript, or subtitles that came in its place.
    pub fn is_translation(&self, layer: LayerId) -> Result<bool> {
        Ok(self.store().layer(layer)?.kind == LayerKind::Translation)
    }
}

/// A text cut where its names are.
fn bits(text: &str, mut places: Vec<(usize, usize, Category)>) -> Vec<Bit> {
    places.sort_by_key(|(from, ..)| *from);
    let (mut out, mut at) = (Vec::new(), 0);
    for (from, to, category) in places {
        if from > at {
            out.push(Bit { text: text[at..from].to_owned(), category: None });
        }
        out.push(Bit { text: text[from..to].to_owned(), category: Some(category) });
        at = to;
    }
    if at < text.len() {
        out.push(Bit { text: text[at..].to_owned(), category: None });
    }
    out
}

fn doubts(names: &Names, segments: &[Segment], kept: &[String]) -> Vec<Doubt> {
    let mut out: Vec<Doubt> = Vec::new();
    for segment in segments {
        for (piece, known) in names.almost(&segment.text) {
            let heard = &segment.text[piece.from..piece.to];
            if kept.iter().any(|one| one == heard) {
                continue;
            }
            if let Some(same) = out.iter_mut().find(|one| one.heard == heard && one.name == known.name) {
                same.segments.push(segment.id);
                continue;
            }
            out.push(Doubt {
                heard: heard.to_owned(),
                name: known.name.clone(),
                glossary: known.glossary.clone(),
                segments: vec![segment.id],
                from: segment.from,
                to: segment.to,
            });
        }
    }
    out.sort_by_key(|one| std::cmp::Reverse(one.segments.len()));
    out
}

#[cfg(test)]
mod tests {
    use cuebrook_core::Origin;

    use super::*;

    #[test]
    fn a_subject_counts_only_when_it_is_said() {
        let say = |text: &str| Segment::new(0, 1, text, Origin::Machine);
        let text = [say("A comporta abriu."), say("As comportas são velhas."), say("Uma escola.")];
        let words = ["Comporta", "comportas", "escola", "Futebol", "a", "são"].map(str::to_owned);
        assert_eq!(topics(&words, &text), [("comporta".to_owned(), 2)]);
    }

    #[test]
    fn a_text_is_cut_where_its_names_are_and_nothing_is_lost() {
        let text = "Que a OTAN não foi à Ucrânia.";
        let places = vec![(24, 32, Category::Place), (6, 10, Category::Acronym)];
        let list = bits(text, places);
        assert_eq!(list.iter().map(|one| one.text.as_str()).collect::<String>(), text);
        assert_eq!(list.iter().filter(|one| one.category.is_some()).count(), 2);
    }
}
