use std::sync::atomic::AtomicBool;

use crate::{Abilities, Engine, EngineError, Heard, Request, Result};

/// The fast engine, with the sure one behind it. When a video card gives up in the middle, the text goes on from the last passage.
pub struct Careful {
    pub fast: Box<dyn Engine>,
    pub sure: Box<dyn Engine>,
    /// Told when the fast one fell, so it is not trusted next time.
    pub fell: Box<dyn Fn() + Send + Sync>,
}

impl Engine for Careful {
    fn abilities(&self) -> Abilities {
        self.sure.abilities()
    }

    fn transcribe(
        &self,
        request: &Request,
        cancel: &AtomicBool,
        hear: &mut dyn FnMut(Heard),
    ) -> Result<Option<String>> {
        let mut last = request.offset;
        let answer = self.fast.transcribe(request, cancel, &mut |heard| {
            if let Heard::Passage(passage) = &heard {
                last = last.max(passage.to);
            }
            hear(heard);
        });
        match answer {
            // These are faults of the machine. The others would be the same on the processor.
            Err(EngineError::Crashed | EngineError::Memory | EngineError::Unexpected(_)) => {
                (self.fell)();
                self.sure.transcribe(&Request { offset: last, ..request.clone() }, cancel, hear)
            }
            other => other,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;
    use crate::Passage;

    /// Says one passage for each second until the end, or until it falls.
    struct Counter {
        until: u64,
        end: Result<Option<String>>,
    }

    impl Engine for Counter {
        fn abilities(&self) -> Abilities {
            Abilities { word_times: true, word_confidence: true, finds_language: true, resumes: true, external: false }
        }

        fn transcribe(&self, request: &Request, _: &AtomicBool, hear: &mut dyn FnMut(Heard)) -> Result<Option<String>> {
            for from in (request.offset..self.until).step_by(1000) {
                let (to, text) = (from + 1000, String::new());
                hear(Heard::Passage(Passage { from, to, text, silence: 0.0, words: Vec::new(), language: None }));
            }
            self.end.clone()
        }
    }

    fn run(end: Result<Option<String>>) -> (Result<Option<String>>, Vec<u64>, usize) {
        let falls = Arc::new(AtomicUsize::new(0));
        let count = Arc::clone(&falls);
        let careful = Careful {
            fast: Box::new(Counter { until: 3_000, end }),
            sure: Box::new(Counter { until: 6_000, end: Ok(Some("pt".into())) }),
            fell: Box::new(move || {
                count.fetch_add(1, Ordering::SeqCst);
            }),
        };
        let request = Request {
            model: "".into(),
            audio: "".into(),
            voice: None,
            language: None,
            many: None,
            prompt: String::new(),
            threads: 1,
            beam: 1,
            offset: 1_000,
        };
        let mut starts = Vec::new();
        let answer = careful.transcribe(&request, &AtomicBool::new(false), &mut |heard| {
            if let Heard::Passage(passage) = heard {
                starts.push(passage.from);
            }
        });
        (answer, starts, falls.load(Ordering::SeqCst))
    }

    #[test]
    fn a_card_that_falls_is_followed_from_where_it_stopped() {
        for fault in [EngineError::Crashed, EngineError::Memory, EngineError::Unexpected("inference")] {
            assert_eq!(run(Err(fault)), (Ok(Some("pt".into())), vec![1_000, 2_000, 3_000, 4_000, 5_000], 1));
        }
    }

    #[test]
    fn what_is_not_a_fault_of_the_card_is_told_at_once() {
        for end in [Err(EngineError::Cancelled), Err(EngineError::Audio), Ok(None)] {
            assert_eq!(run(end.clone()), (end, vec![1_000, 2_000], 0));
        }
    }
}
