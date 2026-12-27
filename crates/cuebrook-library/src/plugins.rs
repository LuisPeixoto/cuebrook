//! Plugins in the places of the app: each kind answers as the engine that it stands for (docs/adr/0014-plugins.md).

use std::fs::{self, File};
use std::io::{BufWriter, Read as _, Seek as _, SeekFrom, Write as _};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use cuebrook_core::{LayerId, Passage, Word};
use cuebrook_engine::{Abilities, Engine, EngineError, Heard, Request};
use cuebrook_language::{Job, Question, Thinker, Translator};
use cuebrook_media::Raw;
use cuebrook_network::{Call as Asked, Network, Purpose};
use cuebrook_plugins::{Call, Fetch, Installed, Kind, Manifest, Need, PluginError, Plugins, Reply, Runner};
use cuebrook_providers::{Key, Vault};
use cuebrook_voice::{People, Said};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::export::clean_name;
use crate::share::free_name;
use crate::{Export, Library, Problem, Result};

/// A plugin in the place of a model: `plugin:com.example.name`.
const NAME: &str = "plugin:";
/// Seconds of sound in each piece.
const PIECE: usize = 5;
/// Lines of a text in each request.
const LINES: usize = 60;
/// What a file made by a plugin can have.
const LARGEST_FILE: usize = 64 << 20;

pub(crate) fn plugin_of(model: &str) -> Option<&str> {
    model.strip_prefix(NAME)
}

fn secret(id: &str) -> String {
    format!("{NAME}{id}")
}

/// Asks services in the name of a plugin, by the same door of everything else, and puts the key where it goes.
struct Door {
    network: Arc<Network>,
    vault: Vault,
}

impl Fetch for Door {
    fn fetch(&self, plugin: &Manifest, call: &Call) -> std::result::Result<Reply, String> {
        let mut headers = Vec::new();
        for (name, value) in &call.headers {
            let value = if value.contains("{key}") {
                let key = self.vault.secret(&secret(&plugin.id)).ok().flatten().ok_or("there is no key")?;
                value.replace("{key}", key.reveal())
            } else {
                value.clone()
            };
            headers.push((name.as_str(), value));
        }
        let headers: Vec<_> = headers.iter().map(|(name, value)| (*name, value.as_str())).collect();
        let asked = Asked {
            method: &call.method,
            url: &call.url,
            headers: &headers,
            body: &call.body,
            purpose: Purpose::Plugin,
        };
        let answer = self.network.call(&asked).map_err(|error| error.to_string())?;
        Ok(Reply { status: answer.status, body: answer.text.into_bytes() })
    }
}

/// The plugins, with what runs them.
pub struct Extensions {
    pub plugins: Arc<Plugins>,
    runner: Runner,
    vault: Vault,
}

/// What a plugin of export gives back.
#[derive(Deserialize)]
struct Made {
    files: Vec<MadeFile>,
}

#[derive(Deserialize)]
struct MadeFile {
    name: String,
    #[serde(default)]
    text: String,
    #[serde(default)]
    bytes: String,
}

/// A plugin, and whether it already has a key when it needs one.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginView {
    #[serde(flatten)]
    pub plugin: Installed,
    pub has_key: bool,
}

impl From<PluginError> for Problem {
    fn from(error: PluginError) -> Self {
        match error {
            PluginError::NotAPlugin(why) => Self::NotAPlugin(why),
            PluginError::BadSignature => Self::PluginChanged,
            PluginError::OtherAuthor => Self::PluginOfAnother,
            PluginError::Incompatible => Self::PluginTooNew,
            PluginError::NotFound => Self::PluginMissing,
            PluginError::NotAllowed(need) => Self::PluginNotAllowed(need),
            PluginError::Failed(why) => Self::PluginFailed(why),
            PluginError::TimedOut => Self::PluginFailed(String::new()),
            PluginError::Cancelled => Self::Cancelled,
            PluginError::Io(error) => error.into(),
        }
    }
}

