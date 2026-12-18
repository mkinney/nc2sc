//! Runs the interpreted moves over the dexel stock with their tools and reports the moves that
//! cut where they must not: a rapid that removes stock, a cut with the spindle stopped, and a
//! steep feed plunge into stock with a tool that is not a drill. Provenance: our own checks.

use std::collections::BTreeMap;

use serde::Serialize;

use crate::dexel::Dexel;
use crate::interp::{MoveKind, Program};
use crate::issue::{Issue, Severity};
use crate::tools::Tool;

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
    /// Tools the program used, with where their shape came from.
    pub tools: BTreeMap<u32, String>,
    /// Moves not simulated because their tool has no shape.
    pub moves_without_tool: usize,
}

pub fn run(
    prog: &Program,
    table: &BTreeMap<u32, Tool>,
    dex: &mut Dexel,
) -> (RunSummary, Vec<Issue>) {
    let mut sum = RunSummary {
        moves: prog.moves.len(),
        ..RunSummary::default()
    };
    let mut issues = Vec::new();
    let add =
        |issues: &mut Vec<Issue>, rule: &'static str, sev: Severity, line: usize, text: String| {
            issues.push(Issue {
                line,
                severity: sev,
                rule,
                text,
            });
        };
    let mut missing: BTreeMap<Option<u32>, usize> = BTreeMap::new();
    for m in &prog.moves {
        let tool = m
            .tool
            .and_then(|t| table.get(&t).or_else(|| prog.comment_tools.get(&t)));
        let Some(tool) = tool else {
            *missing.entry(m.tool).or_insert(0) += 1;
            sum.moves_without_tool += 1;
            continue;
        };
        sum.tools
            .entry(tool.number)
            .or_insert_with(|| tool.origin.clone());
        let from = [
            m.from[0].unwrap_or(m.to[0]),
            m.from[1].unwrap_or(m.to[1]),
            m.from[2].unwrap_or(dex.top.max(m.to[2])),
        ];
        let cut = dex.sweep(tool, from, m.to, m.line as u32);
        if cut.depth <= TOUCH_MM {
            continue;
        }
        sum.cutting_moves += 1;
        sum.removed_mm3 += cut.volume;
        let what = format!(
            "T{} removes {:.3} mm3, up to {:.3} mm deep at X{:.3} Y{:.3} Z{:.3} (mm)",
            tool.number, cut.volume, cut.depth, cut.at[0], cut.at[1], cut.at[2]
        );
        if m.kind == MoveKind::Rapid {
            sum.rapid_into_stock += 1;
            add(
                &mut issues,
                "rapid-into-stock",
                Severity::Error,
                m.line,
                format!("rapid move cuts stock: {what}"),
            );
            continue;
        }
        if !m.spindle_on {
            sum.cut_with_spindle_off += 1;
            add(
                &mut issues,
                "cut-spindle-off",
                Severity::Error,
                m.line,
                format!("cut with the spindle stopped: {what}"),
            );
        }
        let dz = from[2] - m.to[2];
        let run = (m.to[0] - from[0]).hypot(m.to[1] - from[1]);
        if !m.cycle && !tool.is_drill() && dz > TOUCH_MM && run < dz {
            sum.feed_plunges += 1;
            add(
                &mut issues,
                "feed-plunge",
                Severity::Warning,
                m.line,
                format!("feed plunge (steeper than 45 degrees) into stock: {what}"),
            );
        }
    }
    for &(line, z) in &prog.blind_z {
        if z < dex.top {
            let text = format!(
                "Z{z:.3} (below the stock top) at an XY that is not known (after G28, G30 or G53): not simulated"
            );
            add(&mut issues, "unknown-xy", Severity::Error, line, text);
        }
    }
    for &(line, z) in &prog.low_home {
        if z < dex.top - TOUCH_MM {
            let text = format!(
                "X or Y goes to a machine position (G28, G30 or G53) with Z at {z:.3}, below the stock top: the tool may go through the part; raise Z in a block before it"
            );
            add(&mut issues, "low-home-move", Severity::Error, line, text);
        }
    }
    for (t, n) in missing {
        let text = match t {
            Some(t) => format!(
                "T{t} has no shape (no tool table entry and no usable tool comment): its {n} moves are not simulated"
            ),
            None => format!("{n} moves before the first tool change are not simulated"),
        };
        issues.push(Issue {
            line: 0,
            severity: Severity::Error,
            rule: "tool-unknown",
            text,
        });
    }
    (sum, issues)
}
