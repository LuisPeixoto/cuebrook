use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use cuebrook_process::{Limits, ProcessError, stream};
use serde::{Deserialize, Serialize};

use crate::names::context;
use crate::{Abilities, Engine, EngineError, Heard, Passage, Request, Result};

/// Two days: a slow computer with a large model and a long file is slow, and not broken.
const LIMITS: Limits = Limits { time: Duration::from_secs(48 * 60 * 60), output: 1 << 30 };
/// A passage has thirty seconds at most. A line larger than this is not ours.
const LONGEST_LINE: usize = 1 << 20;

/// `cuebrook-worker`: Whisper on this computer.
#[derive(Debug, Clone)]
pub struct Worker {
    pub program: PathBuf,
    pub gpu: bool,
}

/// A video card.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Device {
    pub name: String,
    /// In bytes. What it shares with the processor counts too.
    pub memory: u64,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase", tag = "kind")]
pub(crate) enum Line {
    Ready,
    Device(Device),
    Progress {
        percent: u8,
    },
    Passage(Passage),
    /// A piece of something live was heard.
    Heard {
        id: u32,
        language: String,
    },
    End {
        language: Option<String>,
    },
    Problem {
        code: String,
    },
}

impl Engine for Worker {
    fn abilities(&self) -> Abilities {
        Abilities { word_times: true, word_confidence: true, finds_language: true, resumes: true, external: false }
    }

    fn transcribe(
        &self,
        request: &Request,
        cancel: &AtomicBool,
        hear: &mut dyn FnMut(Heard),
    ) -> Result<Option<String>> {
        if !self.program.is_file() {
            return Err(EngineError::ProgramMissing);
        }
        let mut reader = Reader::default();
        let ran = stream(&self.program, &self.arguments(request), LIMITS, cancel, |piece| reader.take(piece, hear));
        // What the program said of itself is worth more than how it ended.
        match (reader.problem, ran, reader.end) {
            (Some(problem), ..) => Err(problem),
            (_, Err(ProcessError::Cancelled), _) => Err(EngineError::Cancelled),
            (_, Err(ProcessError::TimedOut), _) => Err(EngineError::TimedOut),
            (_, Err(ProcessError::TooMuchOutput), _) => Err(EngineError::Unexpected("too much output")),
            (_, Err(ProcessError::Io(_)), _) => Err(EngineError::Unexpected("the program did not start")),
            (_, Err(ProcessError::Failed(_)), _) | (_, Ok(()), None) => Err(EngineError::Crashed),
            (_, Ok(()), Some(language)) => Ok(language),
        }
    }
}

impl Worker {
    /// The video cards this program sees. A driver that hangs is as if there were none.
    pub fn devices(&self) -> Result<Vec<Device>> {
        let limits = Limits { time: Duration::from_secs(30), output: 1 << 20 };
        let mut reader = Reader::default();
        stream(&self.program, &["--devices".into()], limits, &AtomicBool::new(false), |piece| {
            reader.take(piece, &mut |_| {});
        })
        .map_err(|_| EngineError::Crashed)?;
        Ok(reader.devices)
    }

    fn arguments(&self, request: &Request) -> Vec<OsString> {
        let mut list: Vec<OsString> =
            vec!["--model".into(), request.model.clone().into(), "--audio".into(), request.audio.clone().into()];
        let mut add = |name: &str, value: String| list.extend([name.into(), value.into()]);
        add("--threads", request.threads.to_string());
        add("--beam", request.beam.to_string());
        add("--offset", request.offset.to_string());
        if let Some(language) = &request.language {
            add("--language", language.clone());
        }
        let context = context(&request.prompt, request.language.as_deref());
        if !context.is_empty() {
            add("--prompt", context);
        }
        if let Some(voice) = &request.voice {
            list.extend(["--voice".into(), voice.clone().into()]);
        }
        if let Some(many) = &request.many {
            list.push("--many".into());
            if !many.is_empty() {
                list.extend(["--languages".into(), many.join(",").into()]);
            }
        }
        if self.gpu {
            list.push("--gpu".into());
        }
        list
    }
}

pub(crate) fn problem_of(code: &str) -> EngineError {
    match code {
        "model" => EngineError::Model,
        "audio" => EngineError::Audio,
        "voice" => EngineError::Voice,
        "language" => EngineError::Language,
        "memory" => EngineError::Memory,
        "inference" => EngineError::Unexpected("inference"),
        _ => EngineError::Unexpected("the program refused"),
    }
}

/// Puts the pieces back in lines. The first thing that is not understood ends the conversation.
#[derive(Default)]
struct Reader {
    rest: Vec<u8>,
    devices: Vec<Device>,
    end: Option<Option<String>>,
    problem: Option<EngineError>,
}

impl Reader {
    fn take(&mut self, piece: &[u8], hear: &mut dyn FnMut(Heard)) {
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

    fn line(&mut self, line: &[u8], hear: &mut dyn FnMut(Heard)) {
        if self.problem.is_some() {
            return;
        }
        // A letter can be cut between two pieces of the model; it is shown as unknown instead of losing the passage.
        match serde_json::from_str(&String::from_utf8_lossy(line)) {
            Ok(Line::Ready) => hear(Heard::Ready),
            Ok(Line::Device(device)) => self.devices.push(device),
            Ok(Line::Progress { percent }) => hear(Heard::Progress(percent.min(100))),
            Ok(Line::Passage(passage)) => hear(Heard::Passage(passage)),
            Ok(Line::Heard { .. }) => {}
            Ok(Line::End { language }) => self.end = Some(language),
            Ok(Line::Problem { code }) => {
                self.problem = Some(problem_of(&code));
            }
            Err(_) => self.problem = Some(EngineError::Unexpected("a line that is not ours")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &[u8], size: usize) -> (Vec<Heard>, Reader) {
        let (mut heard, mut reader) = (Vec::new(), Reader::default());
        text.chunks(size).for_each(|piece| reader.take(piece, &mut |one| heard.push(one)));
        (heard, reader)
    }

    #[test]
    fn lines_cut_anywhere_give_the_same_passages() {
        let text = "{\"kind\":\"ready\"}\n{\"kind\":\"passage\",\"from\":0,\"to\":900,\"silence\":0.1,\"text\":\" água\",\"words\":[{\"text\":\" água\",\"from\":0,\"to\":900,\"confidence\":0.9}]}\n{\"kind\":\"end\",\"language\":\"pt\"}\n";
        let whole = read(text.as_bytes(), usize::MAX);
        assert_eq!(whole.1.end, Some(Some("pt".into())));
        assert!(matches!(&whole.0[1], Heard::Passage(passage) if passage.text == " água" && passage.words.len() == 1));
        for size in [1, 2, 7] {
            assert_eq!(read(text.as_bytes(), size).0, whole.0, "{size}");
        }
    }

    #[test]
    fn what_is_not_ours_is_a_problem() {
        assert_eq!(read(b"hello\n", 9).1.problem, Some(EngineError::Unexpected("a line that is not ours")));
        assert!(read(&vec![b'a'; LONGEST_LINE + 1], 4096).1.problem.is_some());
        assert_eq!(read(b"{\"kind\":\"problem\",\"code\":\"model\"}\n", 9).1.problem, Some(EngineError::Model));
    }
}
