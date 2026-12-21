//! The machined part is a closed surface (#50): with equal points taken as one, every edge has two
//! triangles, which run it in opposite directions, and the mesh encloses the volume of the columns.
//! Provenance: our own code; every small grid of a few heights, and pseudo-random ones.

mod common;

use std::collections::HashMap;

use gcode_sim::dexel::{Dexel, Stock};
use gcode_sim::mesh::{self, Mesh};
use gcode_sim::model;
use gcode_sim::write;

const QUANT: f64 = 0.001;

fn grid(nx: usize, ny: usize, bottom: f64, cell: f64, h: Vec<f64>) -> Dexel {
    let stock = Stock {
        min: [-3.0, 2.0, bottom],
        max: [
            -3.0 + nx as f64 * cell - cell / 2.0,
            2.0 + ny as f64 * cell - cell / 2.0,
            bottom + 10.0,
        ],
    };
    let mut d = Dexel::new(&stock, cell).unwrap();
    assert_eq!((d.nx, d.ny), (nx, ny));
    d.h = h;
    d
}

/// What is wrong with the triangles as a solid, with points that are equal in `key` as one.
fn open_edges<K: std::hash::Hash + Eq>(
    tris: &[[[f64; 3]; 3]],
    key: impl Fn([f64; 3]) -> K,
) -> usize {
    let mut ids: HashMap<K, usize> = HashMap::new();
    let mut edges: HashMap<(usize, usize), (u32, u32)> = HashMap::new();
    for t in tris {
        let n = t.map(|p| {
            let next = ids.len();
            *ids.entry(key(p)).or_insert(next)
        });
        for (a, b) in [(n[0], n[1]), (n[1], n[2]), (n[2], n[0])] {
            assert_ne!(a, b, "a triangle with two equal points: {t:?}");
            let uses = edges.entry((a.min(b), a.max(b))).or_default();
            if a < b { uses.0 += 1 } else { uses.1 += 1 }
        }
    }
    edges.values().filter(|&&uses| uses != (1, 1)).count()
}

fn triangles(m: &Mesh) -> Vec<[[f64; 3]; 3]> {
    m.t.iter().map(|t| t.map(|i| m.v[i as usize])).collect()
}

fn volume(tris: &[[[f64; 3]; 3]]) -> f64 {
    let six: f64 = (tris.iter())
        .map(|[a, b, c]| {
            a[0] * (b[1] * c[2] - b[2] * c[1])
                + a[1] * (b[2] * c[0] - b[0] * c[2])
                + a[2] * (b[0] * c[1] - b[1] * c[0])
        })
        .sum();
    six / 6.0
}

fn check(d: &Dexel) {
    let m = mesh::part(d, QUANT);
    let tris = triangles(&m);
    let bits = |p: [f64; 3]| p.map(|v| (v + 0.0).to_bits());
    assert_eq!(open_edges(&tris, bits), 0, "{:?} from {}", d.h, d.bottom);
    // The points are shared: none is there twice, and none is without a triangle.
    let mut used = vec![false; m.v.len()];
    m.t.iter().flatten().for_each(|&i| used[i as usize] = true);
    assert!(used.iter().all(|&u| u));
    let mut seen = std::collections::HashSet::new();
    assert!(m.v.iter().all(|&p| seen.insert(bits(p))), "{:?}", d.h);
    // The SolidCraft design has four decimals, and the 3MF five.
    assert_eq!(open_edges(&tris, |p| p.map(|v| format!("{v:.4}"))), 0);
    let area = d.cell * d.cell;
    let want: f64 = d.h.iter().map(|z| (z - d.bottom) * area).sum();
    // Half a rounding step on each top, and a corner of 0.001 mm where two columns touch.
    let slack = d.h.len() as f64 * (area * QUANT * 0.51 + 20.0 * d.cell * QUANT);
    assert!((volume(&tris) - want).abs() <= slack, "{:?}", d.h);
}

/// Every grid of `nx` x `ny` columns with the given heights.
fn every(nx: usize, ny: usize, levels: &[f64]) {
    for mut n in 0..levels.len().pow((nx * ny) as u32) {
        let mut h = Vec::new();
        for _ in 0..nx * ny {
            h.push(levels[n % levels.len()]);
            n /= levels.len();
        }
        if h.iter().any(|&z| z > levels[0]) {
            check(&grid(nx, ny, levels[0], 0.5, h));
        }
    }
}

#[test]
fn every_small_grid_is_closed() {
    every(2, 2, &[-1.0, 0.0, 1.0, 2.0, 3.0]);
    every(3, 3, &[-1.0, 1.0, 2.0]);
    every(4, 3, &[-1.0, 1.0]);
}

#[test]
fn two_columns_that_touch_at_an_edge_do_not_share_it() {
    // A chequerboard: each inner node has two high columns across from each other.
    let h: Vec<f64> = (0..36).map(|k| ((k + k / 6) % 2) as f64 * 4.0).collect();
    check(&grid(6, 6, 0.0, 0.1, h.clone()));
    check(&grid(6, 6, -4.0, 0.1, h));
}

#[test]
fn rough_parts_are_closed_at_any_bottom_and_cell() {
    let mut seed = 50u64;
    let mut random = move |n: u64| {
        // The 64-bit step of Knuth's MMIX generator.
        seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (seed >> 33) % n
    };
    // The bottom is no whole number of rounding steps, so a cut-through column rounds past it.
    for (bottom, cell) in [
        (0.0, 0.1),
        (-19.0504, 0.1),
        (-19.0506, 0.037),
        (-0.0005, 0.25),
    ] {
        for levels in [3, 8, 100_000] {
            for _ in 0..20 {
                let h = (0..23 * 17)
                    .map(|_| match random(4) {
                        0 => bottom,
                        1 => bottom + 5.0,
                        _ => bottom + random(levels) as f64 * 5.0 / levels as f64,
                    })
                    .collect();
                check(&grid(23, 17, bottom, cell, h));
            }
        }
    }
}

#[test]
fn a_film_thinner_than_half_a_rounding_step_is_cut_through() {
    let mut h = vec![1.0; 9];
    h[4] = 0.0004;
    let d = grid(3, 3, 0.0, 1.0, h);
    check(&d);
    let m = mesh::part(&d, QUANT);
    assert!(m.v.iter().all(|p| p[2] == 0.0 || p[2] == 1.0), "{:?}", m.v);
}

#[test]
fn the_stl_of_a_program_is_closed() {
    // A round pocket through the stock and one that is not, so round walls at two depths.
    let p = "G21 G90 G17\nT5 M6\nM3\nG0 X-8 Y0 Z5\nG1 Z-10 F300\nG1 X-6\nG0 Z5\nG0 X9 Y3\nG1 Z-4\nG1 X11 Y5\nG0 Z5\nM30\n";
    let o = common::run("fanuc", p, None);
    check(&o.dexel);
    let stl = write::stl(&mesh::part(&o.dexel, QUANT));
    let tris = model::read_stl(&stl).unwrap().tris;
    assert_eq!(open_edges(&tris, |p| p.map(f64::to_bits)), 0);
}
