//! Recordings with the real FFmpeg and a file in the place of the microphone, so no test ever records anyone.

use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Once};
use std::time::{Duration, Instant};

use cuebrook_core::{Name, Passage, Preparation, ProjectId, TaskState, Word};
use cuebrook_engine::{EngineError, Listener, LiveAsk, Worker};
use cuebrook_language::{Family, LiveTranslator, LocalTranslator, Writer};
use cuebrook_library::{
    Chosen, Engines, Journal, Library, LiveChoice, LiveEar, Names, Options, Problem, RecordAsk, SoundFrom, Wanted,
    pretend_with,
};
use cuebrook_media::Tools;
use cuebrook_storage::NewProject;

fn here(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(path)
}

fn program(name: &str) -> PathBuf {
    let start = format!("{name}-{}-", std::env::consts::ARCH);
    let mut all = fs::read_dir(here("apps/desktop/src-tauri/binaries")).unwrap().flatten();
    all.find(|entry| entry.file_name().to_string_lossy().starts_with(&start)).expect("a program is not built").path()
}

fn tools() -> Tools {
    let name = program("cuebrook-ffprobe").file_name().unwrap().to_string_lossy().into_owned();
    let after = name.trim_end_matches(std::env::consts::EXE_SUFFIX).trim_start_matches("cuebrook-ffprobe");
    Tools::inside(&here("apps/desktop/src-tauri/binaries"), after).unwrap()
}

