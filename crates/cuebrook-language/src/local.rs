use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

use cuebrook_core::base_language;
use cuebrook_engine::{EngineError, Result};

use crate::{Ask, Family, Job, Reply, Room, Translator, Writer, blocks, read_lines, request};

/// A translator on this computer.
pub struct LocalTranslator {
    pub writer: Writer,
    pub model: PathBuf,
    pub family: Family,
    pub threads: usize,
}

const CONTEXT: usize = 4_096;

impl Translator for LocalTranslator {
    fn external(&self) -> bool {
        false
    }

    fn translate(&self, job: &Job, cancel: &AtomicBool, hear: &mut dyn FnMut(usize, String)) -> Result<()> {
        match self.family {
            Family::Madlad => self.one_by_one(job, cancel, hear),
            _ => self.in_lines(job, cancel, hear),
        }
    }
}

impl LocalTranslator {
    fn room(&self) -> Room {
        Room { threads: self.threads, context: CONTEXT, vectors: false }
    }

    fn in_lines(&self, job: &Job, cancel: &AtomicBool, hear: &mut dyn FnMut(usize, String)) -> Result<()> {
        let list = blocks(job);
        let asks: Vec<_> = list
            .iter()
            .enumerate()
            .map(|(at, block)| {
                let asked = request(job, block, at.checked_sub(1).map(|last| &list[last]));
                let letters: usize = job.lines[block.shown.clone()].iter().map(String::len).sum();
                Ask::Write {
                    parts: self.family.ask(&asked.text, &asked.answer),
                    carry: asked.carry,
                    most: letters + 16 * block.shown.len() + 64,
                    grammar: asked.grammar,
                    temperature: 0.0,
                    live: false,
                }
            })
            .collect();
        let mut stopped = false;
        self.writer.ask(&self.model, &asks, self.room(), cancel, &mut |id, reply| {
            if let Reply::Text(text, _) = reply {
                let Some(block) = list.get(id) else { return };
                for (at, line) in read_lines(&text, block) {
                    hear(at, line);
                }
            }
            stopped = cancel.load(Ordering::Relaxed);
        })?;
        if stopped {
            return Err(EngineError::Cancelled);
        }
        Ok(())
    }

    fn one_by_one(&self, job: &Job, cancel: &AtomicBool, hear: &mut dyn FnMut(usize, String)) -> Result<()> {
        let missing: Vec<_> = (0..job.lines.len()).filter(|at| job.done.get(*at).is_none_or(Option::is_none)).collect();
        // It knows Portuguese, and not the one of each country.
        let to = base_language(&job.to);
        let asks: Vec<_> = missing
            .iter()
            .map(|at| Ask::Translate {
                text: format!("<2{to}> {}", job.lines[*at].replace(['<', '>', '\n'], " ")),
                most: job.lines[*at].len() + 64,
            })
            .collect();
        self.writer.ask(&self.model, &asks, self.room(), cancel, &mut |id, reply| {
            if let (Reply::Text(text, _), Some(at)) = (reply, missing.get(id)) {
                hear(*at, text.trim().to_owned());
            }
        })
    }
}
