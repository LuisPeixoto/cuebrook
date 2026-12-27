//! Who said what: the turns that were heard, put over the words of a text. As in `edit`, nothing here touches the library.

use std::collections::{BTreeMap, HashMap};

use serde::{Deserialize, Serialize};

use crate::{Role, Segment, SegmentId, SpeakerId, Word};

/// A stretch where one person speaks. Two of them can be at the same time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Turn {
    pub from: u64,
    pub to: u64,
    pub speaker: SpeakerId,
}

/// Two people at the same time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Together {
    pub from: u64,
    pub to: u64,
    /// Who was speaking, and who came in.
    pub first: SpeakerId,
    pub second: SpeakerId,
    /// The one who came in went on alone.
    pub interruption: bool,
}

/// Less than this, in milliseconds, is where one voice ends and the other begins, and not two people at once.
const TOUCH: u64 = 250;
/// A word can be a little out of the turn it is part of.
const NEAR: u64 = 600;
/// A run of words shorter than this, between two of the same person, is a mistake of who listened.
const BLINK: u64 = 350;

fn shared(a: (u64, u64), b: (u64, u64)) -> u64 {
    a.1.min(b.1).saturating_sub(a.0.max(b.0))
}

/// Where people speak at the same time, in order.
pub fn together(turns: &[Turn]) -> Vec<Together> {
    let mut list = turns.to_vec();
    list.sort_by_key(|turn| (turn.from, turn.to));
    let mut found = Vec::new();
    for (at, first) in list.iter().enumerate() {
        for second in list[at + 1..].iter().take_while(|second| second.from < first.to) {
            let to = first.to.min(second.to);
            if second.speaker != first.speaker && to - second.from >= TOUCH {
                found.push(Together {
                    from: second.from,
                    to,
                    first: first.speaker,
                    second: second.speaker,
                    interruption: second.to > first.to + TOUCH,
                });
            }
        }
    }
    found.sort_by_key(|one| (one.from, one.to));
    found
}

/// How many times the voice changes from one person to another.
pub fn changes(turns: &[Turn]) -> usize {
    let mut list = turns.to_vec();
    list.sort_by_key(|turn| (turn.from, turn.to));
    list.windows(2).filter(|pair| pair[0].speaker != pair[1].speaker).count()
}

/// Who speaks in this moment. With two people at once, it stays with who was speaking.
fn who(turns: &[Turn], from: u64, to: u64, before: Option<SpeakerId>) -> Option<SpeakerId> {
    let to = to.max(from + 1);
    let mut best: Option<(u64, bool, SpeakerId)> = None;
    for turn in turns.iter().take_while(|turn| turn.from < to) {
        let time = shared((turn.from, turn.to), (from, to));
        let one = (time, Some(turn.speaker) == before, turn.speaker);
        if time > 0 && best.is_none_or(|old| (one.0, one.1) > (old.0, old.1)) {
            best = Some(one);
        }
    }
    let nearest = || {
        turns
            .iter()
            .map(|turn| (turn.from.saturating_sub(to).max(from.saturating_sub(turn.to)), turn.speaker))
            .min_by_key(|(far, _)| *far)
            .filter(|(far, _)| *far <= NEAR)
            .map(|(_, speaker)| speaker)
    };
    best.map(|(.., speaker)| speaker).or(before).or_else(nearest)
}

/// Gives each passage its speaker, and cuts the ones where another person begins to speak. What is locked stays as it is. Only what
/// changed comes back: the passage as it was, and what goes in its place.
pub fn by_person(segments: &[Segment], turns: &[Turn]) -> Vec<(Segment, Vec<Segment>)> {
    let mut turns = turns.to_vec();
    turns.sort_by_key(|turn| (turn.from, turn.to));
    let longest = turns.iter().map(|turn| turn.to - turn.from).max().unwrap_or(0);
    let mut out = Vec::new();
    for old in segments.iter().filter(|one| !one.locked) {
        // Only the turns that can touch this passage, so a long recording does not cost its square.
        let start = turns.partition_point(|turn| turn.from + longest + NEAR < old.from);
        let end = turns.partition_point(|turn| turn.from <= old.to + NEAR);
        let new = cut(old, &turns[start..end.max(start)]);
        if new.len() > 1 || new[0].speaker != old.speaker {
            out.push((old.clone(), new));
        }
    }
    out
}

