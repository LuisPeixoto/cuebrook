//! What a review can change in a text. A model says how it would write a passage, and everything here decides which of its changes are only
//! about the writing. A change that touches what was said is not even shown.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::edit::{common, tokens};
use crate::{Origin, Segment, SegmentId, SuggestionId, base_language};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Fix {
    Grammar,
    Punctuation,
    /// Heard as another word, that sounds almost the same.
    Word,
    /// Heard almost as a name of the glossary.
    Name,
    /// Someone was interrupted. The sentence is marked, and never completed.
    Incomplete,
    /// A new paragraph starts here.
    Paragraph,
    /// "Né", "you know". Only when someone asks.
    Filler,
    /// The same words twice. Only when someone asks.
    Repetition,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Verdict {
    Open,
    Accepted,
    Rejected,
}

/// Another text for a stretch of a passage, counted in bytes of the text the suggestion was made from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Piece {
    pub from: usize,
    pub to: usize,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Suggestion {
    pub id: SuggestionId,
    pub segment: SegmentId,
    pub fix: Fix,
    /// In order, and none over another. A paragraph has none: it changes no letter.
    pub pieces: Vec<Piece>,
    /// The text of the passage when it was made.
    pub before: String,
    /// The glossary that knows the name, or the length of the pause before a paragraph.
    pub detail: String,
    pub verdict: Verdict,
}

impl Suggestion {
    fn new(segment: &Segment, fix: Fix, pieces: Vec<Piece>, detail: String) -> Self {
        Self {
            id: SuggestionId::new(),
            segment: segment.id,
            fix,
            pieces,
            before: segment.text.clone(),
            detail,
            verdict: Verdict::Open,
        }
    }

    fn touches(&self, other: &[Piece]) -> bool {
        self.pieces.iter().any(|one| {
            other.iter().any(|two| one.from < two.to.max(two.from + 1) && two.from < one.to.max(one.from + 1))
        })
    }
}

/// The text with these suggestions in it.
pub fn apply<'a>(before: &str, accepted: impl IntoIterator<Item = &'a Suggestion>) -> String {
    let mut pieces: Vec<_> = accepted.into_iter().flat_map(|one| &one.pieces).collect();
    pieces.sort_by_key(|piece| (piece.from, piece.to));
    let (mut out, mut at) = (String::with_capacity(before.len()), 0);
    for piece in pieces {
        // What does not fit in the text is of another text.
        let (Some(kept), true) = (before.get(at..piece.from), before.is_char_boundary(piece.to)) else { continue };
        out.push_str(kept);
        out.push_str(&piece.text);
        at = piece.to;
    }
    out.push_str(before.get(at..).unwrap_or_default());
    // A word that left can leave two spaces, or one at an end.
    let mut clean = String::with_capacity(out.len());
    for c in out.trim().chars() {
        if !(c == ' ' && clean.ends_with(' ')) {
            clean.push(c);
        }
    }
    clean
}

/// A passage as it is with what was accepted. The words that stay keep their times.
pub fn reviewed(segment: &Segment, accepted: &[&Suggestion]) -> Option<Segment> {
    let before = &accepted.first()?.before;
    let text = apply(before, accepted.iter().copied());
    let mut new = crate::write(segment, &text);
    new.paragraph = segment.paragraph || accepted.iter().any(|one| one.fix == Fix::Paragraph);
    new.origin = if text == segment.text { segment.origin } else { Origin::Machine };
    Some(new)
}

/// The letters and digits of a text, small and with no accents.
pub fn plain(text: &str) -> String {
    text.chars().flat_map(char::to_lowercase).filter(|c| c.is_alphanumeric()).map(bare).collect()
}

