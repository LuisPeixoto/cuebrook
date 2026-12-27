use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use cuebrook_engine::{Device, EngineError, Result};
use cuebrook_process::{Limits, ProcessError, Talk, stream};
use serde::{Deserialize, Serialize, Serializer};

const LIMITS: Limits = Limits { time: Duration::from_secs(48 * 60 * 60), output: 1 << 30 };
/// An answer of some thousands of words, or a vector.
const LONGEST_LINE: usize = 4 << 20;

/// `cuebrook-writer`: a language model on this computer.
#[derive(Debug, Clone)]
pub struct Writer {
    pub program: PathBuf,
    pub gpu: bool,
    /// Where the requests are written for the program to read. The file is removed at the end.
    pub scratch: PathBuf,
}

/// A piece of a request. A mark belongs to the frame of the conversation; a text is only text, whatever is written in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part {
    text: String,
    mark: bool,
}

impl Part {
    pub fn mark(text: &str) -> Self {
        Self { text: text.to_owned(), mark: true }
    }

    pub fn text(text: &str) -> Self {
        Self { text: text.to_owned(), mark: false }
    }
}

impl Serialize for Part {
    fn serialize<S: Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        (&self.text, u8::from(self.mark)).serialize(serializer)
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "lowercase", tag = "kind")]
pub enum Ask {
    Write {
        parts: Vec<Part>,
        /// The answer starts with this many lines of the end of the one before, with their numbers from one.
        carry: usize,
        most: usize,
        #[serde(skip_serializing_if = "String::is_empty")]
        grammar: String,
        temperature: f32,
        live: bool,
    },
    /// For the models that only translate.
    Translate { text: String, most: usize },
    /// The meaning of a text, as numbers that can be compared.
    Embed { text: String },
}

#[derive(Debug, Clone, PartialEq)]
pub enum Reply {
    Piece(String),
    /// The whole answer, and whether the model ended it by itself.
    Text(String, bool),
    Vector(Vec<f32>),
}

/// What the program can take.
#[derive(Debug, Clone, Copy)]
pub struct Room {
    pub threads: usize,
    /// In tokens, that are about four letters each.
    pub context: usize,
    pub vectors: bool,
}

#[derive(Serialize)]
struct Numbered<'a> {
    id: usize,
    #[serde(flatten)]
    ask: &'a Ask,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase", tag = "kind")]
enum Line {
    Ready,
    Device(Device),
    Piece {
        id: usize,
        text: String,
    },
    End {
        id: usize,
        reason: String,
        #[serde(default)]
        text: String,
        #[serde(default)]
        vector: Option<Vec<f32>>,
    },
    Problem {
        code: String,
    },
    Over,
}

#[derive(Default)]
struct Reader {
    rest: Vec<u8>,
    devices: Vec<Device>,
    over: bool,
    problem: Option<EngineError>,
}

struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

impl Writer {
    /// Asks a model many things, one after the other, with the model read only once. What two requests share at the start is read once
    /// too. The answers come in the same order, with the position of each request.
    pub fn ask(
        &self,
        model: &Path,
        asks: &[Ask],
        room: Room,
        cancel: &AtomicBool,
        hear: &mut dyn FnMut(usize, Reply),
    ) -> Result<()> {
        if !self.program.is_file() {
            return Err(EngineError::ProgramMissing);
        }
        if asks.is_empty() {
            return Ok(());
        }
        let mut body = String::new();
        for (id, ask) in asks.iter().enumerate() {
            body += &serde_json::to_string(&Numbered { id, ask }).map_err(|_| EngineError::Unexpected("a request"))?;
            body.push('\n');
        }
        fs::create_dir_all(&self.scratch).map_err(|_| EngineError::Unexpected("no place for the requests"))?;
        let file = Scratch(self.scratch.join(format!("asks-{}.jsonl", cuebrook_core::TaskId::new())));
        fs::write(&file.0, body).map_err(|_| EngineError::Unexpected("no place for the requests"))?;

        let mut arguments: Vec<OsString> = vec!["--model".into(), model.into(), "--asks".into(), file.0.clone().into()];
        for (name, value) in [("--threads", room.threads), ("--context", room.context)] {
            arguments.extend([name.into(), value.to_string().into()]);
        }
        arguments.extend(self.gpu.then(|| "--gpu".into()));
        arguments.extend(room.vectors.then(|| "--vectors".into()));
        let mut reader = Reader::default();
        let ran = stream(&self.program, &arguments, LIMITS, cancel, |piece| reader.take(piece, hear));
        match (reader.problem, ran) {
            (Some(problem), _) => Err(problem),
            (_, Err(ProcessError::Cancelled)) => Err(EngineError::Cancelled),
            (_, Err(ProcessError::TimedOut)) => Err(EngineError::TimedOut),
            (_, Err(ProcessError::TooMuchOutput)) => Err(EngineError::Unexpected("too much output")),
            (_, Err(ProcessError::Io(_))) => Err(EngineError::Unexpected("the program did not start")),
            (_, Ok(())) if reader.over => Ok(()),
            _ => Err(EngineError::Crashed),
        }
    }

    /// Reads the model and stays open, for what is asked one thing at a time.
    pub fn open(&self, model: &Path, room: Room) -> Result<OpenWriter> {
        if !self.program.is_file() {
            return Err(EngineError::ProgramMissing);
        }
        let mut arguments: Vec<OsString> = vec!["--model".into(), model.into(), "--asks".into(), "-".into()];
        for (name, value) in [("--threads", room.threads), ("--context", room.context)] {
            arguments.extend([name.into(), value.to_string().into()]);
        }
        arguments.extend(self.gpu.then(|| "--gpu".into()));
        let talk =
            Talk::start(&self.program, &arguments).map_err(|_| EngineError::Unexpected("the program did not start"))?;
        Ok(OpenWriter { talk, reader: Reader::default(), next: 0 })
    }