fn cut(old: &Segment, turns: &[Turn]) -> Vec<Segment> {
    let whole = |speaker| vec![Segment { speaker, ..old.clone() }];
    // Without the time of the words there is nowhere to cut, and the one who speaks most of the passage has it.
    if old.words.is_empty() || words_differ(old) {
        return whole(who(turns, old.from, old.to, None).or(old.speaker));
    }
    let mut runs: Vec<(Option<SpeakerId>, Vec<Word>)> = Vec::new();
    for word in &old.words {
        let before = runs.last().and_then(|run| run.0);
        let now = who(turns, word.from, word.to, before);
        match runs.last_mut() {
            Some(run) if run.0 == now => run.1.push(word.clone()),
            _ => runs.push((now, vec![word.clone()])),
        }
    }
    let mut at = 1;
    while at + 1 < runs.len() {
        let words = &runs[at].1;
        let length = words[words.len() - 1].to.saturating_sub(words[0].from);
        if runs[at - 1].0 == runs[at + 1].0 && length < BLINK {
            let (blink, after) = (runs.remove(at).1, runs.remove(at).1);
            runs[at - 1].1.extend(blink.into_iter().chain(after));
        } else {
            at += 1;
        }
    }
    if runs.len() == 1 {
        return whole(runs[0].0.or(old.speaker));
    }
    let count = runs.len();
    let mut out: Vec<Segment> = Vec::with_capacity(count);
    for (place, (speaker, words)) in runs.into_iter().enumerate() {
        let from = if place == 0 { old.from } else { words[0].from.clamp(old.from, old.to) };
        let to = if place + 1 == count { old.to } else { words[words.len() - 1].to.clamp(from, old.to) };
        out.push(Segment {
            id: if place == 0 { old.id } else { SegmentId::new() },
            from,
            to,
            text: words.iter().map(|word| word.text.as_str()).collect::<String>().trim().to_owned(),
            words,
            speaker: speaker.or(old.speaker),
            // A note is about the whole, and stays in one place.
            note: if place == 0 { old.note.clone() } else { String::new() },
            ..old.clone()
        });
    }
    out
}

/// The words are of another text: it was written by hand, or it came from a file.
fn words_differ(segment: &Segment) -> bool {
    let plain = |text: &str| text.chars().filter(|c| !c.is_whitespace()).collect::<String>();
    plain(&segment.words.iter().map(|word| word.text.as_str()).collect::<String>()) != plain(&segment.text)
}

/// Which of the people that were already there each new voice is, by how long they speak in the same moments. Names that a person wrote
/// stay with who has them when the voices are looked for again.
pub fn same_people(segments: &[Segment], turns: &[(u64, u64, usize)], voices: usize) -> Vec<Option<SpeakerId>> {
    let mut time: BTreeMap<(usize, SpeakerId), u64> = BTreeMap::new();
    for one in segments {
        let Some(speaker) = one.speaker else { continue };
        for (from, to, voice) in turns {
            let both = shared((*from, *to), (one.from, one.to));
            if both > 0 {
                *time.entry((*voice, speaker)).or_default() += both;
            }
        }
    }
    let mut pairs: Vec<_> = time.into_iter().collect();
    pairs.sort_by_key(|(pair, both)| (std::cmp::Reverse(*both), *pair));
    let mut out = vec![None; voices];
    for ((voice, speaker), _) in pairs {
        if voice < voices && out[voice].is_none() && !out.contains(&Some(speaker)) {
            out[voice] = Some(speaker);
        }
    }
    out
}

