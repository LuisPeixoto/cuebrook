//! What can be told about a text by reading it, with no model: questions and their answers, and words that were translated in more than
//! one way.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use serde::{Deserialize, Serialize};

use crate::Segment;
use crate::review::plain;

/// What a passage is in the recording. It says how something was said, and never if it is right.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Speech {
    /// Someone tells what happened.
    Narration,
    /// Someone says what another person said.
    Direct,
    /// The words of someone else, as they were.
    Quote,
    Question,
    Answer,
    /// An opinion, that is of who speaks.
    Comment,
}

fn asks(segment: &Segment) -> bool {
    segment.text.trim_end().trim_end_matches(['"', '”', '»']).ends_with(['?', '？', '؟'])
}

/// Each question with the passage that answers it, by their positions. The answer is of someone else, when it is known who speaks.
pub fn questions(segments: &[Segment]) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    for (at, one) in segments.iter().enumerate() {
        if !asks(one) {
            continue;
        }
        // The last of many questions in a row is the one that is answered.
        let answer = segments[at + 1..].iter().position(|next| match (one.speaker, next.speaker) {
            (Some(a), Some(b)) => a != b,
            _ => true,
        });
        let Some(answer) = answer.map(|more| at + 1 + more).filter(|answer| answer - at <= 3) else { continue };
        if !asks(&segments[answer]) && !segments[at + 1..answer].iter().any(asks) {
            out.push((at, answer));
        }
    }
    out
}

/// What the marks and the turns already say of each passage. The rest needs a model.
pub fn speech(segments: &[Segment], narrators: &[crate::SpeakerId]) -> Vec<Option<Speech>> {
    let pairs = questions(segments);
    let mut out: Vec<_> = segments
        .iter()
        .map(|one| {
            let text = one.text.trim();
            let whole = text.starts_with(['"', '“', '«'])
                && text.trim_end_matches(['.', ',', '!', '?']).ends_with(['"', '”', '»']);
            let part = text.contains('“') || text.contains('«') || text.matches('"').count() >= 2;
            match () {
                () if whole => Some(Speech::Quote),
                () if asks(one) => Some(Speech::Question),
                () if part => Some(Speech::Direct),
                () if one.speaker.is_some_and(|speaker| narrators.contains(&speaker)) => Some(Speech::Narration),
                () => None,
            }
        })
        .collect();
    for (_, answer) in pairs {
        out[answer].get_or_insert(Speech::Answer);
    }
    out
}

/// A word of the original with the ways it was translated, and in how many passages.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Uneven {
    pub word: String,
    pub ways: Vec<(String, usize)>,
}

/// The start of a word, so its plural and its other endings count as the same.
fn root(word: &str) -> String {
    let letters: Vec<_> = plain(word).chars().collect();
    let keep = if letters.len() > 6 {
        letters.len() - 2
    } else if letters.len() > 4 {
        letters.len() - 1
    } else {
        letters.len()
    };
    letters[..keep].iter().collect()
}