/// The problems of the engines have no place for a sentence of someone else. The page of the plugins has it.
fn as_engine(error: PluginError) -> EngineError {
    match error {
        PluginError::Cancelled => EngineError::Cancelled,
        PluginError::TimedOut => EngineError::TimedOut,
        PluginError::Io(_) => EngineError::ProgramMissing,
        PluginError::Failed(_) => EngineError::Crashed,
        _ => EngineError::Refused,
    }
}

fn wrong(what: &str) -> PluginError {
    PluginError::Failed(format!("its answer has no {what}"))
}

/// Pieces of a raw sound, as a plugin asks for them.
struct Pieces {
    file: File,
    /// Bytes for each millisecond, times a thousand.
    second: usize,
    at: u64,
}

impl Pieces {
    fn open(path: &Path, rate: usize, frame: usize, from: u64) -> std::io::Result<Self> {
        let second = rate * frame;
        let mut file = File::open(path)?;
        file.seek(SeekFrom::Start(from / 1_000 * second as u64))?;
        Ok(Self { file, second, at: from / 1_000 * 1_000 })
    }

    fn next(&mut self) -> std::io::Result<Option<(u64, Vec<u8>)>> {
        let mut bytes = Vec::with_capacity(self.second * PIECE);
        (&mut self.file).take((self.second * PIECE) as u64).read_to_end(&mut bytes)?;
        let from = self.at;
        self.at += (PIECE * 1_000) as u64;
        Ok((!bytes.is_empty()).then_some((from, bytes)))
    }
}

impl Extensions {
    pub fn new(plugins: Arc<Plugins>, program: PathBuf, network: Arc<Network>, vault: Vault) -> Self {
        let door = Arc::new(Door { network, vault: vault.clone() });
        Self { plugins, runner: Runner::new(program, door), vault }
    }

    pub fn views(&self) -> Vec<PluginView> {
        self.plugins.list().into_iter().map(|plugin| self.view(plugin)).collect()
    }

    fn view(&self, plugin: Installed) -> PluginView {
        // The keychain is only asked about the ones that have a key, because it can ask the person.
        let has_key = plugin.manifest.key.is_some()
            && plugin.on
            && self.vault.secret(&secret(&plugin.manifest.id)).is_ok_and(|key| key.is_some());
        PluginView { plugin, has_key }
    }

    pub fn install(&self, file: &Path) -> Result<PluginView> {
        Ok(self.view(self.plugins.install(file)?))
    }

    pub fn remove(&self, id: &str) -> Result<()> {
        if self.plugins.get(id)?.manifest.key.is_some() {
            self.vault.remove_secret(&secret(id))?;
        }
        Ok(self.plugins.remove(id)?)
    }

    /// Keeps the key of the service of a plugin in the keychain, or takes it away.
    pub fn set_key(&self, id: &str, key: &str) -> Result<()> {
        self.plugins.get(id)?;
        if key.trim().is_empty() {
            return Ok(self.vault.remove_secret(&secret(id))?);
        }
        Ok(self.vault.set_secret(&secret(id), &Key::new(key).ok_or(Problem::KeyRefused)?)?)
    }

    /// It sends what it gets to someone else.
    pub(crate) fn is_away(&self, id: &str) -> bool {
        self.plugins.get(id).is_ok_and(|one| one.manifest.needs.contains(&Need::Internet))
    }

    fn of(&self, id: &str, kind: Kind) -> Result<()> {
        if self.plugins.get(id)?.manifest.kinds.contains(&kind) { Ok(()) } else { Err(Problem::PluginMissing) }
    }

    /// One question and one answer.
    fn once(&self, id: &str, ask: &Value, cancel: &AtomicBool) -> std::result::Result<Value, PluginError> {
        self.runner.ask(&self.plugins, id, ask, cancel, &mut || Ok(None), &mut |_| Ok(()))
    }

    pub fn engine(self: &Arc<Self>, id: &str) -> Result<Box<dyn Engine>> {
        self.of(id, Kind::Transcription)?;
        Ok(Box::new(Hears(Arc::clone(self), id.to_owned())))
    }

    pub fn translator(self: &Arc<Self>, id: &str) -> Result<Box<dyn Translator>> {
        self.of(id, Kind::Translation)?;
        Ok(Box::new(Writes(Arc::clone(self), id.to_owned())))
    }

