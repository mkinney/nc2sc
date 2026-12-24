//! Whether a cut goes round an area and leaves the sheet on the way. The cut can have a lead-in and
//! a lead-out, so each place where the path comes back to itself counts, not only its ends.
//! Provenance: a sweep along X over the boxes of the segments, elementary; our own code.

use crate::field::Sheet;
use crate::geom::{P, cross, dist, dot, seg_cross, sub};

/// The point of the segment `a`-`b` nearest to `p`.
pub(crate) fn nearest(p: P, a: P, b: P) -> P {
    let d = sub(b, a);
    let l2 = dot(d, d);
    let t = if l2 > 0.0 {
        (dot(sub(p, a), d) / l2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    [a[0] + d[0] * t, a[1] + d[1] * t]
}

/// Where the segments `a` and `b` are nearest to each other: a point on each.
fn approach(a: [P; 2], b: [P; 2]) -> [P; 2] {
    if let Some(p) = seg_cross(a[0], a[1], b[0], b[1]) {
        return [p, p];
    }
    let mut best = [a[0], nearest(a[0], b[0], b[1])];
    for pair in [
        [a[1], nearest(a[1], b[0], b[1])],
        [nearest(b[0], a[0], a[1]), b[0]],
        [nearest(b[1], a[0], a[1]), b[1]],
    ] {
        if dist(pair[0], pair[1]) < dist(best[0], best[1]) {
            best = pair;
        }
    }
    best
}

/// A part of the path that comes back to within `kerf` of its start, after more than three kerfs,
/// goes round an area and has a point off the sheet.
pub fn leaves_sheet(pts: &[P], kerf: f64, sheet: &Sheet) -> bool {
    let off = |p: P| (0..2).any(|i| p[i] < sheet.min[i] - 1e-6 || p[i] > sheet.max[i] + 1e-6);
    if pts.len() < 3 || !pts.iter().any(|p| off(*p)) {
        return false;
    }
    // Up to each point: the way along the path, twice the area, and the points off the sheet.
    let from = pts[0];
    let turn = |a: P, b: P| cross(sub(a, from), sub(b, from));
    let (mut along, mut twice, mut outside) = (vec![0.0], vec![0.0], vec![0_usize]);
    for (k, w) in pts.windows(2).enumerate() {
        along.push(along[k] + dist(w[0], w[1]));
        twice.push(twice[k] + turn(w[0], w[1]));
        outside.push(outside[k] + usize::from(off(w[0])));
    }
    let closes = |i: usize, j: usize| {
        if along[j + 1] - along[i] <= 3.0 * kerf {
            return false;
        }
        let [p, q] = approach([pts[i], pts[i + 1]], [pts[j], pts[j + 1]]);
        let way = along[j] + dist(pts[j], q) - along[i] - dist(pts[i], p);
        if dist(p, q) > kerf || way <= 3.0 * kerf {
            return false;
        }
        let round = turn(p, pts[i + 1]) + twice[j] - twice[i + 1] + turn(pts[j], q) + turn(q, p);
        let leaves = outside[j + 1] > outside[i + 1] || off(p) || off(q);
        // Out and back on the same line goes round nothing.
        leaves && round.abs() / 2.0 > 0.01 * kerf * kerf
    };
    any_pair(pts, kerf, closes)
}

/// The closed path `pts` (its last point is its first) meets itself at another place than its
/// start, to within `kerf`. The two sides of a sharp corner are near each other too, but not nearer
/// than a tenth of the way round that corner.
pub fn touches_itself(pts: &[P], kerf: f64) -> bool {
    let mut along = vec![0.0];
    for (k, w) in pts.windows(2).enumerate() {
        along.push(along[k] + dist(w[0], w[1]));
    }
    let total = along[along.len() - 1];
    any_pair(pts, kerf, |i, j| {
        let [p, q] = approach([pts[i], pts[i + 1]], [pts[j], pts[j + 1]]);
        let way = along[j] + dist(pts[j], q) - along[i] - dist(pts[i], p);
        let short = way.min(total - way);
        short > kerf && dist(p, q) <= kerf.min(0.1 * short)
    })
}

/// `test` holds for two segments of the path whose boxes are within `kerf` of each other.
pub(crate) fn any_pair(pts: &[P], kerf: f64, test: impl Fn(usize, usize) -> bool) -> bool {
    let span = |k: usize, axis: usize| {
        let (a, b) = (pts[k][axis], pts[k + 1][axis]);
        (a.min(b), a.max(b))
    };
    let mut order: Vec<usize> = (0..pts.len().saturating_sub(1)).collect();
    order.sort_by(|a, b| span(*a, 0).0.total_cmp(&span(*b, 0).0));
    let mut near: Vec<usize> = Vec::new();
    for s in order {
        let (x, y) = (span(s, 0).0, span(s, 1));
        near.retain(|k| span(*k, 0).1 + kerf >= x);
        for &k in &near {
            let v = span(k, 1);
            if v.0 <= y.1 + kerf && y.0 <= v.1 + kerf && test(k.min(s), k.max(s)) {
                return true;
            }
        }
        near.push(s);
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHEET: Sheet = Sheet {
        min: [0.0, 0.0],
        max: [50.0, 50.0],
    };

    #[test]
    fn a_ring_counts_only_where_it_leaves_the_sheet() {
        let ring = |right: f64, lead: P| {
            vec![
                lead,
                [20.0, 40.0],
                [right, 40.0],
                [right, 10.0],
                [10.0, 10.0],
                [10.0, 40.0],
                [20.0, 40.0],
                [25.0, 45.0],
            ]
        };
        assert!(leaves_sheet(&ring(55.0, [20.0, 45.0]), 1.0, &SHEET));
        assert!(!leaves_sheet(&ring(45.0, [20.0, 45.0]), 1.0, &SHEET));
        assert!(!leaves_sheet(&ring(45.0, [20.0, 55.0]), 1.0, &SHEET));
        let mut back = ring(55.0, [20.0, 45.0]);
        back.reverse();
        assert!(leaves_sheet(&back, 1.0, &SHEET));
    }

    #[test]
    fn leads_that_share_a_point_make_the_path_meet_itself() {
        let round = |leave: P, start: P| {
            [
                start,
                [10.0, 15.0],
                [20.0, 15.0],
                [20.0, 0.0],
                [0.0, 0.0],
                [0.0, 15.0],
                leave,
                start,
            ]
        };
        assert!(touches_itself(&round([13.0, 15.0], [10.0, 12.0]), 0.2));
        assert!(touches_itself(&round([9.9, 15.0], [12.0, 12.0]), 0.2));
        // A notch in the outline, and a sharp corner, are no such place.
        assert!(!touches_itself(&round([7.0, 15.0], [8.5, 12.0]), 0.2));
        let corner = [[4.0, 4.0], [12.0, 4.0], [10.93, 8.0], [4.0, 4.0]];
        assert!(!touches_itself(&corner, 0.2));
    }

    #[test]
    fn a_path_out_and_back_is_no_ring() {
        let slot = [[20.0, 20.0], [60.0, 20.0], [20.0, 20.0]];
        assert!(!leaves_sheet(&slot, 1.0, &SHEET));
        // The leads cross, and the corner off the sheet is between them.
        let cross = [[20.0, 20.0], [60.0, 20.0], [60.0, 40.0], [30.0, 10.0]];
        assert!(leaves_sheet(&cross, 1.0, &SHEET));
    }
}
