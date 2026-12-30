//! Runs the interpreted moves over the dexel stock with their tools and reports the moves that
//! cut where they must not: a rapid that removes stock, a cut with the spindle stopped, and a
//! steep feed plunge into stock with a tool that is not a drill. What it says of the tools is in
//! sim_tools.rs; the shank, the holder and the fixtures are in collision.rs. Provenance: our own checks.

use std::cell::RefCell;
use std::collections::BTreeMap;

use crate::catalog::{f3, t, tr};
use serde::Serialize;

use crate::coarse::Coarse;
use crate::collision::Checker;
use crate::dexel::Dexel;
use crate::dogleg::Doglegs;
use crate::fixture::Fixture;
use crate::found::Findings;
use crate::interp::{Move, MoveKind, Program};
use crate::issue::Severity;
use crate::moves::Moves;
use crate::plunges::{Plunges, ToolPlunges};
use crate::rotary::Turner;
pub use crate::sim_tools::{AssumedAngle, MAX_DISAGREE, assumed_angles};
use crate::sim_tools::{tools_without_shape, unchecked};
use crate::thread_check::{Checks, Thread};
use crate::tools::{Shape, Tool};
use crate::work::Watch;
pub use crate::work::run_with_fixtures;

/// A cut shallower than this (mm) is taken as touching, not cutting (float noise of the levels).
pub const TOUCH_MM: f64 = 0.001;

/// What the run removed and found.
#[derive(Debug, Clone, Default, Serialize)]
pub struct RunSummary {
    pub moves: usize,
    pub cutting_moves: usize,
    pub removed_mm3: f64,
    pub rapid_into_stock: usize,
    pub feed_plunges: usize,
    pub cut_with_spindle_off: usize,
    /// Program lines where the shank or the holder of a tool goes into stock, or any part of it
    /// into a fixture (#17), once for each tool, part and fixture.
    pub shank_into_stock: usize,
    pub holder_into_stock: usize,
    pub fixture_hits: usize,
    /// Tools the program used, with where their shape came from.
    pub tools: BTreeMap<u32, String>,
    /// Moves not simulated because their tool has no shape.
    pub moves_without_tool: usize,
    /// Every tool with an assumed point angle (#54), in full: the issue lists are cut, this is not.
    pub assumed_angles: Vec<AssumedAngle>,
    /// The threads of the program (#16), the first [`crate::thread_check::MAX_THREADS`] of them.
    pub threads: Vec<Thread>,
    pub threads_count: usize,
    /// The feed plunges of each tool (#208). The report has them as findings.
    #[serde(skip)]
    pub plunges: Vec<ToolPlunges>,
    /// What each move of the program met (#21).
    #[serde(skip)]
    pub met: Vec<Met>,
}

/// What a move met on its way.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Met {
    /// No stock, or it only touched it ([`TOUCH_MM`]).
    #[default]
    Air,
    Stock,
    /// Its tool has no shape, so it was not simulated.
    NoShape,
}

/// Takes each move of the program, its number and what it met, after it was cut (#221). A run that ends
/// early goes on with the moves that it did not cut, which met nothing, until this says false.
pub type After<'a> = &'a mut dyn FnMut(usize, &Move, Met) -> bool;

impl Program {
    /// The shape of the tool of a move: from the table, or from the program's comments.
    pub fn tool_of<'a>(&'a self, m: &Move, table: &'a BTreeMap<u32, Tool>) -> Option<&'a Tool> {
        let t = m.tool?;
        table.get(&t).or_else(|| self.comment_tools.get(&t))
    }
}

/// Where a move starts: an unknown X or Y is the end's, an unknown Z is above the stock.
pub fn start(m: &Move, top: f64) -> [f64; 3] {
    [
        m.from[0].unwrap_or(m.to[0]),
        m.from[1].unwrap_or(m.to[1]),
        m.from[2].unwrap_or(top.max(m.to[2])),
    ]
}

pub fn run(prog: &Program, table: &BTreeMap<u32, Tool>, dex: &mut Dexel) -> (RunSummary, Findings) {
    run_with_fixtures(prog, table, &[], dex)
}

