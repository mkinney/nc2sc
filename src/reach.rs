//! Where the program sends the machine, against its travel (#18). Each position is kept under the
//! work offset it was written in; Z also under its tool, because each tool has its own length. With
//! the machine position of the work offset, each position is checked; without it, only the distance
//! between the lowest and the highest position is.
//! Provenance: our own checks.

mod cycle;

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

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

/// What the current position of each axis was written with.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Frame {
    /// The work offset of each axis, by its place in the names.
    offset: [usize; 3],
    /// The tool that Z was written with (0 before the first tool change): M61 names another one and
    /// moves nothing.
    tool: u32,
    /// What to add to the current position of each axis for its number in that work offset. Not
    /// zero only after a cycle whose return level is one of another offset or tool.
    delta: [f64; 3],
    /// Z is at this level or at a higher one of another work offset or tool: a cycle returned to the
    /// higher of the two, and their machine positions are not known.
    doubt: Option<f64>,
}

/// Where the check stands before a block, for a block that the control then refuses.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Mark {
    now: usize,
    at: Frame,
    last: [Option<(f64, usize, u32)>; 3],
}

/// What the interpreter keeps for the check; nothing without a travel.
#[derive(Debug, Clone)]
pub(crate) struct Reach {
    travel: Option<Travel>,
    /// The tool of the moves before the first tool change.
    loaded: u32,
    /// The work offsets of the program; the first is in force at the start.
    names: Vec<String>,
    /// The place of each name: a program can have very many (`G54.1 P1` and up).
    places: BTreeMap<String, usize>,
    pub(crate) now: usize,
    /// Compensation cuts a move after later blocks are read, and puts its own frame back for it.
    pub(crate) at: Frame,
    initial: Option<cycle::Initial>,
    /// The last position of each axis, with its work offset and tool: an axis that stays there on
    /// the next lines is not reported again.
    last: [Option<(f64, usize, u32)>; 3],
    /// By work offset, axis and tool (0 for X and Y).
    spans: BTreeMap<(usize, usize, u32), Span>,
    outside: BTreeMap<usize, [Option<Past>; 3]>,
    /// The first G53 whose position cannot be checked.
    g53: Option<usize>,
    /// The first move of Z from a level in doubt.
    unsure: Option<usize>,
}

impl Reach {
    /// `start` is the work offset in force at the start: G54, or on Okuma the one used last.
    pub(crate) fn new(travel: Option<&Travel>, loaded: u32, start: &str) -> Reach {
        Reach {
            travel: travel.cloned(),
            loaded,
            names: vec![start.into()],
            places: BTreeMap::from([(start.into(), 0)]),
            now: 0,
            at: Frame {
                offset: [0; 3],
                tool: loaded,
                delta: [0.0; 3],
                doubt: None,
            },
            initial: None,
            last: [None; 3],
            spans: BTreeMap::new(),
            outside: BTreeMap::new(),
            g53: None,
            unsure: None,
        }
    }

    pub(crate) fn is_on(&self) -> bool {
        self.travel.is_some()
    }

    pub(crate) fn mark(&self) -> Mark {
        let (now, at, last) = (self.now, self.at, self.last);
        Mark { now, at, last }
    }

    pub(crate) fn back_to(&mut self, m: Mark) {
        (self.now, self.at, self.last) = (m.now, m.at, m.last);
    }

    pub(crate) fn select(&mut self, name: &str) {
        self.now = match self.places.get(name) {
            Some(&i) => i,
            None => {
                self.places.insert(name.into(), self.names.len());
                self.names.push(name.into());
                self.names.len() - 1
            }
        };
    }

    /// The program gives this axis an absolute position: it is one of the work offset in force, and
    /// Z of the tool in the spindle. An axis that the block does not name stays where it was.
    pub(crate) fn written(&mut self, axis: usize, tool: Option<u32>) {
        self.at.offset[axis] = self.now;
        self.at.delta[axis] = 0.0;
        if axis == 2 {
            self.at.tool = tool.unwrap_or(self.loaded);
            self.at.doubt = None;
        }
    }

