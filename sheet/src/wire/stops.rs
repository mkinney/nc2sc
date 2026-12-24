//! Cuts the passes of a wire into the grid in the order of the program, and looks at each stop
//! (M00, M01) what is loose there. Only the passes that touch the newest ones are looked at, since
//! a piece that came loose lies between passes that touch each other.
//! Provenance: our own code.

use super::Wired;
use super::marks::Mark;
use super::sort::sort;
use crate::cuts::Cut;
use crate::field::{Field, T};
use crate::geom::P;
use crate::join::Join;
use crate::pieces::{Kind, pieces};

/// A stop of the program.
#[derive(Debug, Clone, PartialEq)]
pub struct Stop {
    pub line: usize,
    /// M00, or M01 after `FLAG2D1`: the control stops here whatever its settings are.
    pub sure: bool,
    /// The number of the pass that it is in, when the wire was cutting.
    pub inside: Option<usize>,
}

/// The passes that are in the grid: the last one can be cut in part only.
struct Done<'a> {
    cuts: &'a [Cut],
    wired: &'a Wired,
    /// Whole passes, and the points of the next one that are cut.
    whole: usize,
    points: usize,
    /// The first pass that no stop has looked at.
    since: usize,
    /// The boxes of the whole passes, with room for the kerf.
    boxes: Vec<[P; 2]>,
}

/// The box round the points, `room` wider on each side.
pub(super) fn around(pts: &[P], room: f64) -> [P; 2] {
    let mut b = [[f64::MAX; 2], [f64::MIN; 2]];
    for p in pts {
        for k in 0..2 {
            b[0][k] = b[0][k].min(p[k] - room);
            b[1][k] = b[1][k].max(p[k] + room);
        }
    }
    b
}

fn touch(a: &[P; 2], b: &[P; 2]) -> bool {
    (0..2).all(|k| a[0][k] <= b[1][k] && b[0][k] <= a[1][k])
}

impl Done<'_> {
    /// The passes that hang together with the ones since the last stop, and the box round them.
    fn group(&self) -> Option<(Vec<usize>, [P; 2])> {
        let mut boxes = self.boxes.clone();
        if self.points > 1 {
            let c = &self.cuts[self.whole];
            boxes.push(around(&c.pts[..self.points], c.kerf));
        }
        let mut open: Vec<usize> = (self.since..boxes.len()).collect();
        let mut rest: Vec<usize> = (0..self.since.min(boxes.len())).collect();
        let mut group = Vec::new();
        while let Some(k) = open.pop() {
            let (near, far) = rest.iter().partition(|r| touch(&boxes[**r], &boxes[k]));
            open.extend::<Vec<usize>>(near);
            rest = far;
            group.push(k);
        }
        group.sort_unstable();
        let mut all = *boxes.get(*group.first()?)?;
        for b in group.iter().map(|k| &boxes[*k]) {
            for k in 0..2 {
                all[0][k] = all[0][k].min(b[0][k]);
                all[1][k] = all[1][k].max(b[1][k]);
            }
        }
        Some((group, all))
    }

    /// Marks what is loose at the stop `n`.
    fn stop(&mut self, f: &mut Field, n: usize, dust: f64) {
        let Some((group, all)) = self.group() else {
            return;
        };
        self.since = self.whole;
        let tile = |p: P, k: usize, more: i64| {
            let at = f.nearest(p);
            let at = if k == 0 { at.0 } else { at.1 } + more;
            at.clamp(0, f.last[k] as i64) as usize / T
        };
        let from = [0, 1].map(|k| tile(all[0], k, -4));
        let to = [0, 1].map(|k| tile(all[1], k, 4));
        let w = f.window(from, to);
        let mut join = Join::new(&w);
        let (mut found, _) = pieces(&w, &mut join, dust);
        if found.iter().all(|p| p.kind == Kind::Sheet) {
            return;
        }
        let mut cuts: Vec<Cut> = group.iter().map(|k| self.cuts[*k].clone()).collect();
        if let (Some(k), Some(c)) = (group.last(), cuts.last_mut())
            && *k == self.whole
        {
            c.pts.truncate(self.points);
            c.by.truncate(self.points - 1);
        }
        let wired = Wired {
            passes: group
                .iter()
                .map(|k| self.wired.passes[*k].clone())
                .collect(),
            ..Wired::default()
        };
        sort(&w, &mut join, &mut found, &cuts, &wired);
        for t in 0..w.tiles[0] * w.tiles[1] {
            let (x, y) = (t % w.tiles[0], t / w.tiles[0]);
            let count = if w.kept.contains_key(&(t as u32)) {
                T * T
            } else {
                1
            };
            for i in 0..count {
                let at = ((x * T + i % T) as i64, (y * T + i / T) as i64);
                let Some(root) = join.piece(&w, at) else {
                    continue;
                };
                let piece = found.iter().find(|p| p.root == root);
                let Some(p) = piece.filter(|p| p.kind != Kind::Sheet) else {
                    continue;
                };
                let main = (at.0 + (from[0] * T) as i64, at.1 + (from[1] * T) as i64);
                let out = p.kind == Kind::Scrap;
                f.set_mark(main, Mark { stop: n, out });
            }
        }
    }
}

/// Takes the kerf of each pass away. A slug that is loose at a stop is out from there on.
pub fn cut(f: &mut Field, cuts: &[Cut], w: &Wired, dust: f64) -> Result<(), String> {
    f.room = 1e-6;
    let mut stops = w.stops.iter().enumerate().peekable();
    let mut done = Done {
        cuts,
        wired: w,
        whole: 0,
        points: 0,
        since: 0,
        boxes: Vec::new(),
    };
    for (k, (c, p)) in cuts.iter().zip(&w.passes).enumerate() {
        while let Some((n, _)) = stops.next_if(|(n, _)| *n < p.stops) {
            done.stop(f, n, dust);
        }
        let mut from = 0;
        for &to in &c.stops {
            if to > from + 1 {
                f.path(k as u32, c.kerf, &c.pts[from..to])?;
                from = to - 1;
            }
            done.points = to;
            if let Some((n, _)) = stops.next_if(|(_, s)| s.inside == Some(k)) {
                done.stop(f, n, dust);
            }
        }
        f.path(k as u32, c.kerf, &c.pts[from..])?;
        done.whole = k + 1;
        done.points = 0;
        done.boxes.push(around(&c.pts, c.kerf));
    }
    for (n, _) in stops {
        done.stop(f, n, dust);
    }
    Ok(())
}
