//! Where a program spends its time (#21): a table for each tool and each operation (cutting, air
//! cutting, rapids, tool changes, dwells) and the longest stretches with their lines. An estimate:
//! what is assumed about the machine is named and can be set, and what has no time here is listed.
//! It gives no advice on feeds or speeds.
//! Provenance: our own code; time is distance over feed, the control facts are in `pace.rs`.

use std::collections::BTreeMap;

use serde::Serialize;

use crate::catalog::t;
use crate::cycle_time_notes::notes;
use crate::interp::{Move, MoveKind, Program};
use crate::operations::Operation;
use crate::pace::{Pace, Pause, Seen, Stop};
use crate::sim::Met;

/// The rapid rate of each axis (mm/min) when none is given. A round number of our own, from no
/// machine: the report says that it is assumed.
pub const ASSUMED_RAPID_MM_MIN: f64 = 10_000.0;
/// The seconds of a tool change when none are given; as [`ASSUMED_RAPID_MM_MIN`].
pub const ASSUMED_TOOL_CHANGE_S: f64 = 10.0;
/// How many stretches are listed.
pub const LONGEST: usize = 10;

/// What the user says about the machine; `None` takes the assumed number.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Machine {
    /// X, Y and Z (mm/min).
    pub rapid_mm_min: Option<[f64; 3]>,
    pub tool_change_s: Option<f64>,
}

impl Machine {
    /// Sets the rapid rate from `V` (every axis) or `X,Y,Z`, in mm/min.
    pub fn set_rapid(&mut self, text: &str) -> Result<(), String> {
        let v: Result<Vec<f64>, _> = text.split(',').map(|v| v.trim().parse::<f64>()).collect();
        let v = match v.as_deref() {
            Ok([v]) => [*v; 3],
            Ok([x, y, z]) => [*x, *y, *z],
            _ => return Err(t("cycle_time.give_one_rate").into()),
        };
        if !v.iter().all(|v| v.is_finite() && *v > 0.0) {
            return Err(t("cycle_time.rapid_above").into());
        }
        self.rapid_mm_min = Some(v);
        Ok(())
    }

    /// Sets the time of one tool change.
    pub fn set_tool_change(&mut self, seconds: f64) -> Result<(), String> {
        if !(seconds.is_finite() && seconds >= 0.0) {
            return Err(t("cycle_time.change_not_negative").into());
        }
        self.tool_change_s = Some(seconds);
        Ok(())
    }
}

/// The machine times that the table was made with.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MachineUsed {
    pub rapid_mm_min: [f64; 3],
    /// Not given by the user.
    pub rapid_assumed: bool,
    pub tool_change_s: f64,
    pub tool_change_assumed: bool,
}

/// Seconds, by what the machine does.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize)]
pub struct Split {
    pub total_s: f64,
    /// Feed moves that remove metal (or cut a thread).
    pub cutting_s: f64,
    /// Feed moves that remove nothing.
    pub air_s: f64,
    /// Feed moves of a tool with no shape: cutting or air, nobody knows.
    pub feed_no_shape_s: f64,
    pub rapid_s: f64,
    pub tool_change_s: f64,
    pub dwell_s: f64,
}

/// What the machine does in a stretch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum What {
    Cutting,
    Air,
    FeedNoShape,
    Rapid,
    ToolChange,
    Dwell,
}

impl What {
    pub fn name(self) -> &'static str {
        match self {
            What::Cutting => t("cycle_time.cutting"),
            What::Air => t("cycle_time.air_cutting"),
            What::FeedNoShape => t("cycle_time.feed_no_shape"),
            What::Rapid => t("cycle_time.rapid"),
            What::ToolChange => t("cycle_time.tool_change"),
            What::Dwell => t("cycle_time.dwell"),
        }
    }
}

