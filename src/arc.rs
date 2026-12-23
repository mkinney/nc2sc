//! Arcs (a centre or a radius, three planes, helical, full circles and more turns), checked and
//! then cut as chords.
//! Provenance: RS-274/NGC arc semantics (NIST RS274NGC v3, public) and the dialect facts.

use std::f64::consts::TAU;

use nc_lint::token::Block;

use crate::comp::Path;
use crate::cycles::CycleState;
use crate::dialect::Control;
use crate::interp::{Interp, MoveKind};
use crate::issue::{Severity, Units};
use crate::motion::{MAX_COORD_MM, in_range};

/// Most chords of one arc, its full turns included. More is an error, not a coarser arc.
pub(crate) const MAX_CHORDS: usize = 100_000;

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

/// The number of chords for the part `span` of a path, each at most `chord_mm` from it. An error
/// when an arc needs more than [`MAX_CHORDS`].
pub(crate) fn chords(path: &Path, span: f64, chord_mm: f64) -> Result<usize, String> {
    let Path::Arc { r0, r1, sweep, .. } = *path else {
        return Ok(1);
    };
    let above_zero = chord_mm > 0.0; // false for a NaN too
    if !above_zero {
        return Err("the chord tolerance is not above zero: the arc is not simulated".into());
    }
    let r = r0.max(r1);
    let step = if r <= chord_mm {
        TAU / 8.0
    } else {
        2.0 * (1.0 - chord_mm / r).acos()
    };
    let count = (sweep.abs() * span / step).ceil().max(1.0);
    if count > MAX_CHORDS as f64 {
        return Err(format!(
            "the arc needs more than {MAX_CHORDS} chords for the tolerance of {chord_mm} mm: not simulated"
        ));
    }
    Ok(count as usize)
}

impl Interp<'_> {
    /// False: Grbl refuses the arc, and with it the whole block (wiki p.25 and p.27).
    pub(crate) fn arc(&mut self, b: &Block, ccw: bool) -> bool {
        self.st.cycle = CycleState::default();
        // From a known position, an arc that fails is one that cannot be made: no chord is cut.
        let known = self.st.pos.iter().all(Option::is_some);
        match self.arc_inner(b, ccw) {
            Ok(cut) => cut,
            Err(e) => {
                self.issue(b.line, Severity::Error, "arc", e);
                self.unknown_axes(b);
                self.d.control != Control::Grbl || !known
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
        let (a, bb, _) = plane_axes(self.st.plane);
        let word = |l: char| b.word(l).and_then(|w| w.value);
        let offs = [word('I'), word('J'), word('K')];
        // Mazak: a block that ends at its start, with a centre, is a full circle, and its R is
        // ignored (ncfacts `mazak-eia-iso`, G02, p.52).
        let closed = (0..3).all(|i| (e[i] - start[i]).abs() < 1e-9);
        let centred = offs[a].is_some() || offs[bb].is_some();
        let no_r = self.d.control == Control::Mazak && closed && centred;
        let by = if let Some(r) = word('R').filter(|_| !no_r) {
            ArcBy::Radius(r * scale)
        } else {
            if !centred {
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
        let Some(mut round) = self.arc_path(b.line, ccw, start, e, by)? else {
            return Ok(false);
        };
        if let Some(p) = word('P') {
            // On grblHAL P is a count of full turns (p.4), and no fact says if the arc itself is
            // one of them: an error.
            if self.d.linuxcnc_family() && p >= 1.0 {
                more_turns(&mut round, p.round() - 1.0);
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
        // Before the compensation holds it: the programmed arc is the one cut when that fails.
        chords(&round, 1.0, self.o.chord_mm)?;
        if !self.comp_move(b, MoveKind::Feed, Some(round), end) {
            self.arc_cut(b.line, start, e, &round)?;
        }
        Ok(true)
    }

    /// The arc from the position `start` to `e` (mm), as a [`Path::Arc`] in the axes of the plane.
    /// `None`: the radius check refuses it on Grbl, which is reported.
    pub(crate) fn arc_path(
        &mut self,
        line: usize,
        ccw: bool,
        start: [f64; 3],
        e: [f64; 3],
        by: ArcBy,
    ) -> Result<Option<Path>, String> {
        let (a, bb, _) = plane_axes(self.st.plane);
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
            if self.d.control == Control::Grbl {
                return Ok(None);
            }
        }
        let a0 = (start[bb] - c[bb]).atan2(start[a] - c[a]);
        let a1 = (e[bb] - c[bb]).atan2(e[a] - c[a]);
        let mut sweep = if ccw { a1 - a0 } else { a0 - a1 };
        sweep = sweep.rem_euclid(TAU);
        if full || sweep < 1e-12 {
            sweep = TAU;
        }
        Ok(Some(Path::Arc {
            c: [c[a], c[bb]],
            r0,
            r1,
            a0,
            sweep: if ccw { sweep } else { -sweep },
        }))
    }

    /// Cuts an arc of [`Self::arc_path`] as chords. One that is refused makes no move.
    pub(crate) fn arc_cut(
        &mut self,
        line: usize,
        start: [f64; 3],
        e: [f64; 3],
        round: &Path,
    ) -> Result<(), String> {
        let (a, bb, n) = plane_axes(self.st.plane);
        let count = chords(round, 1.0, self.o.chord_mm)?;
        let point = |k: usize| {
            if k == count {
                return e;
            }
            let f = k as f64 / count as f64;
            let at = round.point(f);
            let mut p = [0.0; 3];
            (p[a], p[bb]) = (at[0], at[1]);
            p[n] = start[n] + (e[n] - start[n]) * f;
            p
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
            self.keep_arc(first, round, (0.0, 1.0));
        }
        Ok(())
    }
}

/// Adds `turns` full circles to an arc, in its own direction.
pub(crate) fn more_turns(round: &mut Path, turns: f64) {
    if let Path::Arc { sweep, .. } = round {
        *sweep += (TAU * turns).copysign(*sweep);
    }
}

#[cfg(test)]
mod tests {
    use crate::dialect::Dialect;
    use crate::interp::{Options, interpret};
    use crate::issue::Severity;
    use crate::tools::parse_table;

    /// The limit holds for the programmed arc, and for the longer path beside it (G41, G42).
    #[test]
    fn an_arc_with_too_many_chords_is_refused_with_compensation_too() {
        let o = Options {
            tools: parse_table("units mm\n1 flat 6\n").unwrap(),
            ..Options::default()
        };
        let d = Dialect::by_name("linuxcnc").unwrap();
        let run = |code: &str, turns: u32| {
            let text = format!(
                "G21 G90 G17\nT1 M6\nS5000 M3\nG0 X90 Y0 Z1\nG1 {code} X100 F100\nG3 X0 Y100 I-100 P{turns}\nG1 X-10\nG40 X-30\nM30\n"
            );
            let p = interpret(&text, &d, &o);
            let bad = p.issues.iter().filter(|i| i.severity == Severity::Error);
            bad.map(|i| (i.rule, i.line, i.text.contains("100000 chords")))
                .collect::<Vec<_>>()
        };
        // 497 chords a turn on the arc and 504 beside it: 200 turns are too many only beside it.
        assert_eq!(run("", 200), []);
        assert_eq!(run("G42 D1", 190), []);
        assert_eq!(run("", 210), [("arc", 6, true)]);
        assert!(run("G42 D1", 210).contains(&("arc", 6, true)));
        assert_eq!(run("G42 D1", 200), [("cutter-comp", 6, true)]);
    }
}
