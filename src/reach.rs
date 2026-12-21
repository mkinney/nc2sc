//! Where the program sends the machine, against its travel (#18). Each position is kept under the
//! work offset it was written in; Z also under its tool, because each tool has its own length. With
//! the machine position of the work offset, each position is checked; without it, only the distance
//! between the lowest and the highest position is.
//! Provenance: our own checks.

use std::collections::{BTreeMap, BTreeSet};

use nc_lint::token::Block;
use serde::Serialize;

use crate::dialect::Control;
use crate::interp::{Interp, fmt_code};
use crate::issue::{Issue, Severity};
use crate::travel::{Machine, Travel};

/// Float noise of the positions (mm).
const NOISE_MM: f64 = 1e-6;
const AXES: [&str; 3] = ["X", "Y", "Z"];

/// The lowest and the highest program position of an axis (mm), each with its first line.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Span {
    pub min: f64,
    pub min_line: usize,
    pub max: f64,
    pub max_line: usize,
}

/// The program's extent on one axis, in one work offset.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Extent {
    pub work_offset: String,
    pub axis: &'static str,
    /// Z only: the tool, 0 before the first tool change.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool: Option<u32>,
    #[serde(flatten)]
    pub span: Span,
    /// `position`: each position was checked against the limits; `size`: only `max` less `min` was
    /// compared with the length of the travel.
    pub checked: &'static str,
}

/// The travel part of the report.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TravelReport {
    pub machine_mm: Machine,
    pub extents_mm: Vec<Extent>,
    /// Program lines that go past a limit.
    pub lines_outside: usize,
}

/// A position past a limit of the machine: the worst of its line and axis.
#[derive(Debug, Clone, Copy)]
struct Past {
    by: f64,
    at: f64,
    limit: f64,
}

/// What the interpreter keeps for the check; nothing without a travel.
#[derive(Debug, Clone)]
pub(crate) struct Reach {
    travel: Option<Travel>,
    /// The work offsets of the program; the first is in force at the start.
    names: Vec<String>,
    now: usize,
    /// The work offset that the current position of each axis was written in.
    written_in: [usize; 3],
    /// What to add to the current position of each axis for its number in that work offset. Not
    /// zero only after a cycle whose return level is one of another offset.
    delta: [f64; 3],
    /// The Z before the first hole of a cycle, in the work offset it was written in.
    initial: Option<(f64, usize)>,
    /// The last position of each axis, with its work offset and tool: an axis that stays there on
    /// the next lines is not reported again.
    last: [Option<(f64, usize, u32)>; 3],
    /// By work offset, axis and tool (0 for X and Y).
    spans: BTreeMap<(usize, usize, u32), Span>,
    outside: BTreeMap<usize, [Option<Past>; 3]>,
    /// The first G53 whose position cannot be checked.
    g53: Option<usize>,
}

impl Reach {
    pub(crate) fn new(travel: Option<&Travel>) -> Reach {
        Reach {
            travel: travel.cloned(),
            names: vec!["G54".into()],
            now: 0,
            written_in: [0; 3],
            delta: [0.0; 3],
            initial: None,
            last: [None; 3],
            spans: BTreeMap::new(),
            outside: BTreeMap::new(),
            g53: None,
        }
    }

    fn select(&mut self, name: &str) {
        self.now = match self.names.iter().position(|n| n == name) {
            Some(i) => i,
            None => {
                self.names.push(name.into());
                self.names.len() - 1
            }
        };
    }

    /// The program gives this axis an absolute position: it is one of the work offset in force. An
    /// axis that the block does not name stays where it was, a position of the offset before.
    pub(crate) fn written(&mut self, axis: usize) {
        self.written_in[axis] = self.now;
        self.delta[axis] = 0.0;
    }

    /// The current number of this axis is not one of the work offset in force, so it cannot be
    /// taken together with a new one (the start and the end of an arc).
    pub(crate) fn of_another_offset(&self, axis: usize) -> bool {
        self.travel.is_some() && (self.written_in[axis] != self.now || self.delta[axis] != 0.0)
    }

