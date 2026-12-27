//! The cut bar as a closed mesh at A0. The maps say for each point whether it is metal; the surface is
//! found between the points of a lattice, on the edges of six tetrahedra in each of its cubes, and
//! each corner is searched on its edge, so a flat face is flat to a small part of the step.
//! Provenance: marching tetrahedra, public textbook geometry; our own code.

use std::collections::HashMap;

use super::views::Views;
use crate::mesh::Mesh;

/// About how many triangles the mesh may have, and the points of its lattice.
const TRIANGLES: f64 = 500_000.0;
const POINTS: f64 = 12_000_000.0;
/// Triangles for each square of the step on the surface, measured on a round bar and rounded up.
const PER_SQUARE: f64 = 8.0;
/// Halvings of an edge to find the surface on it.
const HALVINGS: usize = 7;

/// The corners of the six tetrahedra of a cube, as bits (X 1, Y 2, Z 4). All share the diagonal from
/// 0 to 7, so the faces of cubes side by side fit.
const TETRAHEDRA: [[usize; 4]; 6] = [
    [0, 1, 3, 7],
    [0, 1, 5, 7],
    [0, 2, 3, 7],
    [0, 2, 6, 7],
    [0, 4, 5, 7],
    [0, 4, 6, 7],
];

struct Lattice {
    min: [f64; 3],
    step: f64,
    n: [usize; 3],
}

impl Lattice {
    fn new(v: &Views) -> Lattice {
        let b = v.box_mm();
        let [w, d, h] = [0, 1, 2].map(|k| b.max[k] - b.min[k]);
        let area = 2.0 * (w * d + w * h + d * h);
        let step = (PER_SQUARE * area / TRIANGLES).sqrt();
        let step = step.max((w * d * h / POINTS).cbrt()).max(v.cell);
        // A little off the bar, so that no face of it is on the lattice, and air all round.
        Lattice {
            min: b.min.map(|m| m - 0.37 * step),
            step,
            n: [w, d, h].map(|side| (side / step).ceil() as usize + 2),
        }
    }

    fn at(&self, p: [usize; 3]) -> [f64; 3] {
        [0, 1, 2].map(|k| self.min[k] + p[k] as f64 * self.step)
    }

    fn index(&self, [i, j, k]: [usize; 3]) -> usize {
        (i * self.n[1] + j) * self.n[2] + k
    }
}

fn corner([i, j, k]: [usize; 3], c: usize) -> [usize; 3] {
    [i + (c & 1), j + (c >> 1 & 1), k + (c >> 2 & 1)]
}

pub(crate) fn part(v: &Views) -> Mesh {
    let l = Lattice::new(v);
    let [nx, ny, nz] = l.n;
    let slice = |i: usize| -> Vec<bool> {
        let points = (0..ny).flat_map(|j| (0..nz).map(move |k| [i, j, k]));
        points.map(|p| v.solid(l.at(p))).collect()
    };
    let mut mesh = Mesh::default();
    // The corner on each lattice edge: its lower point, and the bits of the way to the upper one.
    let mut found: HashMap<(usize, usize), u32> = HashMap::new();
    let mut near = slice(0);
    for i in 0..nx - 1 {
        let far = slice(i + 1);
        for j in 0..ny - 1 {
            for k in 0..nz - 1 {
                let cube = [i, j, k];
                let metal: [bool; 8] = std::array::from_fn(|c| {
                    let [ci, cj, ck] = corner(cube, c);
                    let side = if ci == i { &near } else { &far };
                    side[cj * nz + ck]
                });
                if metal.iter().all(|m| *m == metal[0]) {
                    continue;
                }
                let mut on = |a: usize, b: usize| {
                    let (a, b) = (a.min(b), a.max(b));
                    let low = corner(cube, a);
                    *found.entry((l.index(low), a ^ b)).or_insert_with(|| {
                        let ends = [l.at(low), l.at(corner(cube, b))];
                        mesh.v.push(surface(v, ends, metal[a]));
                        mesh.v.len() as u32 - 1
                    })
                };
                let mut new = Vec::new();
                for tetra in TETRAHEDRA {
                    faces(tetra, &metal, &mut on, &mut new);
                }
                mesh.t.extend(new);
            }
        }
        near = far;
        // Only the edges in the slice that the next cubes share are asked for again.
        let next = l.index([i + 1, 0, 0]);
        found.retain(|(low, _), _| *low >= next);
    }
    mesh
}

