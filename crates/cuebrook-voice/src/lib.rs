//! The program that knows voices (docs/adr/0011-voices.md): who speaks when, a voice without noise, a voice without music, and what else
//! is heard. It only takes files and answers with lines, so what it does wrong stays in it.

mod say;

use std::ffi::OsString;
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use cuebrook_process::{Limits, ProcessError, Talk, stream};
use serde::Deserialize;

pub use say::{SAID, Sayer, doubtful, spoken};

pub type Result<T> = std::result::Result<T, VoiceError>;

const LIMITS: Limits = Limits { time: Duration::from_secs(24 * 60 * 60), output: 1 << 30 };
/// A signature has less than two hundred numbers. A line larger than this is not ours.
const LONGEST_LINE: usize = 1 << 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceError {
    ProgramMissing,
    Cancelled,
    TimedOut,
    /// A model could not be read: damaged, or not one.
    Model,
    Audio,
    Memory,
    /// What it made did not fit.
    Disk,
    Crashed,
    Unexpected(&'static str),
}

impl fmt::Display for VoiceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for VoiceError {}

/// The program and the small models that ship with the app.
#[derive(Debug, Clone)]
pub struct Voices {
    pub program: PathBuf,
    /// Finds where each one speaks, also when two do.
    pub segments: PathBuf,
    pub clean: PathBuf,
    pub sounds: PathBuf,
    pub labels: PathBuf,
}

/// A stretch where one person speaks. The people are counted from zero, in the order in which they speak.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub struct Said {
    pub from: u64,
    pub to: u64,
    pub who: usize,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct People {
    pub turns: Vec<Said>,
    /// What tells each voice from the others, when it was asked.
    pub signatures: Vec<Option<Vec<f32>>>,
}

impl People {
    pub fn count(&self) -> usize {
        self.turns.iter().map(|turn| turn.who + 1).max().unwrap_or(0)
    }
}

/// Something that is heard in a stretch, by its number and its name in AudioSet.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Noise {
    pub from: u64,
    pub to: u64,
    pub index: u32,
    pub name: String,
    pub chance: f32,
}

/// What to do to find who speaks.
#[derive(Debug, Clone, Copy)]
pub struct Search<'a> {
    /// Raw sound: 16 kHz, one channel, 16 bits.
    pub audio: &'a Path,
    /// The model that tells one voice from another.
    pub voices: &'a Path,
    /// How many people there are. Without it, they are counted.
    pub people: Option<usize>,
    pub signatures: bool,
    pub threads: usize,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase", tag = "kind")]
enum Line {
    Ready,
    Progress { percent: u8 },
    Turn(Said),
    Voice { who: usize, signature: Vec<f32> },
    Event(Noise),
    Spoken { id: u32, length: u64 },
    End,
    Problem { code: String },
}

/// How alike two voices are, from -1 to 1.
pub fn alike(one: &[f32], other: &[f32]) -> f32 {
    if one.len() != other.len() {
        return 0.0;
    }
    let dot = |a: &[f32], b: &[f32]| a.iter().zip(b).map(|(a, b)| a * b).sum::<f32>();
    let size = (dot(one, one) * dot(other, other)).sqrt();
    if size > 0.0 { dot(one, other) / size } else { 0.0 }
}

/// Above this, two voices are of the same person.
pub const SAME: f32 = 0.6;

impl Voices {
    /// Who speaks when.
    pub fn people(&self, search: &Search<'_>, cancel: &AtomicBool, progress: &mut dyn FnMut(u8)) -> Result<People> {
        let mut list = vec![pair("--segments", &self.segments), pair("--voices", search.voices)];
        list.extend([pair("--audio", search.audio), pair("--threads", search.threads.to_string())]);
        if let Some(people) = search.people {
            list.push(pair("--people", people.clamp(1, 50).to_string()));
        }
        if search.signatures {
            list.push(pair("--signatures", "1"));
        }
        let mut found = People::default();
        self.run("turns", list, cancel, &mut |line| match line {
            Line::Progress { percent } => progress(percent.min(100)),
            Line::Turn(turn) if turn.from < turn.to && turn.who < 1_000 => found.turns.push(turn),
            Line::Voice { who, signature } if who < 1_000 => {
                if found.signatures.len() <= who {
                    found.signatures.resize(who + 1, None);
                }
                found.signatures[who] = Some(signature).filter(|list| list.iter().all(|value| value.is_finite()));
            }
            _ => {}
        })?;
        found.signatures.resize(found.count(), None);
        Ok(found)
    }

    /// Takes the noise out of a voice: 48 kHz, one channel, 32-bit floats, in and out. `limit` is how much of the noise can go, in
    /// decibels, and zero is all of it.
    pub fn clean(
        &self,
        audio: &Path,
        out: &Path,
        limit: u8,
        threads: usize,
        cancel: &AtomicBool,
        progress: &mut dyn FnMut(u8),
    ) -> Result<()> {
        let list = vec![
            pair("--model", &self.clean),
            pair("--audio", audio),
            pair("--out", out),
            pair("--limit", limit.to_string()),
            pair("--threads", threads.to_string()),
        ];
        self.run("clean", list, cancel, &mut |line| {
            if let Line::Progress { percent } = line {
                progress(percent.min(100));
            }
        })
    }

