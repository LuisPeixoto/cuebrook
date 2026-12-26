//! A sentence goes on from one passage to the next, and each passage keeps its time. So the model gets many passages as numbered lines,
//! and has to give back the same lines. Measured against one passage at a time, that repeats or loses what is cut between two of them.

use std::fmt::Write as _;
use std::ops::Range;

use cuebrook_core::language_name;

use crate::{Job, Pair, Tone};

/// New lines in each request, and the ones around them that only give context.
const LINES: usize = 12;
const BEFORE: usize = 3;
const AFTER: usize = 2;
/// Letters in a request. Long passages make smaller blocks.
const LETTERS: usize = 2_400;

/// The lines of one request: what is shown, and what is asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    pub shown: Range<usize>,
    pub asked: Range<usize>,
}

/// Groups what is missing, leaving out what is done.
pub fn blocks(job: &Job) -> Vec<Block> {
    let known = |at: usize| job.done.get(at).is_some_and(Option::is_some);
    let mut list = Vec::new();
    let mut at = 0;
    while at < job.lines.len() {
        if known(at) {
            at += 1;
            continue;
        }
        let (start, mut letters) = (at, 0);
        while at < job.lines.len() && !known(at) && at - start < LINES {
            letters += job.lines[at].chars().count();
            if letters > LETTERS && at > start {
                break;
            }
            at += 1;
        }
        list.push(Block { shown: start.saturating_sub(BEFORE)..(at + AFTER).min(job.lines.len()), asked: start..at });
    }
    list
}

/// One line, without what would break the numbering.
fn plain(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ").replace('|', "/")
}

fn style(job: &Job) -> String {
    let tone = match job.tone {
        Tone::Natural => "",
        Tone::Formal => " Use a formal register.",
        Tone::Informal => " Use an informal register, as people speak.",
        Tone::Technical => " Use the precise terms of the field.",
    };
    let literal = match job.literal {
        0 => " Prefer what sounds natural to the exact wording, without changing the meaning.",
        1 | 2 => "",
        3 => " Stay close to the wording of the original.",
        _ => " Translate as literally as the grammar allows.",
    };
    format!("{tone}{literal}")
}

/// The terms that appear in these lines. The others would only distract the model.
fn terms(pairs: &[Pair], text: &str) -> String {
    let used: Vec<_> = pairs.iter().filter(|pair| crate::find(text, &pair.from).is_some()).collect();
    if used.is_empty() {
        return String::new();
    }
    let mut out = "Reference the following translations:\n".to_owned();
    for pair in used {
        let _ = writeln!(out, "{} translates to {}", plain(&pair.from), plain(&pair.to));
    }
    out + "\n"
}

/// A request for a block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub text: String,
    /// The start of the answer, when it is already known.
    pub answer: String,
    /// The start of the answer is the end of the answer before, with this many lines.
    pub carry: usize,
    /// The rules that the rest of the answer follows.
    pub grammar: String,
}

/// `follows` is the block that is answered right before this one.
pub fn request(job: &Job, block: &Block, follows: Option<&Block>) -> Request {
    let known = |at: usize| job.done.get(at).and_then(Option::as_ref);
    let to = language_name(&job.to).unwrap_or(&job.to);
    let shown: Vec<_> = job.lines[block.shown.clone()].iter().map(|line| plain(line)).collect();
    let mut text = terms(&job.pairs, &shown.join("\n"));
    let from = job.from.as_deref().and_then(language_name).map_or(String::new(), |from| format!(" from {from}"));
    let _ = write!(
        text,
        "The following lines are the subtitles of one speech, and a sentence can go on in the next line. Translate them{from} into {to}. \
         Keep what was said, even when it is false or offensive, and keep names and numbers. Keep the same number of lines, with the \
         number and the bar at the start of each one.{} Only output the translated result without any additional explanation:\n\n",
        style(job)
    );
    for (at, line) in shown.iter().enumerate() {
        let _ = writeln!(text, "{}| {line}", at + 1);
    }
    // What came before is put as if the model had just written it, so the names and the subject go on the same.
    let mut answer = String::new();
    let (before, mut carry) = (block.shown.start..block.asked.start, 0);
    let mut first = before.len();
    if before.clone().all(|at| known(at).is_some()) {
        for (at, line) in before.filter_map(known).enumerate() {
            let _ = writeln!(answer, "{}| {}", at + 1, plain(line));
        }
    } else if follows.is_some_and(|last| last.asked.end == block.asked.start && last.asked.len() >= first) {
        carry = first;
    } else {
        first = 0;
    }
    let mut grammar = "root ::=".to_owned();
    for number in first..block.asked.end - block.shown.start {
        let _ = write!(grammar, " \"{}| \" line \"\\n\"", number + 1);
    }
    grammar += "\nline ::= [^\\n|]+\n";
    Request { text, answer, carry, grammar }
}

