//! From speech to subtitles: where one ends and where its lines break.

use cuebrook_core::{Segment, Word};
use icu_segmenter::WordSegmenter;
use icu_segmenter::options::WordBreakInvariantOptions;

use crate::rules::{Rules, has_no_spaces, leans, width};

/// A subtitle that was made from a passage, or from the end of one and the start of the next.
#[derive(Debug, Clone, PartialEq)]
pub struct Made {
    pub from: u64,
    pub to: u64,
    /// With `\n` between its lines.
    pub text: String,
    pub words: Vec<Word>,
    /// The place, in the list of passages, of the one where it starts.
    pub of: usize,
}

/// A word with the punctuation that goes with it.
#[derive(Debug, Clone)]
struct Token {
    text: String,
    from: u64,
    to: u64,
    confidence: f32,
    of: usize,
    /// There is a space before it.
    apart: bool,
    width: usize,
}

const OPENING: &str = "([{«“‘¿¡「『（【《〈";
/// A silence this long is where people breathe.
const BREATH: u64 = 350;
/// After a silence this long, what comes is another subtitle, whatever the text says.
const SILENCE: u64 = 1_500;
/// Passages farther than this from each other are not the same sentence.
const APART: u64 = 1_200;
const BAD: u32 = 60;

fn pieces(text: &str, language: &str) -> Vec<(String, bool)> {
    let mut out: Vec<(String, bool)> = Vec::new();
    if !has_no_spaces(language) {
        for word in text.split_whitespace() {
            // A sign alone, such as a dash, stays with the word before it.
            match out
                .last_mut()
                .filter(|_| !word.chars().any(char::is_alphanumeric) && !word.starts_with(|c| OPENING.contains(c)))
            {
                Some(last) => {
                    last.0.push(' ');
                    last.0.push_str(word);
                }
                None => out.push((word.to_owned(), true)),
            }
        }
        return out;
    }
    let segmenter = WordSegmenter::new_auto(WordBreakInvariantOptions::default());
    let ends: Vec<_> = segmenter.segment_str(text).collect();
    let mut space = false;
    let mut open = false;
    for pair in ends.windows(2) {
        let piece = &text[pair[0]..pair[1]];
        if piece.trim().is_empty() {
            space = true;
            continue;
        }
        let is_word = piece.chars().any(char::is_alphanumeric);
        let opens = piece.starts_with(|c| OPENING.contains(c));
        match out.last_mut().filter(|_| (open || (!is_word && !opens)) && !space) {
            Some(last) => last.0.push_str(piece),
            None => out.push((piece.to_owned(), space)),
        }
        open = opens;
        space = false;
    }
    out
}

/// The pieces of a passage, each one with the time when it is said.
fn tokens(one: &Segment, of: usize, language: &str) -> Vec<Token> {
    let letters = |text: &str| text.chars().filter(|c| !c.is_whitespace()).count() as u64;
    // Where each letter is in time. The words of the engine say it; without them, the letters share the passage.
    let mut marks: Vec<(u64, u64, u64, f32)> = Vec::with_capacity(one.words.len());
    let mut done = 0;
    for word in &one.words {
        let count = letters(&word.text);
        if count > 0 {
            marks.push((done, word.from, word.to, word.confidence));
            done += count;
        }
    }
    let total = letters(&one.text).max(1);
    let share = |at: u64| one.from + (one.to - one.from) * at.min(total) / total;
    let exact = done == total;
    let place = |at: u64, end: bool| -> (u64, f32) {
        if !exact {
            return (share(at), 1.0);
        }
        // The end of a word is a place of that word, and not of the next one.
        let letter = if end { at.saturating_sub(1) } else { at };
        let found = marks.partition_point(|mark| mark.0 <= letter).saturating_sub(1);
        let (first, from, to, confidence) = marks[found];
        let next = marks.get(found + 1).map_or(total, |mark| mark.0);
        (from + (to - from) * (at - first).min(next - first) / (next - first).max(1), confidence)
    };
    let mut at = 0;
    pieces(&one.text, language)
        .into_iter()
        .map(|(text, apart)| {
            let count = letters(&text);
            let ((from, confidence), (to, _)) = (place(at, false), place(at + count, true));
            at += count;
            Token { width: width(&text), text, from, to: to.max(from), confidence, of, apart }
        })
        .collect()
}

