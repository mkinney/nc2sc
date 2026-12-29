//! Several programs in order on one bar (#208): each goes on from what the ones before it left. A cut of
//! an earlier program keeps its line with the number of that program in front of it, so that the
//! comparison names both. Provenance: our own code.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use super::views::Views;
use crate::catalog::tr;
use crate::deviation::{ByLine, Deviation, Worst};
use crate::found::Findings;
use crate::interp::{MoveKind, Program};
use crate::issue::Severity;
use crate::limits;
use crate::sim::RunSummary;
use crate::tools::{Said, Tool};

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

/// What must be the same in all the programs on the bar: the work offset, and the tool of a T number.
#[derive(Default)]
pub(super) struct Shared {
    offsets: BTreeSet<String>,
    /// The programs that cut and name no work offset: they cut in the one that the control starts with.
    unnamed: Vec<String>,
    /// The first program whose comments say what a tool is, and that tool.
    tools: BTreeMap<u32, (String, Tool)>,
    /// The first two programs whose comments say two tools for one T number.
    differ: BTreeMap<u32, [String; 2]>,
    used: BTreeSet<u32>,
    /// The first program that takes a tool length offset.
    takes: Option<String>,
    /// Of each program, in order: the first cut of each tool, when it never takes a length offset.
    bare: Vec<Vec<usize>>,
}

impl Shared {
    pub fn add(&mut self, name: &str, prog: &Program, summary: &RunSummary) {
        if prog.lengths.used && self.takes.is_none() {
            self.takes = Some(name.to_string());
        }
        self.bare
            .push(prog.lengths.bare.values().copied().collect());
        self.offsets.extend(prog.work_offsets.iter().cloned());
        if prog.work_offsets.is_empty() && prog.moves.iter().any(|m| m.kind != MoveKind::Rapid) {
            self.unnamed.push(name.to_string());
        }
        self.used.extend(summary.tools.keys());
        for (n, tool) in &prog.comment_tools {
            let (first, known) =
                (self.tools.entry(*n)).or_insert_with(|| (name.to_string(), tool.clone()));
            if !cuts_the_same(known, tool) {
                let two = || [first.clone(), name.to_string()];
                self.differ.entry(*n).or_insert_with(two);
            }
        }
    }

    /// The findings, and the work offsets of all the programs. `table` is the tools list, which goes
    /// before the comments; `done` are the earlier programs, which count their own warnings.
    pub fn settle(
        mut self,
        table: &BTreeMap<u32, Tool>,
        issues: &mut Findings,
        done: &mut [BeforeReport],
    ) -> BTreeSet<String> {
        self.no_length(issues, done);
        // Programs that all name none are in one offset, as a single program that names none.
        if !self.offsets.is_empty() {
            let start = |name: &String| tr!("rotary.before.offset_at_start", program = name);
            self.offsets.extend(self.unnamed.iter().map(start));
        }
        if self.offsets.len() > 1 {
            let all: Vec<&str> = self.offsets.iter().map(String::as_str).collect();
            let text = tr!("rotary.run.offsets", offsets = all.join(", "));
            issues.add("a-work-offsets", Severity::Error, 0, text);
        }
        let differ = self.differ.iter();
        let differ = differ.filter(|(n, _)| self.used.contains(n) && !table.contains_key(n));
        for (n, [first, other]) in differ {
            let text = tr!(
                "rotary.before.two_tools",
                tool = n,
                first = first,
                other = other
            );
            issues.add("tool-comments-disagree", Severity::Error, 0, text);
        }
        self.offsets
    }

    /// A program that cuts and never takes a length offset, on a bar where another one takes one: its
    /// tools were hardly set by hand. In one program it is the same warning (`length_cancel.rs`).
    fn no_length(&self, issues: &mut Findings, done: &mut [BeforeReport]) {
        let Some(takes) = &self.takes else { return };
        for (k, lines) in self.bare.iter().enumerate() {
            for line in lines {
                let mut text = tr!("rotary.before.no_length", other = takes);
                if let Some(own) = done.get_mut(k) {
                    text += &tr!("rotary.run.in_program", program = own.program);
                    own.warnings += 1;
                }
                issues.add("length-cancelled", Severity::Warning, *line, text);
            }
        }
    }
}

/// Two tools from comments have one shape and size, in the rounding of the comments of one program.
fn cuts_the_same(a: &Tool, b: &Tool) -> bool {
    let said = |t: &Tool| Said::Tool {
        shape: t.shape,
        d: t.diameter,
        spot: false,
    };
    said(a).agrees(&said(b))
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