    /// The axis goes to a place that is not known: what comes after it is a new move.
    pub(crate) fn left(&mut self, axis: usize) {
        self.last[axis] = None;
    }

    /// A cycle starts from this Z.
    pub(crate) fn cycle_starts(&mut self, z: Option<f64>) {
        self.initial = z.map(|z| (z + self.delta[2], self.written_in[2]));
    }

    /// An incremental cycle counts its levels from `z`, the Z it started from.
    pub(crate) fn count_from_initial(&mut self, z: f64) {
        if let Some((at, offset)) = self.initial {
            (self.written_in[2], self.delta[2]) = (offset, at - z);
        }
    }

    /// G98: an absolute cycle goes from R back to `back`: the Z it started from, or with `higher`
    /// the higher of that and R. The two can be numbers of different work offsets.
    pub(crate) fn returns(&mut self, r: f64, back: f64, higher: bool) {
        let Some((at, offset)) = self.initial else {
            return;
        };
        let zero = |o: usize| self.travel.as_ref()?.zero(&self.names[o], 2);
        let to_r = higher
            && match (zero(offset), zero(self.now)) {
                (Some(a), Some(b)) => at + a < r + b,
                _ => at < r,
            };
        let (at, offset) = if to_r { (r, self.now) } else { (at, offset) };
        (self.written_in[2], self.delta[2]) = (offset, at - back);
    }

    /// The tool goes to `to` (program positions, mm; `None` is not known).
    pub(crate) fn see(&mut self, line: usize, to: [Option<f64>; 3], tool: Option<u32>) {
        if self.travel.is_none() {
            return;
        }
        for (axis, v) in to.into_iter().enumerate() {
            let Some(v) = v else {
                self.left(axis);
                continue;
            };
            let v = v + self.delta[axis];
            let offset = self.written_in[axis];
            let tool = if axis == 2 { tool.unwrap_or(0) } else { 0 };
            if self.last[axis].replace((v, offset, tool)) == Some((v, offset, tool)) {
                continue;
            }
            let s = self.spans.entry((offset, axis, tool)).or_insert(Span {
                min: v,
                min_line: line,
                max: v,
                max_line: line,
            });
            if v < s.min {
                (s.min, s.min_line) = (v, line);
            }
            if v > s.max {
                (s.max, s.max_line) = (v, line);
            }
            if let Some(travel) = &self.travel
                && let Some(shift) = travel.shift(&self.names[offset], axis, tool)
            {
                past(&mut self.outside, travel, line, axis, v + shift);
            }
        }
    }

    /// The program sends an axis to a machine position (G53).
    pub(crate) fn see_machine(&mut self, line: usize, axis: usize, at: f64) {
        match &self.travel {
            Some(t) if matches!(t.machine(), Machine::Limits { .. }) => {
                past(&mut self.outside, t, line, axis, at);
            }
            Some(_) => {
                self.g53.get_or_insert(line);
            }
            None => {}
        }
    }