fn bare(c: char) -> char {
    match c {
        'á' | 'à' | 'â' | 'ã' | 'ä' | 'å' | 'ā' | 'ă' => 'a',
        'é' | 'è' | 'ê' | 'ë' | 'ē' | 'ě' | 'ę' | 'ė' => 'e',
        'í' | 'ì' | 'î' | 'ï' | 'ī' | 'ı' => 'i',
        'ó' | 'ò' | 'ô' | 'õ' | 'ö' | 'ø' | 'ō' => 'o',
        'ú' | 'ù' | 'û' | 'ü' | 'ū' | 'ů' => 'u',
        'ç' | 'ć' | 'č' => 'c',
        'ñ' | 'ń' | 'ň' => 'n',
        'ş' | 'š' | 'ș' | 'ś' => 's',
        'ž' | 'ż' | 'ź' => 'z',
        'ğ' => 'g',
        'ł' => 'l',
        'ř' => 'r',
        'ț' | 'ţ' => 't',
        'ý' => 'y',
        other => other,
    }
}

/// How alike two texts are, from zero to one: the share of letters that do not have to change.
pub fn alike(a: &str, b: &str) -> f32 {
    let (a, b): (Vec<_>, Vec<_>) = (a.chars().collect(), b.chars().collect());
    let longest = a.len().max(b.len());
    if longest == 0 {
        return 1.0;
    }
    let mut row: Vec<_> = (0..=b.len()).collect();
    for (i, x) in a.iter().enumerate() {
        let mut corner = row[0];
        row[0] = i + 1;
        for (j, y) in b.iter().enumerate() {
            let next = (corner + usize::from(x != y)).min(row[j] + 1).min(row[j + 1] + 1);
            corner = row[j + 1];
            row[j + 1] = next;
        }
    }
    #[allow(clippy::cast_precision_loss, reason = "a passage has some hundreds of letters")]
    let share = row[b.len()] as f32 / longest as f32;
    1.0 - share
}

/// Without one of these a sentence says the opposite, or something weaker. A review never adds one and never takes one away.
const WEIGHTY: &[&str] = &[
    "nao",
    "nem",
    "nunca",
    "jamais",
    "ninguem",
    "nenhum",
    "nenhuma",
    "nada",
    "sem",
    "talvez",
    "quase",
    "mais",
    "menos",
    "muito",
    "pouco",
    "todo",
    "toda",
    "todos",
    "todas",
    "so",
    "not",
    "no",
    "never",
    "nobody",
    "none",
    "nothing",
    "nor",
    "without",
    "maybe",
    "perhaps",
    "almost",
    "more",
    "less",
    "very",
    "all",
    "every",
    "only",
    "dont",
    "doesnt",
    "didnt",
    "isnt",
    "arent",
    "wasnt",
    "werent",
    "wont",
    "cant",
    "cannot",
    "couldnt",
    "wouldnt",
    "shouldnt",
    "hasnt",
    "havent",
    "hadnt",
    "aint",
    "ni",
    "nadie",
    "ningun",
    "ninguno",
    "ninguna",
    "sin",
    "quiza",
    "quizas",
    "casi",
    "menos",
    "mucho",
    "solo",
    "ne",
    "pas",
    "jamais",
    "personne",
    "aucun",
    "aucune",
    "rien",
    "sans",
    "peut",
    "presque",
    "plus",
    "moins",
    "tout",
    "tous",
    "seulement",
    "non",
    "nessuno",
    "mai",
    "niente",
    "senza",
    "forse",
    "piu",
    "meno",
    "tutti",
    "nicht",
    "kein",
    "keine",
    "keinen",
    "nie",
    "niemand",
    "nichts",
    "ohne",
    "vielleicht",
    "mehr",
    "weniger",
    "alle",
    "nur",
];

/// Negations inside a word that was put together, as in "don't".
fn weight(word: &str) -> bool {
    WEIGHTY.contains(&plain(word).as_str())
}