impl Split {
    fn add(&mut self, what: What, seconds: f64) {
        self.total_s += seconds;
        *match what {
            What::Cutting => &mut self.cutting_s,
            What::Air => &mut self.air_s,
            What::FeedNoShape => &mut self.feed_no_shape_s,
            What::Rapid => &mut self.rapid_s,
            What::ToolChange => &mut self.tool_change_s,
            What::Dwell => &mut self.dwell_s,
        } += seconds;
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ToolTime {
    /// `None`: before the first tool.
    pub tool: Option<u32>,
    #[serde(flatten)]
    pub time: Split,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct OperationTime {
    pub name: String,
    pub tool: Option<u32>,
    pub first_line: usize,
    #[serde(flatten)]
    pub time: Split,
}

/// Moves one after the other that do the same, with one tool in one operation.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Stretch {
    pub what: What,
    pub seconds: f64,
    pub first_line: usize,
    pub last_line: usize,
    /// The line of the main program that calls the subprogram of these lines.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub called_at: Option<usize>,
    pub tool: Option<u32>,
    pub operation: Option<String>,
}

/// Where the program spends its time.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CycleTime {
    pub machine: MachineUsed,
    pub total: Split,
    pub by_tool: Vec<ToolTime>,
    pub by_operation: Vec<OperationTime>,
    /// The longest stretches, the longest first. A tool change is not one of them.
    pub longest: Vec<Stretch>,
    /// Feed moves whose time is not known: the real time is longer.
    pub feed_moves_without_time: usize,
    /// What the numbers above take for granted or leave out, in words.
    pub notes: Vec<String>,
}

/// The distance of a move along each axis; an end that is not known counts 0.
fn travel(m: &Move) -> [f64; 3] {
    [0, 1, 2].map(|k| m.from[k].map_or(0.0, |f| (m.to[k] - f).abs()))
}

fn length(m: &Move) -> f64 {
    travel(m).iter().map(|d| d * d).sum::<f64>().sqrt()
}

/// A stretch that is still going on; `operation` and `sub` are indexes.
#[derive(Clone, Copy)]
struct Open {
    what: What,
    seconds: f64,
    lines: [usize; 2],
    tool: Option<u32>,
    operation: usize,
    sub: Option<usize>,
}

struct Table<'a> {
    prog: &'a Program,
    ops: &'a [Operation],
    machine: MachineUsed,
    total: Split,
    tools: BTreeMap<Option<u32>, Split>,
    by_op: Vec<Split>,
    open: Option<Open>,
    longest: Vec<Open>,
    no_pace: Seen,
    blind: usize,
}

impl Table<'_> {
    fn add(&mut self, what: What, seconds: f64, tool: Option<u32>, op: usize) {
        self.total.add(what, seconds);
        self.tools.entry(tool).or_default().add(what, seconds);
        if let Some(split) = self.by_op.get_mut(op) {
            split.add(what, seconds);
        }
    }

    /// Ends the stretch that is going on, and keeps it when it is one of the longest.
    fn close(&mut self) {
        let Some(s) = self.open.take().filter(|s| s.seconds > 0.0) else {
            return;
        };
        // Of two that are as long, the first in the program comes first.
        let at = self.longest.partition_point(|l| l.seconds >= s.seconds);
        self.longest.insert(at, s);
        self.longest.truncate(LONGEST);
    }

    fn stretch(&mut self, s: Open) {
        if s.seconds <= 0.0 {
            return;
        }
        match &mut self.open {
            Some(o)
                if (o.what, o.tool, o.operation, o.sub) == (s.what, s.tool, s.operation, s.sub) =>
            {
                o.seconds += s.seconds;
                o.lines[1] = s.lines[1];
            }
            _ => {
                self.close();
                self.open = Some(s);
            }
        }
    }

    fn stop(&mut self, s: &Stop, before: usize, after: usize) {
        self.close();
        // A dwell is of the operation before it, but not past the comment that starts the next.
        let same_tool = self.ops.get(before).is_some_and(|o| o.tool == s.tool);
        let comment = self.ops.get(after).and_then(|o| o.comment_line);
        let stays = same_tool && comment.is_none_or(|line| s.main_line < line);
        let (what, seconds, op) = match s.what {
            Pause::ToolChange => (What::ToolChange, self.machine.tool_change_s, after),
            Pause::Dwell(t) => (What::Dwell, t, if stays { before } else { after }),
        };
        self.add(what, seconds, s.tool, op);
        if what == What::Dwell {
            let lines = [s.line; 2];
            self.stretch(Open {
                what,
                seconds,
                lines,
                tool: s.tool,
                operation: op,
                sub: None,
            });
            self.close();
        }
    }

    /// The seconds of a rapid: the axis that takes longest.
    fn rapid(&self, m: &Move) -> f64 {
        let (d, v) = (travel(m), self.machine.rapid_mm_min);
        (0..3).map(|k| d[k] / v[k] * 60.0).fold(0.0, f64::max)
    }

    fn fill(&mut self, met: &[Met]) {
        let prog = self.prog;
        let clock = &prog.clock;
        let (mut op, mut sub, mut stop, mut next) = (0, 0, 0, 0);
        let (mut pace, mut per_mm) = (Pace::Unknown, 0.0);
        let last_op = self.ops.len().saturating_sub(1);
        for (i, m) in prog.moves.iter().enumerate() {
            let before = op;
            while op < last_op && self.ops[op].moves.end <= i {
                op += 1;
            }
            while let Some(s) = clock.stops.get(stop).filter(|s| s.at <= i) {
                self.stop(s, before, op);
                stop += 1;
            }
            while prog.subs.get(sub).is_some_and(|(r, _)| r.end <= i) {
                sub += 1;
            }
            let inside = prog.subs.get(sub).is_some_and(|(r, _)| r.contains(&i));
            while let Some(&(_, p)) = clock.paces.get(next).filter(|p| p.0 <= i) {
                next += 1;
                pace = p;
                if let Pace::Block { seconds, .. } = p {
                    // The time of the block is shared by its moves, by their length.
                    let end = clock.paces.get(next).map_or(prog.moves.len(), |p| p.0);
                    let moves = prog.moves[i..end].iter();
                    let feeds = moves.filter(|m| m.kind == MoveKind::Feed);
                    let all: f64 = feeds.map(length).sum();
                    per_mm = if all > 0.0 { seconds / all } else { 0.0 };
                }
            }
            self.blind += usize::from(m.from.iter().any(Option::is_none));
            let (what, seconds) = if m.kind == MoveKind::Rapid {
                (What::Rapid, self.rapid(m))
            } else {
                let what = match met.get(i) {
                    Some(Met::Stock) => What::Cutting,
                    Some(Met::Air) => What::Air,
                    Some(Met::NoShape) | None => What::FeedNoShape,
                };
                let seconds = match pace {
                    Pace::PerMinute(v) => length(m) / v * 60.0,
                    Pace::Block { .. } => length(m) * per_mm,
                    Pace::Unknown => {
                        self.no_pace.at(m.line);
                        0.0
                    }
                };
                (what, seconds)
            };
            self.add(what, seconds, m.tool, op);
            self.stretch(Open {
                what,
                seconds,
                lines: [m.line; 2],
                tool: m.tool,
                operation: op,
                sub: inside.then_some(sub),
            });
        }
        for s in &clock.stops[stop..] {
            self.stop(s, op, op);
        }
        self.close();
    }
}

