//! The operations of a program: a tool change or an `(OPERATION: ...)` comment starts one. The
//! SolidCraft design (`convert/`) and the cycle time (#21) use them.
//! Provenance: our own code, from `convert/src/toolpath.rs` (#23).

use std::ops::Range;

use crate::interp::{Move, MoveKind, Program};
use crate::shown::shown;

/// A run of moves with one tool, from a tool change or an operation comment to the next.
#[derive(Debug, Clone, PartialEq)]
pub struct Operation {
    pub name: String,
    pub tool: Option<u32>,
    pub first_line: usize,
    /// The line of the comment that starts it; `None`: a tool change does.
    pub comment_line: Option<usize>,
    pub moves: Range<usize>,
}

/// The operation comments of the program: line and name, from `(OPERATION: <name>)`.
fn marks(text: &str) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    for (i, line) in text.lines().enumerate() {
        let Some(open) = line.find('(') else { continue };
        let inner = line[open + 1..].split(')').next().unwrap_or("").trim();
        let upper = inner.get(..9).map(str::to_ascii_uppercase);
        if upper.as_deref() == Some("OPERATION") {
            let rest = inner[9..].trim_start_matches([':', ' ', '-']).trim();
            let name: String = rest.chars().take(80).collect();
            out.push((i + 1, shown(&name)));
        }
    }
    out
}

/// The name of an operation that no comment names.
fn default_name(tool: Option<u32>) -> String {
    match tool {
        Some(t) => format!("T{t}"),
        None => crate::catalog::t("operations.before_first_tool").into(),
    }
}

/// Splits the moves into operations. Returns them and whether more than `max`
/// were found (the moves after the last one kept are in it).
pub fn operations(text: &str, prog: &Program, max: usize) -> (Vec<Operation>, bool) {
    let mut split = Splitter::new(text, prog, max);
    for (k, m) in prog.moves.iter().enumerate() {
        split.see(k, m);
    }
    split.finish()
}

/// [`operations`] for moves that come one at a time (#221): the last operation is the one of the last
/// move seen. Its tool and its name can still change until it cuts.
#[derive(Debug)]
pub struct Splitter<'a> {
    marks: Vec<(usize, String)>,
    /// The calls of the program that are not over yet.
    subs: &'a [(Range<usize>, usize)],
    max: usize,
    ops: Vec<Operation>,
    more: bool,
    next: usize,
    fed: bool,
}

impl<'a> Splitter<'a> {
    pub fn new(text: &str, prog: &'a Program, max: usize) -> Splitter<'a> {
        Splitter {
            marks: marks(text),
            subs: &prog.subs,
            max,
            ops: Vec::new(),
            more: false,
            next: 0,
            fed: false,
        }
    }

    /// The operations so far.
    pub fn ops(&self) -> &[Operation] {
        &self.ops
    }

    /// Takes move `m`, number `k` of the program.
    pub fn see(&mut self, k: usize, m: &Move) {
        // A move in a subprogram belongs where the main program calls it: its own line can be
        // below every operation comment.
        while let [(moves, _), rest @ ..] = self.subs
            && moves.end <= k
        {
            self.subs = rest;
        }
        let at = match self.subs.first() {
            Some((moves, call)) if moves.contains(&k) => *call,
            _ => m.line,
        };
        let mut named = None;
        while let Some(mark) = self.marks.get(self.next).filter(|mark| mark.0 <= at) {
            named = Some(mark.clone());
            self.next += 1;
        }
        // A tool change starts an operation, unless the one open has not cut yet (a retract
        // after its comment, before its tool change): then the operation takes the new tool.
        let fed = self.fed;
        let new = (self.ops.last()).is_none_or(|op| named.is_some() || (op.tool != m.tool && fed));
        if !new && let Some(op) = self.ops.last_mut() {
            if op.tool != m.tool && op.name == default_name(op.tool) {
                op.name = default_name(m.tool);
            }
            op.tool = m.tool;
        }
        if new {
            self.fed = false;
        }
        self.fed |= m.kind == MoveKind::Feed;
        if new && self.ops.len() < self.max {
            let comment_line = named.as_ref().map(|n| n.0);
            let name = named
                .map(|n| n.1)
                .filter(|n| !n.is_empty())
                .unwrap_or_else(|| default_name(m.tool));
            self.ops.push(Operation {
                name,
                tool: m.tool,
                first_line: m.line,
                comment_line,
                moves: k..k,
            });
        } else if new {
            self.more = true;
        }
        if let Some(op) = self.ops.last_mut() {
            op.moves.end = k + 1;
        }
    }

    /// The operations, and whether there were more than the most.
    pub fn finish(self) -> (Vec<Operation>, bool) {
        (self.ops, self.more)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn operation_comments_are_found() {
        let text = "G21\n(OPERATION: Face1 - FACE - G54)\n( operation pocket )\n(T3 EM)\n";
        assert_eq!(
            marks(text),
            vec![
                (2, "Face1 - FACE - G54".to_string()),
                (3, "pocket".to_string())
            ]
        );
    }

    #[test]
    fn moves_in_a_subprogram_are_in_the_operation_that_calls_it() {
        use crate::dialect::Dialect;
        use crate::interp::{Options, interpret};
        // The subprogram is below both operation comments.
        let text = "O1\nG21 G90\nT1 M6\n(OPERATION: Left)\nG0 X0. Y0. Z5.\nM98 P9\n\
                    (OPERATION: Right)\nG0 X9.\nM98 P9\nM30\nO9\nG1 Z-1. F100\nG0 Z5.\nM99\n";
        let options = Options {
            chord_mm: 0.01,
            ..Options::default()
        };
        let prog = interpret(text, &Dialect::by_name("fanuc").unwrap(), &options);
        let (ops, more) = operations(text, &prog, 500);
        let got: Vec<_> = (ops.iter())
            .map(|o| (o.name.as_str(), o.first_line, o.moves.clone()))
            .collect();
        assert_eq!(got, [("Left", 5, 0..3), ("Right", 8, 3..6)]);
        assert!(!more);
    }
}
