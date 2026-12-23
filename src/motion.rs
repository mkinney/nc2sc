//! Straight moves, arcs (I/J/K or R, three planes, helical, full circles) and the moves to
//! machine positions (G53, G28, G30), emitted as straight tool moves.
//! Provenance: RS-274/NGC arc and home semantics (NIST RS274NGC v3, public) and the dialect facts.

use std::f64::consts::TAU;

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
fn in_range(v: f64) -> bool {
    v.abs() <= MAX_COORD_MM
}

/// The number of chords for `sweep` (rad) of an arc of radius `r` (mm), each at most `chord_mm`
/// from the arc.
pub(crate) fn chords(sweep: f64, r: f64, chord_mm: f64) -> usize {
    let step = if r <= chord_mm {
        TAU / 8.0
    } else {
        2.0 * (1.0 - chord_mm / r).acos()
    };
    ((sweep / step).ceil() as usize).clamp(1, 100_000)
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

    /// False: Grbl refuses the arc, and with it the whole block (wiki p.25 and p.27).
    pub(crate) fn arc(&mut self, b: &Block, ccw: bool) -> bool {
        self.st.cycle = CycleState::default();
        // From a known position, an arc that fails before its first chord is one that cannot be made.
        let known = self.st.pos.iter().all(Option::is_some);
        let moves = self.out.moves.len();
        match self.arc_inner(b, ccw) {
            Ok(cut) => cut,
            Err(e) => {
                self.issue(b.line, Severity::Error, "arc", e);
                self.unknown_axes(b);
                self.d.control != Control::Grbl || !known || self.out.moves.len() > moves
            }
        }
    }

    /// False: the radius check refuses the arc on Grbl, and nothing is cut.
    fn arc_inner(&mut self, b: &Block, ccw: bool) -> Result<bool, String> {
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
        // In-plane axes (a, b) and the normal axis n, right-handed.
        let (a, bb, n) = match self.st.plane {
            17 => (0, 1, 2),
            18 => (2, 0, 1),
            _ => (1, 2, 0),
        };
        let word = |l: char| b.word(l).and_then(|w| w.value);
        let offs = [word('I'), word('J'), word('K')];
        let mut c = [0.0; 3];
        let full;
        // Mazak: a block that ends at its start, with a centre, is a full circle, and its R is
        // ignored (ncfacts `mazak-eia-iso`, G02, p.52).
        let closed = (0..3).all(|i| (e[i] - start[i]).abs() < 1e-9);
        let centred = offs[a].is_some() || offs[bb].is_some();
        let no_r = self.d.control == Control::Mazak && closed && centred;
        if let Some(r) = word('R').filter(|_| !no_r) {
            let r = r * scale;
            let (dx, dy) = (e[a] - start[a], e[bb] - start[bb]);
            let chord = dx.hypot(dy);
            if chord < 1e-9 {
                return Err("an R arc cannot be a full circle (end equals start)".into());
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
            full = false;
        } else {
            if offs[a].is_none() && offs[bb].is_none() {
                return Err("arc with neither R nor a centre word of the plane".into());
            }
            for axis in [a, bb] {
                let v = offs[axis].map(|v| v * scale);
                c[axis] = if self.st.arc_absolute {
                    v.unwrap_or(start[axis])
                } else {
                    start[axis] + v.unwrap_or(0.0)
                };
            }
            full = (e[a] - start[a]).hypot(e[bb] - start[bb]) < 1e-9;
        }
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
            && rule.refuses(r0, r1, scale > 1.0)
        {
            let text = format!(
                "start and end radii differ by {:.4} mm: the control refuses the arc ({})",
                (r0 - r1).abs(),
                self.d.name
            );
            self.issue(b.line, Severity::Error, "arc-radius", text);
            if self.d.control == Control::Grbl {
                return Ok(false);
            }
        }
        let a0 = (start[bb] - c[bb]).atan2(start[a] - c[a]);
        let a1 = (e[bb] - c[bb]).atan2(e[a] - c[a]);
        let mut sweep = if ccw { a1 - a0 } else { a0 - a1 };
        sweep = sweep.rem_euclid(TAU);
        if full || sweep < 1e-12 {
            sweep = TAU;
        }
        if let Some(p) = word('P') {
            // On grblHAL P is a count of full turns (p.4), and no fact says if the arc itself is
            // one of them: an error.
            if self.d.linuxcnc_family() && p >= 1.0 {
                sweep += TAU * (p.round() - 1.0);
            } else {
                self.issue(
                    b.line,
                    Severity::Error,
                    "arc-turns",
                    "P on an arc not simulated for this control".into(),
                );
            }
        }
        if b.has('L') {
            self.issue(
                b.line,
                Severity::Error,
                "arc-turns",
                "L (repeat) on an arc not simulated".into(),
            );
        }
        let signed = if ccw { sweep } else { -sweep };
        let round = Path::Arc {
            c: [c[0], c[1]],
            r0,
            r1,
            a0,
            sweep: signed,
        };
        if self.comp_move(b, MoveKind::Feed, Some(round), end) {
            return Ok(true);
        }
        let count = chords(sweep, r0.max(r1), self.o.chord_mm);
        let first = self.out.moves.len();
        for k in 1..=count {
            let f = k as f64 / count as f64;
            let ang = a0 + signed * f;
            let rad = r0 + (r1 - r0) * f;
            let mut p = [0.0; 3];
            p[a] = c[a] + rad * ang.cos();
            p[bb] = c[bb] + rad * ang.sin();
            p[n] = start[n] + (e[n] - start[n]) * f;
            if k == count {
                p = e;
            }
            if !p.into_iter().all(in_range) {
                return Err(format!(
                    "the arc goes more than {MAX_COORD_MM} mm from zero: not simulated from there"
                ));
            }
            self.emit(b.line, MoveKind::Feed, p.map(Some), false);
        }
        if n == 2 {
            self.keep_arc(first, &round, (0.0, 1.0));
        }
        Ok(true)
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