/// Makes the table. `met` is what each move met ([`crate::sim::RunSummary::met`]), and `errors` the
/// number of errors of the run.
pub fn cycle_time(
    prog: &Program,
    met: &[Met],
    ops: &[Operation],
    machine: &Machine,
    errors: usize,
) -> CycleTime {
    let machine = MachineUsed {
        rapid_mm_min: machine.rapid_mm_min.unwrap_or([ASSUMED_RAPID_MM_MIN; 3]),
        rapid_assumed: machine.rapid_mm_min.is_none(),
        tool_change_s: machine.tool_change_s.unwrap_or(ASSUMED_TOOL_CHANGE_S),
        tool_change_assumed: machine.tool_change_s.is_none(),
    };
    let mut t = Table {
        prog,
        ops,
        machine,
        total: Split::default(),
        tools: BTreeMap::new(),
        by_op: vec![Split::default(); ops.len()],
        open: None,
        longest: Vec::new(),
        no_pace: Seen::default(),
        blind: 0,
    };
    t.fill(met);
    let longest = t.longest.iter().map(|s| Stretch {
        what: s.what,
        seconds: s.seconds,
        first_line: s.lines[0],
        last_line: s.lines[1],
        called_at: s.sub.and_then(|k| prog.subs.get(k)).map(|(_, line)| *line),
        tool: s.tool,
        operation: ops.get(s.operation).map(|o| o.name.clone()),
    });
    CycleTime {
        longest: longest.collect(),
        notes: notes(&prog.clock, t.no_pace, t.blind, errors),
        feed_moves_without_time: t.no_pace.count,
        total: t.total,
        by_tool: (t.tools.iter())
            .map(|(&tool, &time)| ToolTime { tool, time })
            .collect(),
        by_operation: (ops.iter().zip(&t.by_op))
            .map(|(o, &time)| OperationTime {
                name: o.name.clone(),
                tool: o.tool,
                first_line: o.first_line,
                time,
            })
            .collect(),
        machine: t.machine,
    }
}
