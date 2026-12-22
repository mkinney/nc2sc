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
    // The SolidCraft design has four decimals.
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
fn the_material_decides_what_is_cut_through_not_its_rounded_top() {
    // The bottom is no whole number of rounding steps, so the rounded top is nearer or farther.
    for (bottom, top, stays) in [
        (-19.0504, -19.0496, true),
        (-19.0506, -19.0503, false),
        (-19.0504, -19.0500, false),
        (-19.0496, -19.0490, true),
        (-0.0010, -0.00049, true),
        (0.0, 0.0006, true),
    ] {
        let d = grid(1, 1, bottom, 1.0, vec![top]);
        check(&d);
        let m = mesh::part(&d, QUANT);
        assert_eq!(!m.t.is_empty(), stays, "{bottom} to {top}");
        let high = m.v.iter().map(|p| p[2]).fold(bottom, f64::max);
        assert!((high - top).abs() <= QUANT, "{bottom} to {top}: {high}");
    }
}

#[test]
fn without_a_rounding_step_the_tops_are_exact() {
    for quant in [0.0, -0.001, f64::NAN] {
        for bottom in [0.0, -19.0504, 40_000.0] {
            // One column, with material and without.
            let one = mesh::part(&grid(1, 1, bottom, 1.0, vec![bottom + 1.0]), quant);
            assert_eq!(one.t.len(), 12, "{quant} from {bottom}");
            assert!((volume(&triangles(&one)) - 1.0).abs() < 1e-6);
            let none = mesh::part(&grid(1, 1, bottom, 1.0, vec![bottom]), quant);
            assert!(none.t.is_empty() && none.v.is_empty());
            // Tops nearer than a usual step stay apart, and a thin film stays.
            let h = [1.0, 1.0003, 0.0002, 0.0].map(|z| bottom + z).to_vec();
            let m = mesh::part(&grid(2, 2, bottom, 1.0, h.clone()), quant);
            let bits = |p: [f64; 3]| p.map(|v| (v + 0.0).to_bits());
            assert_eq!(open_edges(&triangles(&m), bits), 0, "{quant} from {bottom}");
            for z in &h {
                assert!(m.v.iter().any(|p| p[2] == *z), "{quant}: no top at {z}");
            }
            assert!(m.v.iter().all(|p| h.contains(&p[2])));
        }
    }
}

#[test]
fn the_stl_is_closed_far_from_zero() {
    let stl_open = |d: &Dexel| {
        let m = mesh::part(d, QUANT);
        // Each grid has material of 0.0006 mm or more somewhere, which is never dropped.
        assert!(!m.t.is_empty(), "{:?} from {}", d.h, d.bottom);
        let tris = model::read_stl(&write::stl(&m)).unwrap().tris;
        open_edges(&tris, |p| p.map(f64::to_bits))
    };
    for far in [40_000.0, -40_000.0, 65_535.0, 262_143.0, 1e6 - 4.0] {
        for bottom in [0.0, far] {
            // The finest cell that is taken there, and a usual one.
            let size = f64::abs(far) as f32 + 4.0;
            let finest = 8.0 * f64::from(size.next_up() - size);
            for cell in [finest, 1.0] {
                for n in 1..5usize.pow(4) {
                    let h = [n % 5, n / 5 % 5, n / 25 % 5, n / 125]
                        .map(|k| bottom + [0.0, 0.0006, 1.0, 1.0011, 3.0][k])
                        .to_vec();
                    let stock = Stock {
                        min: [far, far, bottom],
                        max: [far + 1.5 * cell, far + 1.5 * cell, bottom + 3.0],
                    };
                    let mut d = Dexel::new(&stock, cell).unwrap();
                    d.h = h;
                    assert_eq!(stl_open(&d), 0, "{far} {bottom} {cell} {:?}", d.h);
                }
            }
        }
    }
}

#[test]
fn material_that_an_stl_can_hold_stays_far_from_zero_in_z() {
    // Neighbouring STL numbers, both exact (0.00390625 mm apart at 40,000 mm).
    for (bottom, top) in [(40_000.0, 40_000.00390625), (-40_000.0, -39_999.99609375)] {
        let m = mesh::part(&grid(1, 1, bottom, 1.0, vec![top]), QUANT);
        let tris = model::read_stl(&write::stl(&m)).unwrap().tris;
        assert_eq!(tris.len(), 12, "{bottom} to {top}");
        assert_eq!(open_edges(&tris, |p| p.map(f64::to_bits)), 0);
        let high = tris.iter().flatten().map(|p| p[2]).fold(bottom, f64::max);
        assert_eq!(high, top);
    }
    // Material thinner than one STL step is one step high; under 0.0005 mm it is cut through.
    for (material, high) in [(0.0006, 40_000.00390625), (0.0004, 40_000.0)] {
        let d = grid(1, 1, 40_000.0, 1.0, vec![40_000.0 + material]);
        let m = mesh::part(&d, QUANT);
        let top = m.v.iter().map(|p| p[2]).fold(40_000.0, f64::max);
        assert_eq!(top, high, "{material}");
    }
    // A tall stock with its bottom near zero: the top stays clear of the bottom at four decimals.
    let mut d = grid(1, 1, 0.99999, 1.0, vec![1.000495]);
    d.top = 5_000.0;
    check(&d);
}

/// The triangles of a 3MF package of ours, whose files are stored without compression.
fn read_3mf(bytes: &[u8]) -> Vec<[[f64; 3]; 3]> {
    let text = String::from_utf8_lossy(bytes);
    let values = |tag: &str| -> Vec<[f64; 3]> {
        (text.split(tag).skip(1))
            .map(|t| {
                let mut quoted = t.split('"').skip(1).step_by(2);
                [(); 3].map(|()| quoted.next().unwrap().parse().unwrap())
            })
            .collect()
    };
    let v = values("<vertex ");
    (values("<triangle ").iter())
        .map(|t| t.map(|i| v[i as usize]))
        .collect()
}

#[test]
fn the_3mf_is_closed_at_any_cell() {
    for (origin, cell) in [
        (0.0, 0.000021),
        (0.0, 0.000003),
        (-0.1, 0.0001),
        (-0.1, 0.037),
        (40_000.0, 0.03125),
    ] {
        for h in [[0.0, -1.0, -1.0, 0.0], [-1.0, 0.0, 0.5, -1.0]] {
            let stock = Stock {
                min: [origin, origin, -1.0],
                max: [origin + 1.5 * cell, origin + 1.5 * cell, 1.0],
            };
            let mut d = Dexel::new(&stock, cell).unwrap();
            d.h = h.to_vec();
            let m = mesh::part(&d, QUANT);
            let tris = read_3mf(&write::three_mf(&m).unwrap());
            assert_eq!(tris.len(), m.t.len());
            let open = open_edges(&tris, |p| p.map(f64::to_bits));
            assert_eq!(open, 0, "{cell} at {origin}: {h:?}");
        }
    }
}

#[test]
fn cells_too_fine_for_the_stl_are_refused() {
    let at = |x: f64, cell: f64| {
        let stock = Stock {
            min: [x, 0.0, 0.0],
            max: [x + 2.0, 2.0, 1.0],
        };
        Dexel::new(&stock, cell)
    };
    assert!(at(0.0, 0.01).is_ok());
    assert!(at(39_300.0, 0.05).is_ok());
    let e = at(40_000.0, 0.02).unwrap_err();
    assert!(e.contains("--res of 0.03125 or more"), "{e}");
    assert!(at(40_000.0, 0.03125).is_ok());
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
