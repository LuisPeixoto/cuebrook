//! Transcription while people speak: a Whisper that stays open, and who decides which piece of the sound it hears next.

use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use cuebrook_process::Talk;

use crate::worker::{Line, problem_of};
use crate::{EngineError, Passage, Result, Worker, context};

const RATE: usize = 16_000;
/// Samples in a tenth of a second. The sound is looked at in stretches of this size.
const STEP: usize = RATE / 10;
/// A sentence ends when nobody speaks for this long, in steps.
const PAUSE: usize = 7;
/// What stays around the speech, so no word loses its start or its end.
const AROUND: usize = 3;
/// More than this does not fit in one look of the model, and it is cut where it is most silent.
const LONGEST: usize = 250;

#[derive(Debug, Clone)]
pub struct LiveAsk {
    pub model: PathBuf,
    pub language: Option<String>,
    pub prompt: String,
    pub threads: usize,
    pub beam: usize,
}

/// A Whisper that stays open.
pub struct Listener {
    talk: Talk,
    next: u32,
}

/// How long a model can take to be read, and a piece to be heard. A computer that needs more than this is not live.
const PATIENCE: Duration = Duration::from_secs(180);

impl Listener {
    pub fn start(worker: &Worker, ask: &LiveAsk, cancel: &AtomicBool) -> Result<Self> {
        if !worker.program.is_file() {
            return Err(EngineError::ProgramMissing);
        }
        let mut list: Vec<OsString> = vec!["--live".into(), "--model".into(), ask.model.clone().into()];
        let mut add = |name: &str, value: String| list.extend([name.into(), value.into()]);
        add("--threads", ask.threads.to_string());
        add("--beam", ask.beam.to_string());
        if let Some(language) = &ask.language {
            add("--language", language.clone());
        }
        let context = context(&ask.prompt, ask.language.as_deref());
        if !context.is_empty() {
            add("--prompt", context);
        }
        if worker.gpu {
            list.push("--gpu".into());
        }
        let talk =
            Talk::start(&worker.program, &list).map_err(|_| EngineError::Unexpected("the program did not start"))?;
        let mut one = Self { talk, next: 0 };
        while !matches!(one.line(cancel)?, Line::Ready) {}
        Ok(one)
    }

    fn line(&mut self, cancel: &AtomicBool) -> Result<Line> {
        let start = Instant::now();
        loop {
            if cancel.load(Ordering::Relaxed) {
                return Err(EngineError::Cancelled);
            }
            if start.elapsed() > PATIENCE {
                return Err(EngineError::TimedOut);
            }
            let Some(line) = self.talk.line(Duration::from_millis(100)).map_err(|_| EngineError::Crashed)? else {
                continue;
            };
            return match serde_json::from_str(&String::from_utf8_lossy(&line)) {
                Ok(Line::Problem { code }) => Err(problem_of(&code)),
                Ok(line) => Ok(line),
                Err(_) => Err(EngineError::Unexpected("a line that is not ours")),
            };
        }
    }

    /// Hears one piece. `whole` is when nothing more will be added to it. The times are from its start.
    pub fn hear(&mut self, samples: &[i16], whole: bool, cancel: &AtomicBool) -> Result<(Vec<Passage>, String)> {
        self.next = self.next.wrapping_add(1);
        let count = u32::try_from(samples.len()).map_err(|_| EngineError::Audio)?;
        let head = [0x4C45_5543, self.next, count, u32::from(whole)];
        let mut bytes: Vec<u8> = head.iter().flat_map(|number| number.to_le_bytes()).collect();
        bytes.extend(samples.iter().flat_map(|sample| sample.to_le_bytes()));
        self.talk.give(&bytes).map_err(|_| EngineError::Crashed)?;
        let mut found = Vec::new();
        loop {
            match self.line(cancel)? {
                Line::Passage(passage) => found.push(passage),
                Line::Heard { id, language } if id == self.next => return Ok((found, language)),
                _ => {}
            }
        }
    }
}

/// A stretch of the sound for the model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Piece {
    /// Where it starts, in milliseconds of the recording.
    pub from: u64,
    pub samples: Vec<i16>,
    /// The sentence is over, and this is the last time that it is heard.
    pub whole: bool,
}

/// Decides what is heard next. A sentence that is still being said is heard again and again, longer each time; when a pause ends it, it is heard
/// for the last time and leaves.
pub struct Cutter {
    /// How much has to be new for the sentence to be heard again, in steps.
    interval: usize,
    samples: Vec<i16>,
    /// The volume of each step of what is here, in decibels.
    levels: Vec<f32>,
    /// The step of the recording where what is here starts.
    start: usize,
    /// How low the room is.
    floor: f32,
    looked: usize,
}

impl Cutter {
    pub fn new(interval: Duration) -> Self {
        let interval = usize::try_from(interval.as_millis() / 100).unwrap_or(30).clamp(5, 100);
        Self { interval, samples: Vec::new(), levels: Vec::new(), start: 0, floor: -60.0, looked: 0 }
    }

    pub fn add(&mut self, samples: &[i16]) {
        self.samples.extend_from_slice(samples);
        while (self.levels.len() + 1) * STEP <= self.samples.len() {
            let at = self.levels.len() * STEP;
            #[allow(clippy::cast_precision_loss, reason = "a tenth of a second")]
            let power =
                self.samples[at..at + STEP].iter().map(|value| f32::from(*value).powi(2)).sum::<f32>() / STEP as f32;
            let level = 10.0 * (power / 32_768.0_f32.powi(2)).max(1e-10).log10();
            // It follows a lower one at once, and a higher one slowly: a room that gets louder is known in some seconds, and a voice is not a room.
            self.floor = if level < self.floor { level } else { self.floor + (level - self.floor).min(12.0) * 0.004 };
            self.levels.push(level);
        }
    }

