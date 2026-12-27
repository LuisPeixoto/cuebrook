use std::fmt::Write as _;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use cuebrook_engine::{Abilities, Engine, EngineError, Heard, Passage, Request, Result, Word};
use cuebrook_network::{Answer, Call, Network, NetworkError, Purpose};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::Key;
use crate::sound::{Cut, Sound};
use crate::words::{at, passages};

/// As each one was documented in December of 2026.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Service {
    OpenAi,
    Deepgram,
    AssemblyAi,
    Google,
    /// It only translates.
    DeepL,
    /// Any service that speaks as the transcription of OpenAI did with whisper-1, in an address the user gives.
    Compatible,
}

impl Service {
    pub const ALL: [Self; 6] =
        [Self::OpenAi, Self::Deepgram, Self::AssemblyAi, Self::Google, Self::DeepL, Self::Compatible];

    pub fn transcribes(self) -> bool {
        self != Self::DeepL
    }

    pub fn translates(self) -> bool {
        !matches!(self, Self::Deepgram | Self::AssemblyAi)
    }

    /// It writes what is asked, and not only translations.
    pub fn writes(self) -> bool {
        matches!(self, Self::OpenAi | Self::Compatible)
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::OpenAi => "openai",
            Self::Deepgram => "deepgram",
            Self::AssemblyAi => "assemblyai",
            Self::Google => "google",
            Self::DeepL => "deepl",
            Self::Compatible => "compatible",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::OpenAi => "OpenAI",
            Self::Deepgram => "Deepgram",
            Self::AssemblyAi => "AssemblyAI",
            Self::Google => "Google",
            Self::DeepL => "DeepL",
            Self::Compatible => "",
        }
    }

    /// The model to begin with. The user can write another one.
    pub fn model(self) -> &'static str {
        match self {
            // The ones that gave times, whisper-1 and gpt-4o, are turned off on 2027-02-26.
            Self::OpenAi => "gpt-transcribe",
            Self::Deepgram => "nova-3",
            Self::AssemblyAi => "assemblyai-stt-3-7",
            Self::Google => "latest_long",
            Self::DeepL => "",
            Self::Compatible => "whisper-1",
        }
    }

    /// The model of text to begin with. The ones that only translate choose it by themselves.
    pub fn text_model(self) -> &'static str {
        match self {
            Self::OpenAi => "gpt-6.1-terra",
            _ => "",
        }
    }

    fn address(self) -> &'static str {
        match self {
            Self::OpenAi => "https://api.openai.com/v1",
            Self::Deepgram => "https://api.deepgram.com/v1",
            Self::AssemblyAi => "https://api.assemblyai.com/v2",
            Self::Google => "https://speech.googleapis.com/v1",
            Self::DeepL => "https://api.deepl.com",
            Self::Compatible => "",
        }
    }

    pub fn abilities(self) -> Abilities {
        Abilities {
            word_times: self != Self::OpenAi,
            word_confidence: matches!(self, Self::Deepgram | Self::AssemblyAi | Self::Google),
            // This one only understands the language it is told.
            finds_language: self != Self::Google,
            resumes: true,
            external: true,
        }
    }

    /// The longest piece for one request, in milliseconds. What is lost by a fall is one of these.
    fn longest(self) -> u64 {
        match self {
            // It gives no times, so the piece is the time: short ones keep the text near the sound.
            Self::OpenAi => 28_000,
            // Its limit is about one minute.
            Self::Google => 55_000,
            _ => 10 * 60_000,
        }
    }
}

pub struct Provider {
    pub service: Service,
    pub key: Key,
    pub model: String,
    /// Only for `Compatible`; the others have their own.
    pub address: Option<String>,
    pub network: Arc<Network>,
    /// Between two questions about the same work, and after a refusal for asking too much. It doubles.
    pub patience: Duration,
}

/// What came of one piece.
struct Piece {
    passages: Vec<Passage>,
    language: Option<String>,
}

const TRIES: u32 = 4;
/// One hour for a piece of ten minutes, in a service that puts work in a queue.
const LONGEST_WAIT: Duration = Duration::from_secs(60 * 60);

impl Engine for Provider {
    fn abilities(&self) -> Abilities {
        self.service.abilities()
    }