fn ends_with(text: &str, signs: &str) -> bool {
    text.trim_end_matches(['"', '\'', '”', '’', '»', ')', ']', '」', '』', '）']).ends_with(|c| signs.contains(c))
}

/// How bad it is to part these two words, from nothing to very bad.
fn cost_after(one: &Token, next: &Token, language: &str) -> u32 {
    if ends_with(&one.text, ".!?…。！？؟।") && !leans(language, &one.text) {
        return 0;
    }
    if ends_with(&one.text, ",;:—–、，；：،؛") {
        return 2;
    }
    if leans(language, &one.text) {
        return BAD;
    }
    let capital = |text: &str| text.trim_start_matches(|c| OPENING.contains(c)).starts_with(char::is_uppercase);
    if capital(&one.text) && capital(&next.text) {
        // In German every noun is written so.
        return if language.starts_with("de") { 14 } else { BAD };
    }
    if one.text.chars().all(|c| c.is_ascii_digit()) {
        return 25;
    }
    if next.from.saturating_sub(one.to) >= BREATH {
        return 3;
    }
    if leans(language, &next.text) { 5 } else { 9 }
}

fn wide(tokens: &[Token]) -> usize {
    tokens.iter().enumerate().map(|(at, one)| one.width + usize::from(at > 0 && one.apart)).sum()
}

fn joined(tokens: &[Token]) -> String {
    let mut out = String::new();
    for (at, one) in tokens.iter().enumerate() {
        if at > 0 && one.apart {
            out.push(' ');
        }
        out.push_str(&one.text);
    }
    out
}

/// Where the lines of a subtitle end, and how good it is. None when it does not fit.
fn lines(tokens: &[Token], costs: &[u32], rules: &Rules) -> Option<(Vec<usize>, u32)> {
    let whole = wide(tokens);
    // Even two words in one line are cut when they do not fit, and a single long word goes as it is.
    if whole <= rules.line || tokens.len() == 1 {
        return Some((vec![tokens.len()], 0));
    }
    if rules.lines == 1 || whole > rules.line * rules.lines + rules.lines {
        return None;
    }
    let mut best: Option<(Vec<usize>, u32)> = None;
    let mut try_with = |ends: Vec<usize>| {
        let mut start = 0;
        let mut widths = Vec::with_capacity(ends.len());
        for end in &ends {
            widths.push(wide(&tokens[start..*end]));
            start = *end;
        }
        if widths.iter().zip(&ends).enumerate().any(|(at, (width, end))| {
            let first = if at == 0 { 0 } else { ends[at - 1] };
            *width > rules.line && end - first > 1
        }) {
            return;
        }
        let (most, least) = (widths.iter().max().unwrap_or(&0), widths.iter().min().unwrap_or(&0));
        let uneven = u32::try_from((most - least) * 10 / rules.line).unwrap_or(10);
        // When it cannot be even, the shorter line goes over the longer one.
        let heavy = u32::from(widths[0] > widths[widths.len() - 1]);
        let parted: u32 = ends[..ends.len() - 1].iter().map(|end| costs[*end - 1]).sum();
        let cost = if rules.meaning { parted } else { 0 } + uneven + heavy;
        if best.as_ref().is_none_or(|(_, other)| cost < *other) {
            best = Some((ends, cost));
        }
    };
    let count = tokens.len();
    for first in 1..count {
        try_with(vec![first, count]);
        if rules.lines >= 3 && whole > rules.line * 2 {
            for second in first + 1..count {
                try_with(vec![first, second, count]);
            }
        }
    }
    best
}

/// The lines of a text that is already one subtitle. What does not fit is parted in the best place there is.
pub fn wrap(text: &str, rules: &Rules, language: &str) -> String {
    let rules = rules.safe();
    let whole = Segment::new(0, 1, text, cuebrook_core::Origin::Machine);
    let list = tokens(&whole, 0, language);
    if list.is_empty() {
        return String::new();
    }
    let costs = costs(&list, language);
    let ends = lines(&list, &costs, &rules).map_or_else(
        || {
            // Too long for the rules: lines as full as they can be, and the check points it out.
            let mut ends = Vec::new();
            let mut start = 0;
            for at in 1..=list.len() {
                if at == list.len() || wide(&list[start..=at]) > rules.line {
                    ends.push(at);
                    start = at;
                }
            }
            ends
        },
        |(ends, _)| ends,
    );
    let mut start = 0;
    let parts = ends.iter().map(|end| {
        let line = joined(&list[start..*end]);
        start = *end;
        line
    });
    parts.collect::<Vec<_>>().join("\n")
}

