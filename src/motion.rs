//! Straight moves and the moves to machine positions (G53, G28, G30), emitted as straight tool
//! moves, and the arcs that are kept whole. The arcs are cut in `arc.rs`.
//! Provenance: RS-274/NGC home semantics (NIST RS274NGC v3, public) and the dialect facts.

use crate::catalog::{t, tr};
use nc_lint::token::Block;

use crate::comp::Path;
use crate::cycles::CycleState;
use crate::dialect::Control;
use crate::interp::{Interp, Move};
use crate::issue::Severity;
use crate::words::has_axis;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoveKind {
    Rapid,
    Feed,
}

/// An arc in the XY plane, kept whole beside its chords (a helix when its moves change Z).
#[derive(Debug, Clone, PartialEq)]
pub struct Arc {
    /// Its chords in [`crate::interp::Program::moves`].
    pub moves: std::ops::Range<usize>,
    pub centre: [f64; 2],
    pub radius: f64,
    /// Start angle and signed sweep (radians, counter-clockwise positive).
    pub start: f64,
    pub sweep: f64,
}

/// Farthest coordinate that gcode-sim follows (mm, 1 km): far past any machine, so a number beyond
/// it is a mistake. A bound of the simulation, not a limit of a control (#35).
pub const MAX_COORD_MM: f64 = 1e6;

/// The coordinate is a number, and within [`MAX_COORD_MM`].
pub(crate) fn in_range(v: f64) -> bool {
    v.abs() <= MAX_COORD_MM
}

