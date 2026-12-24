//! Wire EDM programs (#28): dies of several shapes that begin at a corner or in the middle of an edge,
//! alone and with skims, and passes that do only a part of an earlier contour.
//! Provenance: our own programs; the codes from data/ncfacts/sodick-edm.jsonl.

mod wire_common;

use nc2sc_sheet::Report;
use wire_common::*;

type Path = Vec<[f64; 2]>;

fn at(p: [f64; 2]) -> String {
    format!("X{:.4} Y{:.4}\n", p[0], p[1])
}

/// Corners at the radii `r` in turn.
fn wheel(n: usize, r: [f64; 2]) -> Path {
    let corner = |k: usize| {
        let a = std::f64::consts::TAU * k as f64 / n as f64 + 0.1;
        [r[k % 2] * a.cos(), r[k % 2] * a.sin()]
    };
    (0..n).map(corner).collect()
}

/// Round the shape from the corner `from`, or from the middle of the edge after it.
fn round(v: &Path, from: usize, middle: bool) -> Path {
    let n = v.len();
    let mut out: Path = (0..=n).map(|k| v[(from + k) % n]).collect();
    if middle {
        let m = [0, 1].map(|k| (out[0][k] + out[1][k]) / 2.0);
        out.remove(0);
        out.insert(0, m);
        out.push(m);
    }
    out
}

/// A first pass and `skims` skims after stops, each the other way round than the one before.
fn die(v: &Path, hole: [f64; 2], from: usize, middle: bool, skims: usize) -> Report {
    let mut path = round(v, from, middle);
    let mut text = format!("G00 {}T91\n", at(hole));
    for k in 0..=skims {
        let (n, side) = (k + 1, ["G41", "G42"][k % 2]);
        let body: String = path.iter().map(|p| at(*p)).collect();
        let stop = if k > 0 { "M00\n" } else { "" };
        text += &format!("{stop}C00{n}\n{side} H00{n}\nG01 {body}G40 {}", at(hole));
        path.reverse();
    }
    go(&text)
}

#[test]
fn a_die_begins_at_any_corner_or_edge() {
    let ell = [
        [10., 0.],
        [0., 0.],
        [0., 10.],
        [-8., 10.],
        [-8., -8.],
        [10., -8.],
    ];
    let shapes = [
        (wheel(3, [10.0; 2]), [0.5, -0.3]),
        (wheel(6, [9.0; 2]), [0.5, 0.3]),
        (wheel(10, [12.0, 6.0]), [0.2, 0.1]),
        // The teeth of a gear: the wire makes an arc round each inner corner.
        (wheel(48, [10.0, 8.5]), [0.0, 0.0]),
        (ell.to_vec(), [-4.0, -4.0]),
    ];
    for (v, hole) in &shapes {
        for from in (0..v.len()).step_by((v.len() / 2).max(1)) {
            for middle in [true, false] {
                for skims in [0, 2] {
                    let r = die(v, *hole, from, middle, skims);
                    let all = (errors(&r), warnings(&r));
                    let what = format!("{} corners, {from} {middle} {skims}", v.len());
                    assert_eq!(all, (vec![], vec![]), "{what}: {:?}", r.issues);
                }
            }
        }
    }
}

/// From an outside corner the lead goes over the corner of the part: it cuts 0.06 mm off, worked out by
/// hand, and no more.
#[test]
fn a_lead_over_an_outside_corner_is_a_warning_with_its_depth() {
    let tee = [
        [-4., 4.],
        [-4., -10.],
        [4., -10.],
        [4., 4.],
        [12., 4.],
        [12., 10.],
        [-12., 10.],
        [-12., 4.],
    ];
    let r = die(&tee.to_vec(), [0.0, 0.0], 0, false, 0);
    assert_eq!(errors(&r), Vec::<&str>::new(), "{:?}", r.issues);
    let told = r.issues.iter().find(|i| i.rule == "lead-out-in-part");
    assert!(told.unwrap().text.contains("0.06 mm"), "{:?}", r.issues);
}

/// The skim of a slot goes 4 mm too far at one corner: its line there is far from being parallel.
#[test]
fn a_skim_with_a_corner_too_far_out_is_told() {
    let slot = |x: f64| {
        format!(
            "G00 X3. Y.2\nT91\nC001\nG41 H001\nG01 X0. Y1.\nX-10.\nY-1.\nX10.\nY1.\nX0.\nG40 X3. Y.2\n\
             M00\nC002\nG41 H002\nG01 X0. Y1.\nX-10.\nY-1.\nX10.\nX{x:.1} Y1.\nX0.\nG40 X3. Y.2\n"
        )
    };
    clean(&go(&slot(10.0)));
    let r = go(&slot(14.0));
    assert!(warnings(&r).contains(&"skim-order"), "{:?}", r.issues);
}

/// Only a part of the contour again, or a larger opening after a smaller one: no wrong coordinate.
#[test]
fn a_pass_that_is_no_whole_skim_is_not_told() {
    let first = opening(0.0, "G41") + "M00\nC002\n";
    for text in [
        // One edge, two edges, and three.
        "G41 H002\nG01 X4. Y5.\nX-4.\nG40 X0. Y0.\n",
        "G41 H002\nG01 X4. Y5.\nX-5.\nY-4.\nG40 X0. Y0.\n",
        "G41 H002\nG01 X4. Y5.\nX-5.\nY-5.\nX4.\nG40 X0. Y0.\n",
        // The next size, all round.
        "G41 H001\nG01 X8. Y0.\nY8.\nX-8.\nY-8.\nX8.\nY0.\nG40 X0.\n",
    ] {
        let r = go(&(first.clone() + text));
        let told = r
            .issues
            .iter()
            .find(|i| i.text.contains("goes round the contour"));
        assert!(told.is_none(), "{text}: {told:?}");
        assert_eq!(errors(&r), Vec::<&str>::new(), "{text}: {:?}", r.issues);
    }
}