/// What each person seems to do in the recording. A guess from how they speak, that a person corrects.
pub fn roles(segments: &[Segment]) -> HashMap<SpeakerId, Role> {
    #[derive(Default)]
    struct Said {
        time: u64,
        passages: u64,
        questions: u64,
        /// Passages with the same person before and after: someone who tells, and does not talk with the others.
        alone: u64,
    }
    let spoken: Vec<_> = segments.iter().filter_map(|one| Some((one.speaker?, one))).collect();
    let mut people: BTreeMap<SpeakerId, Said> = BTreeMap::new();
    for (at, (speaker, one)) in spoken.iter().enumerate() {
        let same = |other: Option<&(SpeakerId, &Segment)>| other.is_none_or(|(who, _)| who == speaker);
        let said = people.entry(*speaker).or_default();
        said.time += one.to - one.from;
        said.passages += 1;
        said.questions += u64::from(asks(&one.text));
        said.alone += u64::from(same(at.checked_sub(1).and_then(|at| spoken.get(at))) && same(spoken.get(at + 1)));
    }
    let mut out: HashMap<_, _> = people.keys().map(|speaker| (*speaker, Role::Participant)).collect();
    if people.len() < 2 {
        out.values_mut().for_each(|role| *role = Role::Narrator);
        return out;
    }
    let total: u64 = people.values().map(|said| said.time).sum();
    // Who asks: a fifth of what they say are questions, and nobody asks more.
    let asker = people
        .iter()
        .filter(|(_, said)| said.questions >= 2 && said.questions * 5 >= said.passages)
        .max_by_key(|(_, said)| said.questions)
        .map(|(speaker, _)| *speaker);
    if let Some(asker) = asker {
        out.insert(asker, Role::Interviewer);
        let others = people.iter().filter(|(speaker, _)| **speaker != asker);
        if let Some((speaker, _)) = others.max_by_key(|(_, said)| said.time) {
            out.insert(*speaker, Role::Interviewee);
        }
    }
    for (speaker, said) in &people {
        let told = said.passages >= 3 && said.alone * 10 >= said.passages * 8 && said.questions == 0;
        if told && out[speaker] == Role::Participant {
            out.insert(*speaker, Role::Narrator);
        } else if out[speaker] == Role::Participant && said.time * 5 >= total {
            out.insert(*speaker, Role::Guest);
        }
    }
    out
}

