//! Wire EDM programs (#28): a skim with one wrong depth in a narrow slot, and a skim that is moved or
//! turned as a whole.
//! Provenance: our own programs; the codes from data/ncfacts/sodick-edm.jsonl.

mod wire_common;

use nc2sc_sheet::{Config, Report};
use wire_common::*;

fn told(r: &Report) -> bool {
    errors(r).contains(&"skim-order")
}

/// A contour through these points, from the start hole at X0 Y0.
fn pass(c: &str, h: &str, pts: &[[f64; 2]]) -> String {
    let mut out = format!("{c}\n{h}\n");
    for p in pts.iter().chain(&pts[..1]) {
        out += &format!("G01 X{:.4} Y{:.4}\n", p[0], p[1]);
    }
    out + "G40 X0. Y0.\n"
}

/// The first pass, a stop, and the skim; then the same with a new wire for the skim.
fn both(first: &[[f64; 2]], skim: &[[f64; 2]], cfg: &Config) -> [Report; 2] {
    let text = format!(
        "G00 X0. Y0.\nT91\n{}M00\n{}",
        pass("C001", "G41 H001", first),
        pass("C002", "G41 H002", skim)
    );
    let new = text.replace("M00\n", "T90\nM00\nT91\n");
    [go_with(&text, cfg), go_with(&new, cfg)]
}

fn check(first: &[[f64; 2]], skim: &[[f64; 2]], wrong: bool, name: &str) {
    let mut wide = config();
    wide.wire.kerfs = [(1, 0.33), (2, 0.29)].into();
    for (n, cfg) in [config(), wide].iter().enumerate() {
        // A right skim both ways with each kerf, a wrong one once with each.
        let all = both(first, skim, cfg).into_iter().enumerate();
        for (_, r) in all.filter(|(k, _)| !wrong || *k == n) {
            assert_eq!(told(&r), wrong, "{name}: {:?}", r.issues);
            assert_eq!(errors(&r).is_empty(), !wrong, "{name}: {:?}", r.issues);
        }
    }
}

/// A die of 16 by 16 mm with a slot `w` wide in its upper edge, up to `y`.
fn slotted(w: f64, y: f64) -> Vec<[f64; 2]> {
    let h = w / 2.0;
    vec![
        [8.0, 0.0],
        [8.0, 8.0],
        [h, 8.0],
        [h, y],
        [-h, y],
        [-h, 8.0],
        [-8.0, 8.0],
        [-8.0, -8.0],
        [8.0, -8.0],
    ]
}

#[test]
fn a_skim_with_a_wrong_depth_in_a_narrow_slot_is_refused() {
    for w in [0.6, 0.8, 1.0, 1.1, 1.2, 1.5, 2.0, 3.0] {
        let first = slotted(w, 11.0);
        check(&first, &first, false, &format!("slot {w}"));
        for off in [
            -2.0, -1.0, -0.5, -0.1, -0.05, 0.05, 0.1, 0.45, 0.5, 1.0, 5.0,
        ] {
            let name = format!("slot {w}, {off} off");
            check(&first, &slotted(w, 11.0 + off), true, &name);
        }
    }
}

/// A punch of 20 by 20 mm on a tab, with a slot of 1 mm in its lower edge, skimmed back up to `y`.
fn punch_with_slot(y: &str) -> Report {
    go(&format!(
        "G00 X-5. Y10.\nT91\nC001\nG41 H001\nG01 X0. Y10.\nY20.\nX20.\nY0.\nX10.5\nY3.\nX9.5\nY0.\nX0.\nY8.\n\
         G40 X-5.\nC002\nG42 H002\nG01 X0. Y8.\nY0.\nX9.5\nY{y}\nX10.5\nY0.\nX20.\nY20.\nX0.\nY10.\nG40 X-5.\n\
         M00\nC001\nG42 H001\nG01 X0. Y11.\nY7.\nG40 X-5.\n"
    ))
}

#[test]
fn a_skim_of_a_punch_with_a_wrong_slot_is_refused() {
    let r = punch_with_slot("3.");
    assert!(!told(&r) && errors(&r).is_empty(), "{:?}", r.issues);
    for y in ["2.", "2.9", "3.1", "3.3", "4.", "5."] {
        let r = punch_with_slot(y);
        assert!(told(&r), "{y}: {:?}", r.issues);
    }
}

/// G91, and one wrong word in the lead of the skim moves all of it.
#[test]
fn a_round_skim_that_is_moved_as_a_whole_is_refused() {
    let round = |c: &str, h: &str, x: &str| {
        format!("{c}\nG41 {h}\nG01 X{x}\nG03 X-12. I-6. J0.\nX12. I6. J0.\nG40 G01 X-6.\n")
    };
    let two = |x: &str| {
        go(&format!(
            "G00 X0. Y0.\nT91\nG91\n{}M00\n{}G90\n",
            round("C001", "H001", "6."),
            round("C002", "H002", x)
        ))
    };
    clean(&two("6."));
    for x in ["5.7", "5.9", "6.05", "6.1", "6.2", "6.3", "6.4", "6.5"] {
        let r = two(x);
        assert!(told(&r), "{x}: {:?}", r.issues);
    }
}

fn shapes() -> [(&'static str, Vec<[f64; 2]>); 4] {
    let star = (0..10).map(|k| {
        let (a, r) = (36.0_f64 * f64::from(k), if k % 2 == 0 { 9.0 } else { 4.0 });
        [r * a.to_radians().cos(), r * a.to_radians().sin()]
    });
    let diamond = vec![[4.0, 4.0], [0.0, 8.0], [-8.0, 0.0], [0.0, -8.0], [8.0, 0.0]];
    let ell = vec![
        [8.0, 0.0],
        [8.0, 3.0],
        [3.0, 3.0],
        [3.0, 8.0],
        [-4.0, 8.0],
        [-4.0, -4.0],
        [8.0, -4.0],
    ];
    let square = vec![
        [8.0, 0.0],
        [8.0, 8.0],
        [-8.0, 8.0],
        [-8.0, -8.0],
        [8.0, -8.0],
    ];
    [
        ("square", square),
        ("L", ell),
        ("diamond", diamond),
        ("star", star.collect()),
    ]
}

#[test]
fn a_skim_that_is_moved_or_turned_is_refused() {
    for (name, first) in shapes() {
        check(&first, &first, false, name);
        for by in [
            [0.05, 0.05],
            [0.1, -0.1],
            [0.25, 0.25],
            [0.2, 0.0],
            [0.0, -0.1],
        ] {
            let skim: Vec<_> = first.iter().map(|p| [p[0] + by[0], p[1] + by[1]]).collect();
            check(&first, &skim, true, &format!("{name} moved {by:?}"));
        }
        for turn in [1.0_f64, 2.0, 3.0] {
            let (s, c) = turn.to_radians().sin_cos();
            let skim: Vec<_> = first
                .iter()
                .map(|p| [p[0] * c - p[1] * s, p[0] * s + p[1] * c])
                .collect();
            check(&first, &skim, true, &format!("{name} turned {turn}"));
        }
    }
}

/// Stock that is the same on every side cannot be told from wrong sizes.
#[test]
fn a_skim_with_another_size_is_refused() {
    let first = &shapes()[0].1;
    for by in [0.8, 0.99, 0.995, 1.0025, 1.005, 1.02, 1.3] {
        let skim: Vec<_> = first.iter().map(|p| [p[0] * by, p[1] * by]).collect();
        check(first, &skim, true, &format!("times {by}"));
    }
}
