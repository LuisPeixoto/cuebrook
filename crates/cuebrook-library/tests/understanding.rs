//! What is understood of a text, in the queue, with a model that follows a script. It also tries to change what was said, as real ones do.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use cuebrook_core::review::{Fix, Verdict};
use cuebrook_core::{
    AudioTrack, Category, Format, Glossary, GlossaryId, LayerId, LayerKind, MediaId, Moment, Name, Origin, Probe, Rule,
    Segment, SegmentId, Signature, Speaker, SpeakerId, TaskId, TaskState, Term, TermId,
};
use cuebrook_engine::EngineError;
use cuebrook_language::think::Grade;
use cuebrook_language::{Question, Thinker, Writer};
use cuebrook_library::{
    Amount, Change, Chosen, CrossAsk, Engines, Journal, Library, Mind, Nearness, Options, Part, Problem, ReviewAsk,
    Sense, StudyAsk,
};
use cuebrook_media::Tools;
use cuebrook_storage::{NewLayer, NewMedia, NewProject, Task};
use tempfile::TempDir;

#[derive(Default)]
struct Desk {
    asked: Mutex<Vec<String>>,
    /// Stops at this question, once, as a power cut would.
    cut: Mutex<Option<usize>>,
    away: AtomicBool,
}

struct Script(Arc<Desk>, bool);

/// The numbered lines between the start of a question and its task.
fn lines(text: &str, mark: char) -> Vec<String> {
    let body = text.split_once("\n\n").unwrap().1.split_once("\n\nTask:").map_or("", |(body, _)| body);
    body.lines().filter_map(|line| Some(line.split_once(mark)?.1.to_owned())).collect()
}

fn answer(text: &str) -> String {
    let numbered = |list: Vec<String>| -> String {
        list.iter().enumerate().map(|(at, line)| format!("{}|{line}", at + 1)).collect::<Vec<_>>().join("\n")
    };
    match text {
        _ if text.contains("proofread the writing") => numbered(
            lines(text, '|')
                .into_iter()
                .map(|line| match line.as_str() {
                    "the river dont wait" => "The river don't wait.".into(),
                    "we was there twice" => "We were there twice.".into(),
                    "he is a thief" => "He is a controversial person.".into(),
                    "i found a paper" => "I fount a paper.".into(),
                    _ => line,
                })
                .collect(),
        ),
        _ if text.contains("Which one is the better writing") => {
            // The word that does not exist is never better, and the other change always is.
            let (a, b) = text.split_once("\nA: ").unwrap().1.split_once("\nB: ").unwrap();
            let good = |text: &str| !text.contains("fount") && !text.contains("we was");
            match (good(a), good(b)) {
                (true, false) => "A",
                (false, true) => "B",
                _ => "=",
            }
            .into()
        }
        _ if text.contains("summarise the recording") => {
            "Ana said that nobody signed the order.|1\nThe school was under water.|3\nSomething without a place|99"
                .into()
        }
        _ if text.contains("into 1 to 1 chapters") || text.contains("chapters, by subject") => {
            "The order|who signed|1".into()
        }
        _ if text.contains("strongest quotes") => "3\n77".into(),
        _ if text.contains("main subjects") => "order\nfootball".into(),
        _ if text.contains("suggest three titles") => "One\nTwo\nThree".into(),
        _ if text.contains("must know first") => "1\n2".into(),
        _ if text.contains("every proper name") => "Bruno Lima|person\nNobody Else|person".into(),
        _ if text.contains("gives an opinion") => "3".into(),
        _ if text.contains("repeats what another person said") => "0".into(),
        _ if text.contains("agreed or decided") => "0".into(),
        _ if text.contains("promised to do") => "Bruno Lima will send the order on Friday.|4".into(),
        _ if text.contains("compare each translation") => numbered(
            lines(text, '>')
                .into_iter()
                .map(|line| if line.contains("controversa") { "L|softer".into() } else { "H|=".into() })
                .collect(),
        ),
        _ if text.contains("improve each translation") => numbered(
            lines(text, '>').into_iter().map(|line| line.replace("uma pessoa controversa", "um ladrão")).collect(),
        ),
        _ if text.contains("list the idioms") => {
            "1|sign their name|assinar o nome|assumir a culpa\n2|not there|x|y".into()
        }
        _ => panic!("nobody wrote an answer for: {text}"),
    }
}

impl Thinker for Script {
    fn external(&self) -> bool {
        self.1
    }

