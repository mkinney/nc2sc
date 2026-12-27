//! How much work a cut may take, and who can stop it. The time of a run is the moves times the
//! columns under the tool, so a short program with a wide tool can run for hours. The work is
//! counted, not timed: a program gives the same report on every machine.
//! Provenance: our own numbers, measured on our own programs.

use std::collections::BTreeMap;

use crate::catalog::tr;
use crate::dexel::Dexel;
use crate::fixture::Fixture;
use crate::found::Findings;
use crate::interp::Program;
use crate::issue::Severity;
use crate::sim::{RunSummary, run_watched};
use crate::tools::Tool;

/// One unit is a look at a column that is already as low as the tool, about 1 ns. A column whose
/// new height is computed counts this much more,
pub(crate) const TESTED: u64 = 8;
/// and one where the lowest point is searched along a slope this much more.
pub(crate) const SEARCHED: u64 = 400;
/// A piece of a move, before its columns.
pub(crate) const PIECE: u64 = 16;

/// The most work of one run on the command line. docs/decisions/174-outputs-and-limits.md has the
/// work of real programs beside it.
pub const MAX_WORK: u64 = 10_000_000_000_000;

/// The most work of a program whose reading was ended in a loop with no end (#202), a few seconds.
/// It fails whatever its cut is, and each run of the loop can cost as much as a whole good program.
pub const UNENDING_WORK: u64 = 2_000_000_000;

/// The caller is asked again after this much work, or this many moves.
const ASK_WORK: u64 = 50_000_000;
const ASK_MOVES: usize = 1 << 16;

/// [`crate::sim::run`], with boxes that no part of a tool may go into (#17).
pub fn run_with_fixtures(
    prog: &Program,
    table: &BTreeMap<u32, Tool>,
    fixtures: &[Fixture],
    dex: &mut Dexel,
) -> (RunSummary, Findings) {
    run_watched(
        prog,
        table,
        fixtures,
        dex,
        Watch::new(MAX_WORK, &mut |_| true),
    )
}

impl Dexel {
    /// The work of the cuts so far, against [`MAX_WORK`].
    pub fn work(&self) -> u64 {
        self.work
    }

    /// The same for this program. A loop with no end makes the searches that cut nothing again and
    /// again over the same cut, so there they count.
    pub(crate) fn work_of(&self, prog: &Program) -> u64 {
        self.work + if prog.unending { self.idle } else { 0 }
    }
}

/// What can end a run before its last move.
pub struct Watch<'a> {
    max_work: u64,
    /// The program has no end: [`UNENDING_WORK`].
    unending: bool,
    /// Takes how far the run is (0 to 1); false ends it.
    goes_on: &'a mut dyn FnMut(f64) -> bool,
    asked: (u64, usize),
}

impl<'a> Watch<'a> {
    pub fn new(max_work: u64, goes_on: &'a mut dyn FnMut(f64) -> bool) -> Watch<'a> {
        Watch {
            max_work,
            unending: false,
            goes_on,
            asked: (0, 0),
        }
    }

    /// The limit for this program, which is lower when it has no end.
    pub(crate) fn of(self, prog: &Program) -> Watch<'a> {
        let most = if prog.unending {
            UNENDING_WORK
        } else {
            u64::MAX
        };
        Watch {
            max_work: self.max_work.min(most),
            unending: prog.unending,
            ..self
        }
    }

    /// Before move `i` of `moves`, at `line`: whether the run ends here, with an error in `issues`. A
    /// run that did not cut every move never passes, whoever ended it.
    pub(crate) fn ends(
        &mut self,
        (i, moves, line): (usize, usize, usize),
        work: u64,
        issues: &mut Findings,
    ) -> bool {
        let (rule, text) = if work > self.max_work {
            let left = moves - i;
            let text = if self.unending {
                tr!("work.unending", line = line, left = left)
            } else {
                tr!("work.too_much", line = line, left = left)
            };
            ("too-much-work", text)
        } else if self.is_told(i, moves, work) {
            ("stopped", tr!("work.stopped", line = line))
        } else {
            return false;
        };
        issues.add(rule, Severity::Error, line, text);
        true
    }

    /// The caller, asked now and then, ends the run.
    fn is_told(&mut self, i: usize, moves: usize, work: u64) -> bool {
        if work - self.asked.0 < ASK_WORK && i - self.asked.1 < ASK_MOVES {
            return false;
        }
        self.asked = (work, i);
        !(self.goes_on)(i as f64 / moves as f64)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The text of the error when a run with this limit has done this work.
    fn ends(max: u64, unending: bool, work: u64) -> Option<String> {
        let prog = Program {
            unending,
            ..Program::default()
        };
        let mut found = Findings::default();
        let mut goes_on = |_| true;
        let mut watch = Watch::new(max, &mut goes_on).of(&prog);
        let ended = watch.ends((3, 10, 8), work, &mut found);
        assert_eq!(ended, found.count_of("too-much-work") == 1);
        found.iter().map(|i| i.text.clone()).next()
    }

    #[test]
    fn a_program_with_no_end_gets_less_work_and_its_own_text() {
        assert_eq!(ends(MAX_WORK, false, UNENDING_WORK + 1), None);
        assert_eq!(ends(MAX_WORK, true, UNENDING_WORK), None);
        let text = ends(MAX_WORK, true, UNENDING_WORK + 1).unwrap();
        assert!(text.contains("no end") && text.contains("line 8, and 7 moves"));
        // A caller with a lower limit keeps it.
        assert!(ends(5, true, 6).is_some());
        assert!(ends(5, false, 6).unwrap().contains("coarser grid"));
    }
}
