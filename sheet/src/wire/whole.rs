//! Which contours of the program do not close, from the programmed points: the path of the wire begins
//! later than the contour where the lead meets it at an angle, so it cannot say that.
//! Provenance: our own rules and code; elementary plane geometry.

use super::Wired;
use crate::geom::{CHORD_MM, P, dist, seg_dist};
use crate::read::Item;

/// Two places nearer than this (mm) are one.
pub(super) const SAME: f64 = 0.02;
/// The contour closes at one of this many points after its start: arc leads come before it.
const LEAD: usize = 1000;

/// The path comes back to one of its points: a contour with its leads, also with an overlap.
fn closes(pts: &[P]) -> bool {
    pts.iter().take(LEAD).enumerate().any(|(n, p)| {
        let mut away = false;
        pts[n..].windows(2).any(|w| {
            let near = seg_dist(*p, w[0], w[1]) < SAME;
            let back = away && near;
            away |= dist(*p, w[1]) > 2.0 * SAME;
            back
        })
    })
}

/// Gives each pass whose contour does not close the end and the start of that contour.
pub(super) fn mark(items: &[Item], wired: &mut Wired) {
    let mut pass = 0_usize;
    // The offset's number, the passes that it is on in, and the programmed points.
    let mut runs: Vec<(usize, [usize; 2], Vec<P>)> = Vec::new();
    for i in items {
        match i {
            Item::On { .. } => pass += 1,
            Item::Move {
                elem,
                comp: Some(c),
                ..
            } if c.by != 0.0 && pass > 0 => match runs.last_mut() {
                Some((id, of, pts)) if *id == c.id => {
                    of[1] = pass - 1;
                    pts.extend(elem.points(CHORD_MM));
                }
                // The first move brings the offset on: the contour begins at its end.
                _ => runs.push((c.id, [pass - 1; 2], vec![elem.end()])),
            },
            _ => {}
        }
    }
    for (_, of, pts) in runs.iter().filter(|r| !closes(&r.2)) {
        let (Some(start), Some(end)) = (pts.first(), pts.last()) else {
            continue;
        };
        for p in wired.passes.iter_mut().take(of[1] + 1).skip(of[0]) {
            p.open = Some([*end, *start]);
        }
    }
}