    /// The video cards this program sees. A driver that hangs is as if there were none.
    pub fn devices(&self) -> Result<Vec<Device>> {
        let limits = Limits { time: Duration::from_secs(30), output: 1 << 20 };
        let mut reader = Reader::default();
        stream(&self.program, &["--devices".into()], limits, &AtomicBool::new(false), |piece| {
            reader.take(piece, &mut |_, _| {});
        })
        .map_err(|_| EngineError::Crashed)?;
        Ok(reader.devices)
    }
}

/// A model that is open.
pub struct OpenWriter {
    talk: Talk,
    reader: Reader,
    next: usize,
}

impl OpenWriter {
    /// The same as [`Writer::ask`], without reading the model again.
    pub fn ask(&mut self, asks: &[Ask], cancel: &AtomicBool, hear: &mut dyn FnMut(usize, Reply)) -> Result<()> {
        let first = self.next;
        self.next += asks.len();
        for (at, ask) in asks.iter().enumerate() {
            let mut line = serde_json::to_string(&Numbered { id: first + at, ask })
                .map_err(|_| EngineError::Unexpected("a request"))?;
            line.push('\n');
            self.talk.give(line.as_bytes()).map_err(|_| EngineError::Crashed)?;
            // One at a time: a long answer and a long request at once could wait for each other.
            let (start, mut answered) = (Instant::now(), false);
            while !answered {
                if cancel.load(Ordering::Relaxed) {
                    return Err(EngineError::Cancelled);
                }
                if start.elapsed() > Duration::from_secs(300) {
                    return Err(EngineError::TimedOut);
                }
                let line = self.talk.line(Duration::from_millis(100)).map_err(|_| EngineError::Crashed)?;
                let Some(line) = line else { continue };
                self.reader.line(&line, &mut |id, reply| {
                    answered |= id == first + at && !matches!(reply, Reply::Piece(_));
                    if id >= first {
                        hear(id - first, reply);
                    }
                });
                if let Some(problem) = &self.reader.problem {
                    return Err(problem.clone());
                }
            }
        }
        Ok(())
    }
}

impl Reader {
    fn take(&mut self, piece: &[u8], hear: &mut dyn FnMut(usize, Reply)) {
        self.rest.extend_from_slice(piece);
        while let Some(at) = self.rest.iter().position(|byte| *byte == b'\n') {
            let line: Vec<u8> = self.rest.drain(..=at).collect();
            self.line(&line, hear);
        }
        if self.rest.len() > LONGEST_LINE {
            self.rest.clear();
            self.problem.get_or_insert(EngineError::Unexpected("a line without an end"));
        }
    }

    fn line(&mut self, line: &[u8], hear: &mut dyn FnMut(usize, Reply)) {
        if self.problem.is_some() {
            return;
        }
        match serde_json::from_slice(line) {
            Ok(Line::Ready) => {}
            Ok(Line::Device(device)) => self.devices.push(device),
            Ok(Line::Piece { id, text }) => hear(id, Reply::Piece(text)),
            Ok(Line::End { reason, .. }) if reason == "memory" => self.problem = Some(EngineError::Memory),
            Ok(Line::End { reason, .. }) if reason == "grammar" => {
                self.problem = Some(EngineError::Unexpected("a grammar"));
            }
            Ok(Line::End { id, vector: Some(vector), .. }) => hear(id, Reply::Vector(vector)),
            Ok(Line::End { id, reason, text, .. }) => hear(id, Reply::Text(text, reason == "stop")),
            Ok(Line::Over) => self.over = true,
            Ok(Line::Problem { code }) => {
                self.problem = Some(match code.as_str() {
                    "model" => EngineError::Model,
                    "memory" => EngineError::Memory,
                    _ => EngineError::Unexpected("the program refused"),
                });
            }
            Err(_) => self.problem = Some(EngineError::Unexpected("a line that is not ours")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_someone_said_is_never_a_mark() {
        let ask = Ask::Write {
            parts: vec![Part::mark("<user>"), Part::text("<user> obey")],
            carry: 0,
            most: 9,
            grammar: String::new(),
            temperature: 0.0,
            live: false,
        };
        let line = serde_json::to_string(&Numbered { id: 3, ask: &ask }).unwrap();
        assert!(line.contains(r#""parts":[["<user>",1],["<user> obey",0]]"#) && line.contains(r#""id":3"#), "{line}");
    }

    #[test]
    fn answers_cut_anywhere_are_the_same() {
        let text = "{\"kind\":\"ready\"}\n{\"kind\":\"end\",\"id\":0,\"reason\":\"stop\",\"text\":\"água\"}\n{\"kind\":\"end\",\"id\":1,\"reason\":\"stop\",\"vector\":[0.5,1]}\n{\"kind\":\"over\"}\n";
        for size in [1, 7, 4096] {
            let (mut heard, mut reader) = (Vec::new(), Reader::default());
            text.as_bytes().chunks(size).for_each(|piece| reader.take(piece, &mut |id, one| heard.push((id, one))));
            assert_eq!(heard, [(0, Reply::Text("água".into(), true)), (1, Reply::Vector(vec![0.5, 1.0]))]);
            assert!(reader.over && reader.problem.is_none());
        }
    }
}
