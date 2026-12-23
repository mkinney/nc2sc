//! The O labels of a LinuxCNC or PathPilot program, called or not: each is defined once, and a
//! PathPilot number has at most five digits (#9).
//! Provenance: the ncfacts claims O-sub (LinuxCNC Documentation (PDF) p.989) and O-word (Tormach
//! Knowledge Base: Programming - 1100MX p.25), in our own words; our own code.

use std::collections::HashSet;

use nc_lint::token::Block;

use crate::calls::{Cursor, Target, label, read};
use crate::dialect::{Control, Dialect};
use crate::oword::{Keyword, oword};

/// Most different labels that one program may define: a bound of the simulation, as `MAX_CALLED`.
const MAX_LABELS: usize = 10_000;

/// Most digits of a PathPilot label, leading zeros included.
const MAX_DIGITS: usize = 5;

/// What is wrong with the labels, each with its line: the first of each kind.
pub(crate) fn faults(text: &str, d: &Dialect) -> Vec<(usize, String)> {
    if !d.linuxcnc_family() {
        return Vec::new();
    }
    let tormach = d.control == Control::Tormach;
    let (mut long, mut twice) = (None, None);
    let mut seen = HashSet::new();
    let (mut at, mut started) = (Cursor::START, false);
    while let Some(rest) = text.get(at.at..).filter(|r| !r.is_empty()) {
        let end = rest.find('\n').map_or(rest.len(), |i| i + 1);
        // Most lines are moves: only a line that can have a label is split into words.
        if started && !rest[..end].contains(['o', 'O', '%']) {
            at = Cursor {
                at: at.at + end,
                line: at.line + 1,
            };
            continue;
        }
        let Some((b, next)) = read(text, at, d) else {
            break;
        };
        if b.is_percent && started {
            break;
        }
        started |= b.is_macro || !b.words.is_empty();
        at = next;
        let (digits, defined) = labels(&b, tormach);
        if tormach && long.is_none() && digits > MAX_DIGITS {
            let text = "an O label of more than five digits, leading zeros included: PathPilot does not take it";
            long = Some((b.line, text.to_string()));
        }
        let Some(t) = defined.filter(|_| twice.is_none()) else {
            continue;
        };
        if seen.contains(&t) {
            twice = Some((b.line, format!("{t} is defined twice in this program")));
        } else if seen.len() == MAX_LABELS {
            let text = format!(
                "the program defines more than {MAX_LABELS} O labels, the most that are read"
            );
            twice = Some((b.line, text));
        } else {
            seen.insert(t);
        }
    }
    long.into_iter().chain(twice).collect()
}

/// The digits of the longest O number of a line, and the label that the line defines. On PathPilot
/// `O9` and `o9 sub` are one label: an M98 calls both.
fn labels(b: &Block, tormach: bool) -> (usize, Option<Target>) {
    if b.is_macro {
        let Some(w) = oword(&b.text) else {
            return (0, None);
        };
        let number = w.name.parse().ok().filter(|_| tormach);
        let target = number.map_or(Target::Sub(w.name), Target::Program);
        return (w.digits, (w.keyword == Keyword::Sub).then_some(target));
    }
    let digits = |raw: &str| raw.chars().filter(char::is_ascii_digit).count();
    let numbers = b.words.iter().filter(|w| w.letter == 'O');
    let most = numbers.map(|w| digits(&w.raw)).max().unwrap_or(0);
    (most, label(b).map(Target::Program))
}
