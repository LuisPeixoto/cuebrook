//! How a text changes. Every function takes segments and gives back the ones that go in their place, and never touches the library.

use crate::{Origin, Segment, SegmentId, Word};

/// The words of a text, each with the space before it, as the engines write them.
pub(crate) fn tokens(text: &str) -> Vec<String> {
    text.split_whitespace().map(|word| format!(" {word}")).collect()
}

fn same(a: &str, b: &str) -> bool {
    let plain =
        |text: &str| -> String { text.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect() };
    let (one, other) = (plain(a), plain(b));
    if one.is_empty() { a.trim() == b.trim() } else { one == other }
}

/// The longest list of words that both texts have in the same order, as pairs of positions.
pub(crate) fn common(old: &[Word], new: &[String]) -> Vec<(usize, usize)> {
    let start = old.iter().zip(new).take_while(|(a, b)| same(&a.text, b)).count();
    let end = old[start..].iter().rev().zip(new[start..].iter().rev()).take_while(|(a, b)| same(&a.text, b)).count();
    let (a, b) = (&old[start..old.len() - end], &new[start..new.len() - end]);
    let mut pairs: Vec<_> = (0..start).map(|at| (at, at)).collect();
    // Most changes are small. A text written again from the start has nothing to compare.
    if a.len() * b.len() <= 4_000_000 {
        let width = b.len() + 1;
        let mut best = vec![0_u32; (a.len() + 1) * width];
        for i in (0..a.len()).rev() {
            for j in (0..b.len()).rev() {
                best[i * width + j] = if same(&a[i].text, &b[j]) {
                    best[(i + 1) * width + j + 1] + 1
                } else {
                    best[(i + 1) * width + j].max(best[i * width + j + 1])
                };
            }
        }
        let (mut i, mut j) = (0, 0);
        while i < a.len() && j < b.len() {
            if same(&a[i].text, &b[j]) {
                pairs.push((start + i, start + j));
                (i, j) = (i + 1, j + 1);
            } else if best[(i + 1) * width + j] >= best[i * width + j + 1] {
                i += 1;
            } else {
                j += 1;
            }
        }
    }
    pairs.extend((0..end).map(|at| (old.len() - end + at, new.len() - end + at)));
    pairs
}

/// Puts the words of a new text in the time of the old ones. A word that stayed keeps its time. The new ones share the room between the
/// two that stayed around them, by their length, and are as sure as a person is.
pub fn realign(segment: &Segment, text: &str) -> Vec<Word> {
    let new = tokens(text);
    if segment.words.is_empty() || new.is_empty() {
        return Vec::new();
    }
    let pairs = common(&segment.words, &new);
    let mut out: Vec<Word> = Vec::with_capacity(new.len());
    let mut next = pairs.iter().peekable();
    let mut at = 0;
    while at < new.len() {
        if let Some((old, _)) = next.next_if(|(_, new)| *new == at) {
            out.push(Word { text: new[at].clone(), ..segment.words[*old].clone() });
            at += 1;
            continue;
        }
        let until = next.peek().map_or(new.len(), |(_, new)| *new);
        let from = out.last().map_or(segment.from, |word| word.to);
        let to = next.peek().map_or(segment.to, |(old, _)| segment.words[*old].from).max(from);
        let letters: u64 = new[at..until].iter().map(|word| word.chars().count() as u64).sum();
        let mut done = 0;
        for word in &new[at..until] {
            let start = from + (to - from) * done / letters;
            done += word.chars().count() as u64;
            out.push(Word {
                text: word.clone(),
                from: start,
                to: from + (to - from) * done / letters,
                confidence: 1.0,
            });
        }
        at = until;
    }
    out
}

/// The same segment with another text.
pub fn write(segment: &Segment, text: &str) -> Segment {
    let text = text.trim();
    let words = if text == segment.text { segment.words.clone() } else { realign(segment, text) };
    Segment { text: text.to_owned(), words, origin: Origin::Person, ..segment.clone() }
}

/// Cuts a segment in two, before this letter. The time is the one of the word that starts there, or the share of the text.
pub fn split(segment: &Segment, at: usize) -> Option<[Segment; 2]> {
    let (place, _) = segment.text.char_indices().nth(at)?;
    let (left, right) = segment.text.split_at(place);
    let (left, right) = (left.trim(), right.trim());
    if left.is_empty() || right.is_empty() {
        return None;
    }
    let count = tokens(left).len();
    // A cut inside a word leaves half of it on each side, and none of them has a time of its own.
    let whole = count + tokens(right).len() == segment.words.len();
    let letters = segment.text.chars().count() as u64;
    let time = if whole {
        segment.words[count].from
    } else {
        segment.from + (segment.to - segment.from) * at as u64 / letters
    };
    let time = time.clamp(segment.from, segment.to);
    let (before, after) = if whole { segment.words.split_at(count) } else { (&[][..], &[][..]) };
    let end = before.last().map_or(time, |word| word.to.clamp(segment.from, time));
    let first = Segment { to: end.max(segment.from), text: left.to_owned(), words: before.to_vec(), ..segment.clone() };
    let second =
        Segment { id: SegmentId::new(), from: time, text: right.to_owned(), words: after.to_vec(), ..segment.clone() };
    Some([first, second])
}