    /// The report and the findings; nothing without a travel.
    pub(crate) fn finish(&self) -> (Option<TravelReport>, Vec<Issue>) {
        let Some(travel) = &self.travel else {
            return (None, Vec::new());
        };
        let mut issues = Vec::new();
        let mut add = |line, severity, rule, text| {
            issues.push(Issue {
                line,
                severity,
                rule,
                text,
            });
        };
        for (&line, axes) in &self.outside {
            let said: Vec<String> = (AXES.iter().zip(axes))
                .filter_map(|(a, p)| p.map(|p| (a, p)))
                .map(|(a, p)| {
                    format!(
                        "{a} goes to {:.3}, {:.3} mm past the limit {:.3}",
                        p.at, p.by, p.limit
                    )
                })
                .collect();
            let text = format!(
                "outside the travel of the machine: {} (machine positions, mm)",
                said.join("; ")
            );
            add(line, Severity::Error, "travel", text);
        }
        let mut extents = Vec::new();
        let mut by_size = Vec::new();
        let mut unplaced = BTreeSet::new();
        for (&(offset, axis, tool), span) in &self.spans {
            let (name, letter) = (&self.names[offset], AXES[axis]);
            let of_tool = (axis == 2).then_some(tool);
            let placed = travel.shift(name, axis, tool).is_some();
            extents.push(Extent {
                work_offset: name.clone(),
                axis: letter,
                tool: of_tool,
                span: *span,
                checked: if placed { "position" } else { "size" },
            });
            if placed {
                continue;
            }
            if travel.places() && !travel.has_offset(name) {
                if unplaced.insert(offset) {
                    let text = format!(
                        "{name} is used and its machine position is not given, so its moves are not checked against the limits: give --work-offset \"{name}=X,Y,Z\""
                    );
                    add(span.min_line, Severity::Error, "travel-work-offset", text);
                }
            } else if axis == 2 && travel.zero(name, axis).is_some() {
                let what = match tool {
                    0 => "what is in the spindle before the first tool change (T0)".to_string(),
                    t => format!("T{t}"),
                };
                let text = format!(
                    "the length of {what} is not given, so its Z is not checked against the limits: give --tool-length T{tool}=<mm>, or {name} without a Z"
                );
                add(span.min_line, Severity::Error, "travel-tool-length", text);
            }
            let what = match of_tool {
                Some(t) => format!("{letter} of T{t} in {name}"),
                None => format!("{letter} in {name}"),
            };
            let (extent, length) = (span.max - span.min, travel.machine().length(axis));
            if extent > length + NOISE_MM {
                let text = format!(
                    "{what} goes from {:.3} (line {}) to {:.3} (line {}), {extent:.3} mm: more than the travel of {length:.3} mm",
                    span.min, span.min_line, span.max, span.max_line
                );
                add(
                    span.max_line.max(span.min_line),
                    Severity::Error,
                    "travel",
                    text,
                );
            }
            let what = format!("{letter} in {name}");
            if !by_size.contains(&what) {
                by_size.push(what);
            }
        }
        if !by_size.is_empty() {
            let text = format!(
                "compared with the travel by size only, because the machine position is not given (--work-offset): {}",
                by_size.join(", ")
            );
            add(0, Severity::Note, "travel-size-only", text);
        }
        if let Some(line) = self.g53 {
            let text = "G53 positions are not checked: --travel gives lengths, not machine positions (give 6 numbers)";
            add(line, Severity::Warning, "travel-g53", text.into());
        }
        let report = TravelReport {
            machine_mm: *travel.machine(),
            extents_mm: extents,
            lines_outside: self.outside.len(),
        };
        (Some(report), issues)
    }
}

/// Keeps the position when it is past a limit, the worst of its line and axis.
fn past(
    outside: &mut BTreeMap<usize, [Option<Past>; 3]>,
    travel: &Travel,
    line: usize,
    axis: usize,
    at: f64,
) {
    let Machine::Limits { min, max } = travel.machine() else {
        return;
    };
    let limit = if at < min[axis] { min[axis] } else { max[axis] };
    let by = (min[axis] - at).max(at - max[axis]);
    if by > NOISE_MM {
        let worst = &mut outside.entry(line).or_default()[axis];
        if worst.is_none_or(|w| by > w.by) {
            *worst = Some(Past { by, at, limit });
        }
    }
}

impl Interp<'_> {
    /// G54 to G59.3. G54 with a P is a different offset on Centroid (ncfacts `centroid-cnc12`,
    /// G54). On FANUC the facts do not say what it does, so it is kept apart there too: at worst
    /// an error asks for its position. A P that may belong to a dwell, a cycle or a call in the
    /// same block is not taken.
    pub(crate) fn work_offset(&mut self, b: &Block, g: i64) {
        let extended = g == 541
            || (g == 540
                && matches!(self.d.control, Control::Centroid | Control::Fanuc)
                && !b.codes('G').any(|c| matches!(c.1, 40 | 730..=890))
                && !b.codes('M').any(|c| matches!(c.1, 970 | 980 | 1980)));
        let p = match b.word('P').and_then(|w| w.value) {
            Some(p) if extended => format!(" P{p}"),
            _ => String::new(),
        };
        let name = format!("G{}{p}", fmt_code(g));
        self.reach.select(&name);
        self.out.work_offsets.insert(name);
    }
}