fn costs(list: &[Token], language: &str) -> Vec<u32> {
    let mut out: Vec<_> = list.windows(2).map(|pair| cost_after(&pair[0], &pair[1], language)).collect();
    out.push(0);
    out
}

/// Makes subtitles of a text. Passages of the same person that follow each other are one speech, so a sentence that the engine cut in the
/// middle is whole again.
pub fn cut(passages: &[Segment], rules: &Rules, language: &str) -> Vec<Made> {
    let rules = rules.safe();
    let mut out: Vec<Made> = Vec::new();
    let mut start = 0;
    while start < passages.len() {
        let mut end = start + 1;
        while end < passages.len()
            && rules.split
            && passages[end].speaker == passages[end - 1].speaker
            && passages[end].from >= passages[end - 1].to.saturating_sub(200)
            && passages[end].from.saturating_sub(passages[end - 1].to) < APART
        {
            end += 1;
        }
        let list: Vec<_> = (start..end).flat_map(|at| tokens(&passages[at], at, language)).collect();
        if !list.is_empty() {
            speech(&list, &rules, language, &mut out);
        }
        start = end;
    }
    time(&mut out, &rules);
    out
}

fn speech(list: &[Token], rules: &Rules, language: &str, out: &mut Vec<Made>) {
    let count = list.len();
    let costs = costs(list, language);
    // The best way to cut from each word to the end, found from the end to the start.
    let mut best: Vec<(u32, usize, Vec<usize>)> = vec![(0, count, Vec::new()); count + 1];
    for at in (0..count).rev() {
        let mut found: Option<(u32, usize, Vec<usize>)> = None;
        for end in at + 1..=count {
            let part = &list[at..end];
            let alone = part.len() == 1;
            let silence = if alone { 0 } else { list[end - 1].from.saturating_sub(list[end - 2].to) };
            let spoken = list[end - 1].to.saturating_sub(list[at].from);
            if !alone && ((rules.pauses && silence >= SILENCE) || (spoken > rules.longest && rules.split)) {
                break;
            }
            let Some((ends, inside)) = lines(part, &costs[at..end], rules) else {
                if rules.split && wide(part) > rules.line * rules.lines {
                    break;
                }
                continue;
            };
            // Without cutting, only the whole passage is an answer.
            if !rules.split && end != count {
                continue;
            }
            let room = list.get(end).map_or(u64::MAX, |next| next.from.saturating_sub(rules.gap));
            let shown = spoken.max(rules.shortest).max(1).min(room.saturating_sub(list[at].from).max(spoken).max(1));
            let letters = (wide(part) as u64) * 1_000;
            let fast = u32::try_from((letters / shown).saturating_sub(rules.speed as u64)).unwrap_or(0);
            let short = u32::from(shown < rules.shortest) * 16;
            let breath =
                if rules.pauses && silence >= BREATH { u32::try_from(silence / 60).unwrap_or(20).min(25) } else { 0 };
            // A sentence that ends in the middle could have ended the subtitle.
            let sentences = costs[at..end - 1].iter().filter(|cost| **cost == 0).count();
            let parted = if rules.meaning { costs[end - 1] } else { 5 };
            let cost = 8
                + parted
                + inside
                + fast * 3
                + short
                + breath
                + u32::try_from(sentences * 5).unwrap_or(5)
                + best[end].0;
            if found.as_ref().is_none_or(|(other, ..)| cost < *other) {
                found = Some((cost, end, ends));
            }
        }
        // A silence inside a word cannot happen, so one word alone always fits, and there is always an answer when it cuts.
        best[at] = found.unwrap_or_else(|| {
            let part = &list[at..];
            let text = wrap(&joined(part), rules, language);
            let mut ends: Vec<_> = Vec::new();
            let mut done = 0;
            for line in text.lines() {
                let mut taken = done;
                while taken < part.len() && wide(&part[done..=taken]) <= width(line) {
                    taken += 1;
                }
                done = taken.max(done + 1).min(part.len());
                ends.push(done);
            }
            if ends.last() != Some(&part.len()) {
                ends.push(part.len());
            }
            (BAD, count, ends)
        });
    }
    let mut at = 0;
    while at < count {
        let (_, end, ends) = &best[at];
        let part = &list[at..*end];
        let mut first = 0;
        let text: Vec<_> = ends
            .iter()
            .map(|last| {
                let line = joined(&part[first..*last]);
                first = *last;
                line
            })
            .collect();
        out.push(Made {
            from: part[0].from,
            to: part[part.len() - 1].to.max(part[0].from + 1),
            text: text.join("\n"),
            words: part
                .iter()
                .map(|one| Word { text: one.text.clone(), from: one.from, to: one.to, confidence: one.confidence })
                .collect(),
            of: part[0].of,
        });
        at = *end;
    }
}

