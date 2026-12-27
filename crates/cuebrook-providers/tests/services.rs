//! Each service against a server that answers as its documentation says. No key and no sound leaves this computer.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use cuebrook_engine::{Engine, EngineError, Heard, Passage, Request};
use cuebrook_language::{Job, Tone, Translator};
use cuebrook_network::Network;
use cuebrook_providers::{Key, Provider, Service};
use tempfile::TempDir;

const SECRET: &str = "sk-very-secret-key";

#[derive(Debug, Clone)]
struct Asked {
    line: String,
    key: String,
    body: String,
    size: usize,
}

struct Server {
    address: String,
    asked: Arc<Mutex<Vec<Asked>>>,
}

fn serve(answer: impl Fn(&Asked, usize) -> (u16, String) + Send + 'static) -> Server {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let asked = Arc::new(Mutex::new(Vec::new()));
    let log = Arc::clone(&asked);
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let mut reader = BufReader::new(&stream);
            let (mut line, mut key, mut size) = (String::new(), String::new(), 0);
            reader.read_line(&mut line).unwrap();
            loop {
                let mut head = String::new();
                reader.read_line(&mut head).unwrap();
                if head.trim().is_empty() {
                    break;
                }
                let (name, value) = head.split_once(':').unwrap();
                match name.to_lowercase().as_str() {
                    "authorization" | "x-goog-api-key" => key = value.trim().to_owned(),
                    "content-length" => size = value.trim().parse().unwrap(),
                    "transfer-encoding" => panic!("some of these services need the size before the body"),
                    _ => {}
                }
            }
            let mut body = vec![0; size];
            reader.read_exact(&mut body).unwrap();
            let one =
                Asked { line: line.trim().to_owned(), key, body: String::from_utf8_lossy(&body).into_owned(), size };
            let turn = {
                let mut log = log.lock().unwrap();
                log.push(one.clone());
                log.len()
            };
            let (status, text) = answer(&one, turn);
            let mut stream = &stream;
            let _ = write!(
                stream,
                "HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}",
                text.len()
            );
        }
    });
    Server { address, asked }
}

/// Seconds of noise and of silence.
fn sound(parts: &[(u32, bool)]) -> (TempDir, Request) {
    let dir = tempfile::tempdir().unwrap();
    let audio = dir.path().join("a.raw");
    let mut bytes = Vec::new();
    for (seconds, loud) in parts {
        for n in 0..seconds * 16_000 {
            let value = if *loud { i16::try_from(n % 10_007 * 7919 % 12_000).unwrap() - 6_000 } else { 0 };
            bytes.extend_from_slice(&value.to_le_bytes());
        }
    }
    std::fs::write(&audio, bytes).unwrap();
    let request = Request {
        many: None,
        model: "".into(),
        audio,
        voice: None,
        language: Some("pt".into()),
        prompt: "Bazzite, Arch Linux".into(),
        threads: 1,
        beam: 1,
        offset: 0,
    };
    (dir, request)
}

fn provider(service: Service, server: &Server) -> Provider {
    Provider {
        service,
        key: Key::new(SECRET).unwrap(),
        model: service.model().into(),
        address: Some(server.address.clone()),
        network: Arc::default(),
        patience: Duration::from_millis(2),
    }
}

fn run(provider: &Provider, request: &Request) -> (Result<Option<String>, EngineError>, Vec<Passage>) {
    let mut passages = Vec::new();
    let answer = provider.transcribe(request, &AtomicBool::new(false), &mut |heard| {
        if let Heard::Passage(passage) = heard {
            passages.push(passage);
        }
    });
    (answer, passages)
}

fn texts(passages: &[Passage]) -> Vec<(&str, u64, u64)> {
    passages.iter().map(|one| (one.text.as_str(), one.from, one.to)).collect()
}

