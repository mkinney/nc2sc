//! Straight moves, arcs (I/J/K or R, three planes, helical, full circles) and the moves to
//! machine positions (G53, G28, G30), emitted as straight tool moves.
//! Provenance: RS-274/NGC arc and home semantics (NIST RS274NGC v3, public) and the dialect facts.

use std::f64::consts::TAU;

use nc_lint::token::Block;

use crate::dialect::Control;
use crate::interp::{CycleState, Interp, Move};
use crate::issue::{Severity, Units};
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

/// Most chords of one arc, its full turns included. More is an error, not a coarser arc.
const MAX_CHORDS: usize = 100_000;

/// The coordinate is a number, and within [`MAX_COORD_MM`].
fn in_range(v: f64) -> bool {
    v.abs() <= MAX_COORD_MM
}

/// What gives the circle of an arc: its signed radius, or its centre (mm).
pub(crate) enum ArcBy {
    Radius(f64),
    Centre([f64; 3]),
}

/// In-plane axes (a, b) and the normal axis n, right-handed.
fn plane_axes(plane: u8) -> (usize, usize, usize) {
    match plane {
        17 => (0, 1, 2),
        18 => (2, 0, 1),
        _ => (1, 2, 0),
    }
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

    pub(crate) fn linear(&mut self, b: &Block, m: i64) {
        self.st.cycle = CycleState::default();
        match self.target(b) {
            Ok(t) => {
                let kind = if m == 0 {
                    MoveKind::Rapid
                } else {
                    MoveKind::Feed
                };
                self.emit(b.line, kind, t, false);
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

    pub(crate) fn arc(&mut self, b: &Block, ccw: bool) {
        self.st.cycle = CycleState::default();
        if let Err(e) = self.arc_inner(b, ccw) {
            self.issue(b.line, Severity::Error, "arc", e);
            self.unknown_axes(b);
        }
    }

    fn arc_inner(&mut self, b: &Block, ccw: bool) -> Result<(), String> {
        let scale = self.scale(b.line);
        let end = self.target(b)?;
        let (Some(sx), Some(sy), Some(sz)) = (self.st.pos[0], self.st.pos[1], self.st.pos[2])
        else {
            return Err("arc from a position that is not known".into());
        };
        let start = [sx, sy, sz];
        let mut e = [0.0; 3];
        for i in 0..3 {
            e[i] = end[i].ok_or("arc to a position that is not known")?;
        }
        let (a, bb, _) = plane_axes(self.st.plane);
        let word = |l: char| b.word(l).and_then(|w| w.value);
        let offs = [word('I'), word('J'), word('K')];
        let by = if let Some(r) = word('R') {
            ArcBy::Radius(r * scale)
        } else {
            if offs[a].is_none() && offs[bb].is_none() {
                return Err("arc with neither R nor a centre word of the plane".into());
            }
            let mut c = start;
            for axis in [a, bb] {
                match offs[axis].map(|v| v * scale) {
                    Some(v) if self.st.arc_absolute => c[axis] = v,
                    Some(v) => c[axis] += v,
                    None => {}
                }
            }
            ArcBy::Centre(c)
        };
        let turns = word('P').filter(|p| self.d.arc_centre_modes && *p >= 1.0);
        let more = turns.map_or(0.0, |p| p.round() - 1.0);
        self.arc_path(b.line, ccw, start, e, by, more)?;
        if b.has('P') && turns.is_none() {
            self.issue(
                b.line,
                Severity::Error,
                "arc-turns",
                "P on an arc not simulated for this control".into(),
            );
        }
        if b.has('L') {
            self.issue(
                b.line,
                Severity::Error,
                "arc-turns",
                "L (repeat) on an arc not simulated".into(),
            );
        }
        Ok(())
    }

    /// An arc in the plane from the position `start` to `e` (mm), with `turns` full circles more.
    pub(crate) fn arc_path(
        &mut self,
        line: usize,
        ccw: bool,
        start: [f64; 3],
        e: [f64; 3],
        by: ArcBy,
        turns: f64,
    ) -> Result<(), String> {
        let above_zero = self.o.chord_mm > 0.0; // false for a NaN too
        if !above_zero {
            return Err("the chord tolerance is not above zero: the arc is not simulated".into());
        }
        let (a, bb, n) = plane_axes(self.st.plane);
        let mut c = [0.0; 3];
        let full = match by {
            ArcBy::Radius(r) => {
                let (dx, dy) = (e[a] - start[a], e[bb] - start[bb]);
                let chord = dx.hypot(dy);
                if chord < 1e-9 {
                    return Err("an R arc cannot be a full circle (end equals start)".into());
                }
                if r.abs() < 1e-9 {
                    return Err("arc of zero radius".into());
                }
                let half = chord / 2.0;
                let h2 = r * r - half * half;
                if h2 < -(1e-4 * r.abs()).max(1e-6) {
                    return Err(format!(
                        "R{:.4} is smaller than half the chord ({half:.4} mm)",
                        r.abs()
                    ));
                }
                let h = h2.max(0.0).sqrt();
                // Centre left of the chord for a CCW minor arc; a negative R or CW flips it.
                let side = if ccw == (r > 0.0) { 1.0 } else { -1.0 };
                c[a] = start[a] + dx / 2.0 - side * h * dy / chord;
                c[bb] = start[bb] + dy / 2.0 + side * h * dx / chord;
                false
            }
            ArcBy::Centre(at) => {
                (c[a], c[bb]) = (at[a], at[bb]);
                (e[a] - start[a]).hypot(e[bb] - start[bb]) < 1e-9
            }
        };
        let r0 = (start[a] - c[a]).hypot(start[bb] - c[bb]);
        let r1 = (e[a] - c[a]).hypot(e[bb] - c[bb]);
        if r0 < 1e-9 {
            return Err("arc of zero radius".into());
        }
        // The radius check's rounding allowance holds only within the coordinate cap (#51), and
        // a centre past it is a mistake (#35): refused, not passed.
        if !c.into_iter().chain(e).all(in_range) {
            return Err(format!(
                "the arc's centre or end is more than {MAX_COORD_MM} mm from zero: not simulated"
            ));
        }
        if let Some(rule) = self.d.arc_radius_rule
            && rule.refuses(r0, r1, self.st.units == Some(Units::Inch))
        {
            let who = match self.d.control {
                Control::Sinumerik => "over LinuxCNC's limits (this control's own are not known)",
                _ => "the control refuses the arc",
            };
            let text = format!(
                "start and end radii differ by {:.4} mm: {who} ({})",
                (r0 - r1).abs(),
                self.d.name
            );
            self.issue(line, Severity::Error, "arc-radius", text);
        }
        let a0 = (start[bb] - c[bb]).atan2(start[a] - c[a]);
        let a1 = (e[bb] - c[bb]).atan2(e[a] - c[a]);
        let mut sweep = if ccw { a1 - a0 } else { a0 - a1 };
        sweep = sweep.rem_euclid(TAU);
        if full || sweep < 1e-12 {
            sweep = TAU;
        }
        sweep += TAU * turns;
        let signed = if ccw { sweep } else { -sweep };
        let rmax = r0.max(r1);
        let step = if rmax <= self.o.chord_mm {
            TAU / 8.0
        } else {
            2.0 * (1.0 - self.o.chord_mm / rmax).acos()
        };
        let count = (sweep / step).ceil().max(1.0);
        if count > MAX_CHORDS as f64 {
            return Err(format!(
                "the arc needs more than {MAX_CHORDS} chords for the tolerance of {} mm: not simulated",
                self.o.chord_mm
            ));
        }
        let count = count as usize;
        let point = |k: usize| {
            let f = k as f64 / count as f64;
            let ang = a0 + signed * f;
            let rad = r0 + (r1 - r0) * f;
            let mut p = [0.0; 3];
            p[a] = c[a] + rad * ang.cos();
            p[bb] = c[bb] + rad * ang.sin();
            p[n] = start[n] + (e[n] - start[n]) * f;
            if k == count { e } else { p }
        };
        // Before the first chord is cut: a refused arc makes no move.
        if !(1..=count).all(|k| point(k).into_iter().all(in_range)) {
            return Err(format!(
                "the arc goes more than {MAX_COORD_MM} mm from zero: not simulated"
            ));
        }
        let first = self.out.moves.len();
        for k in 1..=count {
            self.emit(line, MoveKind::Feed, point(k).map(Some), false);
        }
        if n == 2 {
            self.out.arcs.push(Arc {
                moves: first..self.out.moves.len(),
                centre: [c[0], c[1]],
                radius: (r0 + r1) / 2.0,
                start: a0,
                sweep: signed,
            });
        }
        Ok(())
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