/// Makes one segment of many, that come in the order of their time. It keeps the name of the first.
pub fn join(segments: &[Segment]) -> Option<Segment> {
    let first = segments.first()?;
    if segments.len() < 2 {
        return None;
    }
    // Languages without spaces are joined without one.
    let glue = |a: &str, b: &str| {
        let wide = |c: Option<char>| {
            c.is_some_and(|c| matches!(u32::from(c), 0x0E00..=0x0EFF | 0x3000..=0x30FF | 0x3400..=0x9FFF))
        };
        if a.is_empty() || b.is_empty() || (wide(a.chars().last()) && wide(b.chars().next())) { "" } else { " " }
    };
    let text = segments.iter().fold(String::new(), |text, one| {
        let space = glue(&text, &one.text);
        text + space + &one.text
    });
    let timed = segments.iter().all(|one| !one.words.is_empty() || one.text.is_empty());
    let notes: Vec<_> = segments.iter().map(|one| one.note.trim()).filter(|note| !note.is_empty()).collect();
    let sources: Vec<_> = segments.iter().filter_map(|one| one.source_text.as_deref()).collect();
    Some(Segment {
        to: segments.iter().map(|one| one.to).max()?,
        text,
        words: if timed { segments.iter().flat_map(|one| one.words.clone()).collect() } else { Vec::new() },
        reviewed: segments.iter().all(|one| one.reviewed),
        locked: segments.iter().any(|one| one.locked),
        favorite: segments.iter().any(|one| one.favorite),
        note: notes.join("\n"),
        source_text: (!sources.is_empty()).then(|| sources.join(" ")),
        origin: Origin::Person,
        ..first.clone()
    })
}

/// Gives a segment another time. Its words are stretched with it.
pub fn retime(segment: &Segment, from: u64, to: u64) -> Option<Segment> {
    if from >= to {
        return None;
    }
    let (start, length) = (segment.from, (segment.to - segment.from).max(1));
    let place = |time: u64| from + (time.clamp(start, segment.to) - start) * (to - from) / length;
    let words =
        segment.words.iter().map(|word| Word { from: place(word.from), to: place(word.to), ..word.clone() }).collect();
    Some(Segment { from, to, words, ..segment.clone() })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn segment(text: &str) -> Segment {
        let words: Vec<_> = tokens(text)
            .into_iter()
            .zip(0..)
            .map(|(text, at)| Word { text, from: 1_000 + at * 100, to: 1_080 + at * 100, confidence: 0.4 })
            .collect();
        let to = words.last().map_or(2_000, |word| word.to);
        Segment { words, ..Segment::new(1_000, to, text, Origin::Machine) }
    }

    fn times(words: &[Word]) -> Vec<(&str, u64, u64)> {
        words.iter().map(|word| (word.text.trim(), word.from, word.to)).collect()
    }

    #[test]
    fn a_word_that_stayed_keeps_its_time_and_a_new_one_goes_between() {
        let old = segment("the dam was open twice");
        let new = write(&old, "The floodgate was opened wide twice.");
        assert_eq!(
            times(&new.words),
            [
                ("The", 1000, 1080),
                ("floodgate", 1080, 1200),
                ("was", 1200, 1280),
                ("opened", 1280, 1350),
                ("wide", 1350, 1400),
                ("twice.", 1400, 1480)
            ]
        );
        assert_eq!((new.words[0].confidence, new.words[1].confidence, new.origin), (0.4, 1.0, Origin::Person));
        assert!(write(&old, "").words.is_empty());
        assert_eq!(write(&old, " the dam was open twice ").words, old.words);
    }

    #[test]
    fn a_cut_and_a_join_give_back_the_same_text_and_times() {
        let old = segment("one two three four");
        for at in 1..18 {
            let Some([first, second]) = split(&old, at) else { continue };
            assert_eq!((first.id, first.from, second.to), (old.id, old.from, old.to));
            assert!(first.to <= second.from && second.id != old.id, "{at}");
            let back = join(&[first, second]).unwrap();
            // Inside a word there is no way back: a person cut it.
            if old.text.as_bytes()[at] == b' ' || old.text.as_bytes()[at - 1] == b' ' {
                assert_eq!(
                    (back.text.as_str(), &back.words, back.from, back.to),
                    (old.text.as_str(), &old.words, old.from, old.to)
                );
            }
        }
        assert!(split(&old, 0).is_none() && split(&old, 99).is_none() && join(&[old]).is_none());
        let chinese = join(&[segment("河流"), segment("不等")]).unwrap();
        assert_eq!(chinese.text, "河流不等");
    }

    #[test]
    fn a_new_time_takes_the_words_along() {
        let old = segment("one two");
        let new = retime(&old, 0, 360).unwrap();
        assert_eq!(times(&new.words), [("one", 0, 160), ("two", 200, 360)]);
        assert!(retime(&old, 5, 5).is_none());
    }
}
