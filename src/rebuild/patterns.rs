//! Patterns of drilled holes (#30): equal holes of one tool in a row, in a grid or on a full bolt
//! circle become one hole and a pattern of it, so one edit changes them all. A pattern puts a copy
//! only where the program drills. Provenance: our own method (plane geometry, textbook).

use std::collections::BTreeMap;
use std::f64::consts::TAU;

use serde::Serialize;

use super::holes::Hole;
use super::path::{P, dist};
use super::script::r6;
use crate::Config;
use crate::catalog::tr;

/// A copy is at most this far from the drilled hole (mm), and closer with a small tolerance or
/// cell. The rounding of an inch program to 4 places moves two holes at most 0.0036 mm apart.
const FIT: f64 = 0.005;
/// How far from its rough place a hole is looked for (mm); [`FIT`] decides afterwards.
const LOOK: f64 = 0.02;
/// The first step of a pattern goes to one of this many nearest holes.
const NEAREST: usize = 8;
/// Holes of one size after which no pattern is looked for, and most rounds of the search: bounds
/// of the run time. Without a pattern, each hole is a feature of its own.
const MAX_HOLES: usize = 2000;
const MAX_ROUNDS: usize = 20;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Layout {
    /// At least three holes at one pitch. Directions are unit vectors; counts have the first hole.
    Row { dir: P, count: usize, spacing: f64 },
    /// At least two holes each way, at right angles.
    Grid {
        dir: P,
        count: usize,
        spacing: f64,
        dir2: P,
        count2: usize,
        spacing2: f64,
    },
    /// At least three holes, at equal angles all the way round.
    Circle {
        centre: P,
        diameter: f64,
        count: usize,
    },
}

/// Equal holes that are one feature and its copies.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Pattern {
    #[serde(flatten)]
    pub layout: Layout,
    /// The places of its holes in the list of holes, from 0. The first is the one that is copied.
    pub holes: Vec<usize>,
    /// The first and the last program line of its holes.
    pub lines: [usize; 2],
}

impl Pattern {
    /// The name of its feature: `Grid 3x2 of hole 1 (lines 20-25)`. The hole counts from 1, as in
    /// the names of the holes.
    pub fn name(&self) -> String {
        let what = match self.layout {
            Layout::Row { count, .. } => tr!("rebuild.patterns.row", count = count),
            Layout::Grid { count, count2, .. } => {
                tr!("rebuild.patterns.grid", count = count, count2 = count2)
            }
            Layout::Circle {
                diameter, count, ..
            } => tr!(
                "rebuild.patterns.circle",
                count = count,
                diameter = diameter
            ),
        };
        let hole = self.holes.first().map_or(0, |k| k + 1);
        let [a, b] = self.lines;
        tr!(
            "rebuild.patterns.name",
            what = what,
            hole = hole,
            from = a,
            to = b
        )
    }
}

fn add(p: P, d: P, k: usize) -> P {
    [p[0] + d[0] * k as f64, p[1] + d[1] * k as f64]
}

fn sub(p: P, q: P) -> P {
    [p[0] - q[0], p[1] - q[1]]
}

fn turn(p: P, w: f64) -> P {
    let (s, c) = w.sin_cos();
    [p[0] * c - p[1] * s, p[0] * s + p[1] * c]
}

impl Layout {
    /// The centres that the pattern gives, in the order of [`Pattern::holes`].
    pub fn places(&self, first: P) -> Vec<P> {
        let along = |dir: P, spacing: f64| dir.map(|v| v * spacing);
        match *self {
            Layout::Row {
                dir,
                count,
                spacing,
            } => (0..count)
                .map(|k| add(first, along(dir, spacing), k))
                .collect(),
            Layout::Grid {
                dir,
                count,
                spacing,
                dir2,
                count2,
                spacing2,
            } => (0..count2)
                .map(|k| add(first, along(dir2, spacing2), k))
                .flat_map(|p| (0..count).map(move |k| add(p, along(dir, spacing), k)))
                .collect(),
            Layout::Circle { centre, count, .. } => (0..count)
                .map(|k| turn(sub(first, centre), TAU * k as f64 / count as f64))
                .map(|p| add(centre, p, 1))
                .collect(),
        }
    }

    /// The better pattern has the smaller rank: more holes, then the kind (four holes in a square
    /// along the axes are a grid, turned they are a bolt circle), then the directions +X and +Y.
    fn rank(&self) -> (std::cmp::Reverse<usize>, u8, [f64; 3]) {
        let axis = |d: P| d[0] == 0.0 || d[1] == 0.0;
        let (n, kind, order) = match *self {
            Layout::Grid {
                dir,
                count,
                dir2,
                count2,
                ..
            } => (
                count * count2,
                if axis(dir) && axis(dir2) { 0 } else { 3 },
                [-dir[0], -dir[1], -dir2[1]],
            ),
            Layout::Circle { count, .. } => (count, 1, [0.0; 3]),
            Layout::Row { dir, count, .. } => (count, 2, [-dir[0], -dir[1], 0.0]),
        };
        (std::cmp::Reverse(n), kind, order)
    }
}