/// Gives each subtitle the time to be read, without taking the one of the next.
fn time(list: &mut [Made], rules: &Rules) {
    for at in 0..list.len() {
        let next = list.get(at + 1).map(|next| next.from);
        let one = &mut list[at];
        let letters = one.text.chars().count() as u64;
        let wanted = (letters * 1_000).div_ceil(rules.speed as u64).max(rules.shortest).min(rules.longest);
        let mut to = one.to.max(one.from + wanted);
        if let Some(next) = next {
            let edge = next.saturating_sub(rules.gap);
            // Two people at the same time: without the rule, both stay.
            if edge > one.from && (rules.overlaps || one.to <= next) {
                to = to.min(edge.max(one.from + 1));
            }
        }
        one.to = to;
    }
    if rules.overlaps {
        for at in 1..list.len() {
            let edge = list[at - 1].to + rules.gap;
            if list[at].from < edge && list[at].to > edge {
                list[at].from = edge;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use cuebrook_core::Origin;

    use super::*;

    fn said(from: u64, to: u64, text: &str) -> Segment {
        Segment::new(from, to, text, Origin::Machine)
    }

    #[test]
    fn lines_break_by_meaning() {
        for (language, text, wanted) in [
            (
                "pt-BR",
                "O engenheiro disse que ninguém queria assinar a ordem da comporta.",
                "O engenheiro disse que ninguém\nqueria assinar a ordem da comporta.",
            ),
            (
                "en",
                "Nobody wanted to sign the order that opened the old floodgate.",
                "Nobody wanted to sign the order\nthat opened the old floodgate.",
            ),
            (
                "pt-BR",
                "Quem mandou abrir a comporta foi Tomás Reis naquela noite.",
                "Quem mandou abrir a comporta\nfoi Tomás Reis naquela noite.",
            ),
            ("en", "Short enough.", "Short enough."),
            (
                "zh-Hans",
                "河流不会等城市做决定，所以水自己决定了整座城市的命运。",
                "河流不会等城市做决定，\n所以水自己决定了整座城市的命运。",
            ),
        ] {
            assert_eq!(wrap(text, &Rules::of(language), language), wanted);
        }
    }

    #[test]
    fn a_sentence_that_the_engine_cut_is_whole_again() {
        let list = [said(0, 2_000, "The water came to the"), said(2_050, 4_000, "school in the morning.")];
        let made = cut(&list, &Rules::of("en"), "en");
        assert_eq!(made.len(), 1);
        assert_eq!(made[0].text.replace('\n', " "), "The water came to the school in the morning.");
        // Somebody else speaks: they are never in the same subtitle.
        let mut other = list.clone();
        other[1].speaker = Some(cuebrook_core::SpeakerId::new());
        assert_eq!(cut(&other, &Rules::of("en"), "en").len(), 2);
    }

    #[test]
    fn a_long_speech_obeys_every_rule_in_each_language() {
        let texts = [
            (
                "en",
                "When did you first notice the water rising? The spring before the bridge closed. The river does not wait for the city to decide, and nobody at the city council wanted to sign their name under the order that Tomás Reis had written by hand in the winter of 1987.",
            ),
            (
                "pt-BR",
                "Quando você percebeu que a água estava subindo? Na primavera antes de fecharem a ponte. O rio não espera a cidade decidir, e ninguém na câmara queria assinar embaixo da ordem que Tomás Reis escreveu à mão no inverno de 1987.",
            ),
            (
                "es",
                "¿Cuándo notó por primera vez que el agua subía? La primavera antes de que cerraran el puente. El río no espera a que la ciudad decida, y nadie en el ayuntamiento quería firmar la orden que Tomás Reis escribió a mano en el invierno de 1987.",
            ),
            (
                "ar",
                "متى لاحظت لأول مرة أن الماء يرتفع؟ في الربيع قبل إغلاق الجسر. النهر لا ينتظر قرار المدينة، ولم يرغب أحد في التوقيع على الأمر الذي كتبه بخط يده في شتاء ذلك العام.",
            ),
            (
                "zh-Hans",
                "你第一次注意到水位上涨是什么时候？在大桥关闭之前的那个春天。河流不会等城市做决定，市议会里没有人愿意在那份手写的命令上签字，那是一九八七年的冬天。",
            ),
        ];
        for (language, text) in texts {
            let rules = Rules::of(language);
            let length = text.chars().count() as u64 * 1_000 / (rules.speed as u64 - 3);
            let made = cut(&[said(1_000, 1_000 + length, text)], &rules, language);
            let plain = |text: &str| text.split_whitespace().collect::<String>();
            assert_eq!(
                made.iter().map(|one| plain(&one.text)).collect::<String>(),
                plain(text),
                "{language}: no letter is lost"
            );
            for (at, one) in made.iter().enumerate() {
                let lines: Vec<_> = one.text.lines().collect();
                assert!(
                    lines.len() <= 2 && lines.iter().all(|line| width(line) <= rules.line),
                    "{language}: {:?}",
                    one.text
                );
                assert!(
                    (rules.shortest..=rules.longest).contains(&(one.to - one.from)),
                    "{language}: {} ms",
                    one.to - one.from
                );
                assert!(
                    crate::rules::speed(&one.text, one.to - one.from) <= rules.speed + 1,
                    "{language}: {:?}",
                    one.text
                );
                for line in &lines {
                    let last = line.split_whitespace().last().unwrap();
                    assert!(!leans(language, last), "{language}: a line ends with {last:?}: {made:#?}");
                    assert!(!line.ends_with("Tomás"), "{language}: a name was parted");
                }
                if let Some(next) = made.get(at + 1) {
                    assert!(one.to + rules.gap <= next.from, "{language}: no gap after {:?}", one.text);
                }
            }
            assert!(made.len() >= 3, "{language}");
        }
    }

    #[test]
    fn words_keep_the_time_when_they_are_said() {
        let mut one = said(0, 4_000, "One two three four");
        one.words = ["One", " two", " three", " four"]
            .iter()
            .zip([(0, 300), (300, 600), (3_000, 3_400), (3_400, 4_000)])
            .map(|(text, (from, to))| Word { text: (*text).into(), from, to, confidence: 0.9 })
            .collect();
        let made = cut(&[one], &Rules::of("en"), "en");
        // There is a long silence in the middle, and the subtitle respects it.
        assert_eq!(
            made.iter().map(|one| (one.from, one.text.as_str())).collect::<Vec<_>>(),
            [(0, "One two"), (3_000, "three four")]
        );
        assert_eq!((made[1].words[1].from, made[1].words[1].to), (3_400, 4_000));
    }

    #[test]
    fn odd_texts_never_stop_it() {
        let long = "a".repeat(300);
        for text in ["", " ", "...", "— —", &long, "🙂🙂🙂", "a\nb\n\nc"] {
            for language in ["en", "th", "zz"] {
                let made = cut(&[said(0, 10, text)], &Rules::of(language), language);
                assert!(made.iter().all(|one| one.to > one.from && !one.text.trim().is_empty()));
            }
        }
        let off = Rules { split: false, ..Rules::default() };
        assert_eq!(cut(&[said(0, 10_000, &"word ".repeat(60))], &off, "en").len(), 1);
    }
}