    /// The current number of this axis is not one of the work offset in force (Z: and of the tool),
    /// so it cannot be taken together with a new one (the start and the end of an arc).
    pub(crate) fn of_another(&self, axis: usize, tool: Option<u32>) -> bool {
        let at = &self.at;
        let z = axis == 2 && (at.tool != tool.unwrap_or(self.loaded) || at.doubt.is_some());
        self.travel.is_some() && (at.offset[axis] != self.now || at.delta[axis] != 0.0 || z)
    }

    /// A position written with `from` and the current one do not have the same zero. `z` is false
    /// when the Z of the first is not known.
    pub(crate) fn crosses(&self, from: &Frame, z: bool) -> bool {
        let to = &self.at;
        let differs = |k: usize| from.offset[k] != to.offset[k] || from.delta[k] != to.delta[k];
        self.travel.is_some()
            && (differs(0) || differs(1) || z && (differs(2) || from.tool != to.tool))
    }

    /// The axis goes to a place that is not known: what comes after it is a new move.
    pub(crate) fn left(&mut self, axis: usize) {
        self.last[axis] = None;
    }

    /// The tool goes to `to` (mm, where the transform in force puts it; `None` is not known).
    pub(crate) fn see(&mut self, line: usize, to: [Option<f64>; 3]) {
        if self.travel.is_none() {
            return;
        }
        for (axis, v) in to.into_iter().enumerate() {
            let Some(v) = v else {
                self.left(axis);
                continue;
            };
            let v = v + self.at.delta[axis];
            if axis == 2 {
                self.check_doubt(line, v);
            }
            let offset = self.at.offset[axis];
            let tool = if axis == 2 { self.at.tool } else { 0 };
            let shift =
                (self.travel.as_ref()).and_then(|t| t.shift(&self.names[offset], axis, tool));
            // A transform (#11) gives an axis that stays the same place but for float noise. A limit
            // past there is not reported again, but a step of noise can still cross one.
            if let Some((at, o, t)) = self.last[axis]
                && (o, t) == (offset, tool)
                && (v - at).abs() <= NOISE_MM
            {
                if let (Some(travel), Some(shift)) = (&self.travel, shift)
                    && excess(travel, axis, at + shift).is_none()
                    && excess(travel, axis, v + shift).is_some()
                {
                    self.last[axis] = Some((v, offset, tool));
                    past(&mut self.outside, travel, line, axis, v + shift);
                }
                continue;
            }
            self.last[axis] = Some((v, offset, tool));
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
            if let (Some(travel), Some(shift)) = (&self.travel, shift) {
                past(&mut self.outside, travel, line, axis, v + shift);
            }
        }
    }

    /// Whether a machine position can be checked: the travel has limits.
    pub(crate) fn has_limits(&self) -> bool {
        let machine = self.travel.as_ref().map(Travel::machine);
        matches!(machine, Some(Machine::Limits { .. }))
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
                        "{name} is used and its machine position is not given, so its moves are not checked against the limits: {}",
                        crate::travel::to_give(name)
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
            // The tools of one axis and offset come one after the other.
            if by_size.last() != Some(&what) {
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
        if let Some(line) = self.unsure {
            let text = "Z moves on from the return level of a cycle (G98), the higher of two levels of different work offsets or tools, and which one that is is not known without the machine position of both: write an absolute Z after the cycle, or give each --work-offset with its Z";
            add(line, Severity::Error, "travel-work-offset", text.into());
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
    if let Some(p) = excess(travel, axis, at) {
        let worst = &mut outside.entry(line).or_default()[axis];
        if worst.is_none_or(|w| p.by > w.by) {
            *worst = Some(p);
        }
    }
}

/// How far a machine position is past a limit, if it is by more than the noise.
fn excess(travel: &Travel, axis: usize, at: f64) -> Option<Past> {
    let Machine::Limits { min, max } = travel.machine() else {
        return None;
    };
    let limit = if at < min[axis] { min[axis] } else { max[axis] };
    let by = (min[axis] - at).max(at - max[axis]);
    (by > NOISE_MM).then_some(Past { by, at, limit })
}