    fn think(
        &self,
        questions: &[Question],
        _: &AtomicBool,
        hear: &mut dyn FnMut(usize, String),
    ) -> Result<(), EngineError> {
        if self.0.away.load(Ordering::SeqCst) {
            return Err(EngineError::NoAnswer);
        }
        for (at, one) in questions.iter().enumerate() {
            if self.0.cut.lock().unwrap().take_if(|cut| *cut == at).is_some() {
                return Err(EngineError::Refused);
            }
            self.0.asked.lock().unwrap().push(one.text.clone());
            hear(at, answer(&one.text));
        }
        Ok(())
    }
}

struct Motor(Arc<Desk>);

impl Engines for Motor {
    fn choose(&self, _: &Options) -> Result<Chosen, Problem> {
        Err(Problem::ModelMissing)
    }

    fn thinker(&self, mind: &Mind, _: usize) -> Result<Box<dyn Thinker>, Problem> {
        Ok(Box::new(Script(Arc::clone(&self.0), mind.service.is_some())))
    }

    fn sense(&self, threads: usize) -> Result<Sense, Problem> {
        sense(threads).ok_or(Problem::ModelMissing)
    }

    fn cost(&self, _: &str, what: Amount) -> u64 {
        let (Amount::Sound(amount) | Amount::Letters(amount)) = what;
        amount
    }

    fn allow(&self, _: &str, spent: u64, more: u64) -> Result<(), Problem> {
        if spent + more > 20 { Err(Problem::LimitReached) } else { Ok(()) }
    }
}

