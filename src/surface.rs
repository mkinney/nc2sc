//! The closed surface of the dexel stock: column tops merged into rectangles of one height, walls
//! between columns, and the bottom, as triangles with shared points. A side of a face is split at
//! each corner of another face on it, so that every edge has exactly two triangles, which run it
//! in opposite directions: that is what a slicer or a CAD program takes as a solid (#50).
//! Provenance: our own code.

use crate::dexel::{Dexel, stl_step};

/// How far a corner moves into its column (mm), where two columns touch along one upright edge
/// only. That edge would have four walls; with one end moved it is two edges of two walls. It is
/// more where an STL number is too coarse for this.
const APART_MM: f64 = 0.001;
/// Material up to this (mm) is noise of the arithmetic, where heights are not rounded.
const FILM_MM: f64 = 1e-9;
/// The bit of a node for a corner at the stock's bottom; bits 0 to 3 are for the heights of the
/// four columns around the node.
const BOTTOM: u32 = 4;
/// The bit for the moved corner of the node (see [`APART_MM`]).
const MOVED: u32 = 5;

/// A corner of a face: a grid node, a height, and the column that the face belongs to.
#[derive(Clone, Copy)]
struct Corner {
    i: usize,
    j: usize,
    z: f64,
    column: (usize, usize),
}

/// The surface of a stock, without its triangles, which are handed over one at a time.
pub struct Surface<'a> {
    d: &'a Dexel,
    /// The column tops as they are in the surface; a column that is cut through is at the bottom.
    h: Vec<f64>,
    /// The corners at each grid node, one bit each.
    bits: Vec<u8>,
    /// The number of the first point of each node.
    first: Vec<u32>,
    points: usize,
}