    fn transcribe(
        &self,
        request: &Request,
        cancel: &AtomicBool,
        hear: &mut dyn FnMut(Heard),
    ) -> Result<Option<String>> {
        if self.service == Service::Google && request.language.is_none() {
            return Err(EngineError::Language);
        }
        let mut sound =
            Sound::open(&request.audio, request.offset, self.service.longest()).map_err(|_| EngineError::Audio)?;
        let (start, total) = (request.offset, sound.total());
        let mut language = request.language.clone();
        hear(Heard::Ready);
        while let Some(cut) = sound.next().map_err(|_| EngineError::Audio)? {
            if cancel.load(Ordering::Relaxed) {
                return Err(EngineError::Cancelled);
            }
            if !cut.silent {
                let piece = self.piece(&cut, language.as_deref(), &request.prompt, cancel)?;
                piece.passages.into_iter().for_each(|passage| hear(Heard::Passage(passage)));
                language = language.or(piece.language);
            }
            let percent = (cut.to - start) * 100 / (total - start).max(1);
            hear(Heard::Progress(u8::try_from(percent).unwrap_or(100)));
        }
        Ok(language)
    }
}

/// Lower case, with no region: what the library keeps.
fn short(language: &str) -> String {
    language.split(['-', '_']).next().unwrap_or(language).to_lowercase()
}

/// Google asks for the region too. The most spoken one of each language is not always right, and it is what can be known.
fn with_region(language: &str) -> String {
    let region = match language {
        "pt" => "BR",
        "en" => "US",
        "es" => "ES",
        "zh" => return "cmn-Hans-CN".into(),
        "ja" => "JP",
        "ko" => "KR",
        "uk" => "UA",
        "ar" => "EG",
        "hi" => "IN",
        "sv" => "SE",
        "da" => "DK",
        "cs" => "CZ",
        "el" => "GR",
        "he" => return "iw-IL".into(),
        "vi" => "VN",
        other => return format!("{other}-{}", other.to_uppercase()),
    };
    format!("{language}-{region}")
}

/// The names as they were typed. A service that takes a list gets a list.
fn names(prompt: &str) -> Vec<String> {
    let clean = |name: &str| name.trim().replace(['<', '>', '\r', '\n'], "");
    prompt.split([',', ';', '\n']).map(clean).filter(|name| !name.is_empty()).take(100).collect()
}

fn encoded(text: &str) -> String {
    text.bytes().fold(String::new(), |mut out, byte| {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
            out.push(char::from(byte));
        } else {
            let _ = write!(out, "%{byte:02X}");
        }
        out
    })
}

impl Provider {
    pub(crate) fn url(&self, path: &str) -> String {
        let base = match self.service {
            Service::Compatible => self.address.as_deref().unwrap_or_default().trim().trim_end_matches('/'),
            // The tests have their own server.
            other => match self.address.as_deref() {
                Some(address) => address,
                // The keys of the free plan say so, and have a server of their own.
                None if other == Service::DeepL && self.key.reveal().ends_with(":fx") => "https://api-free.deepl.com",
                None => other.address(),
            },
        };
        format!("{base}{path}")
    }

    fn authorization(&self) -> (&'static str, String) {
        let key = self.key.reveal();
        match self.service {
            Service::OpenAi | Service::Compatible => ("authorization", format!("Bearer {key}")),
            Service::Deepgram => ("authorization", format!("Token {key}")),
            Service::AssemblyAi => ("authorization", key.to_owned()),
            Service::Google => ("x-goog-api-key", key.to_owned()),
            Service::DeepL => ("authorization", format!("DeepL-Auth-Key {key}")),
        }
    }

    fn call(&self, method: &str, path: &str, kind: &str, body: &[u8], purpose: Purpose) -> Result<Answer> {
        self.call_at(method, &self.url(path), kind, body, purpose)
    }

    fn call_at(&self, method: &str, url: &str, kind: &str, body: &[u8], purpose: Purpose) -> Result<Answer> {
        let (name, value) = self.authorization();
        let headers = [(name, value.as_str()), ("content-type", kind)];
        let call = Call { method, url, headers: &headers, body, purpose };
        self.network.call(&call).map_err(|error| match error {
            NetworkError::Offline => EngineError::Offline,
            NetworkError::NoAnswer => EngineError::NoAnswer,
            NetworkError::Refused(_) => EngineError::Refused,
        })
    }

    /// Asks, and insists when the service is busy or does not answer.
    fn ask(&self, method: &str, path: &str, kind: &str, body: &[u8], cancel: &AtomicBool) -> Result<Value> {
        self.insist(method, &self.url(path), kind, body, Purpose::Audio, cancel)
    }

