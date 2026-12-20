//! An XY bucket grid over the model's triangles: the crossings of a vertical ray (inside or
//! outside the model at a height) and the nearest model surface to a point within a radius.
//! Provenance: our own code (uniform grid, public textbook method).

use crate::model::{Model, V, check_triangles, ray_z, tri_dist2};

pub struct Grid<'a> {
    model: &'a Model,
    x0: f64,
    y0: f64,
    size: f64,
    /// The bucket size before the entry limit grew it: the ray nudge of [`Grid::crossings`]
    /// stays the same whether or not the buckets grew.
    nudge: f64,
    nx: usize,
    ny: usize,
    buckets: Vec<Vec<u32>>,
}

/// Farthest model corner from zero: the same 1 km bound as a program's coordinates (#35, #36).
pub use crate::motion::MAX_COORD_MM;

/// Most buckets in the grid.
const MAX_BUCKETS: f64 = 4.0e6;

/// Most entries in all buckets together, 4 bytes each: a triangle is in every bucket that its box
/// touches, so a few large ones would fill the memory (#37). More than 4 times
/// [`crate::model::MAX_TRIANGLES`], so a grid of 2 x 2 buckets always fits.
const MAX_ENTRIES: u64 = 16_000_000;
const _: () = assert!(MAX_ENTRIES >= 4 * crate::model::MAX_TRIANGLES as u64);

