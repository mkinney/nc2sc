//! Subprogram calls as written: the words of an M97 or M98 block, what each control allows, and
//! where the called subprograms start in the program (#9). The O-word lines are in `oword.rs`.
//! Provenance: the ncfacts claims named in [`rules`], in our own words; our own code.

use std::collections::{HashMap, HashSet};
use std::fmt;

use nc_lint::token::{Block, Word, tokenize};

use crate::dialect::{Control, Dialect};
use crate::mach::plain_comments;
use crate::oword::{Keyword, OWord, oword};

/// Most different subprograms that one program may call. A bound of the simulation (it keeps the
/// place of each), not a limit of a control.
pub const MAX_CALLED: usize = 10_000;

/// The largest program or block number that is read.
const MAX_NUMBER: f64 = 99_999_999.0;

/// The largest P of an M97 or M98 on Haas (Haas Mill Programming Workbook p.32).
const HAAS_MAX_NUMBER: u64 = 99_999;

/// The start of a line in the program: its byte and its 1-based number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Cursor {
    pub at: usize,
    pub line: usize,
}

impl Cursor {
    pub const START: Cursor = Cursor { at: 0, line: 1 };
}

/// The block at `c` and the start of the next line. One line at a time: the words of a whole
/// program take many times the memory of its text (#39).
/// On Mach3 a `//` or `%` comment is read as one (`plain_comments`).
pub(crate) fn read(text: &str, c: Cursor, d: &Dialect) -> Option<(Block, Cursor)> {
    let rest = text.get(c.at..).filter(|r| !r.is_empty())?;
    let end = rest.find('\n').map_or(rest.len(), |i| i + 1);
    let line = rest[..end].lines().next().unwrap_or_default();
    let block = tokenize(&plain_comments(d, line)).into_iter().next();
    let block = block.unwrap_or_default();
    let next = Cursor {
        at: c.at + end,
        line: c.line + 1,
    };
    let line = c.line;
    Some((Block { line, ..block }, next))
}

/// What a call names.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum Target {
    /// The program number of M98: a line that starts with `O<n>`.
    Program(u64),
    /// The block number of the Haas M97: a line that starts with `N<n>`.
    Block(u64),
    /// The name of an O-word subroutine: `o<n> sub`, or `o<name> sub` in lower case.
    Sub(String),
}

impl fmt::Display for Target {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Target::Program(n) => write!(f, "O{n}"),
            Target::Block(n) => write!(f, "N{n}"),
            Target::Sub(s) => write!(f, "o{} sub", crate::comments::quote(s)),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Call {
    pub target: Target,
    pub repeats: u64,
}

/// Where the subprogram of an M98 must be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Order {
    Any,
    /// Below the block that calls it.
    Below,
    /// Passed by the main program before the call.
    Passed,
}

/// What a control allows for a call.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Rules {
    /// Most subprograms that are open at one time.
    pub depth: usize,
    /// The repeat counts that the control takes.
    pub repeats: (u64, u64),
    pub order: Order,
    /// For the report: what is taken, with document and page.
    pub source: &'static str,
}

/// The rules of a control, or `None` when its facts are not read yet: each call is then an error.
pub(crate) fn rules(c: Control) -> Option<Rules> {
    Some(match c {
        // B-64694EN-2/01 gives L 1 to 9999. No fact covers L0.
        Control::Fanuc => Rules {
            depth: 5,
            repeats: (1, 9999),
            order: Order::Any,
            source: "FANUC America Setup, Programming and Machining D74F-0210-PB11/02.1 p.166-167: M98 P with L, or P with the repeat count before a four-digit number; up to 5 levels",
        },
        // The facts give 9 levels for G65 only (p.345); it is taken for M97 and M98 too.
        Control::Haas => Rules {
            depth: 9,
            repeats: (1, 99),
            order: Order::Any,
            source: "Haas Mill Operator's Manual, Next Generation Control, 96-8210 p.486: M97 runs from block N in the same program, M98 a program O; L is 1 to 99 (p.345: 9 levels, given for G65); Haas Mill Programming Workbook p.32: P is up to 99999",
        },
        Control::LinuxCnc => Rules {
            depth: 10,
            repeats: (0, u64::MAX),
            order: Order::Below,
            source: "LinuxCNC Documentation (PDF) p.989-991: O-word sub, call and return, up to 10 levels, each number defined once; M98 P L calls a program O below it, L0 skips it; the two styles do not mix",
        },
        // No fact covers L0.
        Control::Tormach => Rules {
            depth: 10,
            repeats: (1, u64::MAX),
            order: Order::Below,
            source: "Tormach Knowledge Base: Programming - 15L p.17 and PathPilot Post Processor Guidelines p.8: M98 P (or O) with L or Q, before the subprogram, which is an O number or an O-word sub and ends with M99; Programming - 1100MX p.25-26: a label is unique and has up to five digits, 10 levels",
        },
        // 20 levels and the order are in the facts of the lathe manual (p.35); the mill manual
        // gives 20 levels for G65 (p.234).
        Control::Centroid => Rules {
            depth: 20,
            repeats: (0, u64::MAX),
            order: Order::Passed,
            source: "Centroid CNC12 Milling Machine Operators Manual p.286: M98 P9100 to P9999, L0 skips the call; T-Series manual p.35: a subprogram in the program is before its call, up to 20 levels",
        },
        Control::Grbl
        | Control::GrblHal
        | Control::Mach3
        | Control::Mach4
        | Control::Mazak
        | Control::Okuma
        | Control::Sinumerik => return None,
    })
}

