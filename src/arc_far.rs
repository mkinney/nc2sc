//! Where an arc goes farthest, for the limit of the coordinates (#111).
//! Provenance: plane geometry, our own code.

use std::f64::consts::FRAC_PI_2;

use crate::comp::Path;
use crate::interp::Interp;
use crate::motion::Arc;

impl Interp<'_> {
    /// Where on the arc (0 to 1) it is farthest along the axes of its plane, and in XY also along
    /// the axes after the transform.
    pub(crate) fn farthest(&self, round: &Path, xy: bool) -> Vec<f64> {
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