impl Interp<'_> {
    /// Adds a straight move from the current position to a programmed point, both put in place by
    /// the transform in force; an end that is not known ends unknown. An end out of range is an
    /// error, and that axis is not known afterwards.
    pub(crate) fn emit(
        &mut self,
        line: usize,
        kind: MoveKind,
        mut end: [Option<f64>; 3],
        cycle: bool,
    ) {
        let placed = self.st.transform.apply(end);
        for (i, axis) in ['X', 'Y', 'Z'].into_iter().enumerate() {
            let far = |v: Option<f64>| v.is_some_and(|v| !in_range(v));
            if far(placed[i]) || far(end[i]) {
                end[i] = None;
                self.issue(
                    line,
                    Severity::Error,
                    "out-of-range",
                    tr!(
                        "motion.more_from_zero_move",
                        axis = axis,
                        max_coord_mm = MAX_COORD_MM
                    ),
                );
            }
        }
        let from = self.st.transform.apply(self.st.pos);
        let to = self.st.transform.apply(end);
        self.st.pos = end;
        self.reach.see(line, to);
        self.feed_at_unknown_z(line, kind, to[2]);
        let [Some(x), Some(y), Some(z)] = to else {
            if let Some(z) = to[2]
                && (to[0].is_none() || to[1].is_none())
                && from[2] != to[2]
            {
                self.out.blind_z.push((line, z));
            }
            return;
        };
        if from[0].is_none() || from[1].is_none() {
            // From an unknown XY, the tool is taken to come down at the end point. After a repeat
            // count of zero its Z is known, and `sim.rs` reports a move that needs the start.
            let from = if std::mem::take(&mut self.zero.left) {
                from
            } else {
                [Some(x), Some(y), None]
            };
            self.push(line, kind, from, [x, y, z], cycle);
            return;
        }
        self.zero.left = false;
        self.push(line, kind, from, [x, y, z], cycle);
    }

    /// A feed move whose Z is not known is not simulated (#169): one error for each row of them. A
    /// rapid there is taken to be above the stock.
    fn feed_at_unknown_z(&mut self, line: usize, kind: MoveKind, z: Option<f64>) {
        const KEY: &str = "feed-unknown-z";
        if z.is_some() {
            self.said.remove(KEY);
        } else if kind == MoveKind::Feed && self.said.insert(KEY.into()) {
            let text = t("motion.feed_at_unknown_z");
            self.issue(line, Severity::Error, "unknown-z", text.into());
        }
    }

    fn push(
        &mut self,
        line: usize,
        kind: MoveKind,
        from: [Option<f64>; 3],
        to: [f64; 3],
        cycle: bool,
    ) {
        if self.made() >= self.max_moves {
            if !self.full {
                self.full = true;
                let max = self.max_moves;
                self.issue(
                    line,
                    Severity::Error,
                    "too-many-moves",
                    tr!("motion.more_moves_arc_many", max = max),
                );
            }
            return;
        }
        if self.out.moves.last().is_some_and(|m| m.line != line) {
            self.hand_over();
        }
        self.first_tool = self.first_tool.or(self.st.tool);
        if kind == MoveKind::Feed {
            self.feed_lack(line, cycle);
            self.note_pace(line);
        }
        self.out.moves.push(Move {
            line,
            kind,
            from,
            to,
            tool: self.st.tool,
            cycle,
            spindle_on: self.st.spindle_on,
            has_speed: self.st.rates.has_speed(),
            after_change: self.st.rates.after_change,
            turning: self.turning(cycle),
        });
    }

    /// Keeps an arc of the XY plane whole, from the parameter `span.0` to `span.1` of `path`; its
    /// chords are the moves from `first` on. It is put in place like them. A line is no arc. It is
    /// noted as a helix too (#16).
    pub(crate) fn keep_arc(&mut self, first: usize, path: &Path, span: (f64, f64)) {
        if let Path::Arc {
            c: centre,
            r0,
            r1,
            a0,
            sweep,
        } = *path
        {
            let programmed = Arc {
                moves: first..self.made(),
                centre,
                radius: (r0 + r1) / 2.0,
                start: a0 + sweep * span.0,
                sweep: sweep * (span.1 - span.0),
            };
            let placed = self.st.transform.arc(programmed);
            let size = self.st.transform.factors()[0];
            self.note_helix(first, placed.centre, r0 * size, placed.sweep);
            self.out.arcs.push(placed);
        }
    }

    pub(crate) fn linear(&mut self, b: &Block, m: i64) {
        self.unused_repeat(b);
        self.st.cycle = CycleState::default();
        match self.target(b) {
            Ok(t) => {
                let kind = if m == 0 {
                    MoveKind::Rapid
                } else {
                    MoveKind::Feed
                };
                if !self.comp_move(b, kind, None, t) {
                    self.emit(b.line, kind, t, false);
                }
                self.words_on_a_line(b);
                self.lost_on_line(b);
            }
            Err(e) => {
                self.issue(b.line, Severity::Error, "position", e);
                self.unknown_axes(b);
            }
        }
    }

    /// G53, G28 and G30: the named axes (all of them for a bare G28/G30) end at a machine
    /// position that the simulation does not know; Z is taken to be above the stock. A move of X
    /// or Y there with Z at a known level is kept for the check against the stock top.
    pub(crate) fn home_or_machine(&mut self, b: &Block, g: i64) {
        self.st.cycle = CycleState::default();
        // With a bar, `G28 A0.` moves A alone (#13).
        let all = g != 530 && !has_axis(b) && !(self.turns.on && b.has('A'));
        self.note_home(b.line);
        if g == 530 {
            self.see_g53(b);
        }
        if g != 530 && !all {
            // G28/G30 first go to the intermediate point, at rapid.
            match self.home_target(b) {
                Ok(t) => self.emit(b.line, MoveKind::Rapid, t, false),
                Err(e) => self.issue(b.line, Severity::Error, "position", e),
            }
            self.turn_passes();
        }
        // A bare G28 moves all axes together (Haas NGC manual p.371). Centroid's G28 raises Z
        // before it moves X and Y (CNC12 mill manual p.246).
        let z_first = self.d.control == Control::Centroid && g == 280 && (all || b.has('Z'));
        if (all || b.has('X') || b.has('Y'))
            && !z_first
            && let Some(z) = self.st.transform.apply(self.st.pos)[2]
        {
            self.out.low_home.push((b.line, z));
        }
        if all {
            (0..3).for_each(|axis| self.forget(axis));
        } else {
            self.unknown_axes(b);
        }
        self.source_of_machine(b, g, all);
    }
}

#[cfg(test)]
#[path = "motion_tests.rs"]
mod tests;