    pub(crate) fn insist(
        &self,
        method: &str,
        url: &str,
        kind: &str,
        body: &[u8],
        purpose: Purpose,
        cancel: &AtomicBool,
    ) -> Result<Value> {
        let mut turn = 0;
        loop {
            let answer = self.call_at(method, url, kind, body, purpose).and_then(|answer| judge(&answer));
            turn += 1;
            match answer {
                Err(EngineError::Busy | EngineError::NoAnswer) if turn < TRIES => {
                    wait(self.patience * 2_u32.pow(turn), cancel)?;
                }
                other => return other,
            }
        }
    }

    /// Whether the service knows the key. No sound and no text is sent.
    pub fn test(&self) -> Result<()> {
        let answer = match self.service {
            Service::OpenAi | Service::Compatible => {
                self.call("GET", "/models", "application/json", b"", Purpose::KeyTest)
            }
            Service::Deepgram => self.call("GET", "/projects", "application/json", b"", Purpose::KeyTest),
            Service::DeepL => self.call("GET", "/v2/usage", "application/json", b"", Purpose::KeyTest),
            Service::AssemblyAi => self.call("GET", "/transcript?limit=1", "application/json", b"", Purpose::KeyTest),
            // It has no question without sound, so it is asked with nothing: with a good key, the complaint is another.
            Service::Google => {
                let answer = self.call("POST", "/speech:recognize", "application/json", b"{}", Purpose::KeyTest)?;
                return match judge(&answer) {
                    Err(EngineError::Refused) | Ok(_) => Ok(()),
                    Err(error) => Err(error),
                };
            }
        }?;
        judge(&answer).map(|_| ())
    }

    fn piece(&self, cut: &Cut, language: Option<&str>, prompt: &str, cancel: &AtomicBool) -> Result<Piece> {
        match self.service {
            Service::OpenAi => self.openai(cut, language, prompt, cancel),
            Service::Compatible => self.compatible(cut, language, prompt, cancel),
            Service::Deepgram => self.deepgram(cut, language, prompt, cancel),
            Service::AssemblyAi => self.assemblyai(cut, language, prompt, cancel),
            Service::Google => self.google(cut, language, prompt, cancel),
            Service::DeepL => Err(EngineError::Refused),
        }
    }

    fn openai(&self, cut: &Cut, language: Option<&str>, prompt: &str, cancel: &AtomicBool) -> Result<Piece> {
        let mut form = Form::new(&cut.wav);
        form.add("model", &self.model);
        form.add("response_format", "json");
        if let Some(language) = language {
            form.add("languages[]", language);
        }
        names(prompt).iter().for_each(|name| form.add("keywords[]", name));
        let answer = self.ask("POST", "/audio/transcriptions", &form.kind(), &form.finish(), cancel)?;
        let text = answer["text"].as_str().ok_or(EngineError::Unexpected("an answer without text"))?.trim();
        // No times come, so the ones of the piece are the ones of the text.
        let passage = Passage {
            from: cut.from,
            to: cut.to,
            text: format!(" {text}"),
            silence: 0.0,
            words: Vec::new(),
            language: None,
        };
        Ok(Piece { passages: if text.is_empty() { Vec::new() } else { vec![passage] }, language: None })
    }

    fn compatible(&self, cut: &Cut, language: Option<&str>, prompt: &str, cancel: &AtomicBool) -> Result<Piece> {
        let mut form = Form::new(&cut.wav);
        form.add("model", &self.model);
        form.add("response_format", "verbose_json");
        form.add("timestamp_granularities[]", "segment");
        form.add("timestamp_granularities[]", "word");
        if let Some(language) = language {
            form.add("language", language);
        }
        if !prompt.is_empty() {
            form.add("prompt", &cuebrook_engine::context(prompt, language));
        }
        let answer = self.ask("POST", "/audio/transcriptions", &form.kind(), &form.finish(), cancel)?;
        let time = |value: &Value| at(value.as_f64().unwrap_or_default(), cut.from, cut.to);
        let mut segments: Vec<Passage> = list(&answer["segments"])
            .iter()
            .filter_map(|one| {
                let silence = one["no_speech_prob"].as_f64().unwrap_or_default();
                #[allow(clippy::cast_possible_truncation, reason = "from 0 to 1")]
                let silence = silence.clamp(0.0, 1.0) as f32;
                let text = format!(" {}", one["text"].as_str()?.trim());
                Some(Passage {
                    from: time(&one["start"]),
                    to: time(&one["end"]),
                    text,
                    silence,
                    words: Vec::new(),
                    language: None,
                })
            })
            .collect();
        if segments.is_empty() {
            let text = answer["text"].as_str().ok_or(EngineError::Unexpected("an answer without text"))?.trim();
            if !text.is_empty() {
                let words = Vec::new();
                segments.push(Passage {
                    from: cut.from,
                    to: cut.to,
                    text: format!(" {text}"),
                    silence: 0.0,
                    words,
                    language: None,
                });
            }
        }
        // The words come apart, and without confidence. Each one goes to the segment where it starts.
        for one in list(&answer["words"]) {
            let (Some(text), from) = (one["word"].as_str(), time(&one["start"])) else { continue };
            let word = Word { text: format!(" {}", text.trim()), from, to: time(&one["end"]), confidence: 1.0 };
            if let Some(home) = segments.iter_mut().rev().find(|segment| segment.from <= from) {
                home.words.push(word);
            }
        }
        Ok(Piece { passages: segments, language: None })
    }

