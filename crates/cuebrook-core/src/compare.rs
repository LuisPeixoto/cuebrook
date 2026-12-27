//! Two or more transcripts of the same sound, and where they do not agree. A place where only one of them says something else is probably its
//! mistake.

use serde::Serialize;

use crate::edit::{common, tokens};
use crate::{Segment, SegmentId, Word};

/// Why a place matters more than the others.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Matter {
    Name,
    Number,
    Other,
}

/// A place where the results do not say the same.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Dispute {
    pub from: u64,
    pub to: u64,
    /// The word before, that all of them have, to know where it is.
    pub before: String,
    /// What each result says. Empty is nothing.
    pub said: Vec<String>,
    /// The first result that says what most of them say.
    pub most: Option<usize>,
    pub matter: Matter,
    /// Where it is in each result: from this word, and until this one.
    #[serde(skip)]
    pub places: Vec<(usize, usize)>,
}

/// A word, and the segment that has it.
#[derive(Debug, Clone)]
pub struct Placed {
    pub word: Word,
    pub segment: SegmentId,
}

/// Every word of a text in order. A text that was changed by hand has no time for its words, and they share the one of the segment.
pub fn words(segments: &[Segment]) -> Vec<Placed> {
    let mut out = Vec::new();
    for segment in segments {
        let list = tokens(&segment.text);
        let timed = list.len() == segment.words.len();
        let count = list.len().max(1) as u64;
        for (at, text) in list.into_iter().enumerate() {
            let part = |at: u64| segment.from + (segment.to - segment.from) * at / count;
            let word = if timed {
                Word { text, ..segment.words[at].clone() }
            } else {
                Word { text, from: part(at as u64), to: part(at as u64 + 1), confidence: 1.0 }
            };
            out.push(Placed { word, segment: segment.id });
        }
    }
    out
}

/// Words that are compared in one go. The next go begins where all of them agreed.
const WINDOW: usize = 400;
/// How far, in milliseconds, the same word can be in two results.
const FAR: u64 = 4_000;