#[test]
fn openai_gets_short_pieces_because_it_gives_no_times() {
    let server = serve(|_, turn| (200, format!("{{\"text\":\"parte {turn}\",\"usage\":{{\"type\":\"duration\"}}}}")));
    let (_dir, request) = sound(&[(25, true), (1, false), (20, true), (30, false)]);
    let (answer, passages) = run(&provider(Service::OpenAi, &server), &request);
    assert_eq!(answer, Ok(Some("pt".into())));
    assert_eq!(passages.len(), 2, "{passages:?}");
    assert_eq!((passages[0].text.as_str(), passages[0].from), (" parte 1", 0));
    assert!((25_000..=26_000).contains(&passages[0].to) && passages[1].from == passages[0].to);
    let asked = server.asked.lock().unwrap();
    assert_eq!(asked.len(), 2, "silence is not sent");
    assert!(asked[0].line.starts_with("POST /audio/transcriptions"));
    assert_eq!(asked[0].key, format!("Bearer {SECRET}"));
    for part in [
        "name=\"model\"\r\n\r\ngpt-transcribe",
        "name=\"languages[]\"\r\n\r\npt",
        "name=\"keywords[]\"\r\n\r\nArch Linux",
    ] {
        assert!(asked[0].body.contains(part), "{part}");
    }
}

#[test]
fn deepgram_gives_words_with_their_places_in_the_file() {
    let server = serve(|_, _| {
        let words = r#"[{"word":"água","punctuated_word":"Água","start":0.5,"end":0.9,"confidence":0.98},
            {"word":"subiu","punctuated_word":"subiu.","start":1.0,"end":1.4,"confidence":0.4},
            {"word":"fim","start":3.0,"end":99.0,"confidence":0.9}]"#;
        (
            200,
            format!(
                r#"{{"results":{{"channels":[{{"detected_language":"pt-BR","alternatives":[{{"words":{words}}}]}}]}}}}"#
            ),
        )
    });
    let (_dir, request) = sound(&[(9, true)]);
    let request = Request { offset: 4_000, language: None, ..request };
    let (answer, passages) = run(&provider(Service::Deepgram, &server), &request);
    assert_eq!(answer, Ok(Some("pt".into())));
    assert_eq!(texts(&passages), [(" Água subiu.", 4_500, 5_400), (" fim", 7_000, 9_000)]);
    assert!((passages[0].words[1].confidence - 0.4).abs() < 0.001);
    let asked = server.asked.lock().unwrap();
    assert!(asked[0].line.contains("detect_language=true") && asked[0].line.contains("mip_opt_out=true"));
    assert!(asked[0].line.contains("keyterm=Arch%20Linux"));
    assert_eq!((asked[0].key.as_str(), asked[0].size), (format!("Token {SECRET}").as_str(), 44 + 5 * 32_000));
}

