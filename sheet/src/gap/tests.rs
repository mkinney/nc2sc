//! Tests of the paths that nearly close. Provenance: our own shapes.

use std::f64::consts::TAU;

use super::*;

fn at(pts: &[P]) -> Option<f64> {
    let sheet = Metal {
        piece: 0,
        held: true,
        part: false,
    };
    let found = bridge(&Path::plain(pts), 1.0, 0.7, &BTreeMap::new(), &[], |_| {
        Some(sheet)
    });
    assert!(found.scrap.is_empty());
    found.holds.map(|r| r.gap)
}

/// A clockwise outline with a lead-in, whose last side stops at `x`, and then a lead-out.
fn outline(x: f64) -> Vec<P> {
    vec![
        [20.0, 40.0],
        [20.0, 30.0],
        [40.0, 30.0],
        [40.0, 0.0],
        [0.0, 0.0],
        [0.0, 30.0],
        [x, 30.0],
        [10.0, 40.0],
    ]
}

#[test]
fn a_missed_end_between_the_leads_is_a_bridge() {
    assert_eq!(at(&outline(18.0)), Some(2.0));
    let mut back = outline(18.0);
    back.reverse();
    assert_eq!(at(&back), Some(2.0));
    // Closed, open on purpose, and with the bridge cut away by a different cut.
    assert_eq!(at(&outline(20.0)), None);
    assert_eq!(at(&outline(19.5)), None);
    assert_eq!(at(&outline(10.0)), None);
    assert_eq!(
        bridge(
            &Path::plain(&outline(18.0)),
            1.0,
            0.7,
            &BTreeMap::new(),
            &[],
            |_| None
        )
        .holds,
        None
    );
}

#[test]
fn a_missed_end_at_a_corner_or_in_a_circle_is_a_bridge() {
    // The start is a corner, and the last side stops 2 mm before it.
    let corner = [
        [-5.0, -5.0],
        [0.0, 0.0],
        [0.0, 30.0],
        [40.0, 30.0],
        [40.0, 0.0],
        [2.0, 0.0],
        [2.0, -8.0],
    ];
    assert_eq!(at(&corner), Some(2.0));
    for radius in [4.0, 10.0, 50.0] {
        // About 2 mm are missing, with a lead-in and a lead-out from the middle.
        let turn = TAU - 2.0 / radius;
        let mut p: Vec<P> = vec![[0.0, 0.0]];
        for k in 0..=400 {
            let w = turn * f64::from(k) / 400.0;
            p.push([radius * w.cos(), radius * w.sin()]);
        }
        p.push([0.5 * radius, -0.3 * radius]);
        let gap = at(&p).unwrap();
        assert!((1.9..=2.0).contains(&gap), "{radius}: {gap}");
    }
}

#[test]
fn a_flat_lead_in_beside_a_missed_end_does_not_hide_it() {
    // The last side stops 4 mm short, and the lead-in comes over it at 20 to 90 degrees.
    for degrees in [20.0_f64, 30.0, 45.0, 90.0] {
        let (s, c) = degrees.to_radians().sin_cos();
        let mut p = outline(16.0);
        p[0] = [20.0 - 12.0 * c, 30.0 + 12.0 * s];
        p[7] = [16.0, 22.0];
        assert!(at(&p).is_some(), "{degrees}");
    }
}

#[test]
fn slots_on_purpose_are_no_bridge() {
    // A U and a zigzag with sides 3 mm apart, with leads.
    let u = [
        [-9.0, -9.0],
        [0.0, 0.0],
        [60.0, 0.0],
        [60.0, 3.0],
        [0.0, 3.0],
        [-9.0, 12.0],
    ];
    assert_eq!(at(&u), None);
    // The tongue is wider at its tip.
    for wider in [1.0, 2.0, 5.0] {
        let mut u = u;
        u[2][1] = -wider;
        u[3][1] = 3.0 + wider;
        assert_eq!(at(&u), None, "{wider}");
    }
    let mut zigzag = vec![[-9.0, -9.0]];
    for k in 0..6 {
        let sides = if k % 2 == 1 { [60.0, 0.0] } else { [0.0, 60.0] };
        zigzag.extend(sides.map(|x| [x, 3.0 * f64::from(k)]));
    }
    zigzag.push([-9.0, 30.0]);
    assert_eq!(at(&zigzag), None);
    // A straight slot whose leads are both on one side.
    assert_eq!(
        at(&[[0.0, 8.0], [3.0, 0.0], [15.0, 0.0], [18.0, 8.0]]),
        None
    );
}

#[test]
fn a_spiral_is_no_bridge() {
    for (inner, turns) in [
        (12.0, 1.0),
        (12.0, 1.02),
        (12.0, 1.05),
        (12.0, 1.15),
        (12.0, 1.25),
        (10.0, 2.0),
        (12.0, 3.3),
        (20.0, 5.0),
    ] {
        let mut p: Vec<P> = vec![[0.0, 0.0]];
        for k in 0..=400 {
            let w = TAU * turns * f64::from(k) / 400.0;
            let r = inner + 3.0 * w / TAU;
            p.push([r * w.cos(), r * w.sin()]);
        }
        assert_eq!(at(&p), None, "{inner} {turns}");
        p.push([30.0, 30.0]);
        assert_eq!(at(&p), None, "{inner} {turns}, with a lead-out");
    }
    // From the outside in, 1.95 turns 1.8 mm apart: the ends are two turns apart.
    let mut p: Vec<P> = vec![[24.0, 4.0]];
    for k in 0..=300 {
        let left = 1.95 * (1.0 - f64::from(k) / 300.0);
        let r = 8.5 + 1.85 * left;
        p.push([r * (TAU * left).cos(), r * (TAU * left).sin()]);
    }
    p.push([0.0, 0.0]);
    assert_eq!(at(&p), None);
    // Square ones: each side is 3 mm further out than the one a turn before it.
    for corners in [6_u8, 7, 14] {
        let mut p = vec![[0.0, 0.0]];
        for k in 0..corners {
            let r = 12.0 + 0.75 * f64::from(k);
            p.push([[r, -r], [r, r], [-r, r], [-r, -r]][usize::from(k) % 4]);
        }
        assert_eq!(at(&p), None, "{corners}");
    }
}