fn wait<T>(what: &str, patience: u64, mut ready: impl FnMut() -> Option<T>) -> T {
    let start = Instant::now();
    loop {
        if let Some(value) = ready() {
            return value;
        }
        assert!(start.elapsed() < Duration::from_secs(patience), "{what} took too long");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Says how long each piece was. One in each two is of someone else.
struct Counter;

impl LiveEar for Counter {
    fn hear(&mut self, samples: &[i16], _: bool, _: &AtomicBool) -> Result<(Vec<Passage>, String), EngineError> {
        let to = samples.len() as u64 / 16;
        let text = format!(" {to} ms");
        let words = vec![Word { text: text.clone(), from: 0, to, confidence: 0.9 }];
        Ok((vec![Passage { from: 0, to, text, silence: 0.0, words, language: None }], "en".into()))
    }
}

struct Simple;

impl Engines for Simple {
    fn choose(&self, _: &Options) -> Result<Chosen, Problem> {
        Err(Problem::ModelMissing)
    }

    fn live_ear(&self, live: &LiveChoice, _: usize, _: &AtomicBool) -> Result<Box<dyn LiveEar>, Problem> {
        if live.model == "absent" { Err(Problem::ModelMissing) } else { Ok(Box::new(Counter)) }
    }
}

fn open(home: &Path, engines: Arc<dyn Engines>) -> Library {
    static FAKE: Once = Once::new();
    FAKE.call_once(|| pretend_with(here("crates/cuebrook-engine/tests/fixtures/address.raw")));
    let mut library = Library::open(home, Some(tools()), Arc::new(Journal::open(home, "test")), |_| {}).unwrap();
    library.start_queue(engines, 1).unwrap();
    library
}

fn project(library: &Library) -> ProjectId {
    let new = NewProject { name: Name::new("Rio").unwrap(), folder: None };
    library.change(|store, now| store.create_project(&new, now)).unwrap()
}

fn source(from: SoundFrom) -> Wanted {
    Wanted { id: String::new(), from, gain: 0 }
}

fn ask(project: ProjectId, sources: &[SoundFrom], live: Option<LiveChoice>) -> RecordAsk {
    RecordAsk {
        title: "Reunião: a prefeitura/rio".into(),
        project,
        sources: sources.iter().map(|from| source(*from)).collect(),
        stereo: false,
        fine: false,
        pause_after: None,
        live,
        after: None,
        clean: false,
        names: Names {
            all: "Tudo".into(),
            microphone: "Microfone".into(),
            computer: "Computador".into(),
            person: "Falante".into(),
        },
    }
}

fn live(model: &str) -> LiveChoice {
    LiveChoice {
        model: model.into(),
        language: None,
        prompt: String::new(),
        interval: 1_000,
        to: None,
        translator: None,
        people: true,
    }
}

const BOTH: [SoundFrom; 2] = [SoundFrom::Microphone, SoundFrom::Computer];

#[test]
fn a_meeting_becomes_a_file_with_its_tracks_its_text_and_its_marks() {
    let (home, out) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let library = open(home.path(), Arc::new(Simple));
    let project = project(&library);
    library.start_recording(ask(project, &BOTH, Some(live("any")))).unwrap();
    assert!(matches!(library.start_recording(ask(project, &BOTH, None)), Err(Problem::AlreadyRecording)));
    // The recording has pauses, and each one ends a sentence.
    let view = wait("the first sentence", 20, || library.recording_view(0).filter(|view| view.count > 0));
    library.mark_recording(Some(view.lines[0].passage.from + 10), "a frase da represa").unwrap();
    library.mark_recording(None, "").unwrap();
    let view = library.recording_view(0).unwrap();
    assert!(view.now.is_some() || view.count > 0);
    assert_eq!((view.beat.levels.len(), view.marks.len(), view.language.as_deref()), (2, 2, Some("en")));
    assert_eq!(
        library.recording_view(view.count).unwrap().lines.len() + view.count,
        library.recording_view(0).unwrap().count
    );
    wait("some seconds", 20, || library.recording_view(0).filter(|view| view.beat.at > 6_000));
    let media = library.finish_recording(out.path()).unwrap();
    assert!(!library.is_recording() && library.left_recordings().is_empty());

    let entry = library.store().one_media(media).unwrap();
    let titles: Vec<_> = entry.tracks.iter().map(|one| one.track.title.clone().unwrap_or_default()).collect();
    assert_eq!(titles, ["Tudo", "Microfone", "Computador"]);
    let length = entry.media.probe.duration.unwrap().0;
    assert!((6_000..20_000).contains(&length), "{length}");
    let file = out.path().join("Reunião  a prefeitura rio.mka");
    assert!(file.is_file(), "{:?}", fs::read_dir(out.path()).unwrap().flatten().collect::<Vec<_>>());
    let layers = library.store().layers(media).unwrap();
    assert_eq!((layers.len(), layers[0].language.as_str()), (1, "en"));
    let said = library.store().segments(layers[0].id).unwrap();
    assert!(!said.is_empty() && said.windows(2).all(|pair| pair[0].to <= pair[1].from + 100), "{said:?}");
    assert_eq!(said[0].note, "a frase da represa");
    assert!(said.last().unwrap().to <= length + 300, "the last sentence is there: {said:?}");
    let people = library.store().speakers(media).unwrap();
    assert_eq!((people.len(), people[0].name.as_str()), (1, "Falante 1"), "the microphone is louder all the time");
    assert_eq!(library.store().marks(media).unwrap().len(), 2);
    wait("the light copy", 30, || {
        (library.store().one_media(media).unwrap().media.preparation == Preparation::Done).then_some(())
    });
}

#[test]
fn without_a_model_the_sound_is_still_recorded_and_what_is_dropped_leaves_nothing() {
    let (home, out) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let library = open(home.path(), Arc::new(Simple));
    let project = project(&library);
    library.start_recording(ask(project, &BOTH[..1], Some(live("absent")))).unwrap();
    let view = wait("the problem", 10, || library.recording_view(0).filter(|view| view.text_problem.is_some()));
    assert_eq!(view.text_problem, Some(Problem::ModelMissing));
    wait("a second", 10, || library.recording_view(0).filter(|view| view.beat.at > 1_200));
    let media = library.finish_recording(out.path()).unwrap();
    assert!(library.store().layers(media).unwrap().is_empty());
    assert!(library.store().one_media(media).unwrap().media.path.ends_with(".wav"));

    library.start_recording(ask(project, &BOTH[..1], None)).unwrap();
    wait("half a second", 10, || library.recording_view(0).filter(|view| view.beat.at > 500));
    library.drop_recording().unwrap();
    assert_eq!(fs::read_dir(home.path().join("recordings")).unwrap().count(), 0);
    assert!(matches!(library.finish_recording(out.path()), Err(Problem::NotFound)));
    assert!(library.recording_view(0).is_none());
}

/// Not a test by itself: the app that is killed while it records.
#[test]
#[ignore = "it is started by the test below"]
fn the_one_that_is_killed() {
    let Some(home) = std::env::var_os("CUEBROOK_TEST_HOME") else { return };
    let library = open(Path::new(&home), Arc::new(Simple));
    let project = project(&library);
    let ask = match std::env::var_os("CUEBROOK_TEST_STEREO") {
        Some(_) => RecordAsk { stereo: true, ..ask(project, &BOTH[..1], Some(live("any"))) },
        None => ask(project, &BOTH, Some(live("any"))),
    };
    library.start_recording(ask).unwrap();
    std::thread::sleep(Duration::from_secs(120));
}

/// Records in another program, and kills it after a sentence was said and ended. Answers with how long it lived.
fn killed(home: &Path, stereo: bool) -> u64 {
    let mut app = std::process::Command::new(std::env::current_exe().unwrap());
    app.args(["--exact", "the_one_that_is_killed", "--ignored"]).env("CUEBROOK_TEST_HOME", home);
    if stereo {
        app.env("CUEBROOK_TEST_STEREO", "1");
    }
    let mut app = app.spawn().unwrap();
    let dir = || Some(fs::read_dir(home.join("recordings")).ok()?.flatten().next()?.path());
    let started = wait("the recording", 30, || (fs::metadata(dir()?.join("0.raw")).ok()?.len() > 0).then(Instant::now));
    wait("a sentence", 40, || fs::read_to_string(dir()?.join("text.jsonl")).ok().filter(|text| text.contains("line")));
    let lived = u64::try_from(started.elapsed().as_millis()).unwrap();
    app.kill().unwrap();
    app.wait().unwrap();
    lived
}

#[test]
fn killed_while_it_records_it_keeps_everything_but_the_last_second() {
    let (home, out) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let recordings = home.path().join("recordings");
    let lived = killed(home.path(), false);

    let library = open(home.path(), Arc::new(Simple));
    let left = library.left_recordings();
    assert_eq!((left.len(), left[0].title.as_str()), (1, "Reunião: a prefeitura/rio"));
    assert!(left[0].length + 1_000 > lived && left[0].lines > 0, "{lived} ms and {left:?}");
    let project = left[0].project.unwrap();
    let media = library.recover_recording(left[0].id.parse().unwrap(), project, out.path()).unwrap();
    let length = library.store().one_media(media).unwrap().media.probe.duration.unwrap().0;
    assert!(length + 1_000 > lived, "{length} of {lived}");
    assert_eq!(library.store().layers(media).unwrap().len(), 1);
    assert!(library.left_recordings().is_empty() && fs::read_dir(recordings).unwrap().count() == 0);
}

/// The sound of a whole day of meetings is on the disk when the app falls. It is written there, and not waited for.
#[test]
#[ignore = "it writes some 25 GB"]
fn eight_hours_are_there_after_a_fall() {
    const LONG: u64 = 8 * 3_600_000;
    // Stereo goes over the four gigabytes that a common WAV can have.
    for stereo in [true, false] {
        let (home, out) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        killed(home.path(), stereo);
        let dir = fs::read_dir(home.path().join("recordings")).unwrap().flatten().next().unwrap().path();
        let frame = if stereo { 4 } else { 2 };
        for name in ["0.raw", "1.raw"].into_iter().filter(|name| dir.join(name).is_file()) {
            let piece = fs::read(dir.join(name)).unwrap();
            let piece = &piece[..piece.len() / frame * frame];
            let mut file = fs::File::create(dir.join(name)).unwrap();
            let mut left = usize::try_from(LONG).unwrap() * 48 * frame;
            while left > 0 {
                let part = left.min(piece.len());
                file.write_all(&piece[..part]).unwrap();
                left -= part;
            }
        }
        let library = open(home.path(), Arc::new(Simple));
        let left = library.left_recordings();
        assert_eq!((left.len(), left[0].length), (1, LONG));
        let start = Instant::now();
        let media =
            library.recover_recording(left[0].id.parse().unwrap(), left[0].project.unwrap(), out.path()).unwrap();
        println!("stereo {stereo}: recovered in {:?}", start.elapsed());
        let probe = library.store().one_media(media).unwrap().media.probe;
        assert!(probe.duration.unwrap().0.abs_diff(LONG) < 100, "{:?}", probe.duration);
        assert_eq!(library.store().layers(media).unwrap().len(), 1);
        wait("the light copy and the waveform", 900, || {
            (library.store().one_media(media).unwrap().media.preparation == Preparation::Done).then_some(())
        });
        println!("stereo {stereo}: ready after {:?}", start.elapsed());
    }
}

/// Whisper and the translator, open while the recording is made. The models are the ones of the computer of who develops.
struct Real(PathBuf);

impl Engines for Real {
    fn choose(&self, _: &Options) -> Result<Chosen, Problem> {
        Err(Problem::ModelMissing)
    }

    fn live_ear(&self, live: &LiveChoice, threads: usize, cancel: &AtomicBool) -> Result<Box<dyn LiveEar>, Problem> {
        let worker = Worker { program: program("cuebrook-worker"), gpu: false };
        let model = self.0.join(&live.model);
        let ask = LiveAsk { model, language: None, prompt: String::new(), threads, beam: 3 };
        Ok(Box::new(Listener::start(&worker, &ask, cancel)?))
    }

    fn live_translator(&self, model: &str, threads: usize) -> Result<LiveTranslator, Problem> {
        let writer = Writer { program: program("cuebrook-writer"), gpu: false, scratch: std::env::temp_dir() };
        Ok(LocalTranslator { writer, model: self.0.join(model), family: Family::Hy, threads }.open()?)
    }
}

#[test]
#[ignore = "needs the models of CUEBROOK_TEST_MODELS"]
fn what_is_said_is_written_and_translated_while_it_is_said() {
    let (home, out) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let library = open(home.path(), Arc::new(Real(std::env::var("CUEBROOK_TEST_MODELS").unwrap().into())));
    let project = project(&library);
    let choice = LiveChoice {
        to: Some("pt-BR".into()),
        translator: Some("hy-mt3-1.8b-q4_k_m.gguf".into()),
        ..live("ggml-base.bin")
    };
    library.start_recording(ask(project, &BOTH[..1], Some(choice))).unwrap();
    let start = Instant::now();
    let first =
        wait("the first words", 30, || library.recording_view(0).filter(|view| view.now.is_some() || view.count > 0));
    println!("the first words after {:?}: {:?}", start.elapsed(), first.now.map(|line| line.passage.text));
    let mut worst = 0;
    let end = wait("the end of the speech", 60, || {
        let view = library.recording_view(0)?;
        worst = worst.max(view.behind);
        assert_eq!(view.text_problem, None);
        (view.beat.at > 13_000 && view.lines.iter().all(|line| line.translation.is_some())).then_some(view)
    });
    for line in &end.lines {
        println!("{:>5} {} | {}", line.passage.from, line.passage.text, line.translation.as_deref().unwrap_or("-"));
    }
    println!("at most {worst} ms behind");
    assert_eq!((end.language.as_deref(), end.text_problem), (Some("en"), None));
    let all = end.lines.iter().map(|line| line.passage.text.to_lowercase()).collect::<String>();
    assert!(all.contains("country can do for you") && all.contains("fellow americans"), "{all}");
    let media = library.finish_recording(out.path()).unwrap();
    assert_eq!(library.store().layers(media).unwrap().len(), 2, "the text and its translation");
    assert!(library.store().tasks().unwrap().iter().all(|task| task.state != TaskState::Failed));
}
