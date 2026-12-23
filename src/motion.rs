//! Straight moves and the moves to machine positions (G53, G28, G30), emitted as straight tool
//! moves, and the arcs that are kept whole. The arcs are cut in `arc.rs`.
//! Provenance: RS-274/NGC home semantics (NIST RS274NGC v3, public) and the dialect facts.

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
    /// Adds a straight move from the current position; an end that is not known ends unknown. An
    /// end out of range is an error, and that axis is not known afterwards.
    pub(crate) fn emit(
        &mut self,
        line: usize,
        kind: MoveKind,
        mut to: [Option<f64>; 3],
        cycle: bool,
    ) {
        for (axis, v) in ['X', 'Y', 'Z'].into_iter().zip(&mut to) {
            if v.is_some_and(|v| !in_range(v)) {
                *v = None;
                self.issue(
                    line,
                    Severity::Error,
                    "out-of-range",
                    format!(
                        "{axis} is more than {MAX_COORD_MM} mm from zero: the move is not simulated"
                    ),
                );
            }
        }
        let from = self.st.pos;
        self.st.pos = to;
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
            // From an unknown XY, the tool is taken to come down at the end point.
            let from = [Some(x), Some(y), None];
            self.push(line, kind, from, [x, y, z], cycle);
            return;
        }
        self.push(line, kind, from, [x, y, z], cycle);
    }

    fn push(
        &mut self,
        line: usize,
        kind: MoveKind,
        from: [Option<f64>; 3],
        to: [f64; 3],
        cycle: bool,
    ) {
        if self.out.moves.len() >= self.max_moves {
            if !self.full {
                self.full = true;
                let max = self.max_moves;
                self.issue(
                    line,
                    Severity::Error,
                    "too-many-moves",
                    format!(
                        "more than {max} moves (an arc is many): the program is not simulated from here on"
                    ),
                );
            }
            return;
        }
        self.out.moves.push(Move {
            line,
            kind,
            from,
            to,
            tool: self.st.tool,
            cycle,
            spindle_on: self.st.spindle_on,
        });
    }

    /// Keeps an arc of the XY plane whole, from the parameter `span.0` to `span.1` of `path`; its
    /// chords are the moves from `first` on. A line is no arc.
    pub(crate) fn keep_arc(&mut self, first: usize, path: &Path, span: (f64, f64)) {
        if let Path::Arc {
            c: centre,
            r0,
            r1,
            a0,
            sweep,
        } = *path
        {
            self.out.arcs.push(Arc {
                moves: first..self.out.moves.len(),
                centre,
                radius: (r0 + r1) / 2.0,
                start: a0 + sweep * span.0,
                sweep: sweep * (span.1 - span.0),
            });
        }
    }

    pub(crate) fn linear(&mut self, b: &Block, m: i64) {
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
        let all = g != 530 && !has_axis(b);
        if g != 530 && !all {
            // G28/G30 first go to the intermediate point, at rapid.
            match self.home_target(b) {
                Ok(t) => self.emit(b.line, MoveKind::Rapid, t, false),
                Err(e) => self.issue(b.line, Severity::Error, "position", e),
            }
        }
        // A bare G28 moves all axes together (Haas NGC manual p.371). Centroid's G28 raises Z
        // before it moves X and Y (CNC12 mill manual p.246).
        let z_first = self.d.control == Control::Centroid && g == 280 && (all || b.has('Z'));
        if (all || b.has('X') || b.has('Y'))
            && !z_first
            && let Some(z) = self.st.pos[2]
        {
            self.out.low_home.push((b.line, z));
        }
        if all {
            self.st.pos = [None; 3];
        } else {
            self.unknown_axes(b);
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::dialect::Dialect;
    use crate::interp::{Options, interpret, interpret_up_to};
    use crate::issue::Severity;

    #[test]
    fn too_many_moves_is_one_error_and_ends_the_run() {
        let d = Dialect::by_name("linuxcnc").unwrap();
        let o = Options {
            chord_mm: 0.002,
            ..Options::default()
        };
        let text = "G21 G90 G17\nG0 X10 Y0 Z5\nG2 I-10 J0 F100\nG2 I-10 J0\nG1 X0\nM30\n";
        let whole = interpret(text, &d, &o);
        assert!(whole.issues.iter().all(|i| i.severity != Severity::Error));
        let n = whole.moves.len();
        assert_eq!(interpret_up_to(text, &d, &o, n).issues, whole.issues);
        // One less than the program needs: the last move is missing, and the run says so.
        for (max, line) in [(n - 1, 5), (10, 3)] {
            let cut = interpret_up_to(text, &d, &o, max);
            assert_eq!(cut.moves.len(), max);
            let found = cut.issues.iter().filter(|i| i.rule == "too-many-moves");
            let found: Vec<_> = found.map(|i| (i.severity, i.line)).collect();
            assert_eq!(found, [(Severity::Error, line)]);
        }
    }
}