fn binary(name: &str) -> PathBuf {
    let start = format!("{name}-{}-", std::env::consts::ARCH);
    std::fs::read_dir(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../apps/desktop/src-tauri/binaries"))
        .unwrap()
        .flatten()
        .map(|entry| entry.path())
        .find(|path| path.file_name().unwrap().to_string_lossy().starts_with(&start))
        .expect("a program is not built")
}

/// The real model of meaning, when who runs the test has it.
fn sense(threads: usize) -> Option<Sense> {
    let model = std::env::var_os("CUEBROOK_TEST_MEANING")?.into();
    let writer = Writer { program: binary("cuebrook-writer"), gpu: false, scratch: std::env::temp_dir() };
    Some(Sense { writer, model, threads: threads.min(4) })
}

struct Here {
    _home: TempDir,
    library: Library,
    desk: Arc<Desk>,
    media: MediaId,
    source: LayerId,
}

fn here(list: &[&str]) -> Here {
    let home = tempfile::tempdir().unwrap();
    let probe = binary("cuebrook-ffprobe");
    let name = probe.file_name().unwrap().to_string_lossy().into_owned();
    let after = name.trim_end_matches(std::env::consts::EXE_SUFFIX).trim_start_matches("cuebrook-ffprobe").to_owned();
    let tools = Tools::inside(probe.parent().unwrap(), &after).unwrap();
    let journal = Arc::new(Journal::open(home.path(), "test"));
    let mut library = Library::open(home.path(), Some(tools), journal, |_| {}).unwrap();
    let track = AudioTrack {
        stream: 0,
        codec: "mp3".into(),
        sample_rate: 48_000,
        channels: 1,
        bits: None,
        bit_rate: None,
        language: None,
        title: None,
    };
    let file = NewMedia {
        name: Name::new("Interview").unwrap(),
        path: "/nowhere.mp3".into(),
        size: 1,
        modified: Moment(0),
        signature: Signature("a".into()),
        format: Format::Mp3,
        probe: Probe { audio: vec![track], ..Probe::default() },
        stream: None,
    };
    let (media, source) = {
        let mut store = library.store();
        let new = NewProject { name: Name::new("Rio").unwrap(), folder: None };
        let project = store.create_project(&new, Moment(0)).unwrap();
        let media = store.add_media(project, &[file], Moment(0)).unwrap()[0];
        let source = add(&mut store, media, LayerKind::Transcript, "en", None);
        store.add_segments(source, &said(list)).unwrap();
        (media, source)
    };
    let desk = Arc::new(Desk::default());
    library.start_queue(Arc::new(Motor(Arc::clone(&desk))), 1).unwrap();
    Here { _home: home, library, desk, media, source }
}

fn add(
    store: &mut cuebrook_storage::Store,
    media: MediaId,
    kind: LayerKind,
    language: &str,
    source: Option<LayerId>,
) -> LayerId {
    let (name, engine) = (String::new(), String::new());
    store.add_layer(&NewLayer { media, kind, language: language.into(), source, name, engine }, Moment(1)).unwrap()
}

fn said(list: &[&str]) -> Vec<Segment> {
    list.iter().zip(0..).map(|(text, at)| Segment::new(at * 1_000, at * 1_000 + 900, text, Origin::Machine)).collect()
}

fn mind(service: Option<&str>) -> Mind {
    Mind { model: "m".into(), service: service.map(str::to_owned) }
}

fn term(text: &str, category: Category) -> Term {
    Term {
        id: TermId::new(),
        text: text.into(),
        rule: Rule::Keep,
        translations: [].into(),
        wrong: Vec::new(),
        note: String::new(),
        category: Some(category),
        office: None,
    }
}

impl Here {
    fn until(&self, id: TaskId, state: TaskState) -> Task {
        let start = Instant::now();
        loop {
            let task = self.library.store().task(id).unwrap();
            if task.state == state {
                // The page of the tasks reads every kind of them.
                let views = self.library.task_views().unwrap();
                let model = &views.iter().find(|one| one.task.id == id).unwrap().model;
                assert!(!model.is_empty(), "{task:?}");
                return task;
            }
            assert!(start.elapsed() < Duration::from_secs(60), "{task:?}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn texts(&self) -> Vec<String> {
        self.library.store().segments(self.source).unwrap().into_iter().map(|one| one.text).collect()
    }

    fn review(&self, fixes: &[Fix]) {
        let ask = ReviewAsk { fixes: fixes.to_vec(), mind: Some(mind(None)) };
        self.until(self.library.review_text(self.source, &ask).unwrap(), TaskState::Done);
    }

    fn open(&self) -> Vec<(Fix, String)> {
        let view = self.library.review_view(self.source).unwrap();
        let open = view.suggestions.into_iter().filter(|one| one.suggestion.verdict == Verdict::Open);
        open.map(|one| (one.suggestion.fix, one.suggestion.before)).collect()
    }

    fn glossary(&self, terms: Vec<Term>) {
        let glossary = Glossary { id: GlossaryId::new(), name: "Geral".into(), projects: Vec::new(), terms };
        self.library.save_glossary(&glossary).unwrap();
    }
}

const WRITING: [Fix; 3] = [Fix::Grammar, Fix::Punctuation, Fix::Word];
const TALK: [&str; 4] = ["the river dont wait", "we was there twice", "he is a thief", "i found a paper"];

#[test]
fn a_review_only_suggests_and_what_a_person_decides_can_be_undone() {
    let here = here(&TALK);
    here.review(&WRITING);
    assert_eq!(here.texts(), TALK, "a review writes nothing in the text");
    let open = here.open();
    let about = |text: &str| open.iter().filter(|(_, before)| before == text).map(|(fix, _)| *fix).collect::<Vec<_>>();
    assert_eq!(about("he is a thief"), [Fix::Punctuation], "only its capital: a softer word is never shown");
    assert!(!open.iter().any(|(fix, before)| *fix != Fix::Punctuation && before == "i found a paper"), "{open:?}");
    assert!(open.contains(&(Fix::Grammar, "we was there twice".into())), "{open:?}");

    let shown = here.library.review_view(here.source).unwrap().suggestions;
    let grammar =
        shown.iter().find(|one| one.suggestion.fix == Fix::Grammar && one.suggestion.before.starts_with("we")).unwrap();
    let parts: Vec<_> = grammar.parts.iter().map(|cut| (cut.text.as_str(), cut.after.as_deref())).collect();
    assert_eq!(parts, [("we ", None), ("was", Some("were")), (" there twice", None)]);

    let ids = |fix: Fix| -> Vec<_> {
        let view = here.library.review_view(here.source).unwrap();
        view.suggestions.iter().filter(|one| one.suggestion.fix == fix).map(|one| one.suggestion.id).collect()
    };
    let all: Vec<_> = [ids(Fix::Grammar), ids(Fix::Punctuation)].concat();
    here.library.judge_suggestions(here.source, &all, Verdict::Accepted).unwrap();
    assert_eq!(here.texts()[..2], ["The river don't wait.", "We were there twice."]);
    assert_eq!(here.texts()[2], "He is a thief");
    let view = here.library.review_view(here.source).unwrap();
    assert!(view.before.values().any(|text| text == "we was there twice") && here.open().is_empty());

    here.library.undo_text(here.source, false).unwrap();
    assert_eq!(here.texts(), TALK, "one step undoes all of it");
    assert_eq!(here.open().len(), all.len(), "what was undone is open again");

    here.library.judge_suggestions(here.source, &all, Verdict::Rejected).unwrap();
    assert_eq!(here.texts(), TALK);
    here.review(&WRITING);
    assert!(here.open().is_empty(), "what was refused is not asked again");
}

#[test]
fn a_suggestion_about_a_text_that_changed_is_gone_and_a_locked_passage_is_not_touched() {
    let here = here(&TALK);
    here.review(&WRITING);
    let segments = here.library.store().segments(here.source).unwrap();
    let write = Change::Write { id: segments[1].id, text: "another thing".into() };
    here.library.change_text(here.source, &write).unwrap();
    let lock = Change::Mark { ids: vec![segments[0].id], reviewed: None, locked: Some(true), favorite: None };
    let view = here.library.review_view(here.source).unwrap();
    assert!(view.suggestions.iter().all(|one| one.suggestion.segment != segments[1].id));
    let ids: Vec<_> = view.suggestions.iter().map(|one| one.suggestion.id).collect();
    here.library.change_text(here.source, &lock).unwrap();
    here.library.judge_suggestions(here.source, &ids, Verdict::Accepted).unwrap();
    assert_eq!(here.texts()[..2], ["the river dont wait", "another thing"]);
}

#[test]
fn a_review_that_was_cut_goes_on_from_what_it_had() {
    // Enough letters for more than one question.
    let long: Vec<String> = (0..60).map(|at| format!("passage {at} {}", "says something ".repeat(8))).collect();
    let here = here(&long.iter().map(String::as_str).collect::<Vec<_>>());
    *here.desk.cut.lock().unwrap() = Some(1);
    let ask = ReviewAsk { fixes: WRITING.to_vec(), mind: Some(mind(None)) };
    let id = here.library.review_text(here.source, &ask).unwrap();
    here.until(id, TaskState::Failed);
    let first = here.desk.asked.lock().unwrap().drain(..).count();
    assert_eq!(first, 1);
    here.library.retry_task(id).unwrap();
    here.until(id, TaskState::Done);
    let again = here.desk.asked.lock().unwrap().clone();
    assert!(
        !again.is_empty() && again.iter().all(|text| !text.contains("passage 0 ")),
        "the first block is not asked twice"
    );
}

#[test]
fn a_service_over_its_limit_gets_nothing() {
    let here = here(&TALK);
    let ask = ReviewAsk { fixes: WRITING.to_vec(), mind: Some(mind(Some("openai"))) };
    let task = here.until(here.library.review_text(here.source, &ask).unwrap(), TaskState::Failed);
    assert_eq!(task.problem.as_deref(), Some("limit-reached"));
    assert!(here.desk.asked.lock().unwrap().is_empty() && here.texts() == TALK);
}

#[test]
fn a_study_says_where_each_thing_was_said_and_knows_when_it_is_old() {
    let here = here(&[
        "Nobody signed the order?",
        "No. The order had no name.",
        "The school was under water.",
        "Bruno Lima will send the order on Friday.",
        "The minister Elena Barga knew it.",
    ]);
    let (one, other) = (SpeakerId::new(), SpeakerId::new());
    for (id, name) in [(one, "Ana"), (other, "Tom")] {
        let speaker = Speaker { id, name: name.into(), role: cuebrook_core::Role::Participant, tone: 1 };
        here.library.save_speaker(here.media, &speaker).unwrap();
    }
    let ids: Vec<SegmentId> =
        here.library.store().segments(here.source).unwrap().into_iter().map(|one| one.id).collect();
    for (ids, speaker) in [(vec![ids[0]], one), (ids[1..].to_vec(), other)] {
        here.library.change_text(here.source, &Change::Speaker { ids, speaker: Some(speaker) }).unwrap();
    }
    here.glossary(vec![term("Elena Varga", Category::Official), term("order", Category::Other)]);
    let parts = vec![Part::Summary, Part::Context, Part::Minutes];
    let ask = StudyAsk { parts, mind: mind(None), language: "en".into() };
    here.until(here.library.study_text(here.source, &ask).unwrap(), TaskState::Done);

    let view = here.library.analysis_view(here.media).unwrap().unwrap();
    let summary = view.summary.unwrap();
    let facts: Vec<_> = summary.what.facts.iter().map(|one| (one.text.as_str(), one.segment)).collect();
    assert_eq!(facts, [("Ana said that nobody signed the order.", ids[0]), ("The school was under water.", ids[2])]);
    assert_eq!((summary.what.quotes, summary.what.topics), (vec![ids[2]], vec![("order".into(), 3)]));
    assert_eq!((summary.what.titles.len(), summary.what.chapters[0].segment, summary.old), (3, ids[0], false));
    let minutes = view.minutes.unwrap().what;
    assert_eq!((minutes.decisions.len(), minutes.next[0].segment), (0, ids[3]));
    assert_eq!((view.pairs[0].question, view.pairs[0].answer), (ids[0], ids[1]));

    let context = here.library.context_view(here.media).unwrap().unwrap();
    let names: Vec<_> = context.names.iter().map(|one| (one.name.as_str(), one.times)).collect();
    assert_eq!(names, [("order", 3), ("Bruno Lima", 1)], "a name that nobody said is not here");
    let whole: String = context.lines[3].bits.iter().map(|bit| bit.text.as_str()).collect();
    assert_eq!(whole, "Bruno Lima will send the order on Friday.");
    assert_eq!((context.doubts[0].heard.as_str(), context.doubts[0].name.as_str()), ("Elena Barga", "Elena Varga"));

    assert_eq!(here.library.use_name(here.source, "Elena Barga", "Elena Varga").unwrap(), 1);
    assert_eq!(here.texts()[4], "The minister Elena Varga knew it.");
    let kept = here.library.review_view(here.source).unwrap();
    assert!(kept.before.values().any(|text| text.contains("Elena Barga")), "what was heard is still there");
    let view = here.library.analysis_view(here.media).unwrap().unwrap();
    assert!(view.summary.unwrap().old, "the text changed after it");
    here.library.undo_text(here.source, false).unwrap();
    here.library.keep_name(here.source, "Elena Barga").unwrap();
    assert!(here.library.context_view(here.media).unwrap().unwrap().doubts.is_empty());
    assert_eq!(here.library.themes().unwrap(), [("order".to_owned(), 0)]);
}

#[test]
fn another_model_looks_at_a_translation_and_nothing_changes_by_itself() {
    let here = here(&["He is a thief.", "The school was open."]);
    let translation = {
        let mut store = here.library.store();
        let layer = add(&mut store, here.media, LayerKind::Translation, "pt-BR", Some(here.source));
        let sources = store.segments(here.source).unwrap();
        let mut new = said(&["Ele é uma pessoa controversa.", "A escola estava aberta."]);
        for (one, source) in new.iter_mut().zip(&sources) {
            (one.source, one.source_text) = (Some(source.id), Some(source.text.clone()));
        }
        store.add_segments(layer, &new).unwrap();
        layer
    };
    let ask = CrossAsk { second: mind(None), third: mind(None), language: "en".into() };
    here.until(here.library.cross_review(translation, &ask).unwrap(), TaskState::Done);
    let segments = here.library.store().segments(translation).unwrap();
    assert_eq!(segments[0].text, "Ele é uma pessoa controversa.");
    let view = here.library.cross_view(translation).unwrap().unwrap();
    let first = &view.lines[&segments[0].id];
    assert_eq!((first.grade, first.better_grade), (Some(Grade::Low), Some(Grade::High)));
    assert_eq!((first.better.as_deref(), first.note.as_str()), (Some("Ele é um ladrão."), "softer"));
    assert_eq!(view.lines[&segments[1].id].better, None);
    let write = Change::Write { id: segments[0].id, text: "Ele é um ladrão.".into() };
    here.library.change_text(translation, &write).unwrap();
    assert_eq!(here.library.cross_view(translation).unwrap().unwrap().lines.len(), 1, "it was about another text");
    assert!(matches!(here.library.cross_review(here.source, &ask), Err(Problem::NoText)));

    let ask = StudyAsk { parts: vec![Part::Idioms], mind: mind(None), language: "pt-BR".into() };
    here.until(here.library.study_text(translation, &ask).unwrap(), TaskState::Done);
    assert_eq!(here.library.idioms(translation).unwrap(), Some(Vec::new()), "an idiom that was not said is dropped");
}

#[test]
fn the_ready_glossary_comes_in_once_and_belongs_to_the_person() {
    let here = here(&["The President of Ukraine, Volodymyr Zelenskyy, met NATO in Kyiv."]);
    let ready = here.library.ready_glossary().unwrap();
    assert!(ready.there.is_none() && ready.terms > 900);
    let id = here.library.add_ready_glossary("Geopolitics").unwrap();
    assert_eq!(here.library.ready_glossary().unwrap().there, Some(id));
    let view = here.library.context_view(here.media).unwrap().unwrap();
    let kinds: Vec<_> = view.names.iter().map(|one| (one.name.as_str(), one.category)).collect();
    for wanted in [("Kyiv", Category::Place), ("Volodymyr Zelenskyy", Category::Official), ("NATO", Category::Acronym)]
    {
        assert!(kinds.contains(&wanted), "{wanted:?} in {kinds:?}");
    }
    let office = view.names.iter().find_map(|one| one.office.clone()).unwrap();
    assert!(!office.since.is_empty() && office.source.starts_with("https://"));
}

#[test]
#[ignore = "needs CUEBROOK_TEST_MEANING=<embeddinggemma-2-q8_0.gguf>"]
fn a_question_finds_what_was_said_in_other_words_and_in_another_language() {
    let here = here(&[
        "Eu achei um papel no arquivo da companhia, com a ordem de abrir.",
        "O campeonato de futebol terminou empatado no domingo.",
        "A receita leva três ovos e uma xícara de farinha.",
        "O sino da escola ficou debaixo d'água naquela manhã.",
        "O banco central manteve a taxa de juros neste mês.",
        "Minha mãe guardou a chave da casa até hoje.",
    ]);
    let before = here.library.index_view().unwrap();
    assert_eq!((before.texts, before.ready), (1, 0));
    for id in here.library.update_index().unwrap() {
        here.until(id, TaskState::Done);
    }
    let after = here.library.index_view().unwrap();
    assert!(after.ready == 1 && after.bytes > 0 && here.library.update_index().unwrap().is_empty());
    for (question, start) in
        [("unsigned order", "Eu achei"), ("receita de bolo", "A receita"), ("futebol", "O campeonato")]
    {
        let found = here.library.find_meaning(question).unwrap();
        println!("{question}: {:?}", found.iter().map(|one| (one.near, &one.text)).collect::<Vec<_>>());
        assert!(found[0].text.starts_with(start) && found[0].near != Nearness::Related, "{question}");
    }
    assert!(here.library.find_meaning("  ").unwrap().is_empty());
    // With a library this small, almost everything can be the answer, and what is not is still left out.
    let unrelated = here.library.find_meaning("corrida de cavalos na Escócia").unwrap();
    assert!(unrelated.iter().all(|one| one.near != Nearness::Very), "{unrelated:?}");
}

#[test]
fn a_text_with_paragraphs_is_exported_in_them_and_what_was_heard_is_still_there() {
    use cuebrook_core::Passage;
    let here = here(&["The river rose.", "Nobody slept.", "Years later, we came back."]);
    let heard =
        Passage { from: 0, to: 900, text: " the river rows".into(), silence: 0.0, words: Vec::new(), language: None };
    {
        let mut store = here.library.store();
        store.save_passage(here.source, &heard).unwrap();
        let old = store.segments(here.source).unwrap()[2].clone();
        let new = Segment { paragraph: true, ..old.clone() };
        store.change_text(here.source, "review", &[old.id], &[new], Moment(3)).unwrap();
    }
    let text = |verbatim: bool, format: &str| {
        let ask = serde_json::json!({ "layer": here.source, "format": format, "verbatim": verbatim });
        here.library.text_of(&serde_json::from_value(ask).unwrap()).unwrap()
    };
    assert_eq!(text(false, "txt"), "The river rose. Nobody slept.\nYears later, we came back.\n");
    assert_eq!(text(true, "txt"), "the river rows\n");
    assert_eq!(text(false, "srt").matches("-->").count(), 3, "a subtitle is not a paragraph");
}

#[test]
fn another_program_reads_and_starts_work_and_a_watched_folder_takes_what_is_new() {
    use cuebrook_api::{Answer, Ask};
    use cuebrook_library::{Usual, WatchPlan, Watched};
    let here = here(&TALK);
    let usual =
        Usual { model: "m".into(), translator: "t".into(), project: "Entrada".into(), person: "Falante".into() };
    let ask = |method: &str, path: &str, query: &[(&str, &str)], body: serde_json::Value| -> Answer {
        let path = path.split('/').map(str::to_owned).collect();
        let query = query.iter().map(|(a, b)| ((*a).to_owned(), (*b).to_owned())).collect();
        here.library.api(&Ask { method: method.into(), path, query, body }, &usual)
    };
    let none = serde_json::Value::Null;
    let projects = ask("GET", "v1/projects", &[], none.clone());
    let id = projects.body[0]["id"].as_str().unwrap().to_owned();
    assert_eq!((projects.status, projects.body[0]["files"].as_u64()), (200, Some(1)));
    assert_eq!(
        ask("GET", &format!("v1/projects/{id}"), &[], none.clone()).body["files"][0]["texts"][0]["language"],
        "en"
    );
    let subtitles =
        ask("GET", &format!("v1/projects/{id}/subtitles"), &[("lang", "en"), ("format", "vtt")], none.clone());
    assert!(subtitles.body["files"][0]["text"].as_str().unwrap().starts_with("WEBVTT"), "{subtitles:?}");
    for (method, path, query, status) in [
        ("GET", format!("v1/projects/{id}/subtitles"), vec![("lang", "ja")], 409),
        ("GET", format!("v1/projects/{id}/subtitles"), vec![("format", "docx")], 404),
        ("GET", "v1/projects/../../etc".into(), vec![], 404),
        ("GET", "v1/tasks/nothing".into(), vec![], 404),
        ("DELETE", format!("v1/projects/{id}"), vec![], 404),
        ("POST", "v1/projects".into(), vec![], 404),
    ] {
        assert_eq!(ask(method, &path, &query, none.clone()).status, status, "{method} {path} {query:?}");
    }
    let video = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../apps/desktop/scripts/fixtures/address.mp4");
    for (body, status) in [
        (serde_json::json!({ "file": "relative.mp4" }), 404),
        (serde_json::json!({ "file": "/nowhere/a.mp4" }), 404),
        (serde_json::json!({ "file": env!("CARGO_MANIFEST_DIR") }), 404),
        (serde_json::json!({ "path": "/a" }), 400),
        (serde_json::json!({ "file": video, "model": "plugin:com.example.away" }), 400),
        (none.clone(), 400),
    ] {
        assert_eq!(ask("POST", "v1/transcriptions", &[], body.clone()).status, status, "{body}");
    }

    let folder = tempfile::tempdir().unwrap();
    let started = ask("POST", "v1/transcriptions", &[], serde_json::json!({ "file": video, "translate": ["pt-BR"] }));
    assert_eq!((started.status, started.body["tasks"].as_array().unwrap().len()), (202, 2), "{started:?}");
    let task = started.body["tasks"][0].as_str().unwrap();
    assert_eq!(ask("GET", &format!("v1/tasks/{task}"), &[], none.clone()).body["kind"], "transcribe");

    std::fs::copy(&video, folder.path().join("before.mp4")).unwrap();
    let plan = WatchPlan { on: true, folder: Some(folder.path().to_owned()), ..WatchPlan::default() };
    let mut seen = Watched::default();
    let mut look = |plan: &WatchPlan| here.library.watch_once(plan, &mut seen, &usual).unwrap();
    assert_eq!(look(&plan), 0, "what was there is left alone");
    std::fs::copy(&video, folder.path().join("new.mp4")).unwrap();
    std::fs::write(folder.path().join("notes.txt"), "x").unwrap();
    std::fs::write(folder.path().join("broken.mp4"), "this is not a video").unwrap();
    assert_eq!((look(&plan), look(&plan), look(&plan)), (0, 1, 0), "once, and only when it stopped growing");
    assert_eq!(look(&WatchPlan { on: false, ..plan }), 0);
}

/// The files of a folder that have these letters in them. Windows does not let anyone read two that are locked while the library is open: the
/// `-shm` of SQLite, that has only numbers of pages, and the lock itself, that is empty.
fn with(dir: &std::path::Path, letters: &str) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        if entry.path().is_dir() {
            found.extend(with(&entry.path(), letters));
        } else if entry.file_name() == "library.lock" {
            assert_eq!(entry.metadata().unwrap().len(), 0);
        } else if entry.file_name().to_string_lossy().ends_with("-shm") {
        } else if std::fs::read(entry.path()).unwrap().windows(letters.len()).any(|part| part == letters.as_bytes()) {
            found.push(entry.path());
        }
    }
    found
}

#[test]
fn a_closed_project_leaves_nothing_to_read_and_comes_back_as_it_was() {
    const SECRET: &str = "xylophones under the drawbridge";
    let here = here(&[SECRET, "we was there twice"]);
    let home = here._home.path().to_owned();
    let project = here.library.store().one_media(here.media).unwrap().media.project;
    let first = here.library.store().segments(here.source).unwrap()[0].id;
    here.library.change_text(here.source, &Change::Write { id: first, text: format!("{SECRET}!") }).unwrap();
    here.review(&[Fix::Punctuation]);
    let own = Glossary {
        id: GlossaryId::new(),
        name: "Só dele".into(),
        projects: vec![project],
        terms: vec![term("Zzyzx", Category::Place)],
    };
    here.library.save_glossary(&own).unwrap();
    here.glossary(vec![term("Aral", Category::Place)]);
    let work = home.join("projects").join(project.to_string()).join(here.media.to_string());
    std::fs::create_dir_all(&work).unwrap();
    std::fs::write(work.join("wave"), format!("a picture of {SECRET}")).unwrap();
    let before = serde_json::to_value(here.library.store().pack_whole(project).unwrap()).unwrap();

    assert_eq!(here.library.protect(project, "short"), Err(Problem::PasswordShort));
    here.library.protect(project, "correct horse").unwrap();
    assert!(here.library.protect(project, "another one").is_err(), "it already has one");
    here.library.close_project(project).unwrap();
    assert!(here.library.store().projects().unwrap().is_empty());
    assert_eq!(with(&home, "drawbridge"), Vec::<PathBuf>::new(), "in no file, not even where it was erased");
    assert_eq!(with(&home, "Zzyzx"), Vec::<PathBuf>::new());
    assert_eq!(here.library.store().glossaries().unwrap().len(), 1, "the glossary of everyone stays");
    let vaults = here.library.vaults().unwrap();
    assert_eq!((vaults[0].vault.name.as_str(), vaults[0].vault.media, vaults[0].size > 0), ("Rio", 1, true));

    assert_eq!(here.library.open_project(project, "correct house"), Err(Problem::WrongPassword));
    assert_eq!(here.library.change_password(project, "wrong one", "a new password"), Err(Problem::WrongPassword));
    here.library.change_password(project, "correct horse", "a new password").unwrap();
    assert_eq!(here.library.open_project(project, "correct horse"), Err(Problem::WrongPassword));
    here.library.open_project(project, "a new password").unwrap();
    assert_eq!(std::fs::read_to_string(work.join("wave")).unwrap(), format!("a picture of {SECRET}"));
    let mut after = serde_json::to_value(here.library.store().pack_whole(project).unwrap()).unwrap();
    let mut before = before;
    for all in [&mut before, &mut after] {
        // The number of a change is of the database. Their order is what matters.
        all["tables"]["edits"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .for_each(|row| drop(row.as_object_mut().unwrap().remove("id")));
        // An open project prepares its files again at once, and this one is nowhere, so how far that went is of the moment.
        for row in all["tables"]["media"].as_array_mut().unwrap() {
            assert!(["waiting", "failed"].contains(&row["preparation"].as_str().unwrap()), "{row}");
            row["preparation"] = serde_json::Value::Null;
        }
    }
    assert_eq!(before, after);
    let query = serde_json::from_value(serde_json::json!({ "text": "drawbridge" })).unwrap();
    let found = here.library.find(cuebrook_library::Place::Everything, &query).unwrap();
    assert_eq!(found.len(), 1, "the search knows it again");
    here.library.undo_text(here.source, false).unwrap();
    assert_eq!(here.texts()[0], SECRET);

    // A backup never has what is protected, also when it is open.
    let backups = tempfile::tempdir().unwrap();
    let plan = cuebrook_library::BackupPlan { folder: Some(backups.path().to_owned()), daily: false, keep: 2 };
    here.library.set_backup_plan(&plan).unwrap();
    let name = here.library.back_up().unwrap();
    let database = here.library.unpack_backup(&name).unwrap();
    assert_eq!(with(database.parent().unwrap(), "drawbridge"), Vec::<PathBuf>::new());
    assert!(here.library.store().project(project).is_ok(), "here it stays open");

    // The app leaves with it open, and it closes by itself.
    here.library.shut();
    assert_eq!(with(&home, "drawbridge"), Vec::<PathBuf>::new());
    Library::restore(&home, &database).unwrap();
    let library = Library::open(&home, None, Arc::new(Journal::open(&home, "test")), |_| {}).unwrap();
    library.open_project(project, "a new password").unwrap();
    assert_eq!(library.store().segments(here.source).unwrap()[0].text, SECRET);
    // Closed by force: the next opening finds it open, and closes it.
    drop(library);
    let library = Library::open(&home, None, Arc::new(Journal::open(&home, "test")), |_| {}).unwrap();
    assert!(library.closed(project).unwrap().is_some() && with(&home.join("projects"), "drawbridge").is_empty());

    std::fs::write(home.join("sealed").join(format!("{project}.age")), "damaged").unwrap();
    assert!(library.open_project(project, "a new password").is_err());
    assert!(library.closed(project).unwrap().is_some(), "it stays closed, and nothing half made is here");
    library.remove_closed(project).unwrap();
    assert!(library.vaults().unwrap().is_empty());
}

#[test]
fn a_file_with_a_password_only_opens_with_it() {
    let here = here(&["a sentence that nobody else reads"]);
    let project = here.library.store().one_media(here.media).unwrap().media.project;
    let out = tempfile::tempdir().unwrap();
    let file = out.path().join("Rio.cuebrook");
    let share = |password| here.library.share(project, cuebrook_library::Contents::Sound, &file, Some(password));
    assert_eq!(share("1234567"), Err(Problem::PasswordShort));
    share("12345678").unwrap();
    assert!(with(out.path(), "project.json").is_empty(), "not even the names inside");
    assert_eq!(here.library.bring(&file, None, None).unwrap_err(), Problem::PasswordNeeded);
    assert_eq!(here.library.bring(&file, None, Some("12345679")).unwrap_err(), Problem::WrongPassword);
    assert_eq!(here.library.bring(&file, None, Some("12345678")).unwrap().media, 1);
}