impl<'a> Surface<'a> {
    /// Heights are rounded to `quant` mm so that near-equal tops merge. A column with less than
    /// `quant / 2` of material is taken as cut through; any other keeps a top at least that far
    /// above the bottom. Far from zero, where STL numbers are too coarse for this, a top is an STL
    /// number itself, and at least the next one above the bottom's: no other material is dropped.
    /// A `quant` that is not above zero turns rounding off: each top stays as it is, with material
    /// up to [`FILM_MM`] taken as cut through, and tops that differ may be equal in an STL.
    pub fn new(d: &'a Dexel, quant: f64) -> Surface<'a> {
        let coarse = 4.0 * stl_step(d.bottom.abs().max(d.top.abs())) > quant;
        let written = |z: f64| if coarse { f64::from(z as f32) } else { z };
        let mut lowest = written((d.bottom / quant + 0.5).ceil() * quant);
        if coarse {
            lowest = lowest.max(f64::from((d.bottom as f32).next_up()));
        }
        let rounds = quant > 0.0;
        let level = |&z: &f64| {
            if !rounds {
                return if z > d.bottom + FILM_MM { z } else { d.bottom };
            }
            // The material itself decides, not its rounded top: the bottom is not rounded.
            if z - d.bottom < quant / 2.0 {
                return d.bottom;
            }
            written((z / quant).round() * quant).max(lowest)
        };
        let nodes = (d.nx + 1) * (d.ny + 1);
        let mut s = Surface {
            d,
            h: d.h.iter().map(level).collect(),
            bits: Vec::new(),
            first: Vec::with_capacity(nodes),
            points: 0,
        };
        let mut bits = vec![0u8; nodes];
        s.faces(|face| {
            for c in face {
                bits[s.node(c.i, c.j)] |= 1 << s.bit(c);
            }
        });
        for b in &bits {
            s.first.push(s.points as u32);
            s.points += b.count_ones() as usize;
        }
        s.bits = bits;
        s
    }

    fn node(&self, i: usize, j: usize) -> usize {
        j * (self.d.nx + 1) + i
    }

    /// The top of column (i, j), or the bottom outside the grid.
    fn top(&self, i: isize, j: isize) -> f64 {
        if i < 0 || j < 0 || i as usize >= self.d.nx || j as usize >= self.d.ny {
            return self.d.bottom;
        }
        self.h[j as usize * self.d.nx + i as usize]
    }

    /// The tops of the four columns around a node: left and right below it in Y, then above it.
    fn around(&self, i: usize, j: usize) -> [f64; 4] {
        let (i, j) = (i as isize, j as isize);
        [(i - 1, j - 1), (i, j - 1), (i - 1, j), (i, j)].map(|(i, j)| self.top(i, j))
    }

    /// The column (as in [`Self::around`]) whose top corner moves at this node: the lower one of
    /// two that touch along an upright edge only.
    fn moved(h: &[f64; 4]) -> Option<usize> {
        for (a, b, c, d) in [(0, 3, 1, 2), (1, 2, 0, 3)] {
            if h[a].min(h[b]) > h[c].max(h[d]) {
                return Some(if h[b] < h[a] { b } else { a });
            }
        }
        None
    }

    /// The bit of height `z` at a node: the first column of that height.
    fn level_bit(&self, h: &[f64; 4], z: f64) -> u32 {
        match h.iter().position(|&t| t == z) {
            Some(k) if z != self.d.bottom => k as u32,
            _ => BOTTOM,
        }
    }

    fn bit(&self, c: &Corner) -> u32 {
        let h = self.around(c.i, c.j);
        // The column right of the node, or above it, has the node's own number.
        let own = usize::from(c.column.0 == c.i) + 2 * usize::from(c.column.1 == c.j);
        if Self::moved(&h) == Some(own) && h[own] == c.z {
            return MOVED;
        }
        self.level_bit(&h, c.z)
    }

    /// The number of the point of a bit that is set at a node.
    fn number(&self, node: usize, bit: u32) -> u32 {
        let below = u32::from(self.bits[node]) & ((1 << bit) - 1);
        self.first[node] + below.count_ones()
    }

    /// The number of points.
    pub fn points(&self) -> usize {
        self.points
    }

    /// Hands over the points, in the order of their numbers from 0.
    pub fn each_point(&self, mut out: impl FnMut([f64; 3])) {
        let d = self.d;
        // Two STL steps at least, so that the STL has the moved corner apart too. The grid's cells
        // are eight steps or more (see [`Dexel::new`]), so it stays in its column.
        let apart = APART_MM.max(2.0 * d.stl_step()).min(d.cell / 4.0);
        for j in 0..=d.ny {
            for i in 0..=d.nx {
                let bits = self.bits[self.node(i, j)];
                if bits == 0 {
                    continue;
                }
                let (x, y) = (d.x0 + i as f64 * d.cell, d.y0 + j as f64 * d.cell);
                let h = self.around(i, j);
                for (k, &z) in h.iter().chain([&d.bottom]).enumerate() {
                    if bits & (1 << k) != 0 {
                        out([x, y, z]);
                    }
                }
                if bits & (1 << MOVED) != 0
                    && let Some(k) = Self::moved(&h)
                {
                    let to = |upper: bool| if upper { apart } else { -apart };
                    out([x + to(k % 2 == 1), y + to(k >= 2), h[k]]);
                }
            }
        }
    }

    /// Hands over the triangles, as point numbers counter-clockwise seen from outside.
    pub fn each_triangle(&self, mut out: impl FnMut([u32; 3])) {
        let mut ring = Vec::new();
        self.faces(|face| {
            ring.clear();
            let mut corner = [0; 4];
            for k in 0..4 {
                corner[k] = ring.len();
                let c = &face[k];
                ring.push(self.number(self.node(c.i, c.j), self.bit(c)));
                self.between(c, &face[(k + 1) % 4], &mut ring);
            }
            ring.push(ring[0]);
            half(&ring[..=corner[2]], corner[1], &mut out);
            half(&ring[corner[2]..], corner[3] - corner[2], &mut out);
        });
    }

    /// The number of triangles.
    pub fn triangles(&self) -> u64 {
        let mut n = 0;
        self.each_triangle(|_| n += 1);
        n
    }

    /// Adds the points on the side from `a` to `b`, without its ends.
    fn between(&self, a: &Corner, b: &Corner, ring: &mut Vec<u32>) {
        let mut add = |i: usize, j: usize, z: f64| {
            let node = self.node(i, j);
            // Most nodes on a side have no corner; the tops around one that has are looked up.
            if self.bits[node] != 0 {
                let bit = self.level_bit(&self.around(i, j), z);
                if self.bits[node] & (1 << bit) != 0 {
                    ring.push(self.number(node, bit));
                }
            }
        };
        if (a.i, a.j) == (b.i, b.j) {
            let mut levels = self.around(a.i, a.j);
            levels.sort_by(f64::total_cmp);
            if b.z < a.z {
                levels.reverse();
            }
            let (lo, hi) = (a.z.min(b.z), a.z.max(b.z));
            let mut last = a.z;
            for z in levels {
                if z > lo && z < hi && z != last {
                    add(a.i, a.j, z);
                    last = z;
                }
            }
        } else if a.i < b.i {
            (a.i + 1..b.i).for_each(|i| add(i, a.j, a.z));
        } else if a.i > b.i {
            (b.i + 1..a.i).rev().for_each(|i| add(i, a.j, a.z));
        } else if a.j < b.j {
            (a.j + 1..b.j).for_each(|j| add(a.i, j, a.z));
        } else {
            (b.j + 1..a.j).rev().for_each(|j| add(a.i, j, a.z));
        }
    }

    /// Hands over the faces, each a rectangle with its corners counter-clockwise from outside.
    fn faces(&self, mut out: impl FnMut(&[Corner; 4])) {
        let (nx, ny, bottom) = (self.d.nx, self.d.ny, self.d.bottom);
        let h = &self.h;
        // Tops and bottom: greedy rectangles of equal height (tops) or of any material (bottom).
        for under in [false, true] {
            let mut used = vec![false; nx * ny];
            for j in 0..ny {
                for i in 0..nx {
                    let k = j * nx + i;
                    if used[k] || h[k] == bottom {
                        continue;
                    }
                    let same = |kk: usize| !used[kk] && h[kk] != bottom && (under || h[kk] == h[k]);
                    let mut w = 1;
                    while i + w < nx && same(k + w) {
                        w += 1;
                    }
                    let mut l = 1;
                    while j + l < ny && (0..w).all(|a| same((j + l) * nx + i + a)) {
                        l += 1;
                    }
                    for b in 0..l {
                        used[(j + b) * nx + i..][..w].fill(true);
                    }
                    let z = if under { bottom } else { h[k] };
                    let at = |right: usize, upper: usize| Corner {
                        i: i + right * w,
                        j: j + upper * l,
                        z,
                        column: (i + right * (w - 1), j + upper * (l - 1)),
                    };
                    if under {
                        out(&[at(0, 0), at(0, 1), at(1, 1), at(1, 0)]);
                    } else {
                        out(&[at(0, 0), at(1, 0), at(1, 1), at(0, 1)]);
                    }
                }
            }
        }
        // Walls where a column is higher than its neighbour (or the outside), facing the
        // neighbour. On the line x = i, merged along Y while both sides keep their heights.
        for i in 0..=nx {
            let pair = |j: usize| {
                let (i, j) = (i as isize, j as isize);
                (self.top(i - 1, j), self.top(i, j))
            };
            for (ja, jb, (l, r)) in runs(ny, pair) {
                let ci = if l > r { i - 1 } else { i };
                let a = |z: f64| Corner {
                    i,
                    j: ja,
                    z,
                    column: (ci, ja),
                };
                let b = |z: f64| Corner {
                    i,
                    j: jb,
                    z,
                    column: (ci, jb - 1),
                };
                if l > r {
                    out(&[a(r), b(r), b(l), a(l)]);
                } else {
                    out(&[a(l), a(r), b(r), b(l)]);
                }
            }
        }
        // On the line y = j, merged along X.
        for j in 0..=ny {
            let pair = |i: usize| {
                let (i, j) = (i as isize, j as isize);
                (self.top(i, j - 1), self.top(i, j))
            };
            for (ia, ib, (lo, hi)) in runs(nx, pair) {
                let cj = if lo > hi { j - 1 } else { j };
                let a = |z: f64| Corner {
                    i: ia,
                    j,
                    z,
                    column: (ia, cj),
                };
                let b = |z: f64| Corner {
                    i: ib,
                    j,
                    z,
                    column: (ib - 1, cj),
                };
                if lo > hi {
                    out(&[a(hi), a(lo), b(lo), b(hi)]);
                } else {
                    out(&[a(lo), b(lo), b(hi), a(hi)]);
                }
            }
        }
    }
}

/// The triangles of half a face, cut along its diagonal: `chain` goes from one end of the diagonal
/// to the other, around the corner at `chain[m]`. No triangle has all its points on one side.
fn half(chain: &[u32], m: usize, out: &mut impl FnMut([u32; 3])) {
    let Some(&end) = chain.last() else { return };
    for p in chain[..m].windows(2) {
        out([p[0], p[1], end]);
    }
    for q in chain[m..].windows(2) {
        out([chain[m - 1], q[0], q[1]]);
    }
}

/// Runs `[a, b)` of equal, unequal-sided height pairs along a wall line of `n` cells.
fn runs(n: usize, pair: impl Fn(usize) -> (f64, f64)) -> Vec<(usize, usize, (f64, f64))> {
    let mut out = Vec::new();
    let mut k = 0;
    while k < n {
        let p = pair(k);
        let mut e = k + 1;
        while e < n && pair(e) == p {
            e += 1;
        }
        if p.0 != p.1 {
            out.push((k, e, p));
        }
        k = e;
    }
    out
}