impl<'a> Grid<'a> {
    /// Buckets of about `size` mm (made larger when the grid would be too big). A model that
    /// reaches out of [`MAX_COORD_MM`], or has too many triangles, is an error.
    pub fn new(model: &'a Model, size: f64) -> Result<Grid<'a>, String> {
        check_triangles(model.tris.len())?;
        let corners = model.min.iter().chain(&model.max);
        if !corners.into_iter().all(|v| v.abs() <= MAX_COORD_MM) {
            return Err(format!(
                "the model has a corner more than {MAX_COORD_MM} mm from zero: check its unit, --model-scale and --model-offset"
            ));
        }
        let w = model.max[0] - model.min[0];
        let h = model.max[1] - model.min[1];
        let mut size = size.max(1e-6);
        // The buckets along each side count, not only the area: a long thin model has many.
        let count = |side: f64, size: f64| (side / size).ceil() + 1.0;
        while count(w, size) * count(h, size) > MAX_BUCKETS {
            size *= 2.0;
        }
        let nudge = size;
        loop {
            let mut g = Grid {
                model,
                x0: model.min[0],
                y0: model.min[1],
                size,
                nudge,
                nx: count(w, size) as usize,
                ny: count(h, size) as usize,
                buckets: Vec::new(),
            };
            if g.entries() <= MAX_ENTRIES {
                g.fill();
                return Ok(g);
            }
            size *= 2.0;
        }
    }

    /// The first and the last bucket (along X and Y) that the box of `t` touches.
    fn span(&self, t: &[V; 3]) -> ((usize, usize), (usize, usize)) {
        let lo = [0, 1].map(|k| t[0][k].min(t[1][k]).min(t[2][k]));
        let hi = [0, 1].map(|k| t[0][k].max(t[1][k]).max(t[2][k]));
        (self.cell_of(lo[0], lo[1]), self.cell_of(hi[0], hi[1]))
    }

    /// The entries that all buckets together would hold.
    fn entries(&self) -> u64 {
        let of = |t| {
            let ((i0, j0), (i1, j1)) = self.span(t);
            (i1 - i0 + 1) as u64 * (j1 - j0 + 1) as u64
        };
        self.model.tris.iter().map(of).sum()
    }

    fn fill(&mut self) {
        self.buckets = vec![Vec::new(); self.nx * self.ny];
        for (n, t) in self.model.tris.iter().enumerate() {
            let ((i0, j0), (i1, j1)) = self.span(t);
            for j in j0..=j1 {
                for i in i0..=i1 {
                    self.buckets[j * self.nx + i].push(n as u32);
                }
            }
        }
    }

    fn cell_of(&self, x: f64, y: f64) -> (usize, usize) {
        let i = ((x - self.x0) / self.size)
            .floor()
            .clamp(0.0, (self.nx - 1) as f64);
        let j = ((y - self.y0) / self.size)
            .floor()
            .clamp(0.0, (self.ny - 1) as f64);
        (i as usize, j as usize)
    }

    fn outside(&self, x: f64, y: f64, r: f64) -> bool {
        let m = self.model;
        x + r < m.min[0] || x - r > m.max[0] || y + r < m.min[1] || y - r > m.max[1]
    }

    /// The Z of each model surface over (x, y), sorted. The point is nudged by a tiny amount so a
    /// ray does not run through a shared edge twice.
    pub fn crossings(&self, x: f64, y: f64) -> Vec<f64> {
        if self.outside(x, y, 0.0) {
            return Vec::new();
        }
        let (x, y) = (x + 1.37e-7 * self.nudge, y + 2.71e-7 * self.nudge);
        let (i, j) = self.cell_of(x, y);
        let mut zs: Vec<f64> = self.buckets[j * self.nx + i]
            .iter()
            .filter_map(|&n| ray_z(&self.model.tris[n as usize], x, y))
            .collect();
        zs.sort_by(f64::total_cmp);
        zs
    }

    /// The distance from `p` to the nearest model surface, if one is within `r`.
    pub fn nearest(&self, p: V, r: f64) -> Option<f64> {
        if self.outside(p[0], p[1], r) {
            return None;
        }
        let (i0, j0) = self.cell_of(p[0] - r, p[1] - r);
        let (i1, j1) = self.cell_of(p[0] + r, p[1] + r);
        let mut best = r * r;
        let mut found = false;
        for j in j0..=j1 {
            for i in i0..=i1 {
                for &n in &self.buckets[j * self.nx + i] {
                    let t = &self.model.tris[n as usize];
                    let zlo = t[0][2].min(t[1][2]).min(t[2][2]);
                    let zhi = t[0][2].max(t[1][2]).max(t[2][2]);
                    if p[2] < zlo - r || p[2] > zhi + r {
                        continue;
                    }
                    let d2 = tri_dist2(p, t);
                    if d2 <= best {
                        best = d2;
                        found = true;
                    }
                }
            }
        }
        found.then(|| best.sqrt())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Model;

    /// A closed axis-aligned box as 12 triangles (outward normals).
    pub fn cube(min: V, max: V) -> Model {
        let c = |i: usize| {
            [
                if i & 1 == 0 { min[0] } else { max[0] },
                if i & 2 == 0 { min[1] } else { max[1] },
                if i & 4 == 0 { min[2] } else { max[2] },
            ]
        };
        let quads = [
            [0, 2, 3, 1],
            [4, 5, 7, 6],
            [0, 1, 5, 4],
            [2, 6, 7, 3],
            [0, 4, 6, 2],
            [1, 3, 7, 5],
        ];
        let mut tris = Vec::new();
        for q in quads {
            tris.push([c(q[0]), c(q[1]), c(q[2])]);
            tris.push([c(q[0]), c(q[2]), c(q[3])]);
        }
        Model::new(tris).unwrap()
    }

    #[test]
    fn rays_and_distance() {
        let m = cube([0.0, 0.0, -10.0], [10.0, 10.0, 0.0]);
        let g = Grid::new(&m, 1.0).unwrap();
        let zs = g.crossings(5.0, 5.0);
        assert_eq!(zs.len(), 2);
        assert!((zs[0] + 10.0).abs() < 1e-9 && zs[1].abs() < 1e-9);
        assert!(g.crossings(11.0, 5.0).is_empty());
        let d = g.nearest([5.0, 5.0, 0.3], 1.0).unwrap();
        assert!((d - 0.3).abs() < 1e-9);
        let d = g.nearest([10.2, 5.0, -5.0], 1.0).unwrap();
        assert!((d - 0.2).abs() < 1e-9);
        assert!(g.nearest([5.0, 5.0, 3.0], 1.0).is_none());
    }

    #[test]
    fn a_long_thin_model_has_a_bounded_grid() {
        // No Y size: the area is 0, so only the count along X can bound the grid.
        let m = Model::new(vec![[[0.0; 3], [1e6, 0.0, 0.0], [0.0, 0.0, 1.0]]]).unwrap();
        let g = Grid::new(&m, 1e-6).unwrap();
        assert!(g.buckets.len() as f64 <= MAX_BUCKETS);
        assert!(g.nearest([5e5, 0.0, 0.0], 1.0).is_some());
    }

    #[test]
    fn a_model_out_of_range_is_an_error() {
        for far in [1e25, -1e25, 1.1e6] {
            let m = Model::new(vec![[[0.0; 3], [far, 0.0, 0.0], [0.0, 0.0, 1.0]]]).unwrap();
            assert!(Grid::new(&m, 0.5).is_err(), "{far}");
        }
        // Placing the model can also move it out.
        let mut m = cube([0.0; 3], [1.0; 3]);
        m.place(f64::INFINITY, [0.0; 3]);
        assert!(Grid::new(&m, 0.5).is_err());
    }

    /// `n` triangles, 1 mm apart in Z, whose boxes are all the square of `side` mm from zero.
    fn large(n: usize, side: f64) -> Model {
        let at = |z: f64| [[0.0, 0.0, z], [side, 0.0, z], [0.0, side, z]];
        Model::new((0..n).map(|k| at(k as f64)).collect()).unwrap()
    }

    fn held(g: &Grid) -> u64 {
        g.buckets.iter().map(|b| b.len() as u64).sum()
    }

    #[test]
    fn many_large_triangles_have_a_bounded_grid() {
        // The model of #37: each of the 300 triangles was in about a million buckets.
        let m = large(300, 1000.0);
        let g = Grid::new(&m, 0.5).unwrap();
        assert!(held(&g) <= MAX_ENTRIES, "{}", held(&g));
        // The larger buckets change no answer.
        assert_eq!(g.crossings(100.0, 100.0).len(), 300);
        let d = g.nearest([100.0, 100.0, 7.3], 1.0).unwrap();
        assert!((d - 0.3).abs() < 1e-9, "{d}");
    }

    #[test]
    fn the_buckets_grow_only_over_the_entry_limit() {
        // 999 mm at 1 mm: 1000 x 1000 buckets, and the box of each triangle touches them all.
        let fits = large(16, 999.0);
        let g = Grid::new(&fits, 1.0).unwrap();
        assert_eq!((held(&g), g.size), (MAX_ENTRIES, 1.0));
        let over = large(17, 999.0);
        let g = Grid::new(&over, 1.0).unwrap();
        assert!(held(&g) <= MAX_ENTRIES);
        assert_eq!(g.size, 2.0);
        // The ray is nudged as before the buckets grew: this point, a hair under the edge of
        // each triangle, is crossed by all of them at either bucket size.
        let zs: Vec<f64> = (0..17).map(|k| k as f64).collect();
        assert_eq!(g.crossings(500.0, 498.9999994), zs);
    }
}