/// Equal holes that are in no pattern yet: the place in the list of holes and the centre, by X.
struct Free {
    at: Vec<(usize, P)>,
    fit: f64,
}

/// The mean step from `from` to `to` in `n` steps, as a direction and a spacing. A direction that
/// is along an axis to `fit` is exactly along it.
fn step(from: P, to: P, n: usize, fit: f64) -> (P, f64) {
    let d = sub(to, from).map(|v| if v.abs() <= fit { 0.0 } else { v });
    let l = d[0].hypot(d[1]);
    (d.map(|v| r6(v / l)), r6(l / n as f64))
}

impl Free {
    /// The nearest hole within [`LOOK`] of `p`.
    fn find(&self, p: P) -> Option<usize> {
        let first = self.at.partition_point(|(_, q)| q[0] < p[0] - LOOK);
        self.at[first..]
            .iter()
            .take_while(|(_, q)| q[0] <= p[0] + LOOK)
            .enumerate()
            .map(|(k, (_, q))| (k + first, dist(*q, p)))
            .filter(|(_, d)| *d <= LOOK)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(k, _)| k)
    }

    /// The pattern when each of its places is on its hole, and no hole is there twice.
    fn fits(&self, layout: Layout, holes: Vec<usize>) -> Option<(Layout, Vec<usize>)> {
        let places = layout.places(self.at[*holes.first()?].1);
        let on = |(p, k): (&P, &usize)| dist(*p, self.at[*k].1) <= self.fit;
        let mut once = holes.clone();
        once.sort_unstable();
        once.dedup();
        let good = places.len() == holes.len() && once.len() == holes.len();
        (good && places.iter().zip(&holes).all(on)).then_some((layout, holes))
    }

    /// The holes from `k` on, each `d` from the last one, at most `max`.
    fn walk(&self, k: usize, d: P, max: usize) -> Vec<usize> {
        let next = |k: &usize| self.find(add(self.at[*k].1, d, 1)).filter(|n| n != k);
        std::iter::successors(Some(k), next).take(max).collect()
    }

    /// The largest row or grid from the corner `i` whose first step goes to `j`.
    fn rows(&self, i: usize, j: usize) -> Option<(Layout, Vec<usize>)> {
        let corner = self.at[i].1;
        let d = sub(self.at[j].1, corner);
        let l = d[0].hypot(d[1]);
        if l <= 2.0 * LOOK || self.find(sub(corner, d)).is_some() {
            return None;
        }
        let row = self.walk(i, d, self.at.len());
        let (dir, spacing) = step(corner, self.at[*row.last()?].1, row.len() - 1, self.fit);
        let count = row.len();
        let mut best = (count >= 3)
            .then_some(Layout::Row {
                dir,
                count,
                spacing,
            })
            .and_then(|r| self.fits(r, row.clone()));
        for (k, (_, q)) in self.at.iter().enumerate() {
            let e = sub(*q, corner);
            let off = (d[0] * e[0] + d[1] * e[1]) / l;
            if off.abs() > LOOK || e[0].hypot(e[1]) <= 2.0 * LOOK || k == i {
                continue;
            }
            // The rows over this one: each may be shorter, and then the grid is as narrow.
            let mut rows: Vec<Vec<usize>> = Vec::new();
            let mut width = count;
            let mut size = (0, 0);
            for start in self.walk(i, e, self.at.len()) {
                rows.push(self.walk(start, d, width));
                width = rows.last().map_or(0, Vec::len);
                if width < 2 {
                    break;
                }
                if rows.len() > 1 && width * rows.len() > size.0 * size.1 {
                    size = (width, rows.len());
                }
            }
            let (count, count2) = size;
            if count * count2 <= best.as_ref().map_or(3, |(_, h)| h.len()) {
                continue;
            }
            let holes: Vec<usize> = rows[..count2]
                .iter()
                .flat_map(|r| &r[..count])
                .copied()
                .collect();
            let (dir, spacing) = step(corner, self.at[row[count - 1]].1, count - 1, self.fit);
            let last = self.at[rows[count2 - 1][0]].1;
            let (dir2, spacing2) = step(corner, last, count2 - 1, self.fit);
            let grid = Layout::Grid {
                dir,
                count,
                spacing,
                dir2,
                count2,
                spacing2,
            };
            best = self.fits(grid, holes).or(best);
        }
        best
    }

    /// The bolt circle on which `a`, `b` and `c` follow each other.
    fn circle(&self, a: usize, b: usize, c: usize) -> Option<(Layout, Vec<usize>)> {
        let (u, v) = (
            sub(self.at[b].1, self.at[a].1),
            sub(self.at[c].1, self.at[b].1),
        );
        if (u[0].hypot(u[1]) - v[0].hypot(v[1])).abs() > LOOK {
            return None;
        }
        // Each side of a regular polygon turns by the same part of a full turn.
        let w = (u[0] * v[1] - u[1] * v[0]).atan2(u[0] * v[0] + u[1] * v[1]);
        let count = (TAU / w.abs()).round();
        if !(3.0..=self.at.len() as f64).contains(&count) {
            return None;
        }
        let w = (TAU / count).copysign(w);
        let count = count as usize;
        let mut holes = vec![a, b];
        while holes.len() < count {
            let [.., p, q] = holes[..] else { return None };
            let d = turn(sub(self.at[q].1, self.at[p].1), w);
            holes.push(self.find(add(self.at[q].1, d, 1))?);
        }
        if w < 0.0 {
            holes.reverse();
        }
        // The hole that is drilled first is the one that is copied.
        let first = (0..count).min_by_key(|k| self.at[holes[*k]].0)?;
        holes.rotate_left(first);
        let mean = |k: usize| holes.iter().map(|h| self.at[*h].1[k]).sum::<f64>() / count as f64;
        let centre = [r6(mean(0)), r6(mean(1))];
        let circle = Layout::Circle {
            centre,
            diameter: r6(2.0 * dist(centre, self.at[holes[0]].1)),
            count,
        };
        self.fits(circle, holes)
    }

    /// The patterns of these holes that share no hole, the best first.
    fn round(&self) -> Vec<(Layout, Vec<usize>)> {
        let mut all = Vec::new();
        for (i, (_, p)) in self.at.iter().enumerate() {
            let mut near: Vec<usize> = (0..self.at.len()).filter(|k| *k != i).collect();
            let by =
                |a: &usize, b: &usize| dist(self.at[*a].1, *p).total_cmp(&dist(self.at[*b].1, *p));
            if near.len() > NEAREST {
                near.select_nth_unstable_by(NEAREST - 1, by);
                near.truncate(NEAREST);
            }
            near.sort_by(by);
            for (n, a) in near.iter().enumerate() {
                all.extend(self.rows(i, *a));
                all.extend(near[n + 1..].iter().filter_map(|c| self.circle(*a, i, *c)));
            }
        }
        all.sort_by(|(a, h), (b, g)| {
            let ((n, k, d), (m, l, e)) = (a.rank(), b.rank());
            let by_dir = d.iter().zip(&e).map(|(x, y)| x.total_cmp(y));
            (n, k)
                .cmp(&(m, l))
                .then(by_dir.fold(std::cmp::Ordering::Equal, std::cmp::Ordering::then))
                .then(self.at[h[0]].0.cmp(&self.at[g[0]].0))
        });
        let mut used = vec![false; self.at.len()];
        all.retain(|(_, holes)| {
            let free = !holes.iter().any(|h| used[*h]);
            if free {
                holes.iter().for_each(|h| used[*h] = true);
            }
            free
        });
        all
    }
}