/// In Greek the semicolon asks. In the other languages it only separates.
fn asks(text: &str) -> bool {
    let greek = |c| matches!(c, '\u{370}'..='\u{3FF}');
    text.contains(['?', '？', '؟']) || (text.contains([';', '\u{37E}']) && text.chars().any(greek))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Origin;

    fn said(from: u64, text: &str, speaker: Option<SpeakerId>) -> Segment {
        let words: Vec<_> = text
            .split_whitespace()
            .zip(0..)
            .map(|(word, at)| Word {
                text: format!(" {word}"),
                from: from + at * 500,
                to: from + at * 500 + 400,
                confidence: 0.9,
            })
            .collect();
        let to = words.last().unwrap().to;
        Segment { words, speaker, ..Segment::new(from, to, text, Origin::Machine) }
    }

    fn people<const N: usize>() -> [SpeakerId; N] {
        std::array::from_fn(|_| SpeakerId::new())
    }

    #[test]
    fn a_passage_with_two_people_is_cut_where_the_other_begins() {
        let [ana, rui] = people();
        let old = said(1_000, "who told you that nobody did", None);
        let turns = [Turn { from: 900, to: 2_950, speaker: ana }, Turn { from: 3_000, to: 4_000, speaker: rui }];
        let found = by_person(std::slice::from_ref(&old), &turns);
        let parts: Vec<_> = found[0].1.iter().map(|one| (one.text.as_str(), one.from, one.to, one.speaker)).collect();
        assert_eq!(parts, [("who told you that", 1_000, 2_900, Some(ana)), ("nobody did", 3_000, 3_900, Some(rui))]);
        assert_eq!((found[0].1[0].id, found[0].0.id), (old.id, old.id));
        assert_eq!(crate::edit::join(&found[0].1).unwrap().words, old.words);
        // Again over what is right: nothing to change.
        assert!(by_person(&found[0].1, &turns).is_empty());
    }

    #[test]
    fn one_word_out_of_place_does_not_break_a_sentence_and_what_is_locked_stays() {
        let [ana, rui] = people();
        let turns = [
            Turn { from: 0, to: 1_450, speaker: ana },
            Turn { from: 1_500, to: 1_700, speaker: rui },
            Turn { from: 1_950, to: 9_000, speaker: ana },
        ];
        let mut old = said(0, "one two three four five six", None);
        old.words[3].to = 1_700;
        let found = by_person(std::slice::from_ref(&old), &turns);
        assert_eq!((found[0].1.len(), found[0].1[0].speaker), (1, Some(ana)));
        let locked = Segment { locked: true, ..old.clone() };
        assert!(by_person(&[locked], &turns).is_empty());
        // A text that a person wrote again has no time for its words.
        let written = Segment { text: "another thing".into(), ..old };
        let found = by_person(&[written], &turns);
        assert_eq!((found[0].1.len(), found[0].1[0].text.as_str()), (1, "another thing"));
    }

    #[test]
    fn a_word_in_no_turn_goes_with_who_is_near() {
        let [ana] = people();
        let turns = [Turn { from: 1_000, to: 2_000, speaker: ana }];
        assert_eq!(by_person(&[said(2_300, "yes", None)], &turns)[0].1[0].speaker, Some(ana));
        assert!(by_person(&[said(9_000, "far", None)], &turns).is_empty());
        assert!(by_person(&[said(0, "nobody was heard", None)], &[]).is_empty());
    }

    #[test]
    fn who_comes_in_and_goes_on_interrupts() {
        let [ana, rui] = people();
        let turn = |from, to, speaker| Turn { from, to, speaker };
        let turns = [turn(0, 5_000, ana), turn(4_000, 9_000, rui), turn(6_000, 6_500, ana), turn(8_900, 12_000, ana)];
        let found: Vec<_> = together(&turns).iter().map(|one| (one.from, one.to, one.interruption)).collect();
        assert_eq!(found, [(4_000, 5_000, true), (6_000, 6_500, false)]);
        assert_eq!((changes(&turns), changes(&[]), together(&[]).len()), (2, 0, 0));
    }

    #[test]
    fn a_name_stays_with_its_voice_when_the_voices_are_looked_for_again() {
        let [ana, rui] = people();
        let old = [said(0, "a b c d", Some(ana)), said(3_000, "e f g h i j", Some(rui))];
        let found = same_people(&old, &[(0, 1_900, 1), (3_000, 6_000, 0), (7_000, 8_000, 2)], 3);
        assert_eq!(found, [Some(rui), Some(ana), None]);
        // Two voices where there was one person: only the one who speaks more of it has the name.
        assert_eq!(same_people(&old[1..], &[(3_000, 3_500, 0), (3_600, 6_000, 1)], 2), [None, Some(rui)]);
    }

    #[test]
    fn who_asks_interviews_and_who_answers_is_interviewed() {
        let [ana, rui, voice] = people();
        let list = [
            said(0, "the river was here", Some(voice)),
            said(3_000, "long before the city", Some(voice)),
            said(6_000, "and nobody had measured it", Some(voice)),
            said(10_000, "when did it rise?", Some(ana)),
            said(13_000, "in the spring before the bridge was closed to all", Some(rui)),
            said(20_000, "who decided?", Some(ana)),
            said(22_000, "nobody wanted to sign the order that came", Some(rui)),
        ];
        let found = roles(&list);
        assert_eq!((found[&ana], found[&rui]), (Role::Interviewer, Role::Interviewee));
        // Someone who has a good part of the time, and does not only tell.
        assert_eq!(found[&voice], Role::Guest);
        let longer: Vec<_> =
            (0..6).map(|at| said(at * 3_000, "it was told", Some(voice))).chain(list[3..].iter().cloned()).collect();
        assert_eq!(roles(&longer)[&voice], Role::Narrator);
        assert_eq!(roles(&list[..2])[&voice], Role::Narrator);
        assert!(roles(&[]).is_empty());
    }
}