#[test]
fn assemblyai_is_waited_for_and_keeps_nothing() {
    let server = serve(|asked, turn| {
        match asked.line.split(' ').take(2).collect::<Vec<_>>()[..] {
        ["POST", "/upload"] => (200, r#"{"upload_url":"https://cdn.example/x"}"#.into()),
        ["POST", "/transcript"] => (200, r#"{"id":"abc","status":"queued"}"#.into()),
        ["GET", "/transcript/abc"] if turn < 5 => (200, r#"{"id":"abc","status":"processing"}"#.into()),
        ["GET", "/transcript/abc"] => (
            200,
            r#"{"status":"completed","language_code":"pt","words":[{"text":"Água.","start":250,"end":800,"confidence":0.9}]}"#.into(),
        ),
        _ => (200, "{}".into()),
    }
    });
    let (_dir, request) = sound(&[(3, true)]);
    let (answer, passages) = run(&provider(Service::AssemblyAi, &server), &request);
    assert!(answer.is_ok());
    assert_eq!(texts(&passages), [(" Água.", 250, 800)]);
    let asked = server.asked.lock().unwrap();
    assert!(asked.last().unwrap().line.starts_with("DELETE /transcript/abc"), "nothing of ours stays there");
    assert!(asked[1].body.contains(r#""speech_models":["assemblyai-stt-3-7"]"#));
    assert!(asked[1].body.contains(r#""keyterms_prompt":["Bazzite","Arch Linux"]"#));
}

#[test]
fn google_wants_to_know_the_language() {
    let server = serve(|_, _| {
        let words = r#"[{"word":"Água","endTime":"0.400s","confidence":0.9},{"word":"subiu.","startTime":"0.400s","endTime":"1s"}]"#;
        (200, format!(r#"{{"results":[{{"alternatives":[{{"words":{words}}}]}},{{"alternatives":[{{}}]}}]}}"#))
    });
    let (_dir, request) = sound(&[(3, true)]);
    let google = provider(Service::Google, &server);
    let (answer, passages) = run(&google, &request);
    assert!(answer.is_ok());
    assert_eq!(texts(&passages), [(" Água subiu.", 0, 1_000)]);
    assert!(server.asked.lock().unwrap()[0].body.contains(r#""languageCode":"pt-BR""#));
    assert!(!server.asked.lock().unwrap()[0].line.contains(SECRET), "the key is not in the address");
    assert_eq!(run(&google, &Request { language: None, ..request }).0, Err(EngineError::Language));
}

#[test]
fn a_compatible_service_gives_segments_and_words() {
    let server = serve(|_, _| {
        let text = r#"{"text":"A água. Subiu.","segments":[{"start":0,"end":1.5,"text":" A água.","no_speech_prob":0.7},
            {"start":1.5,"end":2.5,"text":" Subiu."}],"words":[{"word":"A","start":0,"end":0.2},{"word":"água","start":0.2,"end":1},
            {"word":"Subiu","start":1.6,"end":2.2}]}"#;
        (200, text.into())
    });
    let (_dir, request) = sound(&[(3, true)]);
    let (answer, passages) = run(&provider(Service::Compatible, &server), &request);
    assert!(answer.is_ok());
    assert_eq!(texts(&passages), [(" A água.", 0, 1_500), (" Subiu.", 1_500, 2_500)]);
    assert_eq!((passages[0].words.len(), passages[1].words.len()), (2, 1));
    assert!(passages[0].silence > 0.6);
}

#[test]
fn each_refusal_has_its_name_and_none_shows_the_key() {
    let (_dir, request) = sound(&[(2, true)]);
    for (status, text, expected, times) in [
        (401, "wrong key sk-very-secret-key", EngineError::Key, 1),
        (400, r#"{"error":{"details":[{"reason":"API_KEY_INVALID"}]}}"#, EngineError::Key, 1),
        (429, r#"{"error":{"code":"insufficient_quota"}}"#, EngineError::NoCredit, 1),
        (402, "", EngineError::NoCredit, 1),
        (413, "", EngineError::Refused, 1),
        (302, "", EngineError::Refused, 1),
        (429, "slow down", EngineError::Busy, 4),
        (503, "", EngineError::Busy, 4),
        (200, "<html>", EngineError::Unexpected("an answer that is not JSON"), 1),
    ] {
        let server = serve(move |_, _| (status, text.into()));
        let (answer, passages) = run(&provider(Service::Deepgram, &server), &request);
        let error = answer.unwrap_err();
        assert_eq!((&error, server.asked.lock().unwrap().len()), (&expected, times), "{status}");
        assert!(passages.is_empty() && !format!("{error:?} {error}").contains("secret"));
    }
    let server = serve(|_, turn| if turn < 3 { (503, String::new()) } else { (200, r#"{"text":"ok"}"#.into()) });
    assert_eq!(run(&provider(Service::OpenAi, &server), &request).1.len(), 1, "a service that comes back is used");
}

#[test]
fn the_test_of_a_key_sends_no_sound() {
    for service in Service::ALL {
        let good = serve(move |_, _| if service == Service::Google { (400, "{}".into()) } else { (200, "{}".into()) });
        assert_eq!(provider(service, &good).test(), Ok(()), "{service:?}");
        assert!(good.asked.lock().unwrap().iter().all(|asked| asked.size <= 2), "{service:?}");
        let bad = serve(|_, _| (401, String::new()));
        assert_eq!(provider(service, &bad).test(), Err(EngineError::Key), "{service:?}");
    }
}

#[test]
fn offline_and_cancelled_ask_nothing_more() {
    let (_dir, request) = sound(&[(2, true)]);
    let network = Arc::new(Network::default());
    network.set_offline(true);
    let away = Provider {
        service: Service::Deepgram,
        key: Key::new(SECRET).unwrap(),
        model: "nova-3".into(),
        address: None,
        network: Arc::clone(&network),
        patience: Duration::from_millis(1),
    };
    assert_eq!(run(&away, &request).0, Err(EngineError::Offline));
    assert_eq!(away.test(), Err(EngineError::Offline));
    assert!(network.connections().is_empty());

    let server = serve(|_, _| (200, r#"{"text":"um"}"#.into()));
    let (_dir, request) = sound(&[(90, true)]);
    let cancel = AtomicBool::new(false);
    let answer = provider(Service::OpenAi, &server).transcribe(&request, &cancel, &mut |heard| {
        cancel.fetch_or(matches!(heard, Heard::Passage(_)), Ordering::Relaxed);
    });
    assert_eq!(answer, Err(EngineError::Cancelled));
    assert_eq!(server.asked.lock().unwrap().len(), 1);
}

fn translate(provider: &Provider, job: &Job) -> (Result<(), EngineError>, Vec<(usize, String)>) {
    let mut lines = Vec::new();
    let answer = provider.translate(job, &AtomicBool::new(false), &mut |at, text| lines.push((at, text)));
    (answer, lines)
}

fn job(lines: &[&str]) -> Job {
    let lines: Vec<_> = lines.iter().map(|line| (*line).to_owned()).collect();
    Job { from: Some("en".into()), to: "pt-BR".into(), done: vec![None; lines.len()], lines, ..Job::default() }
}

#[test]
fn a_model_of_language_is_asked_again_for_the_line_it_left_out() {
    let server = serve(|asked, turn| {
        assert_eq!(
            (asked.line.as_str(), asked.key.as_str()),
            ("POST /chat/completions HTTP/1.1", "Bearer sk-very-secret-key")
        );
        let text = if turn == 1 { "1| um\\n3| tres" } else { "2| dois" };
        (200, format!(r#"{{"choices":[{{"message":{{"content":"{text}"}}}}]}}"#))
    });
    let provider = Provider { model: "m".into(), ..provider(Service::Compatible, &server) };
    let (answer, lines) = translate(&provider, &job(&["one", "two", "three"]));
    assert_eq!((answer, lines), (Ok(()), vec![(0, "um".into()), (2, "tres".into()), (1, "dois".into())]));
    let asked = server.asked.lock().unwrap();
    assert!(asked[1].body.contains("1| um") && asked.len() == 2, "{:?}", asked[1].body);
}

#[test]
fn a_model_that_never_answers_in_lines_is_not_asked_for_ever() {
    let server = serve(|_, _| (200, r#"{"choices":[{"message":{"content":"I cannot do that."}}]}"#.into()));
    let provider = Provider { model: "m".into(), ..provider(Service::Compatible, &server) };
    assert_eq!(translate(&provider, &job(&["one", "two"])), (Ok(()), vec![]));
    assert_eq!(server.asked.lock().unwrap().len(), 1);
}

#[test]
fn deepl_and_google_get_lists_in_the_language_of_each_country() {
    let server = serve(|asked, _| {
        let google = asked.line.contains("/language/translate/v2");
        let list = r#"[{"text":"um","translatedText":"um"},{"text":" dois ","translatedText":"dois"}]"#;
        (
            200,
            if google {
                format!(r#"{{"data":{{"translations":{list}}}}}"#)
            } else {
                format!(r#"{{"translations":{list}}}"#)
            },
        )
    });
    let job = Job { tone: Tone::Formal, ..job(&["one", "two"]) };
    for service in [Service::DeepL, Service::Google] {
        let (answer, lines) = translate(&provider(service, &server), &job);
        assert_eq!((answer, lines), (Ok(()), vec![(0, "um".into()), (1, "dois".into())]), "{service:?}");
    }
    let asked = server.asked.lock().unwrap();
    assert!(
        asked[0].body.contains(r#""target_lang":"PT-BR""#) && asked[0].body.contains("prefer_more"),
        "{}",
        asked[0].body
    );
    assert_eq!(asked[0].key, "DeepL-Auth-Key sk-very-secret-key");
    assert!(
        asked[1].body.contains(r#""target":"pt""#) && asked[1].body.contains(r#""source":"en""#),
        "{}",
        asked[1].body
    );
}

#[test]
fn a_list_of_another_size_is_refused() {
    let server = serve(|_, _| (200, r#"{"translations":[{"text":"um"}]}"#.into()));
    let (answer, lines) = translate(&provider(Service::DeepL, &server), &job(&["one", "two"]));
    assert!(matches!(answer, Err(EngineError::Unexpected(_))) && lines.is_empty());
}