/// The patterns in the holes of a part. Each hole is in one of them at most.
pub fn find(holes: &[Hole], cfg: &Config) -> Vec<Pattern> {
    let mut equal = BTreeMap::<_, Vec<(usize, P)>>::new();
    for (k, h) in holes.iter().enumerate() {
        let size = [h.diameter, h.point_angle, h.tip].map(|v| (v * 1e6).round() as i64);
        equal.entry((h.tool, size)).or_default().push((k, h.centre));
    }
    let mut out = Vec::new();
    for mut at in equal.into_values().filter(|at| at.len() <= MAX_HOLES) {
        at.sort_by(|(_, p), (_, q)| p[0].total_cmp(&q[0]));
        let fit = FIT.min(0.4 * cfg.tolerance).min(cfg.resolution);
        let mut free = Free { at, fit };
        for _ in 0..MAX_ROUNDS {
            let new = free.round();
            if new.is_empty() {
                break;
            }
            let mut used = Vec::new();
            for (layout, list) in new {
                let list: Vec<usize> = list.iter().map(|k| free.at[*k].0).collect();
                let lines = list.iter().map(|k| holes[*k].line);
                let (a, b) = (lines.clone().min(), lines.max());
                used.extend(&list);
                out.push(Pattern {
                    layout,
                    holes: list,
                    lines: [a.unwrap_or(0), b.unwrap_or(0)],
                });
            }
            free.at.retain(|(k, _)| !used.contains(k));
        }
    }
    out.sort_by_key(|p| p.holes.first().copied());
    out
}

/// The holes as the model has them: each copy where its pattern puts it, for the check.
pub fn placed(holes: &[Hole], patterns: &[Pattern]) -> Vec<Hole> {
    let mut out = holes.to_vec();
    for p in patterns {
        let Some(first) = p.holes.first().map(|k| holes[*k].clone()) else {
            continue;
        };
        for (k, centre) in p.holes.iter().zip(p.layout.places(first.centre)) {
            let line = out[*k].line;
            out[*k] = Hole {
                centre,
                line,
                ..first.clone()
            };
        }
    }
    out
}