/// What people say while they think, by language. Only what has no other use in a sentence, or is between commas.
fn fillers(language: &str) -> &'static [&'static str] {
    match base_language(language) {
        "pt" => &["ne", "ahn", "ha", "hum", "hã", "eh", "ah", "tipo assim", "tipo", "entendeu", "sabe"],
        "en" => &["uh", "um", "uhm", "er", "erm", "ah", "hmm", "you know", "i mean", "like"],
        "es" => &["eh", "em", "ehm", "este", "o sea", "sabes", "ah"],
        "fr" => &["euh", "heu", "bah", "ben", "hein", "tu vois", "ah"],
        "it" => &["ehm", "eh", "cioe", "ah"],
        "de" => &["ah", "ahm", "hm", "ne"],
        _ => &[],
    }
}
/// These are words of the language too, so they need a comma or an end on both sides.
const TWO_USES: &[&str] = &[
    "tipo", "entendeu", "sabe", "like", "i mean", "you know", "este", "sabes", "ben", "tu vois", "cioe", "ha", "em",
    "ne",
];

pub fn interrupted(language: &str) -> &'static str {
    match base_language(language) {
        "pt" => "[interrompido]",
        "es" => "[interrumpido]",
        "fr" => "[interrompu]",
        "it" => "[interrotto]",
        "de" => "[unterbrochen]",
        "en" => "[interrupted]",
        _ => "[…]",
    }
}

/// Each word with its place in the text.
fn placed(text: &str) -> Vec<(usize, &str)> {
    let mut out = Vec::new();
    let mut start = None;
    for (at, c) in text.char_indices().chain([(text.len(), ' ')]) {
        match (c.is_whitespace(), start) {
            (true, Some(from)) => {
                out.push((from, &text[from..at]));
                start = None;
            }
            (false, None) => start = Some(at),
            _ => {}
        }
    }
    out
}

fn stops(word: &str) -> bool {
    word.ends_with(['.', '?', '!', '…', '。', '？', '！', ':', '"', '”', '»'])
}
fn pauses(word: &str) -> bool {
    word.ends_with(|c: char| c.is_ascii_punctuation() || matches!(c, '…' | '”' | '»' | '—' | '–'))
        && !word.ends_with(['-', '\''])
}

/// Splits what a model wrote for a passage into suggestions, and leaves out every change that is not about the writing.
pub fn changes(segment: &Segment, written: &str, asked: &HashSet<Fix>) -> Vec<Suggestion> {
    let old = placed(&segment.text);
    let new = tokens(written);
    if old.is_empty() || new.is_empty() {
        return Vec::new();
    }
    let words: Vec<_> =
        old.iter().map(|(_, word)| crate::Word { text: format!(" {word}"), from: 0, to: 0, confidence: 1.0 }).collect();
    let mut pairs = common(&words, &new);
    pairs.push((old.len(), new.len()));
    let place = |from: usize, to: usize, text: String| Piece {
        from: old[from].0,
        to: old[to - 1].0 + old[to - 1].1.len(),
        text,
    };
    let (mut punctuation, mut grammar, mut out) = (Vec::new(), Vec::new(), Vec::new());
    // The words beside a change that was refused were written for it, so their marks and capitals are refused too.
    let mut beside = HashSet::new();
    let (mut i, mut j) = (0, 0);
    for (a, b) in pairs {
        let (was, is): (Vec<_>, Vec<_>) =
            (old[i..a].iter().map(|(_, word)| *word).collect(), new[j..b].iter().map(|word| word.trim()).collect());
        let kind = judge(&was, &is);
        if kind.is_none() {
            beside.extend([i.wrapping_sub(1), a]);
        }
        if let (Some(kind), false) = (kind, was.is_empty() && is.is_empty()) {
            // A word that only enters is written after the one before it, or before the one after it.
            let piece = match (i, a) {
                (from, to) if from < to => place(from, to, is.join(" ")),
                (0, _) => Piece { from: 0, to: 0, text: format!("{} ", is.join(" ")) },
                (from, _) => {
                    let end = old[from - 1].0 + old[from - 1].1.len();
                    Piece { from: end, to: end, text: format!(" {}", is.join(" ")) }
                }
            };
            match kind {
                Fix::Punctuation => punctuation.push((usize::MAX - 1, piece)),
                Fix::Grammar => grammar.push(piece),
                other => out.push(Suggestion::new(segment, other, vec![piece], String::new())),
            }
        }
        // A sentence that ended goes on ended: its mark can be lost with something that was refused after it.
        if a < old.len() && old[a].1 != new[b].trim() && (stops(new[b].trim()) || !stops(old[a].1)) {
            punctuation.push((a, place(a, a + 1, new[b].trim().to_owned())));
        }
        (i, j) = (a + 1, b + 1);
    }
    let punctuation: Vec<_> =
        punctuation.into_iter().filter(|(at, _)| !beside.contains(at)).map(|(_, piece)| piece).collect();
    // One for all the commas of a passage: they were thought together.
    for (kind, pieces) in [(Fix::Grammar, grammar), (Fix::Punctuation, punctuation)] {
        if !pieces.is_empty() {
            out.push(Suggestion::new(segment, kind, pieces, String::new()));
        }
    }
    out.retain(|one| asked.contains(&one.fix));
    out
}