/// Reads an answer. The position is the one in the job. A line without its number is of nobody.
pub fn read_lines(answer: &str, block: &Block) -> Vec<(usize, String)> {
    answer
        .lines()
        .filter_map(|line| {
            let (number, text) = line.split_once('|')?;
            let at = block.shown.start + number.trim().parse::<usize>().ok()?.checked_sub(1)?;
            let text = text.trim();
            (block.asked.contains(&at) && !text.is_empty()).then(|| (at, text.to_owned()))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn job(lines: usize, done: &[usize]) -> Job {
        let done = (0..lines).map(|at| done.contains(&at).then(|| format!("feito {at}"))).collect();
        Job { to: "pt-BR".into(), lines: (0..lines).map(|at| format!("said {at}")).collect(), done, ..Job::default() }
    }

    #[test]
    fn every_missing_line_is_asked_once_and_what_is_done_never() {
        for (lines, done) in [(0, vec![]), (1, vec![]), (30, vec![]), (30, vec![0, 13, 14, 29]), (3, vec![0, 1, 2])] {
            let job = job(lines, &done);
            let mut asked: Vec<_> = blocks(&job).into_iter().flat_map(|block| block.asked).collect();
            asked.extend(&done);
            asked.sort_unstable();
            assert_eq!(asked, (0..lines).collect::<Vec<_>>());
        }
        let long = Job { lines: vec!["a".repeat(1_500); 5], ..job(5, &[]) };
        assert_eq!(blocks(&long).len(), 5);
    }

    #[test]
    fn what_came_before_starts_the_answer() {
        let mut job = job(20, &[0, 1, 2, 3, 4]);
        job.lines[6] = "one | two\nthree".into();
        job.pairs = vec![
            Pair { from: "said 5".into(), to: "disse 5".into() },
            Pair { from: "elsewhere".into(), to: "outro".into() },
        ];
        let block = &blocks(&job)[0];
        assert_eq!((block.shown.clone(), block.asked.clone()), (2..19, 5..17));
        let Request { text, answer, grammar, carry } = request(&job, block, None);
        assert_eq!(carry, 0);
        let next = &blocks(&job)[1];
        assert_eq!((request(&job, next, Some(block)).carry, request(&job, next, None).carry), (3, 0));
        assert!(text.contains("into Brazilian Portuguese") && text.contains("said 5 translates to disse 5"));
        assert!(!text.contains("elsewhere") && text.contains("5| one / two three\n"), "{text}");
        assert_eq!(answer, "1| feito 2\n2| feito 3\n3| feito 4\n");
        assert!(
            grammar.starts_with("root ::= \"4| \" line")
                && grammar.contains("\"15| \"")
                && !grammar.contains("\"16| \"")
        );
        assert_eq!(
            read_lines("4| cinco\n5|seis\n1| velho\nsolto\n99| x\n6|  \n", block),
            [(5, "cinco".into()), (6, "seis".into())]
        );
    }
}
