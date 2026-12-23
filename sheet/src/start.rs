//! How a cut starts: with a pierce in one place, or in a move (#25).
//! Provenance: our own rules; how M3 and M4 burn from the public wiki page "Grbl v1.1 Laser Mode"
//! (gnea/grbl).

use crate::cuts::Cut;
use crate::geom::{P, dist, dot, unit};
use crate::ring::{nearest, touches_itself};

/// What the beam, the torch or the jet does before the first move of the cut.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Start {
    /// It stands: the pierce hole is wider than the kerf.
    #[default]
    InPlace,
    /// A laser with M3 and no dwell: full power from the first move on, at any speed.
    Steady,
    /// A laser with M4: it burns only while the head moves, so there is no pierce hole. A feed in Z
    /// only is a move too, and burns in one place: that start is `InPlace`.
    Moving,
}

/// Below this angle between the first move and the way back, the path runs back on itself.
const NARROW_DEG: f64 = 20.0;

/// The path of a cut with no pierce hole starts at a corner of its own shape: it comes back to its
/// start from another direction. In a sharp corner of a hole most of what lies round that point is
/// the part, as it is at a lead-in in the part; but such a lead-in is left and met on one line.
/// A lead-in and a lead-out can also share their point in the part. The contour then closes at
/// another place than that point, so the path meets itself there.
pub fn on_own_corner(c: &Cut) -> bool {
    let (Start::Steady | Start::Moving, [a, b, ..]) = (c.values.start, &c.pts[..]) else {
        return false;
    };
    let out = unit(*a, *b);
    let mut along = 0.0;
    for (k, w) in c.pts.windows(2).enumerate() {
        if along > 3.0 * c.kerf && dist(*a, nearest(*a, w[0], w[1])) <= c.kerf / 4.0 {
            let back = unit(w[1], w[0]);
            let round: Vec<P> = c.pts[..=k].iter().chain([a]).copied().collect();
            return dot(out, back) < NARROW_DEG.to_radians().cos()
                && !touches_itself(&round, c.kerf);
        }
        along += dist(w[0], w[1]);
    }
    false
}
