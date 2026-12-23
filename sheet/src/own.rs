//! What a cut takes from a part that it let go itself. A contour whose last side runs beside its own
//! lead-in (an arc that leaves it slowly) meets the kerf of that lead before its end. The part is
//! loose from there on, but the cut still ends the edge of the part, and that is right.
//! Provenance: our own rules, from how sheet cutting works in general.

use crate::geom::{P, dist, seg_cross, seg_dist};

pub struct Own<'a> {
    /// The steps of the cut, in order.
    steps: &'a [[P; 2]],
    kerf: f64,
    /// A step, the points of the loose part that it takes, and whether that part is on both of its
    /// sides.
    pub taken: Vec<(usize, u32, bool)>,
}

impl Own<'_> {
    pub fn new(steps: &[[P; 2]], kerf: f64) -> Own<'_> {
        Own {
            steps,
            kerf,
            taken: Vec::new(),
        }
    }

    /// The cut goes on in the part: it takes `sliver` points or more there, without those on the
    /// edge of the part up to the place where the contour ends.
    pub fn cuts_on(&self, sliver: u32) -> bool {
        let all: u32 = self.taken.iter().map(|t| t.1).sum();
        if all < sliver {
            return false;
        }
        let first = self.taken.iter().map(|t| t.0).min();
        let Some(end) = first.and_then(|s| self.closes(s)) else {
            return true;
        };
        let counts = self.taken.iter().filter(|(s, _, both)| *both || *s > end);
        counts.map(|t| t.1).sum::<u32>() >= sliver
    }

    /// The step where the contour ends, from 20 kerfs before the step `at` to 20 kerfs after it: the
    /// path has come to within a kerf of the path before it, and comes no nearer. With a kerf
    /// offset that can be half a kerf from it.
    fn closes(&self, at: usize) -> Option<usize> {
        let most = 20.0 * self.kerf;
        let long = |k: usize| dist(self.steps[k][0], self.steps[k][1]);
        let (mut from, mut way) = (at, 0.0);
        while from > 0 && way <= most {
            from -= 1;
            way += long(from);
        }
        way = 0.0;
        let mut last = None::<f64>;
        for k in from..self.steps.len() {
            let d = self.to_path(k);
            if last.is_some_and(|l| d > l + self.kerf / 100.0) {
                return Some(k - 1);
            }
            if d <= self.kerf / 8.0 {
                return Some(k);
            }
            if way > most {
                return None;
            }
            last = (d <= self.kerf).then_some(d);
            if k >= at {
                way += long(k);
            }
        }
        // It ends near its own path. One that never came near it has no such end.
        last.and(self.steps.len().checked_sub(1))
    }

    /// How near the step `k` ends to the path more than three kerfs before it.
    fn to_path(&self, k: usize) -> f64 {
        let [from, to] = self.steps[k];
        let (mut back, mut best) = (0.0, f64::MAX);
        for t in self.steps[..k].iter().rev() {
            if back > 3.0 * self.kerf {
                if seg_cross(from, to, t[0], t[1]).is_some() {
                    return 0.0;
                }
                best = best.min(seg_dist(to, t[0], t[1]));
            }
            back += dist(t[0], t[1]);
        }
        best
    }
}
