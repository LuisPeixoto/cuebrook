use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

use cuebrook_core::base_language;
use cuebrook_engine::{EngineError, Result};

use crate::{Ask, Family, Job, OpenWriter, Reply, Room, Translator, Writer, blocks, read_lines, request};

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
        let mut ask = |asks: &[Ask], hear: &mut dyn FnMut(usize, Reply)| {
            self.writer.ask(&self.model, asks, self.room(), cancel, hear)
        };
        translate(self.family, job, cancel, &mut ask, hear)
    }
}

/// The same translator, with its model open, for what is said now.
pub struct LiveTranslator {
    writer: OpenWriter,
    family: Family,
}

impl LiveTranslator {
    pub fn translate(&mut self, job: &Job, cancel: &AtomicBool, hear: &mut dyn FnMut(usize, String)) -> Result<()> {
        let family = self.family;
        let mut ask = |asks: &[Ask], hear: &mut dyn FnMut(usize, Reply)| self.writer.ask(asks, cancel, hear);
        translate(family, job, cancel, &mut ask, hear)
    }
}

/// Who gives requests to a model and hands over its answers.
type Asks<'a> = dyn FnMut(&[Ask], &mut dyn FnMut(usize, Reply)) -> Result<()> + 'a;

fn translate(
    family: Family,
    job: &Job,
    cancel: &AtomicBool,
    ask: &mut Asks<'_>,
    hear: &mut dyn FnMut(usize, String),
) -> Result<()> {
    match family {
        Family::Madlad => one_by_one(job, ask, hear),
        _ => in_lines(family, job, cancel, ask, hear),
    }
}

impl LocalTranslator {
    fn room(&self) -> Room {
        Room { threads: self.threads, context: CONTEXT, vectors: false }
    }

    /// Reads the model once, for many small texts.
    pub fn open(&self) -> Result<LiveTranslator> {
        Ok(LiveTranslator { writer: self.writer.open(&self.model, self.room())?, family: self.family })
    }
}

fn in_lines(
    family: Family,
    job: &Job,
    cancel: &AtomicBool,
    ask: &mut Asks<'_>,
    hear: &mut dyn FnMut(usize, String),
) -> Result<()> {
    let list = blocks(job);
    let asks: Vec<_> = list
        .iter()
        .enumerate()
        .map(|(at, block)| {
            let asked = request(job, block, at.checked_sub(1).map(|last| &list[last]));
            let letters: usize = job.lines[block.shown.clone()].iter().map(String::len).sum();
            Ask::Write {
                parts: family.ask(&asked.text, &asked.answer),
                carry: asked.carry,
                most: letters + 16 * block.shown.len() + 64,
                grammar: asked.grammar,
                temperature: 0.0,
                live: false,
            }
        })
        .collect();
    let mut stopped = false;
    ask(&asks, &mut |id, reply| {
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

fn one_by_one(job: &Job, ask: &mut Asks<'_>, hear: &mut dyn FnMut(usize, String)) -> Result<()> {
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
    ask(&asks, &mut |id, reply| {
        if let (Reply::Text(text, _), Some(at)) = (reply, missing.get(id)) {
            hear(*at, text.trim().to_owned());
        }
    })
}
