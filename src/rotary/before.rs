//! Several programs in order on one bar (#208): each goes on from what the ones before it left. A cut of
//! an earlier program keeps its line with the number of that program in front of it, so that the
//! comparison names both. Provenance: our own code.

use serde::Serialize;

use super::views::Views;
use crate::catalog::tr;
use crate::deviation::{ByLine, Deviation, Worst};
use crate::limits;
use crate::sim::RunSummary;

/// At most this many programs before the last one.
pub const MAX_BEFORE: usize = 15;

/// More lines than a program can have.
const STEP: u32 = 1 << 27;
const _: () = assert!(limits::MAX_PROGRAM_BYTES < STEP as usize && MAX_BEFORE < 31);

/// What the JSON report says of an earlier program on the bar. Its findings are in the list of the
/// report, with its name at the end of each text, and `errors` and `warnings` of the report count them.
#[derive(Debug, Clone, Serialize)]
pub struct BeforeReport {
    pub program: String,
    pub errors: usize,
    pub warnings: usize,
    pub turns: usize,
    pub turns_not_judged: usize,
    pub run: RunSummary,
}

/// The programs can be run and told from each other: `before` has their names and texts, `last` is the
/// name of the one after them.
pub(super) fn check(before: &[(String, String)], last: &str) -> Result<(), String> {
    if before.len() > MAX_BEFORE {
        return Err(tr!("rotary.before.too_many", max = MAX_BEFORE));
    }
    for (k, (name, text)) in before.iter().enumerate() {
        limits::check_program(text).map_err(|e| format!("{name}: {e}"))?;
        let mut later = before[k + 1..].iter().map(|b| b.0.as_str()).chain([last]);
        if later.any(|n| n == name) {
            return Err(tr!("rotary.before.same_name", name = name));
        }
    }
    Ok(())
}

/// The cuts since the last call are of program `k` of the earlier ones.
pub(super) fn mark_lines(views: &mut Views, k: usize) {
    let own = (k as u32 + 1) * STEP;
    let all = views.list.iter_mut().flat_map(|v| &mut v.dexel.line);
    all.filter(|line| (1..STEP).contains(*line))
        .for_each(|line| *line += own);
}

/// Takes the lines apart again: the line in its program, and the name of an earlier program.
pub(super) fn name_lines(d: &mut Deviation, before: &[(String, String)]) {
    let apart = |line: u32| {
        let program = (line / STEP) as usize;
        let program = program.checked_sub(1).and_then(|k| before.get(k));
        (line % STEP, program.map(|b| b.0.clone()))
    };
    let worst: [&mut Worst; 3] = [
        &mut d.max_overcut,
        &mut d.max_undercut,
        &mut d.max_stock_left_uncut,
    ];
    for w in worst {
        (w.line, w.program) = apart(w.line);
    }
    let lists: [&mut Vec<ByLine>; 2] = [&mut d.overcut_by_line, &mut d.undercut_by_line];
    for b in lists.into_iter().flatten() {
        (b.line, b.program) = apart(b.line);
    }
}