    pub fn thinker(self: &Arc<Self>, id: &str) -> Result<Box<dyn Thinker>> {
        self.of(id, Kind::Ai)?;
        Ok(Box::new(Writes(Arc::clone(self), id.to_owned())))
    }

    /// Who speaks when. `audio` is raw, with 16 bits at 16 kHz.
    pub(crate) fn people(
        &self,
        id: &str,
        audio: &Path,
        people: Option<usize>,
        cancel: &AtomicBool,
        told: &mut dyn FnMut(u8),
    ) -> Result<People> {
        #[derive(Deserialize)]
        struct Turns {
            turns: Vec<OneTurn>,
        }
        #[derive(Deserialize)]
        struct OneTurn {
            from: u64,
            to: u64,
            speaker: usize,
        }
        self.of(id, Kind::Speakers)?;
        let length = fs::metadata(audio)?.len() / 32;
        let mut pieces = Pieces::open(audio, 16_000, 2, 0)?;
        let ask = json!({ "do": "speakers", "rate": 16_000, "length": length, "people": people });
        let mut give = || {
            let piece = pieces.next()?;
            told(percent(pieces.at, length));
            Ok(piece.map(|(from, bytes)| json!({ "from": from, "audio": STANDARD.encode(bytes) })))
        };
        let answer = self.runner.ask(&self.plugins, id, &ask, cancel, &mut give, &mut |_| Ok(()))?;
        let turns: Turns = serde_json::from_value(answer).map_err(|_| wrong("turns"))?;
        // Numbers of speakers without holes, whatever the plugin calls them.
        let mut known: Vec<usize> = Vec::new();
        let mut out: Vec<Said> = Vec::new();
        for turn in turns.turns.into_iter().filter(|turn| turn.from < turn.to && turn.to <= length + 1_000) {
            let who = known.iter().position(|one| *one == turn.speaker).unwrap_or_else(|| {
                known.push(turn.speaker);
                known.len() - 1
            });
            if who >= 64 {
                return Err(wrong("sense: there are too many speakers").into());
            }
            out.push(Said { from: turn.from, to: turn.to, who });
        }
        out.sort_by_key(|turn| (turn.from, turn.to));
        let signatures = vec![None; known.len()];
        Ok(People { turns: out, signatures })
    }

    /// Passes a raw sound, in numbers of 32 bits, through a plugin. It gives back as much as it gets, so no time changes.
    pub(crate) fn sound(
        &self,
        id: &str,
        raw: &Raw,
        out: &Path,
        cancel: &AtomicBool,
        told: &mut dyn FnMut(u8),
    ) -> Result<()> {
        self.of(id, Kind::Audio)?;
        let frame = 4 * raw.channels;
        let rate = usize::try_from(raw.rate).unwrap_or(48_000);
        let total = fs::metadata(&raw.file)?.len();
        let length = total / (rate * frame) as u64 * 1_000;
        let mut pieces = Pieces::open(&raw.file, rate, frame, 0)?;
        let mut file = BufWriter::new(File::create(out)?);
        let mut written = 0;
        let ask = json!({ "do": "audio", "rate": raw.rate, "channels": raw.channels, "length": length });
        let mut give = || {
            let piece = pieces.next()?;
            told(percent(pieces.at, length));
            Ok(piece.map(|(from, bytes)| json!({ "from": from, "audio": STANDARD.encode(bytes) })))
        };
        let mut take = |part: Value| {
            let bytes =
                part["audio"].as_str().and_then(|text| STANDARD.decode(text).ok()).ok_or_else(|| wrong("audio"))?;
            written += bytes.len() as u64;
            if written > total || bytes.as_chunks::<4>().0.iter().any(|one| !f32::from_le_bytes(*one).is_finite()) {
                return Err(wrong("sound of the same length"));
            }
            Ok(file.write_all(&bytes)?)
        };
        self.runner.ask(&self.plugins, id, &ask, cancel, &mut give, &mut take)?;
        if written != total {
            return Err(wrong("sound of the same length").into());
        }
        file.flush()?;
        Ok(())
    }
}

