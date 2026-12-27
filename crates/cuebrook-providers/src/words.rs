use cuebrook_engine::{Passage, Word};

const PAUSE: u64 = 700;
const LONGEST: u64 = 12_000;

/// Puts words together in passages that can be read: a sentence, or less when it is long or has a pause in the middle.
pub(crate) fn passages(words: Vec<Word>) -> Vec<Passage> {
    let mut out: Vec<Passage> = Vec::new();
    let mut open: Vec<Word> = Vec::new();
    for word in words {
        if let (Some(first), Some(last)) = (open.first(), open.last()) {
            let ended = last.text.trim_end().ends_with(['.', '?', '!', '…', '。', '？', '！']);
            if ended || word.from > last.to + PAUSE || word.to > first.from + LONGEST {
                out.extend(close(&mut open));
            }
        }
        open.push(word);
    }
    out.extend(close(&mut open));
    out
}

fn close(open: &mut Vec<Word>) -> Option<Passage> {
    let words = std::mem::take(open);
    let (from, to) = (words.first()?.from, words.iter().map(|word| word.to).max()?);
    // As the local engine writes them: each word brings the space before it.
    Some(Passage {
        from,
        to,
        text: words.iter().map(|word| word.text.as_str()).collect(),
        silence: 0.0,
        words,
        language: None,
    })
}

/// Seconds in a number to milliseconds after the start of the piece, and never after its end.
pub(crate) fn at(seconds: f64, from: u64, to: u64) -> u64 {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "it is limited on both sides")]
    let ms = (seconds.clamp(0.0, 1e9) * 1000.0).round() as u64;
    (from + ms).min(to)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_become_sentences() {
        let word = |text: &str, from| Word { text: format!(" {text}"), from, to: from + 300, confidence: 0.9 };
        let list = vec![word("A", 0), word("água", 300), word("subiu.", 600), word("E", 950), word("ninguém", 3_000)];
        let texts: Vec<_> = passages(list).into_iter().map(|one| (one.text, one.from, one.to)).collect();
        assert_eq!(
            texts,
            [(" A água subiu.".into(), 0, 900), (" E".into(), 950, 1_250), (" ninguém".into(), 3_000, 3_300)]
        );
        assert!(passages(Vec::new()).is_empty());
        let long = (0..100).map(|n| word("a", n * 300)).collect();
        assert!(passages(long).iter().all(|one| one.to - one.from <= LONGEST));
        assert_eq!(
            (at(1.5, 100, 9_000), at(-1.0, 100, 9_000), at(f64::NAN, 100, 9_000), at(99.0, 100, 9_000)),
            (1_600, 100, 100, 9_000)
        );
    }
}