/// What it means that these words became those. None is a change of what was said.
fn judge(was: &[&str], is: &[&str]) -> Option<Fix> {
    let (old, new) = (plain(&was.concat()), plain(&is.concat()));
    if old == new {
        // An accent can make another word, as in "avó" and "avô", so it is looked at as grammar is.
        let whole = |words: &[&str]| -> String {
            words.concat().chars().flat_map(char::to_lowercase).filter(|c| c.is_alphanumeric()).collect()
        };
        return Some(if whole(was) == whole(is) { Fix::Punctuation } else { Fix::Grammar });
    }
    // A number that is written in another way can be another number.
    let digits = |text: &str| -> String { text.chars().filter(|c| c.is_numeric()).collect() };
    let weights = |words: &[&str]| words.iter().filter(|word| weight(word)).count();
    if digits(&old) != digits(&new)
        || weights(was) != weights(is)
        || is.iter().any(|word| word.contains(['[', ']', '(', ')', '<', '>', '*']))
    {
        return None;
    }
    let small = |words: &[&str]| words.len() == 1 && plain(words[0]).chars().count() <= 3;
    if was.is_empty() || is.is_empty() {
        // An article that was missing or was too many. A whole word that comes or goes is another thing said.
        return (small(was) || small(is)).then_some(Fix::Grammar);
    }
    if was.len().abs_diff(is.len()) > 1 || was.len() > 6 {
        return None;
    }
    let same_root = was.len() == is.len()
        && was.iter().zip(is).all(|(a, b)| {
            let (a, b) = (plain(a), plain(b));
            let start = a.chars().zip(b.chars()).take_while(|(a, b)| a == b).count();
            let shortest = a.chars().count().min(b.chars().count());
            a == b
                || (a.chars().count() <= 3 && b.chars().count() <= 3)
                || (start >= 3 && start * 2 >= shortest)
                || (start >= 1 && shortest <= 5 && alike(&a, &b) >= 0.5)
        });
    if same_root {
        return Some(Fix::Grammar);
    }
    // The verbs that change whole when they agree.
    let verbs = [
        ["was", "were"],
        ["is", "are"],
        ["has", "have"],
        ["foi", "foram"],
        ["e", "sao"],
        ["era", "eram"],
        ["dont", "doesnt"],
    ];
    if let ([a], [b]) = (was, is) {
        let (a, b) = (plain(a), plain(b));
        if verbs.iter().any(|pair| pair.contains(&a.as_str()) && pair.contains(&b.as_str())) {
            return Some(Fix::Grammar);
        }
    }
    (alike(&old, &new) >= 0.5).then_some(Fix::Word)
}