    fn deepgram(&self, cut: &Cut, language: Option<&str>, prompt: &str, cancel: &AtomicBool) -> Result<Piece> {
        // It is asked not to learn from what it hears.
        let mut path = format!("/listen?model={}&smart_format=true&mip_opt_out=true", encoded(&self.model));
        match language {
            Some(language) => _ = write!(path, "&language={}", encoded(language)),
            None => path.push_str("&detect_language=true"),
        }
        for name in names(prompt) {
            let _ = write!(path, "&keyterm={}", encoded(&name));
        }
        let answer = self.ask("POST", &path, "audio/wav", &cut.wav, cancel)?;
        let channel = &answer["results"]["channels"][0];
        let words = list(&channel["alternatives"][0]["words"]).iter().filter_map(|one| {
            let text = one["punctuated_word"].as_str().or(one["word"].as_str())?;
            Some(word(text, one["start"].as_f64()?, one["end"].as_f64()?, &one["confidence"], cut))
        });
        let language = channel["detected_language"].as_str().map(short);
        Ok(Piece { passages: passages(words.collect()), language })
    }

    fn assemblyai(&self, cut: &Cut, language: Option<&str>, prompt: &str, cancel: &AtomicBool) -> Result<Piece> {
        let sent = self.ask("POST", "/upload", "application/octet-stream", &cut.wav, cancel)?;
        let sound = sent["upload_url"].as_str().ok_or(EngineError::Unexpected("an upload without address"))?;
        let mut body = json!({ "audio_url": sound, "speech_models": [self.model] });
        match language {
            Some(language) => body["language_code"] = json!(language),
            None => body["language_detection"] = json!(true),
        }
        let terms = names(prompt);
        if !terms.is_empty() {
            body["keyterms_prompt"] = json!(terms);
        }
        let kind = "application/json";
        let work = self.ask("POST", "/transcript", kind, body.to_string().as_bytes(), cancel)?;
        let id = work["id"].as_str().ok_or(EngineError::Unexpected("a work without a number"))?;
        let path = format!("/transcript/{}", encoded(id));
        let start = Instant::now();
        let done = loop {
            let state = self.ask("GET", &path, kind, b"", cancel);
            match state.as_ref().map(|state| state["status"].as_str().unwrap_or_default().to_owned()).as_deref() {
                Ok("queued" | "processing") if start.elapsed() < LONGEST_WAIT => {}
                Ok("queued" | "processing") => break Err(EngineError::TimedOut),
                Ok("completed") => break state,
                Ok(_) => break Err(EngineError::Refused),
                Err(_) => break state,
            }
            if let Err(stopped) = wait(self.patience * 3, cancel) {
                break Err(stopped);
            }
        };
        // It keeps texts until someone removes them. Whatever happened, nothing of ours stays there.
        let _ = self.call("DELETE", &path, kind, b"", Purpose::Audio);
        let done = done?;
        #[allow(clippy::cast_precision_loss, reason = "a piece has ten minutes")]
        let words = list(&done["words"]).iter().filter_map(|one| {
            let seconds = |name: &str| Some(one[name].as_u64()? as f64 / 1000.0);
            Some(word(one["text"].as_str()?, seconds("start")?, seconds("end")?, &one["confidence"], cut))
        });
        let passages = passages(words.collect());
        Ok(Piece { passages, language: done["language_code"].as_str().map(short) })
    }