    /// Separates the voice from everything else: 44.1 kHz, two channels, 32-bit floats. `models` are the one of the voice and the one of
    /// the rest, and `outs` where each one goes.
    pub fn separate(
        &self,
        models: [&Path; 2],
        audio: &Path,
        outs: [&Path; 2],
        threads: usize,
        cancel: &AtomicBool,
        progress: &mut dyn FnMut(u8),
    ) -> Result<()> {
        let list = vec![
            pair("--voice", models[0]),
            pair("--rest", models[1]),
            pair("--audio", audio),
            pair("--out", outs[0]),
            pair("--out-rest", outs[1]),
            pair("--threads", threads.to_string()),
        ];
        self.run("separate", list, cancel, &mut |line| {
            if let Line::Progress { percent } = line {
                progress(percent.min(100));
            }
        })
    }

    /// What is heard in each five seconds, from the surest to the least. The sound is as the one of [`Search`].
    pub fn listen(
        &self,
        audio: &Path,
        threads: usize,
        cancel: &AtomicBool,
        progress: &mut dyn FnMut(u8),
    ) -> Result<Vec<Noise>> {
        let list = vec![
            pair("--model", &self.sounds),
            pair("--labels", &self.labels),
            pair("--audio", audio),
            pair("--threads", threads.to_string()),
        ];
        let mut found = Vec::new();
        self.run("listen", list, cancel, &mut |line| match line {
            Line::Progress { percent } => progress(percent.min(100)),
            Line::Event(noise) => found.push(noise),
            _ => {}
        })?;
        Ok(found)
    }

    fn run(&self, what: &str, list: Vec<[OsString; 2]>, cancel: &AtomicBool, take: &mut dyn FnMut(Line)) -> Result<()> {
        if !self.program.is_file() {
            return Err(VoiceError::ProgramMissing);
        }
        let words: Vec<_> = std::iter::once(what.into()).chain(list.into_iter().flatten()).collect();
        let mut reader = Reader::default();
        let ran = stream(&self.program, &words, LIMITS, cancel, |piece| reader.take(piece, take));
        // What the program said of itself is worth more than how it ended.
        match (reader.problem, ran) {
            (Some(problem), _) => Err(problem),
            (_, Err(ProcessError::Cancelled)) => Err(VoiceError::Cancelled),
            (_, Err(ProcessError::TimedOut)) => Err(VoiceError::TimedOut),
            (_, Err(ProcessError::TooMuchOutput)) => Err(VoiceError::Unexpected("too much output")),
            (_, Err(ProcessError::Io(_))) => Err(VoiceError::Unexpected("the program did not start")),
            (_, Ok(())) if reader.end => Ok(()),
            _ => Err(VoiceError::Crashed),
        }
    }
}

/// The program open while people speak, to know who each voice is.
pub struct Knower {
    talk: Talk,
    next: u32,
}

impl Voices {
    pub fn know(&self, model: &Path, threads: usize) -> Result<Knower> {
        if !self.program.is_file() {
            return Err(VoiceError::ProgramMissing);
        }
        let list: Vec<_> =
            [pair("--voices", model), pair("--threads", threads.to_string())].into_iter().flatten().collect();
        let words: Vec<_> = std::iter::once("know".into()).chain(list).collect();
        let talk =
            Talk::start(&self.program, &words).map_err(|_| VoiceError::Unexpected("the program did not start"))?;
        let knower = Knower { talk, next: 0 };
        match knower.line()? {
            Line::Ready => Ok(knower),
            _ => Err(VoiceError::Unexpected("a line that is not ours")),
        }
    }
}

impl Knower {
    fn line(&self) -> Result<Line> {
        let line = self.talk.line(Duration::from_secs(60)).map_err(|_| VoiceError::Crashed)?;
        match serde_json::from_slice(&line.ok_or(VoiceError::TimedOut)?) {
            Ok(Line::Problem { .. }) => Err(VoiceError::Model),
            Ok(line) => Ok(line),
            Err(_) => Err(VoiceError::Unexpected("a line that is not ours")),
        }
    }

    /// The signature of who speaks in this piece: 16 kHz, one channel. None is that it is too short to know.
    pub fn signature(&mut self, samples: &[i16]) -> Result<Option<Vec<f32>>> {
        self.next = self.next.wrapping_add(1);
        let count = u32::try_from(samples.len()).map_err(|_| VoiceError::Audio)?;
        let mut bytes: Vec<u8> =
            [0x4C45_5543, self.next, count, 0].iter().flat_map(|number: &u32| number.to_le_bytes()).collect();
        bytes.extend(samples.iter().flat_map(|sample| sample.to_le_bytes()));
        self.talk.give(&bytes).map_err(|_| VoiceError::Crashed)?;
        loop {
            if let Line::Voice { who, signature } = self.line()?
                && who == self.next as usize
            {
                return Ok(
                    Some(signature).filter(|list| !list.is_empty() && list.iter().all(|value| value.is_finite()))
                );
            }
        }
    }
}

