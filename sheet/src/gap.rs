//! A path that nearly closes between its leads: a piece was meant to come out, and a narrow bridge
//! of metal still holds it. The ends of such a cut are on the leads, far from the outline, so each
//! two places of the path are looked at (#121).
//! Provenance: our own rule, elementary geometry.

use crate::geom::{P, add, dist, mul};
use crate::trail::{Return, Trail};

/// The widest bridge that counts, in kerfs: the same as for the end of a cut (`checks.rs`).
const WIDEST: f64 = 5.0;

/// The path past the two places goes on beside itself: a turn of a spiral, not a missed end. Both
/// are looked at a quarter of the way further on, and a quarter of it back.
fn spiral(t: &Trail, r: &Return) -> bool {
    let quarter = r.way / 4.0;
    let beside = |s: f64| {
        let ends = (t.place(r.from + s), t.place(r.from + r.way + s));
        matches!(ends, (Some(a), Some(b)) if dist(a, b) <= 3.0 * r.gap)
    };
    quarter > 3.0 * r.gap && (beside(quarter) || beside(-quarter))
}

/// The width of the bridge that holds the piece inside of a path that nearly closes. The bridge is
/// wider than the kerf, and narrower than the piece is on average: the two sides of a slot in the
/// shape of a U or of a zigzag are as far from each other as what is between them is wide, so
/// they are no bridge. `metal` says whether a place is still metal after the last cut.
pub fn bridge(pts: &[P], kerf: f64, metal: impl Fn(P) -> bool) -> Option<f64> {
    let t = Trail::new(pts);
    let mut best: Option<Return> = None;
    t.any_return(WIDEST * kerf, 3.0 * kerf, |_, _, r| {
        if best.is_none_or(|b| r.gap < b.gap)
            && r.gap < 0.25 * r.way
            && r.gap * (r.way + r.gap) < 2.0 * r.area
            && !spiral(&t, &r)
        {
            best = Some(r);
        }
        false
    });
    // Within a kerf the path does close; what is wrong with such a cut has its own rules.
    let r = best.filter(|r| r.gap > kerf)?;
    metal(mul(add(r.at[0], r.at[1]), 0.5)).then_some(r.gap)
}

#[cfg(test)]
mod tests {
    use std::f64::consts::TAU;

    use super::*;

    fn at(pts: &[P]) -> Option<f64> {
        bridge(pts, 1.0, |_| true)
    }

    /// A clockwise outline with a lead-in, whose last side stops at `x`, and then a lead-out.
    fn outline(x: f64) -> Vec<P> {
        vec![
            [20.0, 40.0],
            [20.0, 30.0],
            [40.0, 30.0],
            [40.0, 0.0],
            [0.0, 0.0],
            [0.0, 30.0],
            [x, 30.0],
            [10.0, 40.0],
        ]
    }

    #[test]
    fn a_missed_end_between_the_leads_is_a_bridge() {
        assert_eq!(at(&outline(18.0)), Some(2.0));
        let mut back = outline(18.0);
        back.reverse();
        assert_eq!(at(&back), Some(2.0));
        // Closed, open on purpose, and with the bridge cut away by a different cut.
        assert_eq!(at(&outline(20.0)), None);
        assert_eq!(at(&outline(19.5)), None);
        assert_eq!(at(&outline(10.0)), None);
        assert_eq!(bridge(&outline(18.0), 1.0, |_| false), None);
    }

    #[test]
    fn slots_on_purpose_are_no_bridge() {
        // A U and a zigzag with sides 3 mm apart, with leads.
        let u = [
            [-9.0, -9.0],
            [0.0, 0.0],
            [60.0, 0.0],
            [60.0, 3.0],
            [0.0, 3.0],
            [-9.0, 12.0],
        ];
        assert_eq!(at(&u), None);
        let mut zigzag = vec![[-9.0, -9.0]];
        for k in 0..6 {
            let sides = if k % 2 == 1 { [60.0, 0.0] } else { [0.0, 60.0] };
            zigzag.extend(sides.map(|x| [x, 3.0 * f64::from(k)]));
        }
        zigzag.push([-9.0, 30.0]);
        assert_eq!(at(&zigzag), None);
        // A straight slot whose leads are both on one side.
        assert_eq!(
            at(&[[0.0, 8.0], [3.0, 0.0], [15.0, 0.0], [18.0, 8.0]]),
            None
        );
    }

    #[test]
    fn a_spiral_is_no_bridge() {
        for (inner, turns) in [(10.0, 2.0), (12.0, 3.3), (20.0, 5.0)] {
            let mut p: Vec<P> = vec![[0.0, 0.0]];
            for k in 0..=400 {
                let w = TAU * turns * f64::from(k) / 400.0;
                let r = inner + 3.0 * w / TAU;
                p.push([r * w.cos(), r * w.sin()]);
            }
            assert_eq!(at(&p), None, "{inner} {turns}");
        }
        // A square one: each side is 3 mm further out than the one a turn before it.
        let mut p = vec![[0.0, 0.0]];
        for k in 0..14_u8 {
            let r = 12.0 + 0.75 * f64::from(k);
            p.push([[r, -r], [r, r], [-r, r], [-r, -r]][usize::from(k) % 4]);
        }
        assert_eq!(at(&p), None);
    }
}
