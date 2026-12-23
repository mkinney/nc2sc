//! Arcs (a centre or a radius, three planes, helical, full circles and more turns), checked and
//! then cut as chords.
//! Provenance: RS-274/NGC arc semantics (NIST RS274NGC v3, public) and the dialect facts.

use std::f64::consts::{FRAC_PI_2, TAU};

use nc_lint::token::Block;

use crate::comp::Path;
use crate::cycles::CycleState;
use crate::dialect::Control;
use crate::interp::{Interp, MoveKind};
use crate::issue::{Severity, Units};
use crate::motion::{Arc, MAX_COORD_MM, in_range};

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
    /// False: Grbl refuses the arc, and with it the whole block (wiki p.25 and p.27).
    pub(crate) fn arc(&mut self, b: &Block, ccw: bool) -> bool {
        self.st.cycle = CycleState::default();
        self.unused_centre(b, b.has('R'));
        if let Err(e) = self.check_arc_start(b) {
            self.issue(b.line, Severity::Error, "arc", e);
            self.unknown_axes(b);
            return true; // the control itself takes it
        }
        // From a known position, an arc that fails is one that cannot be made: no chord is cut.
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
        self.mach_arc(b)?;
        let scale = self.scale(b.line);
        let (a, bb, _) = plane_axes(self.st.plane);
        self.arc_allowed(b, a, bb)?;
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
        let word = |l: char| b.word(l).and_then(|w| w.value);
        let offs = [word('I'), word('J'), word('K')];
        // Mazak: a block that ends at its start, with a centre, is a full circle, and its R is
        // ignored (ncfacts `mazak-eia-iso`, G02, p.52).
        let closed = (0..3).all(|i| (e[i] - start[i]).abs() < 1e-9);
        let centred = offs[a].is_some() || offs[bb].is_some();
        let no_r = self.d.control == Control::Mazak && closed && centred;
        if no_r && b.has('R') {
            self.unused_centre(b, false);
        }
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
            // one of them: an error. No Mach fact names P on an arc.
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
        self.chords(&round)?;
        if !self.comp_move(b, MoveKind::Feed, Some(round), end) {
            self.arc_cut(b.line, start, e, &round)?;
        }
        Ok(true)
    }

    /// The chords of a whole arc, counted at the size that is cut: scaling makes their error larger
    /// too.
    fn chords(&self, round: &Path) -> Result<usize, String> {
        let cut = round.grown(self.st.transform.growth());
        cut.chords(1.0, self.o.chord_mm)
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
                // The allowance holds at the size that is cut: scaling up makes the misfit larger too.
                let k = self.st.transform.factors()[a].max(1.0);
                if h2 * k * k < -(1e-4 * r.abs() * k).max(1e-6) {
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
        // Both where it is programmed and where the transform puts it. The normal axis has no centre.
        let mut centre = start;
        (centre[a], centre[bb]) = (c[a], c[bb]);
        let placed = self.st.transform.apply(centre.map(Some));
        let placed = [placed[a], placed[bb]].into_iter().flatten();
        if !c.into_iter().chain(e).chain(placed).all(in_range) {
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

    /// Where on the arc (0 to 1) it is farthest along the axes of its plane, and in XY also along
    /// the axes after the transform.
    fn farthest(&self, round: &Path, xy: bool) -> Vec<f64> {
        let Path::Arc {
            c,
            r0,
            r1,
            a0,
            sweep,
        } = *round
        else {
            return Vec::new();
        };
        let mut found = farthest_parts(a0, sweep, (r0, r1));
        if xy {
            let placed = self.st.transform.arc(Arc {
                moves: 0..0,
                centre: c,
                radius: r0,
                start: a0,
                sweep,
            });
            // One size for both radii: the parts depend only on their ratio.
            found.extend(farthest_parts(placed.start, placed.sweep, (r0, r1)));
        }
        found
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
        let count = self.chords(round)?;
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
        // Its farthest points lie between two chord ends (#111).
        let far = |f: f64| {
            let at = round.point(f);
            let mut p: [f64; 3] = std::array::from_fn(|i| start[i] + (e[i] - start[i]) * f);
            (p[a], p[bb]) = (at[0], at[1]);
            let placed = self.st.transform.apply(p.map(Some));
            !p.into_iter()
                .chain(placed.into_iter().flatten())
                .all(in_range)
        };
        if self.farthest(round, n == 2).into_iter().any(far)
            || !(1..=count).all(|k| point(k).into_iter().all(in_range))
        {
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

/// Where a sweep from the angle `a0` is farthest toward 0, 90, 180 and 270 degrees, as parts of it.
/// The radius goes from `r.0` to `r.1` ([`Path::point`]), so that is beside the axis when they
/// differ. Of many turns only the first and the last count: a helix goes no farther between them.
fn farthest_parts(a0: f64, sweep: f64, r: (f64, f64)) -> Vec<f64> {
    // One more on each side: the point can be on the arc when the axis is not.
    let first = (a0.min(a0 + sweep) / FRAC_PI_2).floor();
    let count = (sweep.abs() / FRAC_PI_2) as usize + 2;
    (0..=count)
        .filter(|k| *k < 6 || k + 6 >= count)
        .map(|k| farthest_toward((first + k as f64) * FRAC_PI_2, a0, sweep, r))
        // The start and the end are checked as they are written, with no rounding.
        .filter(|t| (1e-11..1.0 - 1e-11).contains(t))
        .collect()
}

/// The part (0 to 1) within 90 degrees of the direction `q` where the arc is farthest toward it.
/// There the distance, radius times cosine, has one maximum, because its logarithm is concave.
fn farthest_toward(q: f64, a0: f64, sweep: f64, (r0, r1): (f64, f64)) -> f64 {
    let part = |side: f64| ((q + side * FRAC_PI_2 - a0) / sweep).clamp(0.0, 1.0);
    let (mut lo, mut hi) = (part(-sweep.signum()), part(sweep.signum()));
    let grows = |t: f64| {
        let (sin, cos) = (a0 + sweep * t - q).sin_cos();
        (r1 - r0) * cos > (r0 + (r1 - r0) * t) * sweep * sin
    };
    // To less than 1e-12 of the arc.
    for _ in 0..40 {
        let mid = (lo + hi) / 2.0;
        if grows(mid) {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    (lo + hi) / 2.0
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