/// The Centroid program numbers that the control takes out of a program into a file of their own.
pub(crate) fn centroid_own_file(n: u64) -> bool {
    (9100..=9999).contains(&n)
}

/// A whole number without a decimal point.
fn whole(w: &Word) -> Option<u64> {
    let v = w.value?;
    (!w.has_decimal && (0.0..=MAX_NUMBER).contains(&v)).then_some(v as u64)
}

/// The number after `letter`, `None` when the block has no such word.
fn number(b: &Block, letter: char) -> Result<Option<u64>, String> {
    let mut words = b.words.iter().filter(|w| w.letter == letter);
    let Some(w) = words.next() else {
        return Ok(None);
    };
    if words.next().is_some() {
        return Err(format!("more than one {letter} word"));
    }
    match whole(w) {
        Some(n) => Ok(Some(n)),
        None => Err(format!(
            "`{}` is not a whole number up to {MAX_NUMBER}",
            crate::comments::quote(&w.raw)
        )),
    }
}

/// The program number of a line that starts with an O word.
pub(crate) fn label(b: &Block) -> Option<u64> {
    let first = b.words.first().filter(|w| w.letter == 'O')?;
    if b.is_macro { None } else { whole(first) }
}

/// The call of an M97 or M98 block (`None`: the block has neither, or is a macro statement).
pub(crate) fn call_of(b: &Block, d: &Dialect) -> Option<Result<Call, String>> {
    let m = b.codes('M').find(|c| matches!(c.1, 970 | 980))?.1;
    (!b.is_macro).then(|| read_call(b, d, m == 970))
}

/// G codes that may be in the block of a call: they set a mode and take no word that the call
/// takes. The mode is taken to hold in the subprogram, which is a warning: no fact gives the order.
fn mode_only(g: i64) -> bool {
    matches!(
        g,
        0 | 10
            | 20
            | 30
            | 170
            | 180
            | 190
            | 200
            | 210
            | 400
            | 490
            | 800
            | 900
            | 910
            | 940
            | 950
            | 980
            | 990
    ) || matches!(g, 540 | 550 | 560 | 570 | 580 | 590)
}

fn read_call(b: &Block, d: &Dialect, local: bool) -> Result<Call, String> {
    let Some(r) = rules(d.control) else {
        return Err(format!("calls are not simulated for {}", d.name));
    };
    if local && d.control != Control::Haas {
        return Err("M97 is a call on Haas only".into());
    }
    // With the number to call in the block, the text in brackets is a comment (LinuxCNC p.925).
    let tormach = d.control == Control::Tormach;
    let numbered = b.has('P') || (tormach && b.has('O'));
    if b.bracketed.contains(&('M', 980)) && !numbered {
        return Err("a call to a file is not simulated".into());
    }
    if b.codes('M').count() != 1 {
        return Err("another M code in the block of a call: the order is not known".into());
    }
    let fits = |w: &Word| match w.letter {
        'N' | 'P' | 'L' | 'M' => true,
        'O' | 'Q' => tormach,
        // An O-word line of LinuxCNC has no other word (p.989); M98 is taken the same way.
        _ if d.linuxcnc_family() => false,
        'F' | 'S' => true,
        'G' => w.code().is_some_and(|c| mode_only(c.1)),
        _ => false,
    };
    if let Some(w) = b.words.iter().find(|w| !fits(w)) {
        return Err(format!(
            "`{}` in the block of a call: the order is not known, write it on its own line",
            crate::comments::quote(&w.raw)
        ));
    }
    let (mut p, mut l) = (number(b, 'P')?, number(b, 'L')?);
    for (slot, other, pair) in [(&mut p, 'O', "P and O"), (&mut l, 'Q', "L and Q")] {
        // Only Tormach gets here with an O or a Q.
        let n = number(b, other)?;
        if slot.is_some() && n.is_some() {
            return Err(format!("both {pair} in the block of a call"));
        }
        *slot = slot.or(n);
    }
    let Some(mut n) = p else {
        return Err("no P word with the number to call".into());
    };
    if d.control == Control::Fanuc && n > 9999 {
        if l.is_some() {
            return Err("P has more than four digits and there is an L: what is called depends on the program format of the control".into());
        }
        (l, n) = (Some(n / 10_000), n % 10_000);
    }
    let repeats = l.unwrap_or(1);
    // A PathPilot label is 0 to 99999 (CNC Programming Subroutines Reference p.1).
    if n == 0 && !tormach {
        return Err("the number to call is 0".into());
    }
    if d.control == Control::Haas && n > HAAS_MAX_NUMBER {
        return Err(format!(
            "P{n} is more than {HAAS_MAX_NUMBER}, the most that the control takes"
        ));
    }
    if repeats < r.repeats.0 || repeats > r.repeats.1 {
        return Err(format!("a repeat count of {repeats} is not in the facts"));
    }
    if d.control == Control::Centroid && !centroid_own_file(n) {
        return Err(format!("P{n} is not 9100 to 9999"));
    }
    let target = if local {
        Target::Block(n)
    } else {
        Target::Program(n)
    };
    Ok(Call { target, repeats })
}

