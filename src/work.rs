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

/// What can end a run before its last move.
pub struct Watch<'a> {
    max_work: u64,
    /// Takes how far the run is (0 to 1); false ends it.
    goes_on: &'a mut dyn FnMut(f64) -> bool,
    asked: (u64, usize),
}

impl<'a> Watch<'a> {
    pub fn new(max_work: u64, goes_on: &'a mut dyn FnMut(f64) -> bool) -> Watch<'a> {
        Watch {
            max_work,
            goes_on,
            asked: (0, 0),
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
            let text = tr!("work.too_much", line = line, left = moves - i);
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
