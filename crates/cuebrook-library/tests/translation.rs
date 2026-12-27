//! Translation in the queue, with a translator that writes the language before each passage, so what is kept, repeated or lost is seen.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use cuebrook_core::find::Query;
use cuebrook_core::{
    AudioTrack, Format, Glossary, GlossaryId, LayerId, LayerKind, MediaId, Moment, Name, Origin, Probe, Rule, Segment,
    Signature, TaskId, TaskState, Term, TermId,
};
use cuebrook_engine::EngineError;
use cuebrook_language::{Job, Translator};
use cuebrook_library::{
    Amount, BackupPlan, Batch, Change, Chosen, Contents, Engines, Export, FileFormat, Journal, Library, Options, Place,
    Problem, TranslateAsk, TranslatedLine, Translation,
};
use cuebrook_media::Tools;
use cuebrook_storage::{NewLayer, NewMedia, NewProject, Task};
use cuebrook_subtitles::Style;
use tempfile::TempDir;

#[derive(Default)]
struct Desk {
    /// What was asked, in order: the language, and the texts that were not ready.
    asked: Mutex<Vec<(String, Vec<String>)>>,
    /// Stop after this many passages, as a power cut would.
    cut: Mutex<Option<usize>>,
    away: AtomicBool,
}

struct Writer(Arc<Desk>, bool);

impl Translator for Writer {
    fn external(&self) -> bool {
        self.1
    }

    fn translate(&self, job: &Job, _: &AtomicBool, hear: &mut dyn FnMut(usize, String)) -> Result<(), EngineError> {
        if self.1 && self.0.away.load(Ordering::SeqCst) {
            return Err(EngineError::NoAnswer);
        }
        let missing: Vec<_> = (0..job.lines.len()).filter(|at| job.done[*at].is_none()).collect();
        self.0.asked.lock().unwrap().push((job.to.clone(), missing.iter().map(|at| job.lines[*at].clone()).collect()));
        for (turn, at) in missing.into_iter().enumerate() {
            if self.0.cut.lock().unwrap().take_if(|cut| *cut == turn).is_some() {
                return Err(EngineError::Refused);
            }
            hear(at, format!("{}: {}", job.to, job.lines[at]));
        }
        Ok(())
    }
}

struct Motor(Arc<Desk>);

impl Engines for Motor {
    fn choose(&self, _: &Options) -> Result<Chosen, Problem> {
        Err(Problem::ModelMissing)
    }

    fn translator(&self, options: &Translation, _: usize) -> Result<Box<dyn Translator>, Problem> {
        Ok(Box::new(Writer(Arc::clone(&self.0), options.service.is_some())))
    }

    fn cost(&self, _: &str, what: Amount) -> u64 {
        let (Amount::Sound(amount) | Amount::Letters(amount)) = what;
        amount
    }

    fn allow(&self, _: &str, spent: u64, more: u64) -> Result<(), Problem> {
        if spent + more > 20 { Err(Problem::LimitReached) } else { Ok(()) }
    }
}

struct Here {
    _home: TempDir,
    library: Library,
    desk: Arc<Desk>,
    media: MediaId,
    source: LayerId,
}

/// A library with a file that already has a transcript, of these lines.
fn here(lines: &[&str]) -> Here {
    let home = tempfile::tempdir().unwrap();
    let binaries = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../apps/desktop/src-tauri/binaries");
    let name = std::fs::read_dir(&binaries)
        .unwrap()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .find(|name| name.starts_with(&format!("cuebrook-ffprobe-{}-", std::env::consts::ARCH)))
        .expect("run tools/build-ffmpeg.sh before the tests");
    let after = name.trim_end_matches(std::env::consts::EXE_SUFFIX).trim_start_matches("cuebrook-ffprobe").to_owned();
    let tools = Tools::inside(&binaries, &after).unwrap();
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
        let layer = NewLayer {
            media,
            kind: LayerKind::Transcript,
            language: "en".into(),
            source: None,
            name: String::new(),
            engine: String::new(),
        };
        let source = store.add_layer(&layer, Moment(1)).unwrap();
        let segments: Vec<_> = lines
            .iter()
            .zip(0..)
            .map(|(text, at)| Segment::new(at * 1_000, at * 1_000 + 900, text, Origin::Machine))
            .collect();
        store.add_segments(source, &segments).unwrap();
        (media, source)
    };
    let desk = Arc::new(Desk::default());
    library.start_queue(Arc::new(Motor(Arc::clone(&desk))), 1).unwrap();
    Here { _home: home, library, desk, media, source }
}

fn export(layer: LayerId, beside: Option<LayerId>, format: FileFormat, times: bool) -> Export {
    let json = serde_json::json!({ "layer": layer, "beside": beside, "format": format, "times": times });
    serde_json::from_value(json).unwrap()
}

