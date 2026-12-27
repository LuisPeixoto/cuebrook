//! The queue with real files and the real FFmpeg. Most tests use an engine that says one passage for each second, so what is lost
//! or repeated is seen exactly. The last one uses the real Whisper and kills the process.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use cuebrook_core::{MediaId, Millis, Name, Passage, Preparation, TaskId, TaskState, Word};
use cuebrook_engine::{Abilities, Engine, EngineError, Heard, Request, Worker, word_errors};
use cuebrook_library::{
    Acceleration, Amount, Chosen, DubState, Engines, Extensions, Journal, Library, Local, Models, Motors, Options,
    Pick, Problem, Providers, SoundFile, Vault,
};
use cuebrook_media::Tools;
use cuebrook_plugins::{Plugins, Version};
use cuebrook_storage::{NewProject, Task};
use tempfile::TempDir;

fn here(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(path)
}

fn program(name: &str) -> PathBuf {
    let start = format!("{name}-{}-", std::env::consts::ARCH);
    let found = fs::read_dir(here("apps/desktop/src-tauri/binaries"))
        .into_iter()
        .flatten()
        .flatten()
        .find(|entry| entry.file_name().to_string_lossy().starts_with(&start));
    found.unwrap_or_else(|| panic!("{name} is not built")).path()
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
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn open(home: &Path, engines: Arc<dyn Engines>, tasks: usize) -> Library {
    let journal = Arc::new(Journal::open(home, "test"));
    let mut library = Library::open(home, Some(tools()), journal, |_| {}).unwrap();
    library.start_queue(engines, tasks).unwrap();
    library
}

fn media(library: &Library, file: &Path) -> MediaId {
    let new = NewProject { name: Name::new("Rio").unwrap(), folder: None };
    let project = library.change(|store, now| store.create_project(&new, now)).unwrap();
    library.start_import(vec![file.to_owned()], false).unwrap();
    wait("the import", 60, || (!library.import_view().busy).then_some(()));
    library.accept_import(project, &[Pick { file: 0, stream: None }]).unwrap()[0]
}

fn options() -> Options {
    Options {
        model: "tiny".into(),
        service: None,
        language: Some("en".into()),
        prompt: String::new(),
        beam: 1,
        captions: None,
        voices: None,
        many: None,
    }
}

/// Sound with this many seconds, as a WAV file.
fn sound(dir: &Path, samples: &[u8]) -> PathBuf {
    let size = u32::try_from(samples.len()).unwrap();
    let mut bytes = [&b"RIFF"[..], &(size + 36).to_le_bytes(), b"WAVEfmt ", &16_u32.to_le_bytes()].concat();
    bytes.extend([1_u16, 1].iter().flat_map(|value| value.to_le_bytes()));
    bytes.extend([16_000_u32, 32_000].iter().flat_map(|value| value.to_le_bytes()));
    bytes.extend([2_u16, 16].iter().flat_map(|value| value.to_le_bytes()));
    bytes.extend([&b"data"[..], &size.to_le_bytes(), samples].concat());
    let path = dir.join("speech.wav");
    fs::write(&path, bytes).unwrap();
    path
}

/// Says the number of each second of the sound, from the offset on.
#[derive(Default)]
struct Counter {
    /// The second where it waits until someone stops it.
    hold: Mutex<Option<u64>>,
    /// The problems to give, before it starts to work.
    problems: Mutex<Vec<EngineError>>,
    runs: AtomicUsize,
    at_once: AtomicUsize,
    most_at_once: AtomicUsize,
}

struct Shared(Arc<Counter>);

impl Engine for Shared {
    fn abilities(&self) -> Abilities {
        Abilities { word_times: true, word_confidence: true, finds_language: true, resumes: true, external: false }
    }

    fn transcribe(
        &self,
        request: &Request,
        cancel: &AtomicBool,
        hear: &mut dyn FnMut(Heard),
    ) -> Result<Option<String>, EngineError> {
        let this = &self.0;
        this.runs.fetch_add(1, Ordering::SeqCst);
        let now = this.at_once.fetch_add(1, Ordering::SeqCst) + 1;
        this.most_at_once.fetch_max(now, Ordering::SeqCst);
        let answer = (|| {
            if let Some(problem) = this.problems.lock().unwrap().pop() {
                return Err(problem);
            }
            let total = fs::metadata(&request.audio).unwrap().len() / 32_000;
            for second in request.offset / 1000..total {
                while *this.hold.lock().unwrap() == Some(second) && !cancel.load(Ordering::Relaxed) {
                    std::thread::sleep(Duration::from_millis(2));
                }
                std::thread::sleep(Duration::from_millis(3));
                if cancel.load(Ordering::Relaxed) {
                    return Err(EngineError::Cancelled);
                }
                let (from, to) = (second * 1000, second * 1000 + 1000);
                let text = format!(" {second}");
                let words = vec![Word { text: text.clone(), from, to, confidence: 0.9 }];
                hear(Heard::Passage(Passage { from, to, text, silence: 0.0, words, language: None }));
                let percent = (to - request.offset) * 100 / (total * 1000 - request.offset);
                hear(Heard::Progress(u8::try_from(percent).unwrap()));
            }
            Ok(Some("en".into()))
        })();
        this.at_once.fetch_sub(1, Ordering::SeqCst);
        answer
    }
}

struct Counting(Arc<Counter>);
/// The sound a service may get in the tests: ten seconds.
const ALLOWED: u64 = 10_000;
impl Engines for Counting {
    fn choose(&self, options: &Options) -> Result<Chosen, Problem> {
        if options.model == "absent" {
            return Err(Problem::ModelMissing);
        }
        Ok(Chosen { engine: Box::new(Shared(Arc::clone(&self.0))), model: PathBuf::new(), voice: None })
    }

    fn cost(&self, _: &str, what: Amount) -> u64 {
        let (Amount::Sound(amount) | Amount::Letters(amount)) = what;
        amount
    }

    fn allow(&self, _: &str, sent: u64, more: u64) -> Result<(), Problem> {
        if sent + more > ALLOWED { Err(Problem::LimitReached) } else { Ok(()) }
    }
}

fn counting(home: &TempDir, tasks: usize) -> (Arc<Counter>, Library) {
    let counter = Arc::new(Counter::default());
    let library = open(home.path(), Arc::new(Counting(Arc::clone(&counter))), tasks);
    (counter, library)
}

fn until(library: &Library, id: TaskId, state: TaskState) -> Task {
    wait(&format!("{state:?}"), 60, || {
        let task = library.store().task(id).unwrap();
        // Waiting for what already failed would only hide why.
        assert!(state == TaskState::Failed || task.state != TaskState::Failed, "it failed: {task:?}");
        (task.state == state).then_some(task)
    })
}

fn text(library: &Library, id: TaskId) -> String {
    let store = library.store();
    store.passages(store.task(id).unwrap().layer.unwrap()).unwrap().into_iter().map(|passage| passage.text).collect()
}

fn all(seconds: u64) -> String {
    (0..seconds).map(|second| format!(" {second}")).collect()
}

#[test]
fn pausing_closing_and_going_on_neither_lose_nor_repeat() {
    let (home, files) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let file = sound(files.path(), &vec![0; 20 * 32_000]);
    let (counter, library) = counting(&home, 1);
    *counter.hold.lock().unwrap() = Some(5);
    // Asked before the sound is ready: it waits for the preparation by itself.
    let id = library.transcribe(&[media(&library, &file)], &options(), 0).unwrap()[0];
    wait("five passages", 30, || (text(&library, id) == all(5)).then_some(()));
    library.pause_task(id).unwrap();
    assert!(matches!(library.pause_task(id), Err(Problem::NotFound)), "it is already paused");
    *counter.hold.lock().unwrap() = Some(12);
    library.resume_task(id).unwrap();
    wait("twelve passages", 30, || (text(&library, id) == all(12)).then_some(()));
    // The app closes in the middle.
    drop(library);

    let (_counter, library) = counting(&home, 1);
    let done = until(&library, id, TaskState::Done);
    assert_eq!(text(&library, id), all(20));
    assert_eq!((done.saved, done.problem), (20_000, None));
    assert!(fs::read_dir(home.path().join("temporary")).unwrap().next().is_none(), "no temporary sound stays");
}

#[test]
fn a_problem_is_tried_again_and_then_told() {
    let (home, files) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (counter, library) = counting(&home, 1);
    let one = media(&library, &sound(files.path(), &vec![0; 3 * 32_000]));
    *counter.problems.lock().unwrap() = vec![EngineError::Crashed];
    let id = library.transcribe(&[one], &options(), 0).unwrap()[0];
    until(&library, id, TaskState::Done);
    assert_eq!((counter.runs.load(Ordering::SeqCst), text(&library, id)), (2, all(3)));

    *counter.problems.lock().unwrap() = vec![EngineError::Memory; 9];
    let id = library.transcribe(&[one], &options(), 0).unwrap()[0];
    let failed = until(&library, id, TaskState::Failed);
    assert_eq!((failed.tries, failed.problem.as_deref()), (2, Some("out-of-memory")));
    counter.problems.lock().unwrap().clear();
    library.retry_task(id).unwrap();
    until(&library, id, TaskState::Done);

    let absent = Options { model: "absent".into(), ..options() };
    let id = library.transcribe(&[one], &absent, 0).unwrap()[0];
    let failed = until(&library, id, TaskState::Failed);
    assert_eq!(
        (failed.tries, failed.problem.as_deref()),
        (1, Some("model-missing")),
        "insisting does not bring a model"
    );
}

#[test]
fn only_so_many_run_at_once_and_removing_a_file_stops_its_task() {
    let (home, files) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (counter, library) = counting(&home, 2);
    let one = media(&library, &sound(files.path(), &vec![0; 10 * 32_000]));
    let ids = library.transcribe(&[one, one, one, one, one], &options(), 0).unwrap();
    for id in ids {
        until(&library, id, TaskState::Done);
        assert_eq!(text(&library, id), all(10));
    }
    assert_eq!(counter.most_at_once.load(Ordering::SeqCst), 2);

    *counter.hold.lock().unwrap() = Some(2);
    let held = library.transcribe(&[one], &options(), 0).unwrap()[0];
    let cancelled = library.transcribe(&[one], &options(), 0).unwrap()[0];
    wait("two passages of each", 30, || {
        (text(&library, held) == all(2) && text(&library, cancelled) == all(2)).then_some(())
    });
    library.cancel_task(cancelled).unwrap();
    assert_eq!(text(&library, cancelled), all(2), "what was heard stays");
    library.remove_media(one).unwrap();
    wait("the engines to leave", 30, || (counter.at_once.load(Ordering::SeqCst) == 0).then_some(()));
    assert!(library.store().tasks().unwrap().is_empty());
}

#[test]
fn a_service_stops_at_the_limit_before_anything_is_sent() {
    let (home, files) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (counter, library) = counting(&home, 1);
    let one = media(&library, &sound(files.path(), &vec![0; 6 * 32_000]));
    let outside = Options { service: Some("openai".into()), ..options() };
    let first = library.transcribe(&[one], &outside, 0).unwrap()[0];
    until(&library, first, TaskState::Done);
    assert_eq!(library.store().task(first).unwrap().sent, 6_000);
    // Six more would make twelve.
    let second = library.transcribe(&[one], &outside, 0).unwrap()[0];
    let stopped = until(&library, second, TaskState::Failed);
    assert_eq!((stopped.problem.as_deref(), stopped.sent, stopped.tries), (Some("limit-reached"), 0, 1));
    assert_eq!(counter.runs.load(Ordering::SeqCst), 1, "the engine was not even called");
    let here = library.transcribe(&[one], &options(), 0).unwrap()[0];
    until(&library, here, TaskState::Done);
}

#[test]
fn words_are_aligned_with_the_sound_and_the_text_stays() {
    let (home, files) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (_, library) = counting(&home, 1);
    let one = media(&library, &sound(files.path(), &vec![0; 9 * 32_000]));
    let first = library.transcribe(&[one], &options(), 0).unwrap()[0];
    let layer = until(&library, first, TaskState::Done).layer.unwrap();
    let id = library.store().segments(layer).unwrap()[3].id;
    let text = "a person wrote this".to_owned();
    library.change_text(layer, &cuebrook_library::Change::Write { id, text: text.clone() }).unwrap();
    let task = library.align(layer, &[id], &options()).unwrap();
    until(&library, task, TaskState::Done);
    let now = library.store().segments(layer).unwrap();
    assert_eq!((now[3].id, &now[3].text, now[3].words.len()), (id, &text, 4));
    assert!(now[3].words.iter().all(|word| word.from >= now[3].from && word.to <= now[3].to), "{:?}", now[3].words);
    assert_eq!(library.undo_text(layer, false).unwrap().as_deref(), Some("align"));
}

fn wait_for(library: &Library, id: TaskId) -> Task {
    wait("the file", 120, || {
        let task = library.store().tasks().unwrap().into_iter().find(|task| task.id == id).unwrap();
        matches!(task.state, TaskState::Done | TaskState::Failed).then_some(task)
    })
}

/// The promise of the product: a video goes in, and finished videos come out.
#[test]
fn a_video_leaves_with_subtitles_drawn_in_tracks_and_without_its_sound() {
    let (home, out) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (_, library) = counting(&home, 1);
    let one = media(&library, &here("crates/cuebrook-media/tests/fixtures/clip.mp4"));
    let task = library.transcribe(&[one], &options(), 0).unwrap()[0];
    let text = until(&library, task, TaskState::Done).layer.unwrap();
    let view = library.video_view(one).unwrap();
    assert!(view.copies_mp4 && view.encoders.iter().any(|one| one.codec == cuebrook_media::Codec::Av1), "{view:?}");
    let stream = library.store().one_media(one).unwrap().media.probe.audio[0].stream;
    let ask = |how: &str, more: serde_json::Value| {
        let mut ask = serde_json::json!({
            "media": one, "container": "mp4", "how": how, "hardware": false, "name": format!("{{media}}_{how}_{{language}}"),
            "languages": [{ "text": text, "title": "English" }],
            "sound": [{ "stream": stream, "language": "en", "title": "Original" }],
        });
        ask.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        serde_json::from_value::<cuebrook_library::RenderAsk>(ask).unwrap()
    };
    assert_eq!(library.render(&ask("soft", serde_json::json!({}))).unwrap_err(), Problem::NoFolder);
    library.set_video_folder(out.path().to_owned());
    let none = serde_json::json!({});
    let small = serde_json::json!({ "codec": "av1", "height": 360, "quality": "low" });
    for ask in [ask("soft", none.clone()), ask("burned", small), ask("soft", serde_json::json!({ "container": "mkv" }))]
    {
        let id = library.render(&ask).unwrap()[0];
        let task = wait_for(&library, id);
        assert_eq!((task.state, task.problem), (TaskState::Done, None), "{ask:?}");
    }
    let sound = serde_json::json!({ "container": "mp3", "how": "none", "languages": [] });
    let id = library.render(&ask("none", sound)).unwrap()[0];
    assert_eq!(wait_for(&library, id).state, TaskState::Done);
    let mut made: Vec<_> =
        fs::read_dir(out.path()).unwrap().map(|one| one.unwrap().file_name().into_string().unwrap()).collect();
    made.sort();
    assert_eq!(made, ["clip_burned_en.mp4", "clip_none.mp3", "clip_soft.mkv", "clip_soft.mp4"]);
    // Again: what is there is never written over.
    let id = library.render(&ask("soft", none)).unwrap()[0];
    assert_eq!(wait_for(&library, id).state, TaskState::Done);
    assert!(out.path().join("clip_soft 2.mp4").is_file());
    let sample =
        library.render_sample(&ask("burned", serde_json::json!({ "codec": "av1", "height": 360 })), 0).unwrap();
    assert!(sample.bit_rate > 10_000 && library.sample_file().is_file(), "{sample:?}");
    // A shared project does not say where the files of a person go.
    let project = library.store().one_media(one).unwrap().media.project;
    let pack = serde_json::to_string(&library.store().pack(project).unwrap()).unwrap();
    assert!(!pack.contains(out.path().to_str().unwrap()));
}

/// A piece from the middle, in every codec that this computer writes, of a format that no window plays.
#[test]
fn a_piece_can_be_watched_before_whatever_the_format() {
    let home = tempfile::tempdir().unwrap();
    let (_, library) = counting(&home, 1);
    let one = media(&library, &here("apps/desktop/scripts/fixtures/address.avi"));
    let task = library.transcribe(&[one], &options(), 0).unwrap()[0];
    let text = until(&library, task, TaskState::Done).layer.unwrap();
    let stream = library.store().one_media(one).unwrap().media.probe.audio[0].stream;
    for codec in library.video_view(one).unwrap().encoders.iter().map(|one| one.codec) {
        let ask: cuebrook_library::RenderAsk = serde_json::from_value(serde_json::json!({
            "media": one, "container": "mp4", "how": "burned", "hardware": true, "codec": codec, "name": "x",
            "languages": [{ "text": text, "title": "English" }],
            "sound": [{ "stream": stream, "language": "en", "title": "Áudio original" }],
        }))
        .unwrap();
        library.render_sample(&ask, 990).unwrap_or_else(|problem| panic!("{codec:?}: {problem}"));
    }
}

/// Two hours, in one go, with a subtitle for each second. The file comes from outside: it is too large to be kept.
#[test]
#[ignore = "needs a long video in CUEBROOK_TEST_VIDEO"]
fn a_long_video_ends_with_its_subtitles_in_their_place() {
    let (home, out) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (_, library) = counting(&home, 1);
    let one = media(&library, Path::new(&std::env::var("CUEBROOK_TEST_VIDEO").unwrap()));
    wait("the preparation", 600, || {
        (library.store().one_media(one).unwrap().media.preparation == Preparation::Done).then_some(())
    });
    let task = library.transcribe(&[one], &options(), 0).unwrap()[0];
    let text = wait("the text", 600, || {
        let task = library.store().tasks().unwrap().into_iter().find(|one| one.id == task).unwrap();
        (task.state == TaskState::Done).then_some(task.layer.unwrap())
    });
    library.set_video_folder(out.path().to_owned());
    let ask = serde_json::from_value(serde_json::json!({
        "media": one, "container": "mp4", "how": "burned", "hardware": true, "codec": "hevc", "quality": "low", "name": "long",
        "languages": [{ "text": text, "title": "English" }], "sound": [],
    }));
    let start = Instant::now();
    let id = library.render(&ask.unwrap()).unwrap()[0];
    let task = wait("the video", 3_000, || {
        let task = library.store().tasks().unwrap().into_iter().find(|task| task.id == id).unwrap();
        matches!(task.state, TaskState::Done | TaskState::Failed).then_some(task)
    });
    assert_eq!((task.state, task.problem), (TaskState::Done, None));
    let made = out.path().join("long.mp4");
    println!("{} s of work, {} MB", start.elapsed().as_secs(), fs::metadata(&made).unwrap().len() >> 20);
    let copy = std::env::var("CUEBROOK_TEST_VIDEO").unwrap() + ".out.mp4";
    fs::rename(&made, copy).unwrap();
}

#[test]
fn a_stretch_is_heard_again_and_only_it_changes() {
    let (home, files) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (_, library) = counting(&home, 1);
    let one = media(&library, &sound(files.path(), &vec![0; 9 * 32_000]));
    let asked = Options { captions: Some(cuebrook_subtitles::Style::default()), ..options() };
    let first = library.transcribe(&[one], &asked, 0).unwrap()[0];
    let layer = until(&library, first, TaskState::Done).layer.unwrap();
    assert!(library.caption_states(one).unwrap()[0].layer.is_some(), "the subtitles came with the text");
    let said = library.store().segments(layer).unwrap();
    let ids: Vec<_> = said[3..5].iter().map(|one| one.id).collect();
    let again = library.hear_again(layer, &ids, &options()).unwrap();
    until(&library, again, TaskState::Done);
    let now = library.store().segments(layer).unwrap();
    assert_eq!((&now[..3], &now[now.len() - 4..]), (&said[..3], &said[5..]));
    // The engine of the tests counts from zero in what it hears.
    let new = &now[3..now.len() - 4];
    assert_eq!(new[0].text, "0");
    assert!(new.iter().all(|one| one.from >= 3_000 && one.to <= 5_000), "{new:?}");
    assert_eq!(library.undo_text(layer, false).unwrap().as_deref(), Some("rehear"));
    assert_eq!(library.store().segments(layer).unwrap(), said);
}

/// The engine that counts, with the real program of voices and the models that ship with the app.
struct Hearing(Counting);

impl Engines for Hearing {
    fn choose(&self, options: &Options) -> Result<Chosen, Problem> {
        self.0.choose(options)
    }

    fn voices(&self) -> Result<cuebrook_voice::Voices, Problem> {
        let shipped = |name: &str| here("apps/desktop/src-tauri/binaries").join(name);
        Ok(cuebrook_voice::Voices {
            program: program("cuebrook-voice"),
            segments: shipped("voice-segments.onnx"),
            clean: shipped("voice-clean.onnx"),
            sounds: shipped("voice-sounds.onnx"),
            labels: shipped("voice-sounds.csv"),
        })
    }
}

/// Eleven seconds of speech, four of a quiet room, and the speech again.
fn talk_with_a_pause(dir: &Path) -> PathBuf {
    let speech = fs::read(here("crates/cuebrook-engine/tests/fixtures/address.raw")).unwrap();
    let room: Vec<u8> =
        (0..64_000_i32).flat_map(|at| i16::try_from(at * 7_919 % 31 - 15).unwrap().to_le_bytes()).collect();
    sound(dir, &[&speech[..], &room, &speech].concat())
}

fn hearing(home: &Path) -> Library {
    open(home, Arc::new(Hearing(Counting(Arc::new(Counter::default())))), 1)
}

#[test]
fn a_text_made_from_a_treated_sound_is_in_the_time_of_the_original() {
    let (home, files) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let library = hearing(home.path());
    let one = media(&library, &talk_with_a_pause(files.path()));
    let how = |text| serde_json::from_str(text).unwrap();
    assert!(matches!(library.treat_sound(one), Err(Problem::NothingToMake)));
    library
        .choose_sound(
            one,
            how(r#"{"treatment":{"silence":{"over":2500,"rest":300},"loudness":-16,"speed":1.25},"beforeText":true}"#),
        )
        .unwrap();
    // The copy is made on the way, because the text asked for it.
    let task = library.transcribe(&[one], &options(), 0).unwrap()[0];
    let layer = until(&library, task, TaskState::Done).layer.unwrap();
    let view = library.sound_view(one, false).unwrap();
    let treated = view.treated.unwrap();
    assert!((treated.level.loudness.unwrap() + 16.0).abs() < 0.6, "{:?}", treated.level);
    assert_eq!((treated.map.pieces.len(), treated.map.speed), (2, 1250), "{:?}", treated.map);
    let (out, back) = (treated.map.pieces[0].to, treated.map.pieces[1].from);
    assert!((10_500..11_800).contains(&out) && (14_300..15_400).contains(&back), "{:?}", treated.map);
    let said = library.store().passages(layer).unwrap();
    assert_eq!(said.len() as u64, view.treated_length.unwrap() / 1_000, "one for each second of what was heard");
    assert!(said.windows(2).all(|pair| pair[0].to <= pair[1].from && pair[0].from < pair[0].to), "{said:?}");
    // Each second of the treated sound is a second and a quarter of the original, and the last ones are after the pause.
    assert_eq!((said[2].from, said[2].to), (2_500, 3_750));
    let last = said.last().unwrap();
    assert!(last.from > 22_000 && last.to <= 26_100 && last.words[0].to == last.to, "{last:?}");

    // Without the choice, everything is as before.
    library.choose_sound(one, how(r#"{"treatment":{"gain":3}}"#)).unwrap();
    let task = library.transcribe(&[one], &options(), 0).unwrap()[0];
    let layer = until(&library, task, TaskState::Done).layer.unwrap();
    assert_eq!(library.store().passages(layer).unwrap()[2].from, 2_000);
}

#[test]
fn a_sound_is_listened_to_treated_and_taken_in_pieces() {
    let (home, files) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let library = hearing(home.path());
    let source = talk_with_a_pause(files.path());
    let original = fs::read(&source).unwrap();
    let one = media(&library, &source);
    until(&library, library.listen_to(one).unwrap(), TaskState::Done);
    let heard = library.sound_view(one, false).unwrap().heard.unwrap();
    let pause = heard.silences.iter().max_by_key(|(from, to)| to - from).unwrap();
    assert!((3_000..5_500).contains(&(pause.1 - pause.0)), "{:?}", heard.silences);
    let spoken: u64 = heard.speech.iter().map(|(from, to)| to - from).sum();
    assert!((12_000..23_000).contains(&spoken), "{:?}", heard.speech);
    assert!(heard.level.loudness.unwrap() < -5.0 && heard.level.peak <= 0.0);

    let treat = r#"{"treatment":{"noise":60,"channels":"stereo","equalizer":[0,0,0,2,2,0,0],"cuts":[[0,1000]]}}"#;
    library.choose_sound(one, serde_json::from_str(treat).unwrap()).unwrap();
    until(&library, library.treat_sound(one).unwrap(), TaskState::Done);
    let view = library.sound_view(one, false).unwrap();
    assert!(view.treated_length.unwrap().abs_diff(25_000) < 60, "{:?}", view.treated_length);
    assert_eq!(library.treated_waveform(one, Millis(0), Millis(25_000), 40).unwrap().len(), 40);

    let out = files.path().join("trecho, São João.mp3");
    let piece =
        |file: &Path| library.save_sound(one, &view.choice.treatment, (500, 4_000), file.to_owned(), SoundFile::Mp3);
    until(&library, piece(&out).unwrap(), TaskState::Done);
    until(&library, piece(&out).unwrap(), TaskState::Done);
    assert!(
        out.is_file() && files.path().join("trecho, São João 2.mp3").is_file(),
        "a name is never taken from another"
    );
    library.start_import(vec![out], false).unwrap();
    wait("the import", 60, || (!library.import_view().busy).then_some(()));
    // From half a second to four, without the first second that was cut.
    let length = serde_json::to_value(&library.import_view().files[0]).unwrap();
    let length = length["found"]["probe"]["duration"].as_u64().unwrap_or_else(|| panic!("{length}"));
    assert!(length.abs_diff(3_000) < 80, "{length:?}");

    assert!(matches!(
        library.save_sound(one, &view.choice.treatment, (5, 5), source.clone(), SoundFile::Wav),
        Err(Problem::NothingToMake)
    ));
    library.drop_treated(one).unwrap();
    assert!(library.sound_view(one, false).unwrap().treated.is_none());
    assert_eq!(fs::read(&source).unwrap(), original, "the original is only read");
    assert_eq!(fs::read_dir(home.path().join("temporary")).unwrap().count(), 0, "nothing is left on the way");
}

/// The model that says a text, from a folder with its files as they are published.
struct Speaking(Hearing, PathBuf);

impl Engines for Speaking {
    fn choose(&self, options: &Options) -> Result<Chosen, Problem> {
        self.0.choose(options)
    }

    fn voices(&self) -> Result<cuebrook_voice::Voices, Problem> {
        self.0.voices()
    }

    fn speaking(&self) -> Result<Vec<PathBuf>, Problem> {
        let models =
            ["duration_predictor", "text_encoder", "vector_estimator", "vocoder"].map(|name| format!("{name}.onnx"));
        let names =
            models.into_iter().chain(["tts.json", "unicode_indexer.json", "F1.json", "M1.json"].map(String::from));
        Ok(names.map(|name| self.1.join(name)).collect())
    }
}

#[test]
#[ignore = "needs the model of CUEBROOK_TEST_SPEAKING"]
fn a_translation_is_said_in_the_time_of_the_original_and_says_that_a_machine_made_it() {
    let (home, files) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let model = PathBuf::from(std::env::var_os("CUEBROOK_TEST_SPEAKING").unwrap());
    let library = open(home.path(), Arc::new(Speaking(Hearing(Counting(Arc::new(Counter::default()))), model)), 1);
    let one = media(&library, &talk_with_a_pause(files.path()));
    let layer = |store: &mut cuebrook_storage::Store, now| {
        let new = cuebrook_storage::NewLayer {
            media: one,
            kind: cuebrook_core::LayerKind::Translation,
            language: "pt-BR".into(),
            source: None,
            name: String::new(),
            engine: String::new(),
        };
        let layer = store.add_layer(&new, now)?;
        let line = |from, to, text| cuebrook_core::Segment::new(from, to, text, cuebrook_core::Origin::Machine);
        let lines = [
            line(500, 4_000, "Meus compatriotas americanos."),
            line(
                5_000,
                6_000,
                "Não perguntem o que o país pode fazer por vocês, e sim o que vocês podem fazer por ele.",
            ),
            line(7_000, 10_000, "Em 1987, 21 pessoas ouviram isto."),
        ];
        store.add_segments(layer, &lines)?;
        Ok((layer, lines.map(|line| line.id)))
    };
    let (layer, ids) = library.change(layer).unwrap();
    let languages = ["pt".to_owned()];
    let view = || library.dub_view(one, layer, true, false, &languages).unwrap();
    assert!(view().speaks && !view().mixed && view().lines.iter().all(|line| line.state == DubState::Waiting));
    until(&library, library.make_dub(layer, &[]).unwrap(), TaskState::Done);
    let first = view();
    let states: Vec<_> = first.lines.iter().map(|line| line.state).collect();
    println!(
        "{:?}",
        first.lines.iter().map(|line| (line.natural, line.length, line.room, line.speed)).collect::<Vec<_>>()
    );
    assert_eq!((states[0], states[1], first.mixed), (DubState::Fits, DubState::Long, true));
    assert!(!first.lines[2].doubtful);

    // A shorter text only for the dubbing. Nothing else is said again.
    let mut choice = first.choice.clone();
    choice.texts.insert(ids[1], "E vocês?".into());
    library.choose_dub(layer, choice).unwrap();
    assert!(!view().mixed && view().lines[1].state == DubState::Waiting && view().lines[0].state == DubState::Fits);
    until(&library, library.make_dub(layer, &[]).unwrap(), TaskState::Done);
    assert!(view().mixed && view().lines[1].state == DubState::Fits, "{:?}", view().lines[1]);
    assert_eq!(view().lines[0].length, first.lines[0].length);

    let out = files.path().join("dublado.mp3");
    until(&library, library.save_dub(layer, out.clone(), SoundFile::Mp3).unwrap(), TaskState::Done);
    let bytes = fs::read(&out).unwrap();
    assert!(bytes.windows(23).any(|part| part == b"trainedAlgorithmicMedia"), "the file says what it is");
    library.set_video_folder(files.path().to_owned());
    let ask = serde_json::json!({
        "media": one, "container": "wav", "how": "none", "hardware": false, "quality": "low", "name": "som", "languages": [],
        "sound": [{ "dub": layer, "language": "pt", "title": "Dublagem" }],
    });
    let id = library.render(&serde_json::from_value(ask).unwrap()).unwrap()[0];
    until(&library, id, TaskState::Done);
    let bytes = fs::read(files.path().join("som.wav")).unwrap();
    assert!(bytes.windows(23).any(|part| part == b"trainedAlgorithmicMedia"));
}

/// The choice of the user, that changes while tasks wait.
struct Allowed(Counting, AtomicUsize);

impl Engines for Allowed {
    fn choose(&self, options: &Options) -> Result<Chosen, Problem> {
        self.0.choose(options)
    }

    fn tasks(&self, most: usize) -> usize {
        self.1.load(Ordering::SeqCst).min(most)
    }
}

#[test]
fn no_more_tasks_run_at_once_than_the_user_allows() {
    let (home, files) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let counter = Arc::new(Counter::default());
    let allowed = Arc::new(Allowed(Counting(Arc::clone(&counter)), AtomicUsize::new(1)));
    let library = open(home.path(), Arc::clone(&allowed) as Arc<dyn Engines>, 4);
    let one = media(&library, &sound(files.path(), &vec![0; 4 * 32_000]));
    let run = |count: usize, together: usize| {
        // Each one waits in the middle, until as many as can run are there, however busy the computer is.
        *counter.hold.lock().unwrap() = Some(2);
        let ids = library.transcribe(&vec![one; count], &options(), 0).unwrap();
        wait("the ones that run", 60, || (counter.at_once.load(Ordering::SeqCst) == together).then_some(()));
        std::thread::sleep(Duration::from_millis(200));
        *counter.hold.lock().unwrap() = None;
        for id in ids {
            until(&library, id, TaskState::Done);
        }
        counter.most_at_once.swap(0, Ordering::SeqCst)
    };
    assert_eq!(run(4, 1), 1);
    allowed.1.store(3, Ordering::SeqCst);
    assert_eq!(run(9, 3), 3);
}

/// It uses the keychain of the computer, with a name of its own.
#[test]
#[ignore = "uses the keychain of the system"]
fn a_key_is_nowhere_but_in_the_keychain() {
    use std::io::{Read as _, Write as _};
    const SECRET: &str = "sk-this-must-never-be-written";
    // A service that repeats the key in its complaint, as some of them do.
    let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}/v1", server.local_addr().unwrap());
    let (heard, seen) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for mut stream in server.incoming().flatten() {
            let mut head = [0; 2048];
            let size = stream.read(&mut head).unwrap();
            let _ = heard.send(String::from_utf8_lossy(&head[..size]).contains(SECRET));
            let text = format!("{{\"error\":\"wrong key {SECRET}\"}}");
            let _ =
                write!(stream, "HTTP/1.1 401 X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}", text.len());
            let _ = std::io::copy(&mut stream, &mut std::io::sink());
        }
    });
    let (home, files) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let journal = Arc::new(Journal::open(home.path(), "test"));
    let models = Arc::new(Models::new(&home.path().join("models"), Arc::clone(&journal), |_| {}));
    let vault = Vault::named(&format!("Cuebrook test {}", std::process::id()));
    let providers = Arc::new(Providers::new(home.path(), models.network(), vault));
    providers.set("compatible", "", "", &address, 0).unwrap();
    providers.save_key("compatible", SECRET).unwrap();
    let none = PathBuf::new;
    let acceleration = Arc::new(Acceleration::new(home.path(), None, none(), none(), Arc::clone(&journal)));
    let plugins = Arc::new(Plugins::open(&home.path().join("plugins"), Version(1, 0, 0)));
    let extensions = Arc::new(Extensions::new(plugins, none(), models.network(), Vault::named("Cuebrook test")));
    let local = Arc::new(Local { models, program: none(), voice: none(), acceleration });
    let mut library = Library::open(home.path(), Some(tools()), journal, |_| {}).unwrap();
    library.start_queue(Arc::new(Motors { local, providers: Arc::clone(&providers), extensions }), 1).unwrap();
    // Something to hear, or nothing would be sent.
    let noise: Vec<u8> = (0..48_000_i32).flat_map(|n| ((n * 7919 % 12_000 - 6_000) as i16).to_le_bytes()).collect();
    let one = media(&library, &sound(files.path(), &noise));
    let outside = Options { service: Some("compatible".into()), ..options() };
    let id = library.transcribe(&[one], &outside, 0).unwrap()[0];
    let failed = wait("the refusal", 30, || {
        Some(library.store().task(id).unwrap()).filter(|task| task.state == TaskState::Failed)
    });
    assert_eq!(failed.problem.as_deref(), Some("key-refused"));
    assert!(seen.try_iter().any(|with_key| with_key), "the service got the key");
    assert_eq!(providers.test("compatible").err(), Some(Problem::KeyRefused));
    let told = format!(
        "{} {:?} {:?}",
        library.report().unwrap(),
        library.task_views().unwrap(),
        library.provider_views(&providers).unwrap()
    );
    assert!(!told.contains(SECRET));
    drop(library);
    let mut folders = vec![home.path().to_owned()];
    let mut read = 0;
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(folder).unwrap().flatten() {
            if entry.path().is_dir() {
                folders.push(entry.path());
                continue;
            }
            let bytes = fs::read(entry.path()).unwrap();
            read += 1;
            assert!(!bytes.windows(SECRET.len()).any(|part| part == SECRET.as_bytes()), "{:?}", entry.path());
        }
    }
    assert!(read > 5, "it looked in {read} files");
    providers.remove_key("compatible").unwrap();
}