/// Words of an original that have two translations that are never together: one in some passages, and the other in the rest. It counts where
/// words appear, and knows no language, so it can be wrong, and only a person changes something.
pub fn uneven(pairs: &[(&str, &str)]) -> Vec<Uneven> {
    type Places = HashMap<String, (BTreeSet<usize>, BTreeMap<String, usize>)>;
    let index = |side: &dyn Fn(usize) -> String| -> Places {
        let mut out = Places::new();
        for at in 0..pairs.len() {
            for word in side(at).split(|c: char| !c.is_alphanumeric() && c != '-') {
                if word.chars().count() >= 3 && !word.chars().any(char::is_numeric) {
                    let entry = out.entry(root(word)).or_default();
                    entry.0.insert(at);
                    *entry.1.entry(word.to_lowercase()).or_default() += 1;
                }
            }
        }
        out
    };
    let (source, target) = (index(&|at| pairs[at].0.to_owned()), index(&|at| pairs[at].1.to_owned()));
    let shown = |places: &Places, root: &str| -> String {
        let forms = &places[root].1;
        forms
            .iter()
            .max_by_key(|(word, count)| (**count, std::cmp::Reverse(word.len())))
            .map_or_else(String::new, |(word, _)| word.clone())
    };
    let mut out = Vec::new();
    for (word, (lines, _)) in &source {
        // A word in too many passages is one of the grammar, and in too few it proves nothing.
        if lines.len() < 5 || lines.len() * 4 > pairs.len().max(40) {
            continue;
        }
        // How much of the uses of the other word are for this one.
        let mut list: Vec<_> = target
            .iter()
            .filter_map(|(root, (places, _))| {
                let both = places.intersection(lines).count();
                (both >= 2 && both * 5 >= places.len() * 4).then_some((both, root, places))
            })
            .collect();
        // Between words that are always together, the longest says more.
        list.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| (b.1.len(), a.1).cmp(&(a.1.len(), b.1))));
        let Some((most, first, places)) = list.first() else { continue };
        let second = list[1..].iter().find(|(both, _, other)| {
            other.intersection(places).count() == 0 && both * 8 >= lines.len() && (most + both) * 5 >= lines.len() * 4
        });
        if let Some((both, second, _)) = second {
            out.push(Uneven {
                word: shown(&source, word),
                ways: vec![(shown(&target, first), *most), (shown(&target, second), *both)],
            });
        }
    }
    out.sort_by(|a, b| b.ways[0].1.cmp(&a.ways[0].1).then_with(|| a.word.cmp(&b.word)));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Origin, SpeakerId};

    #[test]
    fn a_question_finds_its_answer() {
        let (one, other) = (SpeakerId::new(), SpeakerId::new());
        let say =
            |who: Option<SpeakerId>, text: &str| Segment { speaker: who, ..Segment::new(0, 1, text, Origin::Machine) };
        let talk = [
            say(Some(one), "Você tem os nomes?"),
            say(Some(one), "Quem são eles?"),
            say(Some(other), "Tenho."),
            say(Some(other), "E você, quer saber?"),
            say(Some(one), "“Quero”, disse o prefeito."),
            say(Some(one), "“O rio não espera.”"),
            say(Some(one), "Foi assim."),
        ];
        assert_eq!(questions(&talk), [(1, 2), (3, 4)]);
        use Speech::*;
        assert_eq!(
            speech(&talk, &[]),
            [Some(Question), Some(Question), Some(Answer), Some(Question), Some(Direct), Some(Quote), None]
        );
        assert_eq!(speech(&talk, &[one])[6], Some(Narration));
        assert_eq!(questions(&[say(None, "Quem?"), say(None, "Eu.")]), [(0, 1)]);
        assert!(questions(&[say(None, "Quem?")]).is_empty() && questions(&[]).is_empty());
    }

    #[test]
    fn a_word_with_two_translations_is_found_and_one_with_one_is_not() {
        let mut lines = Vec::new();
        for at in 0..60 {
            let (source, target) = match at {
                0..=6 => (format!("The dam broke, part {at} of it"), "A represa rompeu nesse ponto".to_owned()),
                7..=9 => ("They built the dam again".to_owned(), "Eles fizeram a barragem outra vez".to_owned()),
                10..=17 => ("The school was closed".to_owned(), "A escola estava fechada".to_owned()),
                _ => (format!("Another sentence {at} about nothing"), format!("Outra frase {at} sobre nada")),
            };
            lines.push((source, target));
        }
        let pairs: Vec<_> = lines.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
        let found = uneven(&pairs);
        assert_eq!(found, [Uneven { word: "dam".into(), ways: vec![("represa".into(), 7), ("barragem".into(), 3)] }]);
        assert!(uneven(&[]).is_empty());
    }
}