fn ask(languages: &[&str], service: Option<&str>) -> TranslateAsk {
    serde_json::from_value(serde_json::json!({ "languages": languages, "model": "m", "service": service })).unwrap()
}

impl Here {
    fn until(&self, id: TaskId, state: TaskState) -> Task {
        let start = Instant::now();
        loop {
            let task = self.library.store().task(id).unwrap();
            if task.state == state {
                return task;
            }
            assert!(start.elapsed() < Duration::from_secs(20), "{task:?}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn translate(&self, languages: &[&str]) -> Vec<LayerId> {
        let ids = self.library.translate(&[self.media], &ask(languages, None)).unwrap();
        ids.into_iter().map(|id| self.until(id, TaskState::Done).layer.unwrap()).collect()
    }

    fn lines(&self, layer: LayerId) -> Vec<TranslatedLine> {
        self.library.text_view(layer).unwrap().lines
    }

    fn texts(&self, layer: LayerId) -> Vec<String> {
        self.library.store().segments(layer).unwrap().into_iter().map(|one| one.text).collect()
    }

    fn write_time(&self, at: usize, from: u64, to: u64) {
        let id = self.library.store().segments(self.source).unwrap()[at].id;
        self.library.change_text(self.source, &Change::Time { id, from, to }).unwrap();
    }

    fn write(&self, layer: LayerId, at: usize, change: impl FnOnce(&mut Segment)) {
        let mut store = self.library.store();
        let mut one = store.segments(layer).unwrap()[at].clone();
        change(&mut one);
        store.change_text(layer, "write", &[one.id], &[one.clone()], Moment(9)).unwrap();
    }
}

#[test]
fn five_languages_come_with_the_times_of_the_original() {
    let here = here(&["One.", "Two.", "Three."]);
    let languages = ["pt-BR", "pt-PT", "es", "fr", "de"];
    let layers = here.translate(&languages);
    let times = |layer| -> Vec<_> {
        here.library.store().segments(layer).unwrap().iter().map(|one| (one.from, one.to)).collect()
    };
    for (layer, language) in layers.iter().zip(languages) {
        assert_eq!(here.texts(*layer), ["One.", "Two.", "Three."].map(|text| format!("{language}: {text}")));
        assert_eq!(times(*layer), times(here.source));
    }
    let views = here.library.layer_views(here.media).unwrap();
    assert_eq!(views.iter().map(|one| (one.segments, one.missing, one.outdated)).collect::<Vec<_>>(), [(3, 0, 0); 6]);
}

#[test]
fn only_the_translation_of_what_changed_is_outdated_and_a_locked_one_is_never_written() {
    let here = here(&["One.", "Two.", "Three."]);
    let layers = here.translate(&["es", "fr"]);
    here.write(here.source, 1, |one| one.text = "2.".into());
    here.write(here.source, 2, |one| one.text = "3.".into());
    for layer in &layers {
        assert_eq!(here.lines(*layer).iter().map(|line| line.outdated).collect::<Vec<_>>(), [false, true, true]);
    }
    here.write(layers[0], 2, |one| (one.text, one.locked) = ("Tres, revisado.".into(), true));
    let task = here.library.translate_again(layers[0], &[]).unwrap();
    here.until(task, TaskState::Done);
    assert_eq!(here.texts(layers[0]), ["es: One.", "es: 2.", "Tres, revisado."]);
    assert_eq!(here.desk.asked.lock().unwrap().last().unwrap(), &("es".to_owned(), vec!["2.".to_owned()]));
    assert_eq!(here.texts(layers[1])[1], "fr: Two.", "the other language waits for its turn");
    // What a machine writes over another text can be undone too.
    here.library.store().undo_text(layers[0], false).unwrap();
    assert_eq!(here.texts(layers[0])[1], "es: Two.");
}

#[test]
fn chosen_passages_are_translated_again_and_no_others() {
    let here = here(&["One.", "Two.", "Three."]);
    let layer = here.translate(&["es"])[0];
    let second = here.library.store().segments(here.source).unwrap()[1].id;
    here.until(here.library.translate_again(layer, &[second]).unwrap(), TaskState::Done);
    assert_eq!(here.desk.asked.lock().unwrap().last().unwrap().1, ["Two."]);
}

#[test]
fn a_task_that_is_cut_goes_on_from_what_it_had() {
    let here = here(&["One.", "Two.", "Three."]);
    *here.desk.cut.lock().unwrap() = Some(2);
    let id = here.library.translate(&[here.media], &ask(&["es"], None)).unwrap()[0];
    let stopped = here.until(id, TaskState::Failed);
    assert_eq!((stopped.problem.as_deref(), stopped.saved), (Some("service-refused"), 1_900));
    here.library.retry_task(id).unwrap();
    let layer = here.until(id, TaskState::Done).layer.unwrap();
    assert_eq!(here.texts(layer), ["es: One.", "es: Two.", "es: Three."]);
    assert_eq!(here.desk.asked.lock().unwrap()[1].1, ["Three."]);
}

#[test]
fn a_service_stops_at_the_limit_and_the_model_of_this_computer_goes_on_when_asked() {
    let here = here(&["Twelve chars", "Twelve more."]);
    let id = here.library.translate(&[here.media], &ask(&["es"], Some("openai"))).unwrap()[0];
    assert_eq!(here.until(id, TaskState::Failed).problem.as_deref(), Some("limit-reached"));
    assert!(here.desk.asked.lock().unwrap().is_empty(), "nothing was sent");
    here.desk.away.store(true, Ordering::SeqCst);
    let other = TranslateAsk { otherwise: Some("local".into()), ..ask(&["fr"], Some("openai")) };
    let done = here.until(here.library.translate(&[here.media], &other).unwrap()[0], TaskState::Done);
    assert_eq!((here.texts(done.layer.unwrap()).len(), done.spent), (2, 0));
}

#[test]
fn a_term_of_the_glossary_that_did_not_come_out_is_listed() {
    let here = here(&["The supply chain.", "NATO."]);
    let term = |text: &str, rule, to: &[(&str, &str)]| Term {
        id: TermId::new(),
        text: text.into(),
        rule,
        translations: to
            .iter()
            .map(|(language, text)| ((*language).to_owned(), (*text).to_owned()))
            .collect::<BTreeMap<_, _>>(),
        wrong: Vec::new(),
        note: String::new(),
        category: None,
        office: None,
    };
    let glossary = Glossary {
        id: GlossaryId::new(),
        name: "General".into(),
        projects: Vec::new(),
        terms: vec![
            term("supply chain", Rule::Translate, &[("es", "cadena de suministro"), ("de", "Lieferkette")]),
            term("NATO", Rule::Keep, &[]),
        ],
    };
    here.library.store().save_glossary(&glossary, Moment(1)).unwrap();
    let layer = here.translate(&["es"])[0];
    let missing: Vec<_> = here
        .lines(layer)
        .into_iter()
        .map(|line| line.terms.into_iter().map(|one| one.to).collect::<Vec<_>>())
        .collect();
    assert_eq!(missing, [vec!["cadena de suministro".to_owned()], vec![]]);
}

#[test]
fn a_language_is_not_translated_into_itself_and_a_country_is_a_language() {
    let here = here(&["One."]);
    assert_eq!(here.library.translate(&[here.media], &ask(&["en"], None)), Err(Problem::SameLanguage));
    assert!(here.library.translate(&[here.media], &ask(&["en-GB"], None)).is_ok());
    assert!(matches!(here.library.translate(&[here.media], &ask(&["../x"], None)), Err(Problem::Unexpected(_))));
}

#[test]
fn a_text_changes_by_steps_that_are_undone_one_by_one() {
    let here = here(&["The dam was open.", "Nobody signed.", "It rained."]);
    let first = here.library.store().segments(here.source).unwrap();
    let ids: Vec<_> = first.iter().map(|one| one.id).collect();
    let change = |json: serde_json::Value| {
        let change: Change = serde_json::from_value(json).unwrap();
        here.library.change_text(here.source, &change)
    };
    let steps = [
        serde_json::json!({ "what": "write", "id": ids[0], "text": "The floodgate was open." }),
        serde_json::json!({ "what": "split", "id": ids[1], "at": 6 }),
        serde_json::json!({ "what": "mark", "ids": ids, "reviewed": true, "locked": true }),
        serde_json::json!({ "what": "time", "id": ids[2], "from": 2100, "to": 2500 }),
        serde_json::json!({ "what": "insert", "from": 5000, "to": 6000, "text": "The end." }),
        serde_json::json!({ "what": "join", "ids": [ids[2], ids[0]] }),
        serde_json::json!({ "what": "note", "id": ids[1], "note": "Ask her." }),
        serde_json::json!({ "what": "write-all", "texts": [[ids[1], "No one"]] }),
        serde_json::json!({ "what": "remove", "ids": [ids[1]] }),
    ];
    let count = steps.len();
    for step in steps {
        change(step).unwrap();
    }
    assert_eq!(here.texts(here.source), ["The floodgate was open. It rained.", "signed.", "The end."]);
    assert!(change(serde_json::json!({ "what": "mark", "ids": [ids[0]], "reviewed": true })).is_ok(), "nothing new");
    for bad in [
        serde_json::json!({ "what": "write", "id": ids[1], "text": "gone" }),
        serde_json::json!({ "what": "split", "id": ids[0], "at": 0 }),
        serde_json::json!({ "what": "time", "id": ids[0], "from": 9, "to": 9 }),
        serde_json::json!({ "what": "write", "id": ids[0], "text": "a\u{0}b" }),
    ] {
        assert!(change(bad).is_err());
    }
    for _ in 0..count {
        assert!(here.library.undo_text(here.source, false).unwrap().is_some());
    }
    assert_eq!(here.library.undo_text(here.source, false), Ok(None));
    assert_eq!(here.library.store().segments(here.source).unwrap(), first);
}

#[test]
fn a_translation_that_is_still_right_is_kept() {
    let here = here(&["One."]);
    let layer = here.translate(&["es"])[0];
    here.write(here.source, 0, |one| one.text = "One!".into());
    assert!(here.lines(layer)[0].outdated);
    let id = here.library.store().segments(layer).unwrap()[0].id;
    here.library.change_text(layer, &Change::Keep { ids: vec![id] }).unwrap();
    assert!(!here.lines(layer)[0].outdated);
}

#[test]
fn a_translation_is_exported_alone_or_with_its_original() {
    let here = here(&["One.", " ", "Three."]);
    let layer = here.translate(&["es"])[0];
    let text = |layer, beside, format, times| here.library.text_of(&export(layer, beside, format, times)).unwrap();
    assert_eq!(text(layer, None, FileFormat::Txt, false), "es: One.\nes: Three.\n");
    assert_eq!(
        text(layer, Some(here.source), FileFormat::Txt, true),
        "[00:00:00] es: One.\nOne.\n\n[00:00:02] es: Three.\nThree.\n\n"
    );
    assert_eq!(
        text(here.source, Some(layer), FileFormat::Srt, false),
        "1\n00:00:00,000 --> 00:00:00,900\nOne.\nes: One.\n\n2\n00:00:02,000 --> 00:00:02,900\nThree.\nes: Three.\n\n"
    );
}

#[test]
fn subtitles_of_another_program_are_translated_with_their_times() {
    let here = here(&["One."]);
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("Trailer final.srt");
    let said =
        ["Every river keeps a record of what happened.", "This one kept a bridge and the people who crossed it."];
    std::fs::write(
        &file,
        format!("1\n00:00:01,200 --> 00:00:03,480\n{}\n\n2\n00:00:03,900 --> 00:00:06,120\n{}\n", said[0], said[1]),
    )
    .unwrap();
    here.library.open_subtitles(&file).unwrap();
    let opened = here.library.opened_subtitles().unwrap();
    assert_eq!(
        (opened.name.as_str(), opened.language.as_deref(), opened.opened.cues.len()),
        ("Trailer final.srt", Some("en"), 2)
    );
    let project = here.library.store().one_media(here.media).unwrap().media.project;
    let kept = here.library.keep_subtitles(project, None, "en").unwrap();
    assert!(here.library.opened_subtitles().is_none());
    let id = here.library.translate(&[kept.media], &ask(&["pt-BR"], None)).unwrap()[0];
    let layer = here.until(id, TaskState::Done).layer.unwrap();
    let out = here.library.text_of(&export(layer, None, FileFormat::Srt, false)).unwrap();
    assert!(out.starts_with("1\n00:00:01,200 --> 00:00:03,480\npt-BR: Every river"), "{out}");
    std::fs::write(&file, "a letter").unwrap();
    assert_eq!(here.library.open_subtitles(&file), Err(Problem::NotSubtitles));
}

#[test]
fn a_table_of_terms_becomes_a_glossary() {
    let here = here(&["One."]);
    let id = GlossaryId::new();
    here.library.save_glossary(&Glossary { id, name: "Rio".into(), projects: vec![], terms: vec![] }).unwrap();
    let file = here._home.path().join("terms.csv");
    std::fs::write(
        &file,
        "Term;Rule;pt-BR;es;Wrong\nfloodgate;;comporta;compuerta;\nKyiv;prefer;;;Kiev|Kiew\n;;x;;\nNATO;keep;;;\n",
    )
    .unwrap();
    assert_eq!(here.library.import_terms(id, &file), Ok(3));
    assert_eq!(here.library.import_terms(id, &file), Ok(3), "the same terms take their own place");
    let terms = here.library.store().glossaries().unwrap().remove(0).terms;
    assert_eq!(
        terms.iter().map(|one| (one.text.as_str(), one.rule)).collect::<Vec<_>>(),
        [("floodgate", Rule::Translate), ("Kyiv", Rule::Prefer), ("NATO", Rule::Keep)]
    );
    assert_eq!((terms[0].translations["es"].as_str(), terms[1].wrong.len()), ("compuerta", 2));
    std::fs::write(&file, "a,b\n1,2\n").unwrap();
    assert_eq!(here.library.import_terms(id, &file), Err(Problem::NotAGlossary));
}

#[test]
fn a_word_is_replaced_in_many_places_as_one_change() {
    let here = here(&["The comporta was open.", "Which comporta?", "A comforta, locked.", "Nothing."]);
    here.write(here.source, 2, |one| one.locked = true);
    let query = Query { text: "comporta".into(), case: false, whole: true, similar: true };
    let found = here.library.find(Place::Layer(here.source), &query).unwrap();
    assert_eq!(found.iter().map(|one| one.found.segment.from).collect::<Vec<_>>(), [0, 1_000, 2_000]);
    let all: Vec<_> = found.iter().map(|one| (one.found.layer, one.found.segment.id)).collect();
    assert_eq!(here.library.replace(&query, "floodgate", &all), Ok(2), "the locked one stays");
    assert_eq!(here.texts(here.source)[..3], ["The floodgate was open.", "Which floodgate?", "A comforta, locked."]);
    here.library.undo_text(here.source, false).unwrap();
    assert_eq!(here.texts(here.source)[0], "The comporta was open.");
    let project = here.library.store().one_media(here.media).unwrap().media.project;
    assert_eq!(here.library.find(Place::Project(project), &query).unwrap().len(), 3);
    assert_eq!(
        here.library.find(Place::Everything, &query).unwrap().len(),
        2,
        "the whole library looks for the word itself"
    );
}

#[test]
fn any_moment_of_a_text_can_be_compared_and_brought_back() {
    let here = here(&["The river does not weight.", "Nobody wanted to sing.", "So."]);
    let raw = here.texts(here.source);
    here.write(here.source, 0, |one| one.text = "The river does not wait.".into());
    let ids: Vec<_> = here.library.store().segments(here.source).unwrap().iter().map(|one| one.id).collect();
    here.library.change_text(here.source, &Change::Join { ids: vec![ids[1], ids[2]] }).unwrap();
    let edits = here.library.edits(here.source).unwrap();
    assert_eq!(edits.iter().map(|one| one.what.as_str()).collect::<Vec<_>>(), ["join", "write"]);
    let changes = here.library.differences(here.source, None, None).unwrap();
    assert_eq!(changes.len(), 3);
    assert_eq!(changes[0].before.as_deref(), Some("The river does not weight."));
    assert_eq!(here.library.differences(here.source, None, Some(edits[1].id)).unwrap().len(), 1);
    here.library.restore_text(here.source, None, None).unwrap();
    assert_eq!(here.texts(here.source), raw);
    here.library.undo_text(here.source, false).unwrap();
    assert_eq!(here.texts(here.source), ["The river does not wait.", "Nobody wanted to sing. So."]);
    // Only what was joined comes back, and the other correction stays.
    here.library.restore_text(here.source, None, Some(ids[2])).unwrap();
    assert_eq!(here.texts(here.source), ["The river does not wait.", "Nobody wanted to sing.", "So."]);
}

#[test]
fn speakers_have_names_and_colours_and_two_become_one() {
    let here = here(&["One.", "Two.", "Three."]);
    let [marina, unknown] = ["Marina", "Speaker 2"].map(|name| here.library.new_speaker(here.media, name).unwrap());
    let ids: Vec<_> = here.library.store().segments(here.source).unwrap().iter().map(|one| one.id).collect();
    here.library.change_text(here.source, &Change::Speaker { ids: vec![ids[0]], speaker: Some(marina) }).unwrap();
    here.library.change_text(here.source, &Change::Speaker { ids: ids[1..].to_vec(), speaker: Some(unknown) }).unwrap();
    let people = here.library.speakers(here.media).unwrap();
    assert_eq!(
        people.iter().map(|one| (one.name.as_str(), one.tone)).collect::<Vec<_>>(),
        [("Marina", 1), ("Speaker 2", 2)]
    );
    here.library.merge_speakers(here.media, unknown, marina).unwrap();
    assert_eq!(here.library.speakers(here.media).unwrap().len(), 1);
    assert!(here.library.store().segments(here.source).unwrap().iter().all(|one| one.speaker == Some(marina)));
    assert!(here.library.new_speaker(here.media, "  ").is_err());
}

/// Thousands of changes of every kind, chosen by chance and undone one by one, give back the text to the letter.
#[test]
fn a_long_day_of_editing_is_undone_to_the_start() {
    let lines: Vec<String> = (0..40).map(|at| format!("line {at} of what was said that day")).collect();
    let here = here(&lines.iter().map(String::as_str).collect::<Vec<_>>());
    let first = here.library.store().segments(here.source).unwrap();
    let mut seed = 20_261_226_u32;
    let mut chance = |most: usize| {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 8) as usize % most.max(1)
    };
    let mut done = 0;
    for _ in 0..1_500 {
        let now = here.library.store().segments(here.source).unwrap();
        let one = &now[chance(now.len())];
        let change = match chance(8) {
            0 => Change::Write { id: one.id, text: format!("{} {}", one.text, chance(100)) },
            1 => Change::Split { id: one.id, at: 1 + chance(one.text.chars().count()) },
            2 if now.len() > 5 => {
                Change::Join { ids: now[chance(now.len() - 1)..].iter().take(2).map(|one| one.id).collect() }
            }
            3 => Change::Time { id: one.id, from: one.from, to: one.to + 1 + chance(500) as u64 },
            4 if now.len() > 5 => Change::Remove { ids: vec![one.id] },
            5 => Change::Insert { from: one.from, to: one.from + 100, text: "new".into(), source: None },
            6 => Change::Mark { ids: vec![one.id], reviewed: Some(!one.reviewed), locked: None, favorite: None },
            _ => Change::Note { id: one.id, note: format!("note {}", chance(1_000)) },
        };
        done += usize::from(here.library.change_text(here.source, &change).is_ok());
    }
    let last = here.library.store().segments(here.source).unwrap();
    let mut undone = 0;
    while here.library.undo_text(here.source, false).unwrap().is_some() {
        undone += 1;
    }
    assert!(done > 1_000 && undone <= done, "{done} {undone}");
    assert_eq!(here.library.store().segments(here.source).unwrap(), first);
    while here.library.undo_text(here.source, true).unwrap().is_some() {}
    assert_eq!(here.library.store().segments(here.source).unwrap(), last);
}

#[test]
fn a_batch_has_a_file_for_each_language_and_format() {
    let here = here(&["One.", "Two."]);
    let layers = here.translate(&["es", "pt-BR"]);
    let marina = here.library.new_speaker(here.media, "Marina").unwrap();
    let ids: Vec<_> = here.library.store().segments(here.source).unwrap().iter().map(|one| one.id).collect();
    here.library.change_text(here.source, &Change::Speaker { ids: vec![ids[0]], speaker: Some(marina) }).unwrap();
    let batch = |json: serde_json::Value| -> Batch { serde_json::from_value(json).unwrap() };
    let whole = batch(serde_json::json!({
        "layers": [here.source, layers[0], layers[1]], "formats": ["srt", "txt", "docx", "xlsx", "json", "pdf"],
        "name": "{project}: {media}_{language}", "folders": true, "speakers": true, "times": true, "both": true,
    }));
    let names = here.library.batch_names(&whole).unwrap();
    assert_eq!((names.len(), names[0].clone()), (18, ["en", "Rio  Interview_en.srt"].iter().collect::<PathBuf>()));
    let out = tempfile::tempdir().unwrap();
    assert_eq!(here.library.export_batch(&whole, out.path()), Ok(18));
    let read = |name: &str| std::fs::read_to_string(out.path().join(name)).unwrap();
    assert_eq!(read("en/Rio  Interview_en.txt"), "[00:00:00] Marina: One.\n[00:00:01] Two.\n");
    assert!(read("pt-BR/Rio  Interview_pt-BR.srt").contains("pt-BR: Two.\nTwo.\n"));
    assert!(read("es/Rio  Interview_es.json").contains("\"beside\": \"One.\""));
    // One name for all of them, and still no file over another. Only what was picked, in every language.
    let same = batch(serde_json::json!({ "layers": layers, "formats": ["txt"], "name": "../x", "only": [ids[1]] }));
    let names = here.library.batch_names(&same).unwrap();
    assert_eq!(names, [PathBuf::from(".. x.txt"), PathBuf::from(".. x 2.txt")]);
    here.library.export_batch(&same, out.path()).unwrap();
    assert_eq!(read(".. x.txt"), "es: Two.\n");
    let range = batch(serde_json::json!({ "layers": [here.source], "formats": ["txt"], "name": "r", "to": 950 }));
    here.library.export_batch(&range, out.path()).unwrap();
    assert_eq!(read("r.txt"), "One.\n");
}

#[test]
fn a_project_goes_to_another_computer_and_comes_whole() {
    let there = here(&["One.", "Two."]);
    let layer = there.translate(&["es"])[0];
    there.write(there.source, 0, |one| one.text = "One!".into());
    let project = there.library.store().one_media(there.media).unwrap().media.project;
    let speaker = there.library.new_speaker(there.media, "Marina").unwrap();
    let first = there.library.store().segments(there.source).unwrap()[0].id;
    there.library.change_text(there.source, &Change::Speaker { ids: vec![first], speaker: Some(speaker) }).unwrap();
    let out = tempfile::tempdir().unwrap();
    let file = out.path().join("Rio.cuebrook");
    there.library.share(project, Contents::Texts, &file, None).unwrap();

    let inside = std::fs::File::open(&file).unwrap();
    let mut inside = zip::ZipArchive::new(inside).unwrap();
    let text = std::io::read_to_string(inside.by_name("project.json").unwrap()).unwrap();
    let place = there.library.store().one_media(there.media).unwrap().media.path;
    let folder = std::path::Path::new(&place).parent().unwrap().to_str().unwrap().to_owned();
    assert!(!folder.is_empty() && !text.contains(&folder), "the folders of a person stay with the person");

    let other = here(&["Another."]);
    let arrived = other.library.bring(&file, None, None).unwrap();
    assert_eq!((arrived.name.as_str(), arrived.media, arrived.converted), ("Rio", 1, false));
    let media = other.library.store().media(arrived.project).unwrap()[0].media.id;
    let views = other.library.layer_views(media).unwrap();
    assert_eq!(views.iter().map(|one| (one.segments, one.outdated)).collect::<Vec<_>>(), [(2, 0), (2, 1)]);
    let source = views[0].layer.id;
    let people = other.library.speakers(media).unwrap();
    let said = other.library.store().segments(source).unwrap();
    assert_eq!((said[0].text.as_str(), said[0].speaker), ("One!", Some(people[0].id)));
    assert_ne!(said[0].id, first, "the ids are new");
    // The history came too, and works.
    other.library.undo_text(source, false).unwrap();
    other.library.undo_text(source, false).unwrap();
    assert_eq!(other.texts(source)[0], "One.");
    // Twice is two projects, and in the same computer too.
    assert_ne!(other.library.bring(&file, None, None).unwrap().project, arrived.project);
    assert_eq!(there.texts(layer), ["es: One.", "es: Two."]);
    there.library.bring(&file, None, None).unwrap();

    std::fs::write(&file, "not a project").unwrap();
    assert_eq!(other.library.bring(&file, None, None), Err(Problem::NotAProject));
    assert_eq!(other.library.store().projects().unwrap().len(), 3, "nothing is left of what did not come");
}

#[test]
fn a_backup_brings_everything_back_and_the_old_ones_leave() {
    let here = here(&["One."]);
    let folder = tempfile::tempdir().unwrap();
    assert_eq!(here.library.back_up(), Err(Problem::NotFound), "nobody said where");
    let plan = BackupPlan { folder: Some(folder.path().to_owned()), daily: true, keep: 2 };
    here.library.set_backup_plan(&plan).unwrap();
    assert_eq!(here.library.back_up_today(), Ok(true));
    assert_eq!(here.library.back_up_today(), Ok(false), "one is enough for a day");
    let first = here.library.backups()[0].name.clone();
    here.write(here.source, 0, |one| one.text = "Lost.".into());
    let database = here.library.unpack_backup(&first).unwrap();
    for _ in 0..3 {
        std::thread::sleep(Duration::from_millis(20));
        here.library.back_up().unwrap();
    }
    assert_eq!(here.library.backups().len(), 2);
    assert_eq!(here.library.unpack_backup("../library.db"), Err(Problem::NotFound));
    let (home, source) = (here._home, here.source);
    drop(here.library);
    Library::restore(home.path(), &database).unwrap();
    let journal = Arc::new(Journal::open(home.path(), "test"));
    let library = Library::open(home.path(), None, journal, |_| {}).unwrap();
    assert_eq!(library.store().segments(source).unwrap()[0].text, "One.");
}

#[test]
fn subtitles_are_made_from_a_text_and_follow_it() {
    let here = here(&[
        "When did you first notice the water rising in the streets of the old town?",
        "The spring before the",
        "bridge closed. Nobody at the city council wanted to sign the order.",
        "So.",
    ]);
    let captions = here.library.make_captions(here.source, None).unwrap();
    assert_eq!(here.library.make_captions(here.source, None), Ok(captions), "one for each text");
    let view = here.library.caption_view(captions).unwrap();
    assert_eq!((view.behind, view.text.id), (0, here.source));
    let plain = |text: &str| text.replace('\n', " ");
    let all = |view: &cuebrook_library::CaptionView| {
        view.cues.iter().map(|one| plain(&one.text)).collect::<Vec<_>>().join(" ")
    };
    let said = here.texts(here.source).join(" ");
    assert_eq!(all(&view), said);
    assert!(view.cues.iter().all(|one| !one.text.ends_with("the")), "{:?}", view.cues);

    // A correction in the text goes to its subtitles, and the others stay the same ones.
    let last = view.cues.last().unwrap().id;
    here.write(here.source, 0, |one| one.text = one.text.replace("streets", "alleys"));
    assert_eq!(here.library.caption_view(captions).unwrap().behind, 1);
    assert_eq!(here.library.follow_text(captions, false), Ok(0));
    let view = here.library.caption_view(captions).unwrap();
    assert!(view.behind == 0 && all(&view).contains("alleys"));
    assert_eq!(view.cues.last().unwrap().id, last);

    // Where a person worked, nothing changes until they ask.
    let first = view.cues[0].id;
    here.library.change_text(captions, &Change::Write { id: first, text: "Written\nby hand.".into() }).unwrap();
    here.write(here.source, 0, |one| one.text = one.text.replace("alleys", "roads"));
    assert_eq!(here.library.follow_text(captions, false), Ok(1));
    let view = here.library.caption_view(captions).unwrap();
    assert_eq!((view.behind, view.cues[0].text.as_str()), (1, "Written\nby hand."));
    assert_eq!(here.library.follow_text(captions, true), Ok(0));
    let view = here.library.caption_view(captions).unwrap();
    assert!(view.behind == 0 && all(&view).contains("roads"), "{:?}", all(&view));
    here.library.undo_text(captions, false).unwrap();
    assert_eq!(here.library.caption_view(captions).unwrap().cues[0].text, "Written\nby hand.");
}

#[test]
fn five_languages_leave_with_no_warning() {
    let here = here(&[
        "When did you first notice the water rising in the streets?",
        "The river does not wait for the city to decide what to do about it.",
        "Nobody wanted to sign their name under the order of that night.",
    ]);
    // Speech with the time that it takes, and not the short passages of the other tests.
    for (at, from) in [(2, 12_000), (1, 6_000), (0, 0)] {
        here.write_time(at, from, from + 5_500);
    }
    let mut layers = here.translate(&["pt-BR", "es", "de", "fr"]);
    layers.push(here.source);
    let folder = tempfile::tempdir().unwrap();
    for layer in &layers {
        let captions = here.library.make_captions(*layer, None).unwrap();
        here.library.fix_captions(captions, &[]).unwrap();
        let view = here.library.caption_view(captions).unwrap();
        assert!(view.warnings.is_empty(), "{}: {:?} {:?}", view.layer.language, view.warnings, view.cues);
    }
    let media = here.library.caption_states(here.media).unwrap();
    assert_eq!(media.iter().map(|one| (one.layer.is_some(), one.warnings)).collect::<Vec<_>>(), [(true, 0); 5]);
    let style = Style { by_speaker: false, size: 60.0, ..Style::ready()[3].1.clone() };
    let first = here.library.make_captions(layers[0], None).unwrap();
    here.library.set_style(first, &style, true).unwrap();
    let batch: Batch = serde_json::from_value(serde_json::json!({
        "layers": layers, "formats": ["srt", "ass", "vtt"], "name": "{language}", "both": true,
    }))
    .unwrap();
    assert_eq!(here.library.export_batch(&batch, folder.path()), Ok(15));
    let read = |name: &str| std::fs::read_to_string(folder.path().join(name)).unwrap();
    let ass = read("es.ass");
    assert!(ass.contains("Style: Default,Archivo,71") && ass.contains("\\1c&H002D45F2&"), "{ass}");
    let srt = read("pt-BR.srt");
    assert!(srt.contains("pt-BR: ") && srt.contains("river does not wait"), "both languages: {srt}");

    // The preview is a picture at the right moment, and nothing when nobody speaks.
    let draw = |at| here.library.draw_caption(first, Some(here.source), None, at, (640, 360)).unwrap();
    assert!(draw(500).unwrap().png().unwrap().starts_with(&[0x89, b'P', b'N', b'G']));
    assert!(draw(5_990).is_none() && draw(90_000).is_none());
}

#[test]
fn warnings_are_solved_accepted_and_come_back() {
    let here = here(&[
        "A very long sentence that nobody could ever read in so little time, not even once.",
        "Another one that is over it and is fast too.",
    ]);
    let captions = here.library.make_captions(here.source, None).unwrap();
    let view = here.library.caption_view(captions).unwrap();
    let hard = view.warnings.iter().find(|one| !one.simple).expect("there is no room for it");
    here.library.accept_caption(captions, hard.id, hard.fault).unwrap();
    let left = here.library.caption_view(captions).unwrap().warnings;
    assert!(!left.iter().any(|one| (one.id, one.fault) == (hard.id, hard.fault)));
    here.library.save_style("one", " Rio ", &Style::default()).unwrap();
    assert_eq!(here.library.styles().unwrap()[0].name, "Rio");
    assert!(here.library.save_style("../x", "Rio", &Style::default()).is_err());
}

#[test]
fn subtitles_that_came_from_a_file_stay_as_their_author_made_them() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("Trailer.srt");
    std::fs::write(&file, "1\n00:00:01,000 --> 00:00:01,400\nEvery river keeps\na record of the\n\n2\n00:00:01,410 --> 00:00:04,000\nwater.\n").unwrap();
    let here = here(&["One."]);
    let project = here.library.store().one_media(here.media).unwrap().media.project;
    here.library.open_subtitles(&file).unwrap();
    let kept = here.library.keep_subtitles(project, None, "en").unwrap();
    let captions = here.library.make_captions(kept.layer, None).unwrap();
    let view = here.library.caption_view(captions).unwrap();
    let seen: Vec<_> = view.cues.iter().map(|one| (one.from, one.to, one.text.as_str())).collect();
    assert_eq!(seen, [(1_000, 1_400, "Every river keeps\na record of the"), (1_410, 4_000, "water.")]);
    assert!(!view.warnings.is_empty(), "and what is wrong with them is said");
    here.library.set_rules(captions, &view.rules, true).unwrap();
    assert_eq!(here.library.caption_view(captions).unwrap().cues.len(), 1, "until a person asks to make them again");
}