/// [`run_with_fixtures`], with what can end the run before its last move.
pub fn run_watched(
    prog: &Program,
    table: &BTreeMap<u32, Tool>,
    fixtures: &[Fixture],
    dex: &mut Dexel,
    watch: Watch,
) -> (RunSummary, Findings) {
    let moves = Moves::Kept(&prog.moves);
    run_moves(prog, &moves, table, fixtures, dex, watch, None)
}

/// [`run_watched`] with the moves of `prog` from `moves`: each is swept as it comes (#19).
pub fn run_moves(
    prog: &Program,
    moves: &Moves,
    table: &BTreeMap<u32, Tool>,
    fixtures: &[Fixture],
    dex: &mut Dexel,
    watch: Watch,
    after: Option<After>,
) -> (RunSummary, Findings) {
    run_turned((prog, moves), table, fixtures, dex, None, watch, after)
}

/// [`run_watched`], also of a bar that `rotary` turns (#13): `dex` is then the bar as it is seen at
/// the angle of the moment.
pub(crate) fn run_turned(
    (prog, moves): (&Program, &Moves),
    table: &BTreeMap<u32, Tool>,
    fixtures: &[Fixture],
    dex: &mut Dexel,
    mut rotary: Option<&mut Turner>,
    watch: Watch,
    mut after: Option<After>,
) -> (RunSummary, Findings) {
    let mut watch = watch.of(prog);
    let mut sum = RunSummary {
        moves: moves.len(),
        assumed_angles: assumed_angles(prog, table),
        ..RunSummary::default()
    };
    let met = RefCell::new(vec![Met::Air; moves.len()]);
    let meets = |i: usize, what: Met| met.borrow_mut()[i] = what;
    let (mut issues, add) = (Findings::default(), Findings::add);
    // What was found at the angles before this one.
    let mut before = Findings::default();
    let mut plunges = Plunges::default();
    let mut missing: BTreeMap<Option<u32>, usize> = BTreeMap::new();
    let mut checker = Checker::new(dex, fixtures);
    // Where a tool of unknown height is taken to be: above the stock and the fixtures.
    let above = fixtures.iter().map(Fixture::top).fold(dex.top, f64::max);
    let mut threads = Checks::new(prog);
    let mut coarse = Coarse::default();
    let mut doglegs = Doglegs::new(prog.rapids, dex, fixtures, above);
    let mut cut = |i: usize, m: &Move| {
        let at = (i, moves.len(), m.line);
        let work = dex.work_of(prog) + checker.work + doglegs.work();
        if watch.ends(at, work, &mut issues) {
            return false;
        }
        if let Some(r) = rotary.as_deref_mut() {
            let leaves = r.leaves(i);
            if leaves {
                dex.work += checker.work + doglegs.work();
                let rapids = Doglegs::new(prog.rapids, dex, fixtures, above);
                issues.extend(std::mem::replace(&mut doglegs, rapids).finish());
                let parts = Checker::new(dex, fixtures);
                issues.extend(std::mem::replace(&mut checker, parts).finish(&mut sum));
                issues.mark(&r.tail());
                before.append(std::mem::take(&mut issues));
            }
            r.turn(i, prog, table, dex);
        }
        let tool = prog.tool_of(m, table);
        let from = start(m, above);
        let cuts = sum.cutting_moves;
        let threaded = threads.step((i, m), [from, m.to], tool, dex, &mut sum);
        let Some(tool) = tool else {
            meets(i, Met::NoShape);
            *missing.entry(m.tool).or_insert(0) += 1;
            sum.moves_without_tool += 1;
            return true;
        };
        sum.tools
            .entry(tool.number)
            .or_insert_with(|| tool.origin.clone());
        // Only after a cycle with a repeat count of zero is Z known and X or Y not (`repeat.rs`).
        if let [None, _, Some(z)] | [_, None, Some(z)] = m.from
            && z.min(m.to[2]) < above - TOUCH_MM
        {
            let text = tr!("sim.from_xy_not_known", z = f3(z.min(m.to[2])));
            add(&mut issues, "unknown-xy", Severity::Error, m.line, text);
            return true;
        }
        if let Some(r) = rotary.as_deref_mut()
            && !r.sees(m, from, tool, dex)
        {
            return true;
        }
        coarse.see(m.line, [from, m.to], tool, dex);
        doglegs.look(m, tool, dex);
        if threaded {
            // The feed out of a tapped hole follows the feed in, which is the one that counts.
            let out = matches!(tool.shape, Shape::Tap(_))
                && m.cycle
                && i > 0
                && met.borrow()[i - 1] == Met::Stock;
            if sum.cutting_moves > cuts || (out && m.kind == MoveKind::Feed) {
                meets(i, Met::Stock);
            }
            // A thread removes nothing, but its shank, holder and fixtures are still checked.
            checker.pass(dex, tool, from, m.to, m.line);
            return true;
        }
        dex.proper = m.kind != MoveKind::Rapid && crate::spindle::stopped(m).is_none();
        let (cut, again) = checker.sweep(dex, tool, from, m.to, m.line);
        if cut.depth <= TOUCH_MM {
            sum.removed_mm3 += cut.wall;
            return true;
        }
        meets(i, Met::Stock);
        sum.cutting_moves += 1;
        sum.removed_mm3 += cut.volume - again;
        let what = tr!(
            "sim.removes_mm3_up_deep",
            tool = tool.number,
            volume = f3(cut.volume),
            depth = f3(cut.depth),
            x = f3(cut.at[0]),
            y = f3(cut.at[1]),
            z = f3(cut.at[2])
        );
        if m.kind == MoveKind::Rapid {
            sum.rapid_into_stock += 1;
            add(
                &mut issues,
                "rapid-into-stock",
                Severity::Error,
                m.line,
                tr!("sim.rapid_move_cuts_stock", what = what),
            );
            return true;
        }
        if let Some(why) = crate::spindle::stopped(m) {
            sum.cut_with_spindle_off += 1;
            add(
                &mut issues,
                "cut-spindle-off",
                Severity::Error,
                m.line,
                tr!("sim.cut_spindle_stopped", why = why, what = what),
            );
        } else {
            threads.unsure(m, &what);
        }
        let dz = from[2] - m.to[2];
        let run = (m.to[0] - from[0]).hypot(m.to[1] - from[1]);
        if !m.cycle && !tool.is_drill() && dz > TOUCH_MM && run < dz {
            sum.feed_plunges += 1;
            let at = rotary.as_deref().map(|r| r.tail()).unwrap_or_default();
            plunges.add(tool.number, m.line, cut.depth, what + &at);
        }
        true
    };
    let mut ended = false;
    moves.each(&mut |i, m| {
        ended = ended || !cut(i, m);
        match after.as_deref_mut() {
            Some(f) => {
                let what = met.borrow()[i];
                f(i, m, what)
            }
            None => !ended,
        }
    });
    sum.met = met.into_inner();
    let (steep, by_tool) = plunges.finish();
    sum.plunges = by_tool;
    if let Some(r) = rotary.as_deref_mut() {
        issues.extend(doglegs.finish());
        issues.extend(checker.finish(&mut sum));
        issues.mark(&r.tail());
        before.append(issues);
        issues = steep;
        issues.append(before);
        issues.append(threads.finish());
        issues.extend(coarse.finish(dex.cell));
        // The turns after the last move.
        r.turn(usize::MAX, prog, table, dex);
    } else {
        issues.append(steep);
        issues.append(threads.finish());
        issues.extend(coarse.finish(dex.cell));
        issues.extend(doglegs.finish());
        issues.extend(checker.finish(&mut sum));
    }
    let asked = rotary.is_some();
    issues.extend(unchecked(prog, table, fixtures, &sum.tools, asked));
    let top = if above > dex.top {
        t("sim.fixture_top")
    } else {
        t("sim.stock_top")
    };
    for &(line, z) in &prog.blind_z {
        if z < above {
            let text = tr!("sim.below_xy_not_known", z = f3(z), top = top);
            add(&mut issues, "unknown-xy", Severity::Error, line, text);
        }
    }
    for &(line, z) in &prog.low_home {
        if z < above - TOUCH_MM {
            let text = tr!("sim.goes_machine_position_g28", z = f3(z), top = top);
            add(&mut issues, "low-home-move", Severity::Error, line, text);
        }
    }
    tools_without_shape(prog, table, &sum, missing, &mut issues);
    (sum, issues)
}
