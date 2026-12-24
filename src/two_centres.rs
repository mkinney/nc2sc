//! An arc with an R and a centre word (#109): the two must give one arc, as far as the rounding of
//! their words lets them.
//! Provenance: plane geometry, our own code; the pages are those of the ncfacts claims named below
//! (data/ncfacts, page-checked).

use crate::arc::{centre_by_radius, turn};
use crate::catalog::{f4, t, tr};
use crate::dialect::{Control, LCNC_RADIUS};
use crate::interp::Interp;
use crate::issue::{Severity, Units};

/// One step of a coordinate (mm), our choice: 0.001 mm, or 0.0001 in. A word is off by half of it.
const STEP_MM: f64 = 0.001;
const STEP_INCH: f64 = 0.0001 * 25.4;

/// Over this sweep (degrees) LinuxCNC warns of an R arc, up to the full circle (p.937). There the
/// rounding of the end can turn the whole arc about its start, so no allowance is made for it.
const NEAR_FULL: f64 = 345.0;

/// The arc from `start` to `end` about `centre`, in the axes of the plane: its middle point, and how
/// far its two radii differ.
fn middle(start: [f64; 2], end: [f64; 2], centre: [f64; 2], ccw: bool) -> ([f64; 2], f64) {
    let from = [start[0] - centre[0], start[1] - centre[1]];
    let to = [end[0] - centre[0], end[1] - centre[1]];
    let (r0, r1) = (from[0].hypot(from[1]), to[0].hypot(to[1]));
    let (a0, a1) = (from[1].atan2(from[0]), to[1].atan2(to[0]));
    let half = turn(a0, a1, ccw) / 2.0;
    let at = if ccw { a0 + half } else { a0 - half };
    let r = (r0 + r1) / 2.0;
    (
        [centre[0] + r * at.cos(), centre[1] + r * at.sin()],
        (r0 - r1).abs(),
    )
}

fn apart(p: [f64; 2], q: [f64; 2]) -> f64 {
    (p[0] - q[0]).hypot(p[1] - q[1])
}

/// How far the middle of the R arc can move when the start, the end and the R are each off by half a
/// step. Near a half circle that is far more than the step.
fn rounding(start: [f64; 2], end: [f64; 2], r: f64, ccw: bool, step: f64) -> f64 {
    let minor = 2.0 * (apart(start, end) / 2.0 / r.abs()).min(1.0).asin();
    if r < 0.0 && 360.0 - minor.to_degrees() > NEAR_FULL {
        return 0.0;
    }
    let by_r = |end, r| middle(start, end, centre_by_radius(start, end, r, ccw), ccw).0;
    let at = by_r(end, r);
    let mut most = 0.0_f64;
    for dx in [-step, step] {
        for dy in [-step, step] {
            for dr in [-step / 2.0, step / 2.0] {
                let end = [end[0] + dx, end[1] + dy];
                // `max` leaves out the NaN of an end that falls on the start.
                most = most.max(apart(at, by_r(end, r + dr)));
            }
        }
    }
    most
}

impl Interp<'_> {
    /// An arc with the signed radius `r` (mm) that has a centre word too: `start`, `end` and `centre`
    /// in the axes of the plane. Haas uses the centre and not the R (Workbook p.41), Mazak the R
    /// (p.52), and for the others no fact says which. So the two must give one arc, within LinuxCNC's
    /// limits for the radii of an arc and the rounding of the words of the R arc.
    pub(crate) fn two_centres(
        &mut self,
        line: usize,
        r: f64,
        [start, end, centre]: [[f64; 2]; 3],
        ccw: bool,
    ) -> Result<(), String> {
        if self.d.control == Control::Mazak {
            return Ok(());
        }
        // The scaling makes the gap between the two larger or smaller, so it is not compared.
        if self.st.transform.factors() != [1.0; 3] {
            return Err(t("own_words.scaled_r_and_centre").into());
        }
        let (at, misfit) = middle(start, end, centre, ccw);
        let (by_r, _) = middle(start, end, centre_by_radius(start, end, r, ccw), ccw);
        let gap = apart(at, by_r);
        let over = |gap: f64| LCNC_RADIUS.refuses(r.abs(), r.abs() + gap.max(0.0), false);
        let step = match self.st.units {
            Some(Units::Inch) => STEP_INCH,
            _ => STEP_MM,
        };
        let name = self.d.name;
        if over(misfit) || (over(gap) && over(gap - rounding(start, end, r, ccw, step))) {
            let gap = f4(gap.max(misfit));
            return Err(tr!("own_words.two_different_arcs", gap = gap, name = name));
        }
        let text = if !over(gap) {
            tr!("own_words.arcs_agree", name = name)
        } else if self.d.control == Control::Haas {
            tr!("own_words.arcs_rounded_haas", gap = f4(gap))
        } else {
            tr!("own_words.arcs_rounded", gap = f4(gap), name = name)
        };
        self.once(line, Severity::Warning, "arc", text);
        Ok(())
    }
}
