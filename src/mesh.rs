//! Meshes of the dexel stock: the machined part (column tops merged into rectangles of one
//! height, walls between columns, the bottom), and a colour mesh of the deviation (one flat quad
//! per block of columns, coloured blue for material left, green within tolerance, red for
//! over-cut). Provenance: our own code.

use crate::dexel::Dexel;

/// Indexed triangles, with an optional colour for each vertex.
#[derive(Debug, Clone, Default)]
pub struct Mesh {
    pub v: Vec<[f64; 3]>,
    pub t: Vec<[u32; 3]>,
    pub rgb: Vec<[u8; 3]>,
}

impl Mesh {
    fn quad(&mut self, q: [[f64; 3]; 4], colour: Option<[u8; 3]>) {
        let base = self.v.len() as u32;
        self.v.extend_from_slice(&q);
        if let Some(c) = colour {
            self.rgb.extend_from_slice(&[c; 4]);
        }
        self.t.push([base, base + 1, base + 2]);
        self.t.push([base, base + 2, base + 3]);
    }
}

/// The height of column (i, j), or the bottom outside the grid.
fn at(d: &Dexel, i: isize, j: isize) -> f64 {
    if i < 0 || j < 0 || i as usize >= d.nx || j as usize >= d.ny {
        return d.bottom;
    }
    d.h[j as usize * d.nx + i as usize]
}

/// The machined part. Heights are rounded to `quant` mm so that near-equal tops merge.
pub fn part(d: &Dexel, quant: f64) -> Mesh {
    let mut m = Mesh::default();
    part_quads(d, quant, |q| m.quad(q, None));
    m
}

/// The quads of [`part`], in its order, each handed to `out` (corners counter-clockwise seen
/// from outside), without keeping them, for a caller that writes them as it goes (#19, #23).
pub fn part_quads(d: &Dexel, quant: f64, mut out: impl FnMut([[f64; 3]; 4])) {
    let q = |z: f64| {
        if quant > 0.0 {
            (z / quant).round() * quant
        } else {
            z
        }
    };
    let (nx, ny, c) = (d.nx, d.ny, d.cell);
    let hq: Vec<f64> = d.h.iter().map(|&z| q(z)).collect();
    let x = |i: usize| d.x0 + i as f64 * c;
    let y = |j: usize| d.y0 + j as f64 * c;
    let full = |k: usize| hq[k] > d.bottom + 1e-9;
    // Tops and bottom: greedy rectangles of equal height (tops) or of any material (bottom).
    for bottom in [false, true] {
        let mut used = vec![false; nx * ny];
        for j in 0..ny {
            for i in 0..nx {
                let k = j * nx + i;
                if used[k] || !full(k) {
                    continue;
                }
                let same = |kk: usize| !used[kk] && full(kk) && (bottom || hq[kk] == hq[k]);
                let mut w = 1;
                while i + w < nx && same(k + w) {
                    w += 1;
                }
                let mut h = 1;
                while j + h < ny && (0..w).all(|a| same((j + h) * nx + i + a)) {
                    h += 1;
                }
                for b in 0..h {
                    for a in 0..w {
                        used[(j + b) * nx + i + a] = true;
                    }
                }
                let (xa, xb, ya, yb) = (x(i), x(i + w), y(j), y(j + h));
                if bottom {
                    let z = d.bottom;
                    out([[xa, ya, z], [xa, yb, z], [xb, yb, z], [xb, ya, z]]);
                } else {
                    let z = hq[k];
                    out([[xa, ya, z], [xb, ya, z], [xb, yb, z], [xa, yb, z]]);
                }
            }
        }
    }
    // Walls: where a column is higher than its neighbour (or the outside), facing the neighbour.
    let hq_at = |i: isize, j: isize| {
        let z = at(d, i, j);
        if i < 0 || j < 0 || i as usize >= nx || j as usize >= ny {
            z
        } else {
            hq[j as usize * nx + i as usize]
        }
    };
    // Walls on the line x = x(i + 1), merged along Y while both sides keep their heights.
    for i in -1..nx as isize {
        let pair = |j: usize| (hq_at(i, j as isize), hq_at(i + 1, j as isize));
        for (ja, jb, (l, r)) in runs(ny, pair) {
            let (xa, ya, yb) = (x((i + 1) as usize), y(ja), y(jb));
            if l > r {
                out([[xa, ya, r], [xa, yb, r], [xa, yb, l], [xa, ya, l]]);
            } else {
                out([[xa, ya, l], [xa, ya, r], [xa, yb, r], [xa, yb, l]]);
            }
        }
    }
    // Walls on the line y = y(j + 1), merged along X.
    for j in -1..ny as isize {
        let pair = |i: usize| (hq_at(i as isize, j), hq_at(i as isize, j + 1));
        for (ia, ib, (lo, hi)) in runs(nx, pair) {
            let (ya, xa, xb) = (y((j + 1) as usize), x(ia), x(ib));
            if lo > hi {
                out([[xa, ya, hi], [xa, ya, lo], [xb, ya, lo], [xb, ya, hi]]);
            } else {
                out([[xa, ya, lo], [xb, ya, lo], [xb, ya, hi], [xa, ya, hi]]);
            }
        }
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

/// Colour of a signed deviation at tolerance `tol`: red over-cut, green within, blue left.
pub fn colour(dev: f32, tol: f64) -> [u8; 3] {
    if dev.is_nan() {
        return [160, 160, 160];
    }
    let t = tol.max(1e-9) as f32;
    let f = |x: f32| (x.clamp(0.0, 1.0) * 255.0) as u8;
    if dev < -t {
        let s = ((-dev - t) / (4.0 * t)).min(1.0);
        [255, f(0.6 - 0.6 * s), 0]
    } else if dev > t {
        let s = ((dev - t) / (4.0 * t)).min(1.0);
        [0, f(0.6 - 0.6 * s), 255]
    } else {
        [40, 200, 60]
    }
}

/// The deviation colour mesh: blocks of `step` x `step` columns, each a quad at the lowest top of
/// the block, coloured by its worst deviation.
pub fn colour_map(d: &Dexel, field: &[f32], tol: f64, step: usize) -> Mesh {
    let step = step.max(1);
    let mut m = Mesh::default();
    for j in (0..d.ny).step_by(step) {
        for i in (0..d.nx).step_by(step) {
            let (mut z, mut worst) = (f64::MAX, f32::NAN);
            for jj in j..(j + step).min(d.ny) {
                for ii in i..(i + step).min(d.nx) {
                    let k = jj * d.nx + ii;
                    z = z.min(d.h[k]);
                    let v = field.get(k).copied().unwrap_or(f32::NAN);
                    if !v.is_nan() && (worst.is_nan() || v.abs() > worst.abs()) {
                        worst = v;
                    }
                }
            }
            let (xa, ya) = (d.x0 + i as f64 * d.cell, d.y0 + j as f64 * d.cell);
            let xb = d.x0 + ((i + step).min(d.nx)) as f64 * d.cell;
            let yb = d.y0 + ((j + step).min(d.ny)) as f64 * d.cell;
            m.quad(
                [[xa, ya, z], [xb, ya, z], [xb, yb, z], [xa, yb, z]],
                Some(colour(worst, tol)),
            );
        }
    }
    m
}