fn percent(done: u64, all: u64) -> u8 {
    u8::try_from((done * 100 / all.max(1)).min(100)).unwrap_or(100)
}

/// A plugin that turns speech into text.
struct Hears(Arc<Extensions>, String);

/// A passage, as a plugin says it.
#[derive(Deserialize)]
struct Spoken {
    from: u64,
    to: u64,
    text: String,
    #[serde(default)]
    words: Vec<SpokenWord>,
}

#[derive(Deserialize)]
struct SpokenWord {
    from: u64,
    to: u64,
    text: String,
    #[serde(default = "sure")]
    confidence: f32,
}

fn sure() -> f32 {
    1.0
}

impl Engine for Hears {
    fn abilities(&self) -> Abilities {
        Abilities {
            word_times: false,
            word_confidence: false,
            finds_language: true,
            resumes: true,
            external: self.0.is_away(&self.1),
        }
    }

    fn transcribe(
        &self,
        request: &Request,
        cancel: &AtomicBool,
        hear: &mut dyn FnMut(Heard),
    ) -> cuebrook_engine::Result<Option<String>> {
        let length = fs::metadata(&request.audio).map_err(|_| EngineError::Audio)?.len() / 32;
        let mut pieces = Pieces::open(&request.audio, 16_000, 2, request.offset).map_err(|_| EngineError::Audio)?;
        let ask = json!({
            "do": "transcribe", "rate": 16_000, "from": pieces.at, "length": length, "language": request.language, "expect": request.prompt,
        });
        let reached = std::cell::Cell::new(request.offset);
        let mut give = || {
            let piece = pieces.next()?;
            Ok(piece.map(|(from, bytes)| json!({ "from": from, "audio": STANDARD.encode(bytes) })))
        };
        hear(Heard::Ready);
        let mut take = |part: Value| {
            let one: Spoken = serde_json::from_value(part).map_err(|_| wrong("passage"))?;
            // Time only goes on, and nothing is said after the end.
            if one.from > one.to || one.to > length + 1_000 || one.from + 5_000 < reached.get() {
                return Err(wrong("passage in its time"));
            }
            reached.set(one.to);
            let words = one.words.into_iter().filter(|word| word.from <= word.to);
            let words = words.map(|word| Word {
                text: word.text,
                from: word.from.clamp(one.from, one.to),
                to: word.to.clamp(one.from, one.to),
                confidence: if word.confidence.is_finite() { word.confidence.clamp(0.0, 1.0) } else { 1.0 },
            });
            let words = words.collect();
            hear(Heard::Passage(Passage {
                from: one.from,
                to: one.to,
                text: one.text,
                silence: 0.0,
                words,
                language: None,
            }));
            hear(Heard::Progress(percent(
                one.to.saturating_sub(request.offset),
                length.saturating_sub(request.offset),
            )));
            Ok(())
        };
        let answer =
            self.0.runner.ask(&self.0.plugins, &self.1, &ask, cancel, &mut give, &mut take).map_err(as_engine)?;
        let language = answer["language"].as_str().map(str::to_owned).or_else(|| request.language.clone());
        Ok(language.filter(|code| cuebrook_core::language_name(code).is_some()))
    }
}

/// A plugin that translates, or that answers about a text.
struct Writes(Arc<Extensions>, String);

impl Translator for Writes {
    fn external(&self) -> bool {
        self.0.is_away(&self.1)
    }