struct Whisper;
impl Engines for Whisper {
    fn choose(&self, _: &Options) -> Result<Chosen, Problem> {
        Ok(Chosen {
            engine: Box::new(Worker { program: program("cuebrook-worker"), gpu: false }),
            model: std::env::var_os("CUEBROOK_TEST_MODEL").expect("CUEBROOK_TEST_MODEL has the path of a model").into(),
            voice: Some(here("apps/desktop/src-tauri/binaries/voice.bin")),
        })
    }
}

/// Not a test by itself: the app that is killed. It works until someone ends it.
#[test]
#[ignore = "it is started by the test below"]
fn the_one_that_is_killed() {
    let Some(home) = std::env::var_os("CUEBROOK_TEST_HOME") else { return };
    let _library = open(Path::new(&home), Arc::new(Whisper), 1);
    std::thread::sleep(Duration::from_secs(300));
}

#[test]
#[ignore = "needs a model"]
fn killed_in_the_middle_it_goes_on_and_loses_less_than_thirty_seconds() {
    const TIMES: usize = 20;
    let (home, files) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    // The same eleven seconds of speech, twenty times: almost four minutes.
    let speech = fs::read(here("crates/cuebrook-engine/tests/fixtures/address.raw")).unwrap();
    let file = sound(files.path(), &speech.repeat(TIMES));
    let id = {
        let library =
            Library::open(home.path(), Some(tools()), Arc::new(Journal::open(home.path(), "test")), |_| {}).unwrap();
        let one = media(&library, &file);
        wait("the sound", 60, || {
            (library.store().one_media(one).unwrap().media.preparation == Preparation::Done).then_some(())
        });
        library.transcribe(&[one], &options(), 0).unwrap()[0]
    };
    let mut app = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "the_one_that_is_killed", "--ignored"])
        .env("CUEBROOK_TEST_HOME", home.path())
        .spawn()
        .unwrap();
    // Looked at from outside, as the app has the library.
    let saved = || {
        let connection = rusqlite::Connection::open(home.path().join("library.db")).ok()?;
        connection.query_row("SELECT coalesce(max(finish), 0) FROM passages", [], |row| row.get::<_, i64>(0)).ok()
    };
    let before = wait("the first minute of text", 280, || saved().filter(|at| *at >= 60_000));
    app.kill().unwrap();
    app.wait().unwrap();
    assert!(before < 200_000, "it was killed in the middle, at {before}");

    let start = Instant::now();
    let library = open(home.path(), Arc::new(Whisper), 1);
    assert!(library.store().task(id).unwrap().saved >= u64::try_from(before).unwrap(), "nothing saved was lost");
    wait("the end", 280, || (library.store().task(id).unwrap().state == TaskState::Done).then_some(()));
    let store = library.store();
    let passages = store.passages(store.task(id).unwrap().layer.unwrap()).unwrap();
    for pair in passages.windows(2) {
        assert!(pair[1].from + 50 >= pair[0].to, "nothing is said twice: {pair:?}");
        assert!(pair[1].from < pair[0].to + 5_000, "nothing is missing: {pair:?}");
    }
    let said =
        "And so my fellow Americans ask not what your country can do for you ask what you can do for your country. "
            .repeat(TIMES);
    let written: String = passages.iter().map(|passage| passage.text.as_str()).collect();
    let errors = word_errors(&said, &written);
    println!("killed at {before} ms, went on for {:?}, word error rate {errors:.3}", start.elapsed());
    assert!(errors < 0.15, "{errors}: {written}");
}