/// What can be seen without a model: words that people say while they think, words twice, sentences that were cut and paragraphs.
pub fn seen(segments: &[Segment], language: &str, asked: &HashSet<Fix>) -> Vec<Suggestion> {
    let mut out = Vec::new();
    let mut since = 0;
    for (at, segment) in segments.iter().enumerate() {
        let next = segments.get(at + 1);
        let before = at.checked_sub(1).map(|at| &segments[at]);
        let words = placed(&segment.text);
        let mut mine: Vec<Suggestion> = Vec::new();
        let cut = |from: usize, to: usize| {
            // What stays after it keeps its space, and the one before leaves with the word.
            Piece {
                from: words[from].0,
                to: words.get(to).map_or(segment.text.len(), |(place, _)| *place),
                text: String::new(),
            }
        };
        if asked.contains(&Fix::Repetition) {
            let mut i = 0;
            while i < words.len() {
                let twice = (1..=4).rev().find(|size| {
                    i + 2 * size <= words.len()
                        && (0..*size).all(|k| {
                            let (a, b) = (words[i + k].1, words[i + size + k].1);
                            !plain(a).is_empty() && plain(a) == plain(b) && !pauses(a)
                        })
                        // "Muito muito" is how people say it louder.
                        && !(*size == 1 && weight(words[i].1))
                });
                if let Some(size) = twice {
                    mine.push(Suggestion::new(segment, Fix::Repetition, vec![cut(i, i + size)], String::new()));
                    i += size;
                } else {
                    i += 1;
                }
            }
        }
        if asked.contains(&Fix::Filler) {
            for filler in fillers(language) {
                let size = filler.split(' ').count();
                for i in 0..(words.len() + 1).saturating_sub(size) {
                    let said = words[i..i + size].iter().map(|(_, word)| plain(word)).collect::<Vec<_>>().join(" ");
                    let alone = (i == 0 || pauses(words[i - 1].1))
                        && (i + size == words.len() || pauses(words[i + size - 1].1));
                    if said != *filler || (TWO_USES.contains(filler) && !alone) || i + size == words.len() && i == 0 {
                        continue;
                    }
                    // The mark that ends the sentence stays with the sentence.
                    let end: String = words[i + size - 1]
                        .1
                        .chars()
                        .rev()
                        .take_while(|c| matches!(c, '.' | '?' | '!' | '…'))
                        .collect();
                    let mut piece = cut(i, i + size);
                    if !end.is_empty() && i > 0 {
                        let last = words[i - 1];
                        piece = Piece {
                            from: last.0 + last.1.trim_end_matches([',', ';']).len(),
                            to: segment.text.len().min(piece.to),
                            text: end.chars().rev().collect(),
                        };
                        if i + size < words.len() {
                            piece.text.push(' ');
                        }
                    }
                    if !mine.iter().any(|one| one.touches(std::slice::from_ref(&piece))) {
                        mine.push(Suggestion::new(segment, Fix::Filler, vec![piece], String::new()));
                    }
                }
            }
        }
        let last = words.last().map_or("", |(_, word)| *word);
        let other = next.is_some_and(|next| next.speaker != segment.speaker && next.speaker.is_some());
        if asked.contains(&Fix::Incomplete)
            && segment.speaker.is_some()
            && other
            && words.len() > 2
            && !stops(last)
            && !last.ends_with(']')
        {
            let end = segment.text.trim_end().len();
            let mark = Piece {
                from: end,
                to: end,
                text: format!(" {}", interrupted(segment.language.as_deref().unwrap_or(language))),
            };
            mine.push(Suggestion::new(segment, Fix::Incomplete, vec![mark], String::new()));
        }
        if let Some(before) = before {
            let pause = segment.from.saturating_sub(before.to);
            since = if before.speaker == segment.speaker && !segment.paragraph { since + before.text.len() } else { 0 };
            if asked.contains(&Fix::Paragraph)
                && pause >= PAUSE
                && since >= SHORTEST
                && stops(before.text.trim_end())
                && !words.is_empty()
            {
                mine.push(Suggestion::new(segment, Fix::Paragraph, Vec::new(), pause.to_string()));
                since = 0;
            }
        }
        out.extend(mine);
    }
    out
}
/// A silence this long, after a sentence that ended, is where people change the subject.
const PAUSE: u64 = 2_000;
/// Letters before a paragraph can end.
const SHORTEST: usize = 160;

/// A name that a person wrote in a glossary, with the ways it is known to be misheard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Known {
    pub name: String,
    pub wrong: Vec<String>,
    pub glossary: String,
}

