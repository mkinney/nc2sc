//! A first guess of the stock from the tool paths, for a program whose stock nobody gave: the
//! job card example and nc2sc-convert use it, and both say that it is a guess.
//! Provenance: our own code (moved here from examples/job-card).

use std::collections::BTreeMap;

use crate::dexel::Stock;
use crate::interp::{MoveKind, Program};
use crate::moves::Moves;
use crate::tools::Tool;

/// X and Y are the box that the cutter covers at feed (from the start of each feed move to its
/// end), the top is the highest level cut (or Z0
/// when every level is below it), the bottom is the deepest cut of a tool that is not a drill (or
/// of the drill when there is nothing else). `None` when no feed move has a known tool.
pub fn guess_stock(prog: &Program, tools: &BTreeMap<u32, Tool>) -> Option<Stock> {
    guess_stock_in(&Moves::Kept(&prog.moves), tools)
}

/// [`guess_stock`] with the moves of the program from a [`Moves`] (#221): one walk over them.
pub fn guess_stock_in(moves: &Moves, tools: &BTreeMap<u32, Tool>) -> Option<Stock> {
    let (mut min, mut max) = ([f64::MAX; 2], [f64::MIN; 2]);
    let (mut top, mut mill, mut drill) = (f64::MIN, f64::MAX, f64::MAX);
    moves.each(&mut |_, m| {
        let tool = m.tool.filter(|_| m.kind == MoveKind::Feed);
        let Some(t) = tool.and_then(|t| tools.get(&t)) else {
            return true;
        };
        // A feed move cuts from its start to its end, so both count where they are known: the
        // start of a ramp, of an arc's first chord (an arc arrives as chords whose ends lie on it,
        // so its extreme points count to within the chord tolerance) and of the first feed after
        // a tool change (X and Y known, Z not). From an unknown X and Y the interpreter starts
        // the move at its end, so only the end counts.
        let r = t.radius();
        for k in 0..2 {
            let start = m.from[k].unwrap_or(m.to[k]);
            min[k] = min[k].min(m.to[k].min(start) - r);
            max[k] = max[k].max(m.to[k].max(start) + r);
        }
        let level = m.from[2].is_some_and(|z| (z - m.to[2]).abs() < 1e-6);
        if level && !m.cycle {
            top = top.max(m.to[2]);
        }
        let deepest = m.from[2].map_or(m.to[2], |z| z.min(m.to[2]));
        if t.is_drill() {
            drill = drill.min(deepest);
        } else {
            mill = mill.min(deepest);
        }
        true
    });
    let bottom = if mill < f64::MAX { mill } else { drill };
    if min[0] > max[0] || bottom == f64::MAX {
        return None;
    }
    let top = if top <= 0.0 { 0.0 } else { top };
    (top > bottom).then_some(Stock {
        min: [min[0], min[1], bottom],
        max: [max[0], max[1], top],
    })
}
