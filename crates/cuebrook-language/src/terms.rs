use serde::Serialize;

use crate::Pair;

/// A term that the translation should have, and does not.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Missing {
    pub from: String,
    pub to: String,
}

fn lower(text: &str) -> Vec<(usize, char)> {
    // Each letter keeps the place it had, because some change their size when they become small.
    text.char_indices().flat_map(|(at, c)| c.to_lowercase().map(move |c| (at, c))).collect()
}

/// Languages that do not put spaces between words. There, any place is the start of a word.
fn joined(c: char) -> bool {
    matches!(u32::from(c), 0x0E00..=0x0EFF | 0x1000..=0x109F | 0x1780..=0x17FF | 0x3040..=0x30FF | 0x3400..=0x9FFF | 0xAC00..=0xD7AF)
}

/// Where a term is said, as whole words and with any capitals.
pub fn find(text: &str, term: &str) -> Option<(usize, usize)> {
    let term: Vec<char> = term.trim().to_lowercase().chars().collect();
    let letters = lower(text);
    let edge = |a: Option<char>, b: char| a.is_none_or(|a| !a.is_alphanumeric() || !b.is_alphanumeric() || joined(b));
    (!term.is_empty()).then_some(())?;
    (0..(letters.len() + 1).checked_sub(term.len())?).find_map(|start| {
        let end = start + term.len();
        let same = letters[start..end].iter().map(|(_, c)| c).eq(term.iter());
        let before = start.checked_sub(1).map(|at| letters[at].1);
        let after = letters.get(end).map(|(_, c)| *c);
        (same && edge(before, term[0]) && edge(after, term[term.len() - 1]))
            .then(|| (letters[start].0, letters.get(end).map_or(text.len(), |(at, _)| *at)))
    })
}

/// The terms of the glossary that were said and did not come out as they should. An inflection of the term is accepted when it starts
/// the same way, because languages change the end of the words.
pub fn missing(source: &str, translation: &str, pairs: &[Pair]) -> Vec<Missing> {
    let written = translation.to_lowercase();
    let there = |to: &str| {
        let to = to.trim().to_lowercase();
        let letters = to.chars().count();
        let stem: String = to.chars().take(if letters > 5 { letters - 2 } else { letters }).collect();
        written.contains(&stem)
    };
    pairs
        .iter()
        .filter(|pair| find(source, &pair.from).is_some() && !there(&pair.to))
        .map(|pair| Missing { from: pair.from.clone(), to: pair.to.clone() })
        .collect()
}

/// Puts the right spelling in the place of each wrong one. Only spellings that a person wrote in a glossary are changed.
pub fn prefer(text: &str, right: &str, wrong: &[String]) -> String {
    let mut out = text.to_owned();
    for wrong in wrong.iter().filter(|wrong| wrong.trim() != right) {
        let (mut done, mut rest) = (String::new(), out);
        while let Some((from, to)) = find(&rest, wrong) {
            done.push_str(&rest[..from]);
            done.push_str(right);
            rest = rest[to..].to_owned();
        }
        out = done + &rest;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_term_is_found_as_a_word_and_not_inside_another() {
        for (text, term, found) in [
            ("The Bank of England", "bank", true),
            ("The bankers left", "bank", false),
            ("ÁGUA e pão", "água", true),
            ("我去北京大学", "北京", true),
            ("AI", "ai", true),
            ("said", "ai", false),
            ("", "ai", false),
            ("anything", " ", false),
        ] {
            assert_eq!(find(text, term).is_some(), found, "{term} in {text}");
        }
        assert_eq!(find("İstanbul, ok", "ok").map(|(from, to)| &"İstanbul, ok"[from..to]), Some("ok"));
    }

    #[test]
    fn a_term_that_was_not_respected_is_listed() {
        let pairs = [("supply chain", "cadeia de suprimentos"), ("NATO", "OTAN"), ("river", "rio")]
            .map(|(from, to)| Pair { from: from.into(), to: to.into() });
        let missing = missing("NATO and the supply chain", "A Otan e a cadeia logística", &pairs);
        assert_eq!(missing, [Missing { from: "supply chain".into(), to: "cadeia de suprimentos".into() }]);
        assert!(super::missing("the river", "os rios", &pairs).is_empty());
    }

    #[test]
    fn only_the_wrong_spellings_of_the_glossary_change() {
        let wrong = ["CacheOS".to_owned(), "cachi os".to_owned()];
        assert_eq!(
            prefer("O CacheOS, o cachi OS e o CacheOSX.", "CachyOS", &wrong),
            "O CachyOS, o CachyOS e o CacheOSX."
        );
    }
}
