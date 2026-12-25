//! The real program with the smallest real model. They run with `--ignored`, because the model is a download of 78 MB:
//! `CUEBROOK_TEST_MODEL=<ggml-tiny.bin> cargo test -p cuebrook-engine -- --ignored`

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use cuebrook_engine::{Engine, EngineError, Heard, Passage, Request, Worker, proves};

/// Eleven seconds of the inaugural address of John F. Kennedy, of 1961, in the public domain.
const SAID: &str =
    "And so, my fellow Americans, ask not what your country can do for you, ask what you can do for your country.";

fn here(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(path)
}

fn worker() -> Worker {
    let dir = here("../../apps/desktop/src-tauri/binaries");
    let program = std::fs::read_dir(&dir).into_iter().flatten().flatten().map(|entry| entry.path()).find(|path| {
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        name.starts_with(&format!("cuebrook-worker-{}-", std::env::consts::ARCH))
    });
    Worker { program: program.expect("run tools/build-worker.sh before the tests"), gpu: false }
}

fn request() -> Request {
    let model = std::env::var_os("CUEBROOK_TEST_MODEL").expect("CUEBROOK_TEST_MODEL has the path of ggml-tiny.bin");
    Request {
        model: model.into(),
        audio: here("tests/fixtures/address.raw"),
        language: None,
        prompt: String::new(),
        threads: 4,
        beam: 5,
        offset: 0,
    }
}

fn run(request: &Request) -> (Result<Option<String>, EngineError>, Vec<Passage>) {
    let mut passages = Vec::new();
    let answer = worker().transcribe(request, &AtomicBool::new(false), &mut |heard| {
        if let Heard::Passage(passage) = heard {
            passages.push(passage);
        }
    });
    (answer, passages)
}

#[test]
#[ignore = "needs a model"]
fn speech_becomes_text_with_times_and_confidence() {
    let (language, passages) = run(&request());
    assert_eq!(language, Ok(Some("en".into())));
    let text: String = passages.iter().map(|passage| passage.text.as_str()).collect();
    assert!(proves(SAID, &text), "{text}");
    let words: Vec<_> = passages.iter().flat_map(|passage| &passage.words).collect();
    assert_eq!(words.iter().map(|word| word.text.as_str()).collect::<String>(), text, "the words are the text");
    assert!(
        words.iter().all(|word| word.from <= word.to && word.to <= 11_500 && (0.0..=1.0).contains(&word.confidence))
    );
    assert!(words.is_sorted_by_key(|word| word.from));
}

#[test]
#[ignore = "needs a model"]
fn it_goes_on_from_the_middle_with_the_times_of_the_file() {
    let (answer, passages) = run(&Request { offset: 7_500, language: Some("en".into()), ..request() });
    assert!(answer.is_ok());
    assert!(!passages.is_empty() && passages.iter().all(|passage| passage.from >= 7_500 && passage.to <= 11_500));
}

#[test]
#[ignore = "needs a model"]
fn it_stops_when_asked_and_says_what_is_wrong() {
    let cancel = AtomicBool::new(false);
    let start = Instant::now();
    let stopped = worker().transcribe(&request(), &cancel, &mut |_| cancel.store(true, Ordering::Relaxed));
    assert_eq!(stopped, Err(EngineError::Cancelled));
    assert!(start.elapsed() < Duration::from_secs(10));
    assert_eq!(run(&Request { audio: "nowhere".into(), ..request() }).0, Err(EngineError::Audio));
    assert_eq!(run(&Request { model: here("Cargo.toml"), ..request() }).0, Err(EngineError::Model));
    assert_eq!(run(&Request { language: Some("xx".into()), ..request() }).0, Err(EngineError::Language));
    let gone = Worker { program: "nowhere".into(), gpu: false };
    assert_eq!(gone.transcribe(&request(), &AtomicBool::new(false), &mut |_| {}), Err(EngineError::ProgramMissing));
}
