//! Finding a text inside another, for searching and for replacing in many places at once.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Query {
    pub text: String,
    #[serde(default)]
    pub case: bool,
    /// Not inside another word.
    #[serde(default)]
    pub whole: bool,
    /// Also the words that are nearly the same: another ending, or one letter that the engine heard wrong.
    #[serde(default)]
    pub similar: bool,
}

/// A piece of a text, that is or is not what was looked for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Piece {
    pub text: String,
    pub hit: bool,
}

struct Letter {
    at: usize,
    end: usize,
    plain: char,
}

fn letters(text: &str, case: bool) -> Vec<Letter> {
    text.char_indices()
        .flat_map(|(at, c)| {
            let end = at + c.len_utf8();
            let small: Vec<char> = if case { vec![c] } else { c.to_lowercase().collect() };
            small.into_iter().map(move |plain| Letter { at, end, plain })
        })
        .collect()
}

/// How many letters have to change to make one word of the other. It stops counting when they are clearly different.
fn distance(a: &[char], b: &[char], most: usize) -> usize {
    if a.len().abs_diff(b.len()) > most {
        return most + 1;
    }
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.iter().enumerate() {
        let mut corner = row[0];
        row[0] = i + 1;
        for (j, y) in b.iter().enumerate() {
            let changed = corner + usize::from(x != y);
            corner = row[j + 1];
            row[j + 1] = changed.min(corner + 1).min(row[j] + 1);
        }
    }
    row[b.len()]
}

fn alike(word: &[char], wanted: &[char]) -> bool {
    if word == wanted {
        return true;
    }
    // Short words are near too many others.
    let near = wanted.len() >= 5 && distance(word, wanted, 1) <= 1;
    let same = word.iter().zip(wanted).take_while(|(a, b)| a == b).count();
    let ending = wanted.len() >= 5 && same + 2 >= wanted.len() && word.len() <= wanted.len() + 2;
    near || ending
}

/// Where a query is, as places of the text in bytes.
pub fn find_all(text: &str, query: &Query) -> Vec<(usize, usize)> {
    let wanted: Vec<char> = letters(query.text.trim(), query.case).into_iter().map(|letter| letter.plain).collect();
    let all = letters(text, query.case);
    if wanted.is_empty() || wanted.len() > 500 {
        return Vec::new();
    }
    let mut found = Vec::new();
    if query.similar && wanted.iter().all(|c| c.is_alphanumeric()) {
        let mut start = 0;
        while start < all.len() {
            let length = all[start..].iter().take_while(|letter| letter.plain.is_alphanumeric()).count();
            let word: Vec<char> = all[start..start + length].iter().map(|letter| letter.plain).collect();
            if length > 0 && alike(&word, &wanted) {
                found.push((all[start].at, all[start + length - 1].end));
            }
            start += length.max(1);
        }
        return found;
    }
    let mut start = 0;
    while start + wanted.len() <= all.len() {
        let end = start + wanted.len();
        let same = all[start..end].iter().map(|letter| letter.plain).eq(wanted.iter().copied());
        let part = |at: Option<usize>, edge: char| {
            edge.is_alphanumeric() && at.and_then(|at| all.get(at)).is_some_and(|letter| letter.plain.is_alphanumeric())
        };
        let whole = !part(start.checked_sub(1), wanted[0]) && !part(Some(end), wanted[wanted.len() - 1]);
        if same && (whole || !query.whole) {
            found.push((all[start].at, all[end - 1].end));
            start = end;
        } else {
            start += 1;
        }
    }
    found
}

/// The text cut where the query is, to show it. None when it is not there.
pub fn pieces(text: &str, query: &Query) -> Option<Vec<Piece>> {
    let found = find_all(text, query);
    let mut out = Vec::new();
    let mut last = 0;
    for (from, to) in &found {
        if *from > last {
            out.push(Piece { text: text[last..*from].to_owned(), hit: false });
        }
        out.push(Piece { text: text[*from..*to].to_owned(), hit: true });
        last = *to;
    }
    if last < text.len() {
        out.push(Piece { text: text[last..].to_owned(), hit: false });
    }
    (!found.is_empty()).then_some(out)
}

/// The text with something else in each place.
pub fn replace_all(text: &str, query: &Query, with: &str) -> String {
    let mut out = String::new();
    let mut last = 0;
    for (from, to) in find_all(text, query) {
        out.push_str(&text[last..from]);
        out.push_str(with);
        last = to;
    }
    out + &text[last..]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn query(text: &str, case: bool, whole: bool, similar: bool) -> Query {
        Query { text: text.into(), case, whole, similar }
    }

    #[test]
    fn each_choice_finds_what_it_says() {
        let text = "A Comporta, as comportas e a comforta. Comportamento!";
        for (query, count) in [
            (query("comporta", false, false, false), 3),
            (query("comporta", false, true, false), 1),
            (query("comporta", true, false, false), 1),
            (query("comporta", false, true, true), 3),
            (query("Comporta,", false, true, false), 1),
            (query("a", false, true, false), 2),
            (query("rio", false, true, true), 0),
            (query("", false, false, true), 0),
        ] {
            assert_eq!(find_all(text, &query).len(), count, "{query:?}");
        }
        assert_eq!(
            replace_all(text, &query("comporta", false, true, true), "floodgate"),
            "A floodgate, as floodgate e a floodgate. Comportamento!"
        );
    }

    #[test]
    fn places_are_right_with_letters_of_any_size() {
        let text = "İstanbul 河流 não, NÃO";
        assert_eq!(replace_all(text, &query("não", false, true, false), "sim"), "İstanbul 河流 sim, sim");
        assert_eq!(replace_all(text, &query("河", false, true, false), "x"), "İstanbul 河流 não, NÃO");
        assert_eq!(replace_all(text, &query("河", false, false, false), "x"), "İstanbul x流 não, NÃO");
        let shown = pieces("aXa", &query("x", false, false, false)).unwrap();
        assert_eq!(
            shown.iter().map(|one| (one.text.as_str(), one.hit)).collect::<Vec<_>>(),
            [("a", false), ("X", true), ("a", false)]
        );
        assert!(pieces("aaa", &query("x", false, false, false)).is_none());
    }
}
