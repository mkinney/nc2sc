//! A first guess of the stock from the tool paths, for a program whose stock nobody gave: the
//! job card example and nc2sc-convert use it, and both say that it is a guess.
//! Provenance: our own code (moved here from examples/job-card).

use std::collections::BTreeMap;

use crate::dexel::Stock;
use crate::interp::{MoveKind, Program};
use crate::tools::Tool;

/// X and Y are the box that the cutter covers at feed, the top is the highest level cut (or Z0
/// when every level is below it), the bottom is the deepest cut of a tool that is not a drill (or
/// of the drill when there is nothing else). `None` when no feed move has a known tool.
pub fn guess_stock(prog: &Program, tools: &BTreeMap<u32, Tool>) -> Option<Stock> {
    let (mut min, mut max) = ([f64::MAX; 2], [f64::MIN; 2]);
    let (mut top, mut mill, mut drill) = (f64::MIN, f64::MAX, f64::MAX);
    for m in prog.moves.iter().filter(|m| m.kind == MoveKind::Feed) {
        let Some(t) = m.tool.and_then(|t| tools.get(&t)) else {
            continue;
        };
        for k in 0..2 {
            min[k] = min[k].min(m.to[k] - t.radius());
            max[k] = max[k].max(m.to[k] + t.radius());
        }
        let level = m.from[2].is_some_and(|z| (z - m.to[2]).abs() < 1e-6);
        if level && !m.cycle {
            top = top.max(m.to[2]);
        }
        if t.is_drill() {
            drill = drill.min(m.to[2]);
        } else {
            mill = mill.min(m.to[2]);
        }
    }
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