    /// The moment until where the sound was given, in milliseconds.
    pub fn end(&self) -> u64 {
        (self.start + self.levels.len()) as u64 * 100
    }

    fn speaks(&self, level: f32) -> bool {
        level > (self.floor + 9.0).clamp(-55.0, -20.0)
    }

    fn drop_steps(&mut self, count: usize) {
        self.samples.drain(..count * STEP);
        self.levels.drain(..count);
        self.start += count;
        self.looked = 0;
    }

    fn piece(&self, to: usize, whole: bool) -> Piece {
        Piece { from: self.start as u64 * 100, samples: self.samples[..to * STEP].to_vec(), whole }
    }

    /// The next thing to hear, when there is one. `over` is when the recording ended, and what is left is whole.
    pub fn next(&mut self, over: bool) -> Option<Piece> {
        let voices: Vec<bool> = self.levels.iter().map(|level| self.speaks(*level)).collect();
        let first = voices.iter().position(|voice| *voice);
        let Some(first) = first else {
            // Nobody spoke. What is near the end can be the start of someone.
            let silent = self.levels.len().saturating_sub(AROUND);
            self.drop_steps(silent);
            return None;
        };
        if first > AROUND {
            self.drop_steps(first - AROUND);
            return self.next(over);
        }
        let last = voices.iter().rposition(|voice| *voice).unwrap_or(first);
        let silent = self.levels.len() - 1 - last;
        if silent >= PAUSE || over {
            let to = (last + 1 + AROUND).min(self.levels.len());
            let piece = self.piece(to, true);
            self.drop_steps(to);
            return Some(piece);
        }
        // After a pause in the middle, the sentence before it is over, although someone is already speaking again.
        let mut run = 0;
        for (at, voice) in voices.iter().enumerate().skip(first) {
            run = if *voice { 0 } else { run + 1 };
            if run >= PAUSE {
                let to = at + 1 - PAUSE + AROUND;
                let piece = self.piece(to, true);
                self.drop_steps(to);
                return Some(piece);
            }
        }
        if self.levels.len() >= LONGEST {
            let from = LONGEST - 80;
            let quietest =
                (from..LONGEST).min_by(|a, b| self.levels[*a].total_cmp(&self.levels[*b])).unwrap_or(LONGEST - 1);
            let piece = self.piece(quietest + 1, true);
            self.drop_steps(quietest + 1);
            return Some(piece);
        }
        if self.levels.len() >= self.looked + self.interval {
            self.looked = self.levels.len();
            return Some(self.piece(self.levels.len(), false));
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Seconds of voice, when it is more than zero, and of a room.
    fn sound(parts: &[f32]) -> Vec<i16> {
        let mut out: Vec<i16> = Vec::new();
        for part in parts {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "some seconds")]
            let count = (part.abs() * 16_000.0) as usize;
            let high = if *part > 0.0 { 6_000 } else { 30 };
            out.extend((0..count).map(|at| if at % 40 < 20 { high } else { -high }));
        }
        out
    }

    /// As it arrives: a tenth of a second at a time, and looking after each one.
    fn run(parts: &[f32], interval: u64) -> Vec<(u64, u64, bool)> {
        let mut cutter = Cutter::new(Duration::from_millis(interval));
        let mut out = Vec::new();
        let mut keep = |piece: Piece| out.push((piece.from, piece.from + piece.samples.len() as u64 / 16, piece.whole));
        for step in sound(parts).chunks(STEP) {
            cutter.add(step);
            while let Some(piece) = cutter.next(false) {
                keep(piece);
            }
        }
        while let Some(piece) = cutter.next(true) {
            keep(piece);
        }
        out
    }

    #[test]
    fn a_sentence_is_heard_as_it_grows_and_leaves_with_the_pause() {
        let found = run(&[-2.0, 3.0, -1.5, 1.0, -0.2], 1_000);
        let whole: Vec<_> = found.iter().filter(|one| one.2).copied().collect();
        assert_eq!(whole, [(1_700, 5_300, true), (6_200, 7_700, true)], "{found:?}");
        let first: Vec<_> = found.iter().take_while(|one| !one.2).map(|one| one.1 - one.0).collect();
        assert_eq!(first, [1_000, 2_000, 3_000], "each look is longer than the one before");
    }

    #[test]
    fn silence_asks_for_nothing_and_someone_who_never_stops_is_cut() {
        assert!(run(&[-30.0], 1_000).is_empty());
        let long: Vec<_> = run(&[60.0], 3_000).into_iter().filter(|one| one.2).collect();
        assert!(long.len() >= 3 && long.iter().all(|one| one.1 - one.0 <= 25_000), "{long:?}");
        assert!(long.windows(2).all(|pair| pair[0].1 == pair[1].0), "nothing is lost between two pieces: {long:?}");
        assert_eq!(long.last().unwrap().1, 60_000);
    }

    #[test]
    fn who_was_slow_finds_each_sentence_apart() {
        let mut cutter = Cutter::new(Duration::from_secs(1));
        cutter.add(&sound(&[-1.0, 2.0, -1.0, 2.0, -1.0, 2.0]));
        let mut found = Vec::new();
        while let Some(piece) = cutter.next(false) {
            found.push((piece.from, piece.whole));
        }
        assert_eq!(found, [(700, true), (3_700, true), (6_700, false)]);
        assert_eq!(cutter.end(), 9_000);
    }
}
