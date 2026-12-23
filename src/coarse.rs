//! A tool so small that no column of the grid may be under it (#118): its moves in the stock would
//! cut nothing and meet nothing, and the report would look right. One error for each such tool.
//! Provenance: our own check.

use std::collections::BTreeMap;

use crate::collision::side;
use crate::dexel::Dexel;
use crate::issue::{Issue, Severity};
use crate::sim::TOUCH_MM;
use crate::thread_hole::too_coarse;
use crate::tools::Tool;

/// The first line where each tool that the grid may not see goes below the stock's top.
#[derive(Debug, Default)]
pub(crate) struct Coarse(BTreeMap<u32, usize>);

impl Coarse {
    pub(crate) fn see(&mut self, line: usize, path: [[f64; 3]; 2], tool: &Tool, dex: &Dexel) {
        if too_coarse(tool.radius(), dex)
            && !self.0.contains_key(&tool.number)
            && dips(path, side(tool.radius()), dex)
        {
            self.0.insert(tool.number, line);
        }
    }

    pub(crate) fn finish(self, cell: f64) -> impl Iterator<Item = Issue> {
        self.0.into_iter().map(move |(tool, line)| Issue {
            line,
            severity: Severity::Error,
            rule: "grid-too-coarse",
            text: format!(
                "T{tool} goes into the stock, and the {cell} mm grid is too coarse to see it: its cuts and its rapids are not checked for sure; use a finer one"
            ),
        })
    }
}

/// The tip goes below the stock's top while a tool of radius `r` reaches the stock in X and Y.
fn dips([p, q]: [[f64; 3]; 2], r: f64, dex: &Dexel) -> bool {
    let Some((s0, s1)) = dex.over_stock(p, q, r) else {
        return false;
    };
    let z = |s: f64| p[2] + (q[2] - p[2]) * s;
    z(s0).min(z(s1)) < dex.top - TOUCH_MM
}