/// Where the surface is between two points, of which the first is metal or not.
fn surface(v: &Views, [a, b]: [[f64; 3]; 2], metal: bool) -> [f64; 3] {
    let at = |s: f64| [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * s);
    let (mut lo, mut hi) = (0.0, 1.0);
    for _ in 0..HALVINGS {
        let mid = 0.5 * (lo + hi);
        if v.solid(at(mid)) == metal {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    at(0.5 * (lo + hi))
}

/// The triangles of one tetrahedron, seen anticlockwise from the air.
fn faces(
    tetra: [usize; 4],
    metal: &[bool; 8],
    on: &mut impl FnMut(usize, usize) -> u32,
    out: &mut Vec<[u32; 3]>,
) {
    let (inside, air): (Vec<usize>, Vec<usize>) = tetra.iter().partition(|c| metal[**c]);
    let edges: Vec<(usize, usize)> = match (&inside[..], &air[..]) {
        (&[a], &[p, q, r]) => vec![(a, p), (a, q), (a, r)],
        (&[a, b, c], &[p]) => vec![(a, p), (b, p), (c, p)],
        // Round the four edges, each next to the one before.
        (&[a, b], &[p, q]) => vec![(a, p), (a, q), (b, q), (b, p)],
        _ => return,
    };
    // Which way round, from the middles of the edges: the corners found on them can be very near.
    let place = |c: usize| [c & 1, c >> 1 & 1, c >> 2 & 1].map(|b| b as f64);
    let middle = |(a, b): (usize, usize)| {
        let (a, b) = (place(a), place(b));
        [0, 1, 2].map(|k| 0.5 * (a[k] + b[k]))
    };
    let sub = |a: [f64; 3], b: [f64; 3]| [0, 1, 2].map(|k| a[k] - b[k]);
    let [m0, m1, m2] = [0, 1, 2].map(|k| middle(edges[k]));
    let (u, w) = (sub(m1, m0), sub(m2, m0));
    let normal = [
        u[1] * w[2] - u[2] * w[1],
        u[2] * w[0] - u[0] * w[2],
        u[0] * w[1] - u[1] * w[0],
    ];
    let to_air = sub(place(edges[0].1), place(edges[0].0));
    let outward = (0..3).map(|k| normal[k] * to_air[k]).sum::<f64>() > 0.0;
    let mut ids: Vec<u32> = edges.iter().map(|&(a, b)| on(a, b)).collect();
    if !outward {
        ids.reverse();
    }
    for k in 1..ids.len() - 1 {
        out.push([ids[0], ids[k], ids[k + 1]]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rotary::{Bar, Setup};

    #[test]
    fn the_mesh_of_a_bar_is_closed_and_has_its_volume() {
        for (bar, area) in [
            (Bar::Round(20.0), std::f64::consts::PI * 100.0),
            (Bar::Square(20.0), 400.0),
        ] {
            let (views, _) = Views::new(&Setup::new(bar, [0.0, 30.0]), -1.0, 0.25).unwrap();
            let m = part(&views);
            assert!(m.t.len() < 600_000, "{}", m.t.len());
            // Each side of a triangle is once in its neighbour, the other way round.
            let mut sides = std::collections::HashSet::new();
            let mut six = 0.0;
            for t in &m.t {
                for k in 0..3 {
                    assert!(sides.insert((t[k], t[(k + 1) % 3])));
                }
                let [a, b, c] = t.map(|i| m.v[i as usize]);
                six += a[0] * (b[1] * c[2] - b[2] * c[1]) + a[1] * (b[2] * c[0] - b[0] * c[2]);
                six += a[2] * (b[0] * c[1] - b[1] * c[0]);
            }
            assert!(sides.iter().all(|(a, b)| sides.contains(&(*b, *a))));
            let volume = six / 6.0;
            assert!((volume / (area * 30.0) - 1.0).abs() < 0.005, "{volume}");
        }
    }
}