/// The people of something live. Each voice is one that was already heard, or someone new.
#[derive(Debug, Default)]
pub struct Faces {
    /// The sum of what was heard of each one.
    known: Vec<Vec<f32>>,
}

/// A piece of one sentence says less of a voice than minutes of it, so less is asked.
const NEAR: f32 = 0.45;

impl Faces {
    pub fn who(&mut self, signature: &[f32]) -> usize {
        let near = self.known.iter().map(|one| alike(one, signature)).enumerate();
        let best = near.max_by(|a, b| a.1.total_cmp(&b.1)).filter(|(_, how)| *how >= NEAR);
        // More than this many people in a room is one voice that was not understood.
        let place = match best {
            Some((place, _)) => place,
            None if self.known.len() < 12 => {
                self.known.push(vec![0.0; signature.len()]);
                self.known.len() - 1
            }
            None => return 0,
        };
        let size = signature.iter().map(|value| value * value).sum::<f32>().sqrt().max(1e-6);
        self.known[place].iter_mut().zip(signature).for_each(|(sum, value)| *sum += value / size);
        place
    }
}

fn pair(name: &str, value: impl Into<OsString>) -> [OsString; 2] {
    [name.into(), value.into()]
}

/// Puts the pieces back in lines. The first thing that is not understood ends the conversation.
#[derive(Default)]
struct Reader {
    rest: Vec<u8>,
    end: bool,
    problem: Option<VoiceError>,
}

impl Reader {
    fn take(&mut self, piece: &[u8], take: &mut dyn FnMut(Line)) {
        self.rest.extend_from_slice(piece);
        while let Some(at) = self.rest.iter().position(|byte| *byte == b'\n') {
            let line: Vec<u8> = self.rest.drain(..=at).collect();
            if self.problem.is_some() {
                continue;
            }
            match serde_json::from_slice(&line) {
                Ok(Line::End) => self.end = true,
                Ok(Line::Problem { code }) => {
                    self.problem = Some(match code.as_str() {
                        "model" => VoiceError::Model,
                        "audio" => VoiceError::Audio,
                        "memory" => VoiceError::Memory,
                        "disk" => VoiceError::Disk,
                        _ => VoiceError::Unexpected("the program refused"),
                    });
                }
                Ok(line) => take(line),
                Err(_) => self.problem = Some(VoiceError::Unexpected("a line that is not ours")),
            }
        }
        if self.rest.len() > LONGEST_LINE {
            self.rest.clear();
            self.problem.get_or_insert(VoiceError::Unexpected("a line without an end"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &[u8], size: usize) -> (usize, Reader) {
        let (mut count, mut reader) = (0, Reader::default());
        text.chunks(size).for_each(|piece| reader.take(piece, &mut |_| count += 1));
        (count, reader)
    }

    #[test]
    fn lines_cut_anywhere_say_the_same_and_what_is_not_ours_is_a_problem() {
        let text = b"{\"kind\":\"progress\",\"percent\":9}\n{\"kind\":\"turn\",\"from\":1,\"to\":9,\"who\":0}\n{\"kind\":\"end\"}\n";
        for size in [1, 7, 500] {
            let (count, reader) = read(text, size);
            assert_eq!((count, reader.end, reader.problem), (2, true, None), "{size}");
        }
        assert_eq!(read(b"hello\n", 9).1.problem, Some(VoiceError::Unexpected("a line that is not ours")));
        assert_eq!(read(b"{\"kind\":\"problem\",\"code\":\"disk\"}\n", 9).1.problem, Some(VoiceError::Disk));
        assert!(read(&vec![b'a'; LONGEST_LINE + 1], 4096).1.problem.is_some());
    }

    #[test]
    fn a_voice_is_like_itself_and_not_like_another() {
        assert!(alike(&[1.0, 2.0], &[2.0, 4.0]) > 0.999);
        assert!(alike(&[1.0, 0.0], &[0.0, 1.0]).abs() < 0.001);
        assert_eq!((alike(&[], &[]), alike(&[1.0], &[1.0, 2.0]), alike(&[0.0], &[1.0])), (0.0, 0.0, 0.0));
    }

    #[test]
    fn a_voice_that_comes_back_is_the_same_person() {
        let mut faces = Faces::default();
        let (ana, rui) = ([1.0, 0.1, 0.0], [0.0, 1.0, 0.2]);
        assert_eq!([faces.who(&ana), faces.who(&rui), faces.who(&[0.8, 0.3, 0.1]), faces.who(&rui)], [0, 1, 0, 1]);
    }

    #[test]
    fn a_missing_program_is_said_and_nothing_starts() {
        let nowhere = PathBuf::from("nowhere");
        let voices = Voices {
            program: nowhere.clone(),
            segments: nowhere.clone(),
            clean: nowhere.clone(),
            sounds: nowhere.clone(),
            labels: nowhere.clone(),
        };
        let answer = voices.listen(&nowhere, 1, &AtomicBool::new(false), &mut |_| {});
        assert_eq!(answer, Err(VoiceError::ProgramMissing));
    }
}