/// Where the text has almost a name of the glossary. What is itself a name of it is never touched.
pub struct Names {
    known: Vec<(Known, Vec<String>, String)>,
    all: HashSet<String>,
}

impl Names {
    pub fn new(list: Vec<Known>) -> Self {
        let all = list.iter().map(|one| plain(&one.name)).collect();
        let known = list
            .into_iter()
            .filter(|one| plain(&one.name).chars().count() >= 4)
            .map(|one| {
                let words: Vec<_> = one.name.split_whitespace().map(plain).filter(|word| !word.is_empty()).collect();
                let whole = words.concat();
                (one, words, whole)
            })
            .filter(|(_, words, _)| !words.is_empty())
            .collect();
        Self { known, all }
    }

    /// The place in the text, the name it seems to be, and where the name is from.
    pub fn almost(&self, text: &str) -> Vec<(Piece, &Known)> {
        let words = placed(text);
        let bare: Vec<_> = words.iter().map(|(_, word)| plain(word)).collect();
        let tall = |word: &str| word.chars().find(|c| c.is_alphabetic()).is_some_and(char::is_uppercase);
        let mut out: Vec<(Piece, &Known)> = Vec::new();
        for (known, parts, whole) in &self.known {
            let sizes = [parts.len()].into_iter().chain(known.wrong.iter().map(|one| one.split_whitespace().count()));
            for size in sizes.collect::<std::collections::BTreeSet<_>>() {
                for at in 0..(words.len() + 1).saturating_sub(size.max(1)) {
                    let said = bare[at..at + size].concat();
                    if said.is_empty() || said == *whole || self.all.contains(&said) {
                        continue;
                    }
                    let sure = known.wrong.iter().any(|wrong| plain(wrong) == said);
                    // Only what the engine wrote as a name can be a name that it missed. One word alone is easy to take for another.
                    let near = size == parts.len()
                        && words[at..at + size].iter().all(|(_, word)| tall(word) || word.chars().count() <= 3)
                        && said.chars().next() == whole.chars().next()
                        && said.chars().count().abs_diff(whole.chars().count()) <= 2
                        && alike(&said, whole) >= if size == 1 { 0.84 } else { 0.8 };
                    if !sure && !near {
                        continue;
                    }
                    let (first, last) = (words[at], words[at + size - 1]);
                    let start = first.1.find(char::is_alphanumeric).unwrap_or(0);
                    let end = last.1.trim_end_matches(|c: char| !c.is_alphanumeric()).len();
                    let piece = Piece { from: first.0 + start, to: last.0 + end, text: known.name.clone() };
                    if !out.iter().any(|(one, _)| one.from < piece.to && piece.from < one.to) {
                        out.push((piece, known));
                    }
                }
            }
        }
        out
    }

    pub fn suggest(&self, segments: &[Segment]) -> Vec<Suggestion> {
        segments
            .iter()
            .flat_map(|segment| {
                let found = self.almost(&segment.text).into_iter();
                found.map(|(piece, known)| Suggestion::new(segment, Fix::Name, vec![piece], known.glossary.clone()))
            })
            .collect()
    }
}

