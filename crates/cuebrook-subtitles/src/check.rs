//! What a careful reader would complain about, and how to fix it without touching what is said.

use serde::{Deserialize, Serialize};

use crate::cut::wrap;
use crate::rules::{Rules, speed, width};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Fault {
    /// More letters in a second than a person reads.
    Fast,
    /// A line with too many letters.
    Line,
    /// More lines than allowed.
    Lines,
    Short,
    Long,
    /// Too close to the next one.
    Gap,
    /// Over the next one.
    Overlap,
}

/// The place in the list, what is wrong, and how much: letters, lines or milliseconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Warning {
    pub at: usize,
    pub fault: Fault,
    pub value: u64,
}

/// One subtitle, as the check sees it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub from: u64,
    pub to: u64,
    pub text: String,
}

pub fn check(list: &[Line], rules: &Rules) -> Vec<Warning> {
    let rules = rules.safe();
    let mut out = Vec::new();
    for (at, one) in list.iter().enumerate() {
        let duration = one.to.saturating_sub(one.from);
        let mut say = |fault, value| out.push(Warning { at, fault, value });
        let letters = speed(&one.text, duration);
        // A letter more than the limit in a second is within what the eye forgives, and within the rounding.
        if letters > rules.speed + 1 {
            say(Fault::Fast, letters as u64);
        }
        let longest = one.text.lines().map(width).max().unwrap_or(0);
        if longest > rules.line {
            say(Fault::Line, longest as u64);
        }
        let lines = one.text.lines().count();
        if lines > rules.lines {
            say(Fault::Lines, lines as u64);
        }
        if duration < rules.shortest {
            say(Fault::Short, duration);
        }
        if duration > rules.longest {
            say(Fault::Long, duration);
        }
        if let Some(next) = list.get(at + 1) {
            if next.from < one.to {
                say(Fault::Overlap, one.to - next.from);
            } else if next.from - one.to < rules.gap {
                say(Fault::Gap, next.from - one.to);
            }
        }
    }
    out
}

/// What would solve a warning, when it can be solved without changing the words. Only the time and the lines change.
pub fn fix(list: &[Line], warning: Warning, rules: &Rules, language: &str) -> Option<Line> {
    let rules = rules.safe();
    let one = list.get(warning.at)?.clone();
    let room = list.get(warning.at + 1).map_or(u64::MAX, |next| next.from.saturating_sub(rules.gap));
    let new = match warning.fault {
        Fault::Fast | Fault::Short => {
            let letters = one.text.trim().chars().count() as u64;
            let wanted = (letters * 1_000).div_ceil(rules.speed as u64).max(rules.shortest).min(rules.longest);
            // It goes into the silence after it, and never over the next one.
            Line { to: (one.from + wanted).min(room), ..one.clone() }
        }
        Fault::Line | Fault::Lines => Line { text: wrap(&one.text, &rules, language), ..one.clone() },
        Fault::Long => {
            let letters = one.text.trim().chars().count() as u64;
            Line { to: one.from + rules.longest.max((letters * 1_000).div_ceil(rules.speed as u64)), ..one.clone() }
        }
        Fault::Gap | Fault::Overlap => Line { to: room, ..one.clone() },
    };
    if new == one || new.to <= new.from {
        return None;
    }
    // A fix that leaves the same problem, or makes another, is not one.
    let mut after = list.to_vec();
    after[warning.at] = new.clone();
    let count = |list: &[Line]| check(list, &rules).iter().filter(|one| one.at == warning.at).count();
    let solved = !check(&after, &rules).iter().any(|one| one.at == warning.at && one.fault == warning.fault);
    (solved && count(&after) < count(list)).then_some(new)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(from: u64, to: u64, text: &str) -> Line {
        Line { from, to, text: text.into() }
    }

    #[test]
    fn each_fault_is_found_and_the_simple_ones_have_a_fix() {
        let rules = Rules::of("pt-BR");
        let list = [
            line(0, 1_000, "A comporta foi aberta duas vezes."),
            line(3_000, 5_000, "Voltamos no domingo."),
            line(4_880, 8_000, "A prefeitura publicou o aviso só na quinta-feira."),
            line(8_020, 8_400, "Sim."),
            line(10_000, 19_000, "E depois veio o silêncio."),
            line(20_000, 21_000, "Uma frase comprida demais para o tempo que ela tem na tela, de verdade."),
            line(21_080, 23_000, "Fim."),
        ];
        let found = check(&list, &rules);
        let faults: Vec<_> = found.iter().map(|one| (one.at, one.fault, one.value)).collect();
        assert_eq!(
            faults,
            [
                (0, Fault::Fast, 33),
                (1, Fault::Overlap, 120),
                (2, Fault::Line, 49),
                (2, Fault::Gap, 20),
                (3, Fault::Short, 380),
                (4, Fault::Long, 9_000),
                (5, Fault::Fast, 71),
                (5, Fault::Line, 71),
            ]
        );
        let fixed: Vec<_> = found.iter().map(|one| fix(&list, *one, &rules, "pt-BR")).collect();
        assert_eq!(fixed[0], Some(line(0, 1_942, "A comporta foi aberta duas vezes.")));
        assert_eq!(fixed[1].as_ref().unwrap().to, 4_800);
        assert_eq!(fixed[2].as_ref().unwrap().text, "A prefeitura publicou\no aviso só na quinta-feira.");
        assert_eq!(fixed[4].as_ref().unwrap().to, 9_020);
        assert_eq!(fixed[6], None, "there is no room: only a person can make it shorter");
    }
}
