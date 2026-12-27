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

/// A text ready to be looked in many times.
pub struct Looked<'a> {
    text: &'a str,
    letters: Vec<(usize, char)>,
}

impl<'a> Looked<'a> {
    pub fn new(text: &'a str) -> Self {
        Self { text, letters: lower(text) }
    }

    /// Every place where a term is said, as whole words and with any capitals.
    pub fn all(&self, term: &str) -> Vec<(usize, usize)> {
        let term: Vec<char> = term.trim().to_lowercase().chars().collect();
        let (mut out, mut from) = (Vec::new(), 0);
        while let Some(start) = self.next(&term, from) {
            let end = start + term.len();
            out.push((self.letters[start].0, self.letters.get(end).map_or(self.text.len(), |(at, _)| *at)));
            from = end;
        }
        out
    }

    fn next(&self, term: &[char], from: usize) -> Option<usize> {
        let first = *term.first()?;
        let letters = &self.letters;
        let edge =
            |a: Option<char>, b: char| a.is_none_or(|a| !a.is_alphanumeric() || !b.is_alphanumeric() || joined(b));
        (from..(letters.len() + 1).checked_sub(term.len())?).find(|start| {
            if letters[*start].1 != first {
                return false;
            }
            let end = start + term.len();
            letters[*start..end].iter().map(|(_, c)| c).eq(term.iter())
                && edge(start.checked_sub(1).map(|at| letters[at].1), first)
                && edge(letters.get(end).map(|(_, c)| *c), term[term.len() - 1])
        })
    }
}

/// Where a term is said, as whole words and with any capitals.
pub fn find(text: &str, term: &str) -> Option<(usize, usize)> {
    Looked::new(text).all(term).into_iter().next()
}

/// The terms of the glossary that were said and did not come out as they should. An inflection of the term is accepted when it starts
/// the same way, because languages change the end of the words.
pub fn missing(source: &str, translation: &str, pairs: &[Pair]) -> Vec<Missing> {
    let written = translation.to_lowercase();
    let said = Looked::new(source);
    let there = |to: &str| {
        let to = to.trim().to_lowercase();
        let letters = to.chars().count();
        let stem: String = to.chars().take(if letters > 5 { letters - 2 } else { letters }).collect();
        written.contains(&stem)
    };
    pairs
        .iter()
        .filter(|pair| !said.all(&pair.from).is_empty() && !there(&pair.to))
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