/// A target and the program it is in: the line of the `O` number of that program for the block of
/// an M97 (two programs may have the same `N`), 0 for the others.
type Key = (Target, usize);

fn key(t: Target, scope: usize) -> Key {
    let scope = if matches!(t, Target::Block(_)) {
        scope
    } else {
        0
    };
    (t, scope)
}

/// Where the called subprograms start, and how many lines start each of them.
#[derive(Debug, Default)]
pub(crate) struct Index {
    places: HashMap<Key, (Cursor, usize)>,
    /// The program has O-word subroutines that an M98 must not be mixed with. On PathPilot an M98
    /// may name an `o<n> sub` that M99 ends, so there the other O-words tell the style.
    pub subs: bool,
}

impl Index {
    /// The place of `t`, called from the program whose `O` number is on line `scope`.
    pub fn place(&self, t: &Target, scope: usize) -> Option<(Cursor, usize)> {
        self.places.get(&key(t.clone(), scope)).copied()
    }

    /// Reads the program twice, up to its closing `%`: for the calls, then for their targets.
    pub fn build(text: &str, d: &Dialect) -> Result<Index, String> {
        let lcnc = d.linuxcnc_family();
        let tormach = d.control == Control::Tormach;
        let word = |b: &Block| (lcnc && b.is_macro).then(|| oword(&b.text)).flatten();
        let mut index = Index::default();
        let mut called = HashSet::new();
        let mut scope = 0;
        each(text, d, |b, at| {
            if label(b).is_some() {
                scope = at.line;
            }
            let w = word(b);
            let mixes = |w: &OWord| (w.keyword == Keyword::Sub) != tormach;
            index.subs |= w.as_ref().is_some_and(mixes);
            let target = match w {
                Some(w) if w.keyword == Keyword::Call => Some(Target::Sub(w.name)),
                Some(_) => None,
                None => call_of(b, d).and_then(Result::ok).map(|c| c.target),
            };
            called.extend(target.map(|t| key(t, scope)));
            called.len() <= MAX_CALLED
        });
        if called.len() > MAX_CALLED {
            return Err(format!(
                "the program calls more than {MAX_CALLED} subprograms, the most that are read"
            ));
        }
        scope = 0;
        each(text, d, |b, at| {
            if label(b).is_some() {
                scope = at.line;
            }
            let found = match (word(b), label(b), b.words.first()) {
                (Some(w), ..) if w.keyword == Keyword::Sub => {
                    let n = w.name.parse().ok().filter(|_| tormach);
                    [Some(Target::Sub(w.name)), n.map(Target::Program)]
                }
                (Some(_), ..) => [None, None],
                (_, Some(n), _) => [Some(Target::Program(n)), None],
                (_, _, Some(w)) if w.letter == 'N' => [whole(w).map(Target::Block), None],
                _ => [None, None],
            };
            for k in found.into_iter().flatten().map(|t| key(t, scope)) {
                if called.contains(&k) {
                    index.places.entry(k).or_insert((at, 0)).1 += 1;
                }
            }
            true
        });
        Ok(index)
    }
}

/// Calls `f` with each block and its place, until it is false or the closing `%` comes.
fn each(text: &str, d: &Dialect, mut f: impl FnMut(&Block, Cursor) -> bool) {
    let (mut at, mut started) = (Cursor::START, false);
    while let Some((b, next)) = read(text, at, d) {
        if (b.is_percent && started) || !f(&b, at) {
            return;
        }
        started |= b.is_macro || !b.words.is_empty();
        at = next;
    }
}

#[cfg(test)]
#[path = "calls_tests.rs"]
mod tests;
