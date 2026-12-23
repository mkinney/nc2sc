//! `--rebuild` of a program with cutter compensation (#1 with #75): the arcs of the tool centre stay
//! whole, so a feature has true arcs with the programmed sizes, not the chords of the simulation.
//! Provenance: programs and expected values written by us for these tests.

mod common;

use common::config;
use gcode_sim::rebuild::outline::Piece;
use gcode_sim::rebuild::{Kind, Rebuilt, rebuild};

const HEAD: &str = "G21 G90 G17\nT1 M6\nS8000 M3\nG0 Z5\n";

fn go(body: &str) -> Rebuilt {
    let cfg = config("linuxcnc");
    let o = gcode_sim::run(&format!("{HEAD}{body}"), "t.nc", None, &cfg).unwrap();
    assert_eq!(o.report.errors, 0, "{:?}", o.report.issues);
    let r = rebuild(&o, &cfg).unwrap();
    assert!(r.matches, "{:?}", r.check);
    r
}

#[test]
fn a_compensated_round_pocket_is_a_bore_of_its_programmed_size() {
    // The programmed wall is a circle of radius 5 about X0 Y0; the 6 mm tool runs at radius 2.
    let r = go("G0 X0 Y0\nG1 Z-2 F200\nG41 D1 G1 X5 Y0 F500\nG3 I-5\nG40 G1 X-2 Y0\nG0 Z5\nM30\n");
    let [f] = &r.floors[..] else {
        panic!("{:?}", r.floors)
    };
    assert_eq!(f.kind, Kind::Bore, "{:?}", f.outline);
    let [Piece::Circle { centre, radius }] = f.outline[..] else {
        panic!("{:?}", f.outline)
    };
    assert!((radius - 5.0).abs() < 1e-6, "{radius}");
    assert!(centre[0].hypot(centre[1]) < 1e-6, "{centre:?}");
}

#[test]
fn the_arc_about_an_outside_corner_is_one_arc() {
    // Round a 16 x 16 boss: the outer edge of the cut has a corner of radius 6 at each boss corner.
    let r = go(
        "G0 X-16 Y-16\nG1 Z-3 F200\nG41 D1 G1 X-8 Y-12 F500\nG1 Y8\nG1 X8\nG1 Y-8\nG1 X-12\nG40 G1 X-16 Y-16\nG0 Z5\nM30\n",
    );
    let arcs: Vec<([f64; 2], f64)> = r.floors[0]
        .outline
        .iter()
        .filter_map(|p| match p {
            Piece::Arc { centre, radius, .. } => Some((*centre, *radius)),
            _ => None,
        })
        .collect();
    for corner in [[-8.0, 8.0], [8.0, 8.0], [8.0, -8.0]] {
        let at = arcs.iter().filter(|(c, r)| {
            (c[0] - corner[0]).hypot(c[1] - corner[1]) < 1e-6 && (r - 6.0).abs() < 1e-6
        });
        assert_eq!(at.count(), 1, "{corner:?}: {arcs:?}");
    }
}