    fn google(&self, cut: &Cut, language: Option<&str>, prompt: &str, cancel: &AtomicBool) -> Result<Piece> {
        let mut config = json!({
            "encoding": "LINEAR16",
            "sampleRateHertz": 16_000,
            "languageCode": with_region(language.ok_or(EngineError::Language)?),
            "model": self.model,
            "enableWordTimeOffsets": true,
            "enableWordConfidence": true,
            "enableAutomaticPunctuation": true,
        });
        let phrases = names(prompt);
        if !phrases.is_empty() {
            config["speechContexts"] = json!([{ "phrases": phrases }]);
        }
        let body = json!({ "config": config, "audio": { "content": STANDARD.encode(&cut.wav[44..]) } }).to_string();
        let answer = self.ask("POST", "/speech:recognize", "application/json", body.as_bytes(), cancel)?;
        let seconds = |value: &Value| value.as_str().and_then(|text| text.trim_end_matches('s').parse::<f64>().ok());
        let words = list(&answer["results"])
            .iter()
            .flat_map(|result| list(&result["alternatives"][0]["words"]))
            .filter_map(|one| {
                // A word at the very start comes without its time.
                let from = seconds(&one["startTime"]).unwrap_or_default();
                Some(word(one["word"].as_str()?, from, seconds(&one["endTime"])?, &one["confidence"], cut))
            });
        Ok(Piece { passages: passages(words.collect()), language: None })
    }
}

fn list(value: &Value) -> &[Value] {
    value.as_array().map_or(&[], Vec::as_slice)
}

fn word(text: &str, from: f64, to: f64, confidence: &Value, cut: &Cut) -> Word {
    let (from, to) = (at(from, cut.from, cut.to), at(to, cut.from, cut.to));
    #[allow(clippy::cast_possible_truncation, reason = "from 0 to 1")]
    let confidence = confidence.as_f64().unwrap_or(1.0).clamp(0.0, 1.0) as f32;
    Word { text: format!(" {}", text.trim()), from, to: to.max(from), confidence }
}

/// The text of a refusal can have the key or the text of the user, so only its meaning goes on.
fn judge(answer: &Answer) -> Result<Value> {
    match answer.status {
        200..=299 if answer.text.trim().is_empty() => Ok(Value::Null),
        200..=299 => {
            serde_json::from_str(&answer.text).map_err(|_| EngineError::Unexpected("an answer that is not JSON"))
        }
        401 | 403 => Err(EngineError::Key),
        // Google says this about a wrong key.
        400 if answer.text.contains("API_KEY_INVALID") => Err(EngineError::Key),
        // The money is over: asking again does not help, and OpenAI says it with the number of who asks too much.
        402 => Err(EngineError::NoCredit),
        // DeepL says this when the letters of the month are over.
        456 => Err(EngineError::NoCredit),
        429 if answer.text.contains("insufficient_quota") => Err(EngineError::NoCredit),
        408 | 429 | 500..=599 => Err(EngineError::Busy),
        _ => Err(EngineError::Refused),
    }
}

fn wait(time: Duration, cancel: &AtomicBool) -> Result<()> {
    let end = Instant::now() + time;
    while Instant::now() < end {
        if cancel.load(Ordering::Relaxed) {
            return Err(EngineError::Cancelled);
        }
        thread::sleep(Duration::from_millis(50).min(time));
    }
    Ok(())
}

/// A form with a file, as browsers send it.
struct Form {
    mark: String,
    body: Vec<u8>,
}

impl Form {
    fn new(wav: &[u8]) -> Self {
        // It must not appear in the file, so it grows until it does not.
        let mut mark = "cuebrook-form".to_owned();
        while wav.windows(mark.len()).any(|part| part == mark.as_bytes()) {
            mark.push('x');
        }
        let mut form = Self { mark, body: Vec::with_capacity(wav.len() + 2048) };
        let head = "Content-Disposition: form-data; name=\"file\"; filename=\"sound.wav\"\r\nContent-Type: audio/wav";
        form.part(head, wav);
        form
    }

    fn part(&mut self, head: &str, value: &[u8]) {
        self.body.extend_from_slice(format!("--{}\r\n{head}\r\n\r\n", self.mark).as_bytes());
        self.body.extend_from_slice(value);
        self.body.extend_from_slice(b"\r\n");
    }

    fn add(&mut self, name: &str, value: &str) {
        self.part(&format!("Content-Disposition: form-data; name=\"{name}\""), value.as_bytes());
    }

    fn kind(&self) -> String {
        format!("multipart/form-data; boundary={}", self.mark)
    }

    fn finish(&self) -> Vec<u8> {
        [&self.body[..], format!("--{}--\r\n", self.mark).as_bytes()].concat()
    }
}