    fn translate(
        &self,
        job: &Job,
        cancel: &AtomicBool,
        hear: &mut dyn FnMut(usize, String),
    ) -> cuebrook_engine::Result<()> {
        let missing: Vec<_> = (0..job.lines.len()).filter(|at| job.done.get(*at).is_none_or(Option::is_none)).collect();
        for group in missing.chunks(LINES) {
            if cancel.load(Ordering::Relaxed) {
                return Err(EngineError::Cancelled);
            }
            let lines: Vec<_> = group.iter().map(|at| job.lines[*at].as_str()).collect();
            let said = lines.join("\n");
            let terms: Vec<_> = job
                .pairs
                .iter()
                .filter(|pair| cuebrook_language::find(&said, &pair.from).is_some())
                .map(|pair| json!({ "from": pair.from, "to": pair.to }))
                .collect();
            let ask = json!({ "do": "translate", "from": job.from, "to": job.to, "lines": lines, "terms": terms });
            let answer = self.0.once(&self.1, &ask, cancel).map_err(as_engine)?;
            let made: Vec<Option<String>> = serde_json::from_value(answer["lines"].clone())
                .map_err(|_| EngineError::Unexpected("the lines of a plugin"))?;
            if made.len() != group.len() {
                return Err(EngineError::Unexpected("another number of lines"));
            }
            // One that it does not know is null, and is for another engine or for a person.
            for (at, text) in group.iter().zip(made) {
                if let Some(text) = text {
                    hear(*at, text.trim().to_owned());
                }
            }
        }
        Ok(())
    }
}

impl Thinker for Writes {
    fn external(&self) -> bool {
        self.0.is_away(&self.1)
    }

    fn think(
        &self,
        questions: &[Question],
        cancel: &AtomicBool,
        hear: &mut dyn FnMut(usize, String),
    ) -> cuebrook_engine::Result<()> {
        for (at, one) in questions.iter().enumerate() {
            if cancel.load(Ordering::Relaxed) {
                return Err(EngineError::Cancelled);
            }
            let answer = self.0.once(&self.1, &json!({ "do": "answer", "text": one.text, "most": one.most }), cancel);
            let answer = answer.map_err(as_engine)?;
            hear(at, answer["text"].as_str().ok_or(EngineError::Unexpected("an answer without text"))?.to_owned());
        }
        Ok(())
    }
}

impl Library {
    /// Gives a text to a plugin of export, and writes the files that it makes in a folder that the person chose. Says their names.
    pub fn export_with(
        &self,
        extensions: &Extensions,
        id: &str,
        format: &str,
        export: &Export,
        folder: &Path,
    ) -> Result<Vec<String>> {
        let plugin = extensions.plugins.get(id)?;
        let kind = plugin.manifest.formats.iter().find(|one| one.id == format).ok_or(Problem::PluginMissing)?;
        let (media, project, language) = self.about(export.layer)?;
        let rows = self.rows(export)?;
        let lines: Vec<_> = rows
            .iter()
            .map(|row| json!({ "from": row.from, "to": row.to, "speaker": row.speaker, "text": row.text, "beside": row.beside }))
            .collect();
        let rate = media.probe.video.as_ref().and_then(|video| video.frame_rate);
        let ask = json!({
            "do": "export", "format": format, "project": project, "language": language, "name": media.name, "rate": rate,
            "length": media.probe.duration.map(|length| length.0), "lines": lines,
        });
        let answer = extensions.once(id, &ask, &AtomicBool::new(false))?;
        let made: Made = serde_json::from_value(answer).map_err(|_| wrong("files"))?;
        if made.files.is_empty() || made.files.len() > 200 {
            return Err(wrong("files").into());
        }
        let mut names = Vec::new();
        for file in made.files {
            let bytes = if file.bytes.is_empty() {
                file.text.into_bytes()
            } else {
                STANDARD.decode(&file.bytes).map_err(|_| wrong("bytes in base64"))?
            };
            if bytes.len() > LARGEST_FILE {
                return Err(wrong("file of a possible size").into());
            }
            // It says a name, and never a place or another kind of file. What is there is not replaced.
            let stem =
                Path::new(&file.name).file_stem().map(|stem| stem.to_string_lossy().into_owned()).unwrap_or_default();
            let path = free_name(&folder.join(format!("{}.{}", clean_name(&stem), kind.extension)));
            crate::export::save(&path, &bytes)?;
            names.extend(path.file_name().map(|name| name.to_string_lossy().into_owned()));
        }
        Ok(names)
    }

    fn about(&self, layer: LayerId) -> Result<(cuebrook_core::Media, String, String)> {
        let store = self.store();
        let layer = store.layer(layer)?;
        let media = store.one_media(layer.media)?.media;
        let project = store.project(media.project)?.name.into();
        Ok((media, project, layer.language))
    }
}
