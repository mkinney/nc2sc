//! Meshes of the dexel stock: the machined part (its closed surface, see [`crate::surface`]), and a
//! colour mesh of the deviation (one flat quad per block of columns, coloured blue for material
//! left, green within tolerance, red for over-cut). Provenance: our own code.

use crate::dexel::Dexel;
use crate::surface::Surface;

/// Indexed triangles, with an optional colour for each vertex.
#[derive(Debug, Clone, Default)]
pub struct Mesh {
    pub v: Vec<[f64; 3]>,
    pub t: Vec<[u32; 3]>,
    pub rgb: Vec<[u8; 3]>,
}

impl Mesh {
    fn quad(&mut self, q: [[f64; 3]; 4], colour: [u8; 3]) {
        let base = self.v.len() as u32;
        self.v.extend_from_slice(&q);
        self.rgb.extend_from_slice(&[colour; 4]);
        self.t.push([base, base + 1, base + 2]);
        self.t.push([base, base + 2, base + 3]);
    }
}

/// The machined part. Heights are rounded to `quant` mm so that near-equal tops merge; a
/// `quant` that is not above zero turns this off (see [`Surface::new`]).
pub fn part(d: &Dexel, quant: f64) -> Mesh {
    let surface = Surface::new(d, quant);
    let mut m = Mesh::default();
    m.v.reserve_exact(surface.points());
    surface.each_point(|p| m.v.push(p));
    surface.each_triangle(|t| m.t.push(t));
    m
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
                colour(worst, tol),
            );
        }
    }
    m
}