fn plain(text: &str) -> String {
    text.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// For each word of the first list, the one of the other that is the same.
fn matched(first: &[Placed], other: &[Placed]) -> Vec<Option<usize>> {
    let mut out = vec![None; first.len()];
    let (mut at, mut there) = (0, 0);
    while at < first.len() && there < other.len() {
        let one: Vec<Word> =
            first[at..(at + WINDOW).min(first.len())].iter().map(|placed| placed.word.clone()).collect();
        let end = one[one.len() - 1].to + FAR;
        // One that wrote much more, or much less, in the same time.
        let until = there + other[there..].iter().take(WINDOW * 3).take_while(|placed| placed.word.from <= end).count();
        let texts: Vec<_> = other[there..until].iter().map(|placed| placed.word.text.clone()).collect();
        let pairs: Vec<_> = common(&one, &texts)
            .into_iter()
            .filter(|(a, b)| one[*a].from.abs_diff(other[there + b].word.from) < FAR)
            .collect();
        let last = at + one.len() >= first.len();
        // What is near the end can still have a better pair in the next go, so only the first part is kept.
        let keep = if last { pairs.len() } else { pairs.partition_point(|(a, _)| *a < WINDOW * 3 / 4) };
        for (a, b) in &pairs[..keep] {
            out[at + a] = Some(there + b);
        }
        if last {
            break;
        }
        match pairs[..keep].last() {
            Some((a, b)) => (at, there) = (at + a + 1, there + b + 1),
            None => {
                at += WINDOW * 3 / 4;
                there += other[there..].iter().take_while(|placed| placed.word.to < first[at].word.from).count();
            }
        }
    }
    out
}

/// Where the results do not agree. The first one is the measure of the others.
pub fn disputes(results: &[Vec<Placed>], names: &[String]) -> Vec<Dispute> {
    let Some((first, others)) = results.split_first() else { return Vec::new() };
    if others.is_empty() {
        return Vec::new();
    }
    let maps: Vec<_> = others.iter().map(|other| matched(first, other)).collect();
    let mut out = Vec::new();
    // The end of the last place where everyone said the same, in each result.
    let mut open = vec![0; results.len()];
    let mut before = String::new();
    let anchors = (0..=first.len()).filter_map(|at| {
        if at == first.len() {
            return Some(results.iter().map(Vec::len).collect::<Vec<_>>());
        }
        let mut places = vec![at];
        for map in &maps {
            places.push(map[at]?);
        }
        Some(places)
    });
    for places in anchors {
        // Pairs of each result alone always go forward. Together they do too, but a broken one is only left out.
        if places.iter().zip(&open).any(|(now, last)| now < last) {
            continue;
        }
        let ranges: Vec<_> = open.iter().copied().zip(places.iter().copied()).collect();
        let said: Vec<_> = ranges
            .iter()
            .zip(results)
            .map(|((from, to), result)| {
                result[*from..*to].iter().map(|placed| placed.word.text.as_str()).collect::<String>().trim().to_owned()
            })
            .collect();
        let same: Vec<_> = said.iter().map(|text| plain(text)).collect();
        if same.iter().any(|text| *text != same[0]) {
            let inside = ranges.iter().zip(results).flat_map(|((from, to), result)| &result[*from..*to]);
            let (start, end) = inside
                .fold((u64::MAX, 0), |(start, end), placed| (start.min(placed.word.from), end.max(placed.word.to)));
            let votes = |text: &String| same.iter().filter(|other| *other == text).count();
            let most = (0..same.len()).find(|at| votes(&same[*at]) * 2 > same.len());
            out.push(Dispute {
                from: start,
                to: end,
                before: before.clone(),
                matter: matter(&said, names),
                said,
                most,
                places: ranges,
            });
        }
        if let Some(word) = first.get(places[0]) {
            before = word.word.text.trim().to_owned();
        }
        open = places.iter().map(|place| place + 1).collect();
    }
    out
}

fn matter(said: &[String], names: &[String]) -> Matter {
    if said.iter().any(|text| text.chars().any(char::is_numeric)) {
        return Matter::Number;
    }
    let known = |text: &str| {
        let text = plain(text);
        !text.is_empty() && names.iter().any(|name| plain(name).contains(&text) || text.contains(&plain(name)))
    };
    // More than one word with a capital is a name wherever it is. One alone can be the start of a sentence.
    let capitals =
        |text: &str| text.split_whitespace().filter(|word| word.chars().next().is_some_and(char::is_uppercase)).count();
    if said.iter().any(|text| known(text) || capitals(text) > 1) { Matter::Name } else { Matter::Other }
}

/// Puts what was chosen in the first result: for each place, the result that is right there. Gives back the segments that change, with their
/// new text. What is chosen from the first one changes nothing.
pub fn settle(
    segments: &[Segment],
    results: &[Vec<Placed>],
    disputes: &[Dispute],
    choices: &[(usize, usize)],
) -> Vec<(SegmentId, String)> {
    let Some(first) = results.first() else { return Vec::new() };
    // The words of the first result, each one with what goes in its place.
    let mut texts: Vec<String> = first.iter().map(|placed| placed.word.text.clone()).collect();
    let mut touched = Vec::new();
    for (place, result) in choices {
        let (Some(dispute), Some(chosen)) = (disputes.get(*place), results.get(*result)) else { continue };
        if *result == 0 {
            continue;
        }
        let ((from, to), (start, end)) = (dispute.places[0], dispute.places[*result]);
        let new: String = chosen[start..end].iter().map(|placed| placed.word.text.as_str()).collect();
        if from < to {
            texts[from] = new;
            texts[from + 1..to].iter_mut().for_each(String::clear);
        } else if from > 0 {
            // The first result said nothing there: it goes after the word before, that is the same in both and has the right point or comma.
            let last = start.checked_sub(1).and_then(|at| chosen.get(at));
            texts[from - 1] = last.map_or(texts[from - 1].clone(), |placed| placed.word.text.clone()) + &new;
        } else if let Some(text) = texts.first_mut() {
            *text = new + text;
        }
        touched.extend(
            first[from.saturating_sub(usize::from(from == to))..to.max(from)].iter().map(|placed| placed.segment),
        );
        if from == 0 && to == 0 {
            touched.extend(first.first().map(|placed| placed.segment));
        }
    }
    segments
        .iter()
        .filter(|segment| touched.contains(&segment.id))
        .map(|segment| {
            let mine = first.iter().zip(&texts).filter(|(placed, _)| placed.segment == segment.id);
            let text: String = mine.map(|(_, text)| text.as_str()).collect();
            (segment.id, text.trim().to_owned())
        })
        .filter(|(id, text)| segments.iter().any(|segment| segment.id == *id && segment.text != *text))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Origin;

    fn result(lines: &[&str]) -> Vec<Segment> {
        let mut at = 0;
        lines
            .iter()
            .map(|line| {
                let from = at;
                let words = tokens(line)
                    .into_iter()
                    .map(|text| {
                        at += 300;
                        Word { text, from: at - 300, to: at - 20, confidence: 0.9 }
                    })
                    .collect();
                Segment { words, ..Segment::new(from, at, line, Origin::Machine) }
            })
            .collect()
    }

    fn compare(results: &[Vec<Segment>], names: &[&str]) -> (Vec<Vec<Placed>>, Vec<Dispute>) {
        let placed: Vec<_> = results.iter().map(|one| words(one)).collect();
        let names: Vec<_> = names.iter().map(|name| (*name).to_owned()).collect();
        let found = disputes(&placed, &names);
        (placed, found)
    }

    #[test]
    fn what_only_one_says_is_shown_and_the_others_are_right() {
        let results = [
            result(&["The river does not wait", "for the city.", "The gate opened since eighty-seven."]),
            result(&["The river does not weight", "for the city.", "The gate opened since 1987."]),
            result(&["the river, does not wait for", "the city. Thank you.", "The gate opened since 87."]),
        ];
        let (_, found) = compare(&results, &[]);
        let short: Vec<_> =
            found.iter().map(|one| (one.before.as_str(), one.said.clone(), one.most, one.matter)).collect();
        let text = |list: [&str; 3]| list.map(str::to_owned).to_vec();
        assert_eq!(
            short,
            [
                ("not", text(["wait", "weight", "wait"]), Some(0), Matter::Other),
                ("city.", text(["", "", "Thank you."]), Some(0), Matter::Other),
                ("since", text(["eighty-seven.", "1987.", "87."]), None, Matter::Number),
            ]
        );
        assert!(found[0].from >= 1_200 && found[0].to <= 1_500, "{:?}", found[0]);
        assert!(compare(&results[..1], &[]).1.is_empty() && compare(&[], &[]).1.is_empty());
        assert!(compare(&[results[0].clone(), results[0].clone()], &[]).1.is_empty());
    }

    #[test]
    fn a_name_is_a_name_because_of_the_glossary_or_of_its_letters() {
        let results =
            [result(&["then Lúcia Prado said that Olmo left"]), result(&["then Luzia Pardo said that elmo left"])];
        let (_, found) = compare(&results, &["Olmo"]);
        assert_eq!(found.iter().map(|one| one.matter).collect::<Vec<_>>(), [Matter::Name, Matter::Name]);
        assert_eq!(found[0].most, None, "with two, nobody is most");
    }

    #[test]
    fn the_choices_go_to_the_first_text_and_nothing_else_moves() {
        let results = [
            result(&["The flood gate was open", "and nobody knew.", "The end."]),
            result(&["The floodgate was opened", "and nobody knew it then.", "The end."]),
        ];
        let (placed, found) = compare(&results, &[]);
        assert_eq!(found.len(), 2, "{found:?}");
        let all: Vec<_> = (0..found.len()).map(|at| (at, 1)).collect();
        let changed = settle(&results[0], &placed, &found, &all);
        assert_eq!(
            changed,
            [
                (results[0][0].id, "The flood gate was opened".to_owned()),
                (results[0][1].id, "and nobody knew it then.".to_owned())
            ]
            .to_vec()
        );
        assert!(settle(&results[0], &placed, &found, &[(0, 0), (1, 0), (9, 1)]).is_empty());
    }

    #[test]
    fn hours_of_text_are_compared_in_a_moment_and_nothing_is_lost_between_windows() {
        let line = |at: usize, wrong: bool| {
            let odd = if wrong && at % 50 == 7 { "wrong" } else { "right" };
            format!("sentence {at} of the long recording is {odd} here and goes on")
        };
        let make = |wrong: bool| -> Vec<Segment> {
            let lines: Vec<_> = (0..3_000).map(|at| line(at, wrong)).collect();
            result(&lines.iter().map(String::as_str).collect::<Vec<_>>())
        };
        let start = std::time::Instant::now();
        let (_, found) = compare(&[make(false), make(true)], &[]);
        assert_eq!(found.len(), 60);
        assert!(found.iter().all(|one| one.said == ["right", "wrong"]));
        assert!(start.elapsed().as_secs() < 20, "{:?}", start.elapsed());
    }
}
