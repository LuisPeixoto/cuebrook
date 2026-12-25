/// Lower case, with no punctuation: how a text is compared, never how it is kept.
fn words(text: &str) -> Vec<String> {
    let plain: String =
        text.chars().map(|c| if c.is_alphanumeric() || c == '\'' { c } else { ' ' }).collect::<String>().to_lowercase();
    plain.split_whitespace().map(str::to_owned).collect()
}

/// The word error rate: words missing, extra or changed, for each word that was said. Zero is perfect, and it can pass one.
#[allow(clippy::cast_precision_loss, reason = "a text has fewer words than the numbers a float counts")]
pub fn word_errors(said: &str, written: &str) -> f64 {
    let (said, written) = (words(said), words(written));
    if said.is_empty() {
        return if written.is_empty() { 0.0 } else { 1.0 };
    }
    let mut row: Vec<usize> = (0..=written.len()).collect();
    for (i, wanted) in said.iter().enumerate() {
        let mut corner = row[0];
        row[0] = i + 1;
        for (j, found) in written.iter().enumerate() {
            let changed = corner + usize::from(wanted != found);
            corner = row[j + 1];
            row[j + 1] = changed.min(corner + 1).min(row[j] + 1);
        }
    }
    row[written.len()] as f64 / said.len() as f64
}

/// Whether an acceleration can be trusted, after it transcribed the sample. The smallest model gets it right, so a fifth of the
/// words wrong is not a small model: it is a driver that computes wrong.
pub fn proves(sample: &str, written: &str) -> bool {
    word_errors(sample, written) <= 0.2
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_counts_words_and_not_punctuation() {
        assert_eq!(word_errors("A ponte velha foi fechada.", "a ponte velha, foi fechada"), 0.0);
        assert_eq!(word_errors("a b c d", "a x c d"), 0.25);
        assert_eq!(word_errors("a b c d", "a b c"), 0.25);
        assert_eq!(word_errors("a b", "a b c d"), 1.0);
        assert_eq!((word_errors("", ""), word_errors("", "a"), word_errors("a", "")), (0.0, 1.0, 1.0));
    }

    #[test]
    fn the_text_a_wrong_driver_gave_does_not_pass() {
        let sample = "And so my fellow Americans ask not what your country can do for you";
        assert!(proves(sample, "And so, my fellow Americans, ask not what your country can do for you."));
        assert!(!proves(sample, "can, ( ( ( ( ( ( of of"));
        assert!(!proves(sample, ""));
    }
}