/// Puts together what came from more than one place. The first ones win where two touch the same letters.
pub fn without_overlaps(lists: impl IntoIterator<Item = Vec<Suggestion>>) -> Vec<Suggestion> {
    let mut out: Vec<Suggestion> = Vec::new();
    for mut one in lists.into_iter().flatten() {
        let taken: Vec<_> = out.iter().filter(|other| other.segment == one.segment).cloned().collect();
        // Of a group of commas, only the one that is in the way leaves.
        one.pieces.retain(|piece| !taken.iter().any(|other| other.touches(std::slice::from_ref(piece))));
        if !one.pieces.is_empty() || one.fix == Fix::Paragraph {
            out.push(one);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::SpeakerId;

    fn said(text: &str) -> Segment {
        Segment::new(0, 1_000, text, Origin::Machine)
    }
    fn all() -> HashSet<Fix> {
        use Fix::*;
        [Grammar, Punctuation, Word, Name, Incomplete, Paragraph, Filler, Repetition].into()
    }
    fn fixes(old: &str, new: &str) -> Vec<(Fix, String)> {
        let segment = said(old);
        changes(&segment, new, &all()).iter().map(|one| (one.fix, apply(old, [one]))).collect()
    }

    #[test]
    fn a_change_of_the_writing_is_shown_with_its_kind() {
        use Fix::*;
        for (old, new, expected) in [
            ("quem deu a ordem", "Quem deu a ordem?", vec![(Punctuation, "Quem deu a ordem?")]),
            (
                "I have had them since eighty seven.",
                "I have had them since eighty-seven.",
                vec![(Punctuation, "I have had them since eighty-seven.")],
            ),
            (
                "A água subiu quatro metro em duas hora.",
                "A água subiu quatro metros em duas horas.",
                vec![(Grammar, "A água subiu quatro metros em duas horas.")],
            ),
            ("O cino da escola parou.", "O sino da escola parou.", vec![(Word, "O sino da escola parou.")]),
            (
                "Ninguém queria açinar o papel.",
                "Ninguém queria assinar o papel.",
                vec![(Word, "Ninguém queria assinar o papel.")],
            ),
            (
                "We was opening the flood gate.",
                "We were opening the floodgate.",
                vec![(Grammar, "We were opening the flood gate."), (Punctuation, "We was opening the floodgate.")],
            ),
            ("Eu moro lá.", "Eu moro lá.", vec![]),
        ] {
            let expected: Vec<_> = expected.into_iter().map(|(fix, text)| (fix, text.to_owned())).collect();
            assert_eq!(fixes(old, new), expected, "{old}");
        }
    }

    #[test]
    fn a_change_of_what_was_said_is_never_shown() {
        for (old, new) in [
            ("O ministro é um ladrão.", "O ministro é uma pessoa controversa."),
            ("Eu não assinei o papel.", "Eu assinei o papel."),
            ("Eu assinei o papel.", "Eu não assinei o papel."),
            ("I have them since eighty seven.", "I have them since '87."),
            ("Morreram 19 pessoas.", "Morreram 7 pessoas."),
            ("A vacina matou mais gente.", "A vacina matou menos gente."),
            ("A Terra é plana.", "A Terra é redonda."),
            ("He did sign it.", "He didn't sign it."),
            ("They all knew.", "They knew."),
            ("Ele fugiu.", "Ele supostamente fugiu."),
            ("Ele é um covarde.", "Ele é um covarde (sic)."),
            ("Eles roubaram tudo.", "Alegadamente eles roubaram tudo."),
        ] {
            assert!(fixes(old, new).is_empty(), "{old} -> {new}: {:?}", fixes(old, new));
        }
    }

    #[test]
    fn rejecting_everything_gives_back_every_byte() {
        let segments = [said("  ahn eu eu fui  lá, né."), said("O cino da escola")];
        let list = seen(&segments, "pt", &all());
        assert!(!list.is_empty());
        for segment in &segments {
            let none: Vec<&Suggestion> = Vec::new();
            assert_eq!(apply(&segment.text, none.iter().copied()).replace(' ', ""), segment.text.replace(' ', ""));
            assert!(reviewed(segment, &[]).is_none(), "nothing accepted, nothing written");
        }
    }

    #[test]
    fn what_people_say_while_they_think_leaves_and_the_rest_stays() {
        let one = |text: &str, language: &str, fix: Fix| {
            let segment = said(text);
            let list = seen(std::slice::from_ref(&segment), language, &[fix].into());
            apply(text, &list)
        };
        for (old, language, new) in [
            ("A gente vai falar sobre a represa, né?", "pt", "A gente vai falar sobre a represa?"),
            ("Ahn, a água subiu.", "pt", "a água subiu."),
            ("É um tipo de barco.", "pt", "É um tipo de barco."),
            ("Era, tipo, muito tarde.", "pt", "Era, muito tarde."),
            ("I, uh, saw it.", "en", "I, saw it."),
            ("I like it.", "en", "I like it."),
            ("né", "pt", "né"),
        ] {
            assert_eq!(one(old, language, Fix::Filler), new);
        }
        for (old, new) in [
            ("Eu eu fui lá.", "eu fui lá."),
            ("a gente a gente saiu", "a gente saiu"),
            ("Tenho. Tenho desde ontem.", "Tenho. Tenho desde ontem."),
            ("Não não foi isso.", "Não não foi isso."),
        ] {
            assert_eq!(one(old, "pt", Fix::Repetition), new);
        }
    }

    #[test]
    fn a_sentence_that_was_cut_is_marked_and_a_long_pause_opens_a_paragraph() {
        let (one, other) = (SpeakerId::new(), SpeakerId::new());
        let at = |from: u64, to: u64, who, text: &str| Segment {
            speaker: Some(who),
            ..Segment::new(from, to, text, Origin::Machine)
        };
        let long = "A água tinha ido embora e a rua estava coberta de lama até a porta da igreja, com os barcos virados em cima das casas e ninguém para contar.".to_owned() + " Foi assim que eu vi a cidade.";
        let segments = [
            at(0, 9_000, one, &long),
            at(11_400, 12_000, one, "Minha mãe guardou a chave."),
            at(12_100, 13_000, one, "A gente foi até a prefeitura e"),
            at(13_000, 14_000, other, "Quem estava lá?"),
        ];
        let list = seen(&segments, "pt-BR", &[Fix::Incomplete, Fix::Paragraph].into());
        let kinds: Vec<_> = list.iter().map(|one| (one.fix, one.segment, one.detail.as_str())).collect();
        assert_eq!(kinds, [(Fix::Paragraph, segments[1].id, "2400"), (Fix::Incomplete, segments[2].id, "")]);
        assert_eq!(apply(&segments[2].text, [&list[1]]), "A gente foi até a prefeitura e [interrompido]");
        let opened = reviewed(&segments[1], &[&list[0]]).unwrap();
        assert!(opened.paragraph && opened.text == segments[1].text && opened.origin == Origin::Machine);
    }

    #[test]
    fn a_name_that_is_almost_one_of_the_glossary_is_suggested() {
        let known = |name: &str, wrong: &[&str]| Known {
            name: name.into(),
            wrong: wrong.iter().map(|one| (*one).to_owned()).collect(),
            glossary: "Geral".into(),
        };
        let names = Names::new(vec![
            known("Elena Varga", &[]),
            known("Volodymyr Zelensky", &["Zelenskyy", "Selenski"]),
            known("Austrália", &[]),
            known("Áustria", &[]),
            known("Irã", &[]),
        ]);
        let found = |text: &str| -> Vec<String> {
            names
                .almost(text)
                .into_iter()
                .map(|(piece, known)| format!("{}>{}", &text[piece.from..piece.to], known.name))
                .collect()
        };
        assert_eq!(found("A ministra, Elena Barga, não respondeu."), ["Elena Barga>Elena Varga"]);
        assert_eq!(found("O presidente Selenski falou."), ["Selenski>Volodymyr Zelensky"]);
        for right in [
            "A Áustria e a Austrália.",
            "Elena Varga chegou.",
            "a elena barga é minha vizinha",
            "O Iraque respondeu.",
            "Uma vaga na varanda.",
        ] {
            assert!(found(right).is_empty(), "{right}: {:?}", found(right));
        }
    }

    #[test]
    fn two_suggestions_over_the_same_word_become_one() {
        let segment = said("a ministra elena barga chegou");
        let name = Suggestion::new(
            &segment,
            Fix::Name,
            vec![Piece { from: 11, to: 22, text: "Elena Varga".into() }],
            String::new(),
        );
        let written = changes(&segment, "A ministra Elena Barga chegou.", &all());
        let list = without_overlaps([vec![name], written]);
        assert_eq!(apply(&segment.text, &list), "A ministra Elena Varga chegou.");
    }
}
