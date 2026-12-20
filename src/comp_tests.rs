//! The offset geometry of cutter compensation. Provenance: our own tests, with values worked by
//! hand (#1).

use std::f64::consts::{FRAC_PI_2, PI, TAU};

use super::*;

fn line(a: P2, b: P2) -> Path {
    Path::Line { a, b }
}

/// An arc of a true circle about `c`.
fn arc(c: P2, r: f64, a0: f64, sweep: f64) -> Path {
    let (r0, r1) = (r, r);
    Path::Arc {
        c,
        r0,
        r1,
        a0,
        sweep,
    }
}

fn near(a: P2, b: P2) -> bool {
    dist(a, b) < 1e-9
}

/// The joint of two programmed elements, with their offsets.
fn joined(prev: &Path, next: &Path, side: Side, r: f64) -> Result<(Joint, Path, Path), String> {
    let (po, no) = (prev.offset(side, r)?, next.offset(side, r)?);
    Ok((joint(prev, next, side, r, &po, &no)?, po, no))
}

#[test]
fn a_line_moves_to_its_left_for_g41_and_to_its_right_for_g42() {
    // Travel along +X: the left is +Y.
    let l = line([0.0, 0.0], [10.0, 0.0]);
    assert_eq!(l.offset(Side::Left, 3.0), Ok(line([0.0, 3.0], [10.0, 3.0])));
    assert_eq!(
        l.offset(Side::Right, 3.0),
        Ok(line([0.0, -3.0], [10.0, -3.0]))
    );
    // Travel along -Y: the left is +X.
    let down = line([0.0, 5.0], [0.0, 0.0])
        .offset(Side::Left, 2.0)
        .unwrap();
    assert!(near(down.start(), [2.0, 5.0]) && near(down.end(), [2.0, 0.0]));
    assert!(
        line([1.0, 1.0], [1.0, 1.0])
            .offset(Side::Left, 1.0)
            .is_err()
    );
}

#[test]
fn an_arc_keeps_its_centre_and_changes_its_radius() {
    let radius = |p: Path| match p {
        Path::Arc { c, r0, r1, .. } => (c, r0, r1),
        Path::Line { .. } => panic!("an arc"),
    };
    // Counter-clockwise: the centre is on the left, so G41 is inside.
    let ccw = arc([1.0, 2.0], 10.0, 0.0, PI);
    assert_eq!(
        radius(ccw.offset(Side::Left, 3.0).unwrap()),
        ([1.0, 2.0], 7.0, 7.0)
    );
    assert_eq!(radius(ccw.offset(Side::Right, 3.0).unwrap()).1, 13.0);
    // Clockwise: the other way round.
    let cw = arc([1.0, 2.0], 10.0, 0.0, -PI);
    assert_eq!(radius(cw.offset(Side::Left, 3.0).unwrap()).1, 13.0);
    assert_eq!(radius(cw.offset(Side::Right, 3.0).unwrap()).1, 7.0);
    // The offset starts beside the start, on the same ray from the centre.
    let o = ccw.offset(Side::Left, 3.0).unwrap();
    assert!(near(o.start(), [8.0, 2.0]) && near(o.end(), [-6.0, 2.0]));
}

#[test]
fn an_inside_arc_not_larger_than_the_tool_is_refused() {
    let ccw = arc([0.0, 0.0], 3.0, 0.0, PI);
    for r in [3.0, 3.5] {
        let e = ccw.offset(Side::Left, r).unwrap_err();
        assert!(e.contains("inside arc") && e.contains("gouge"), "{e}");
    }
    assert!(ccw.offset(Side::Left, 2.9).is_ok());
    // On the outside any radius fits.
    assert!(ccw.offset(Side::Right, 50.0).is_ok());
    assert!(
        arc([0.0, 0.0], 3.0, 0.0, -PI)
            .offset(Side::Left, 50.0)
            .is_ok()
    );
}

#[test]
fn an_outside_corner_is_an_arc_about_the_corner() {
    // Along +X, then a right turn to -Y, tool on the left: the outside of the corner (10, 0).
    let (a, b) = (
        line([0.0, 0.0], [10.0, 0.0]),
        line([10.0, 0.0], [10.0, -10.0]),
    );
    let (j, po, no) = joined(&a, &b, Side::Left, 3.0).unwrap();
    let Joint::Round(round) = j else {
        panic!("{j:?}");
    };
    let Path::Arc {
        c, r0, r1, sweep, ..
    } = round
    else {
        panic!("an arc");
    };
    assert_eq!((c, r0, r1), ([10.0, 0.0], 3.0, 3.0));
    // Clockwise by a quarter, from the end of the first offset to the start of the second.
    assert!((sweep + FRAC_PI_2).abs() < 1e-12);
    assert!(near(round.start(), po.end()) && near(round.start(), [10.0, 3.0]));
    assert!(near(round.end(), no.start()) && near(round.end(), [13.0, 0.0]));
    // Half way, the tool is still the radius from the corner.
    assert!((dist(round.point(0.5), [10.0, 0.0]) - 3.0).abs() < 1e-12);
    // The mirror: a left turn with the tool on the right.
    let up = line([10.0, 0.0], [10.0, 10.0]);
    let (j, ..) = joined(&a, &up, Side::Right, 3.0).unwrap();
    assert!(
        matches!(j, Joint::Round(Path::Arc { sweep, .. }) if (sweep - FRAC_PI_2).abs() < 1e-12)
    );
}

#[test]
fn an_inside_corner_is_where_the_offsets_cross() {
    // Along +X, then a left turn to +Y, tool on the left: the inside of the corner (10, 0).
    let (a, b) = (
        line([0.0, 0.0], [10.0, 0.0]),
        line([10.0, 0.0], [10.0, 10.0]),
    );
    let (j, po, no) = joined(&a, &b, Side::Left, 3.0).unwrap();
    let Joint::Meet { ta, tb } = j else {
        panic!("{j:?}");
    };
    assert!(near(po.point(ta), [7.0, 3.0]) && near(no.point(tb), [7.0, 3.0]));
    assert!((ta - 0.7).abs() < 1e-12 && (tb - 0.3).abs() < 1e-12);
    // A sharp inside corner of 45 degrees: the crossing is r / tan(22.5 deg) before the corner.
    let back = line([10.0, 0.0], [0.0, 10.0]);
    let (j, po, _) = joined(&a, &back, Side::Left, 1.0).unwrap();
    let Joint::Meet { ta, .. } = j else {
        panic!("{j:?}");
    };
    let before = 1.0 / (PI / 8.0).tan();
    assert!(near(po.point(ta), [10.0 - before, 1.0]));
}

#[test]
fn an_inside_corner_with_no_room_is_refused() {
    // The second move is 2 mm long: a 3 mm radius does not fit in the corner.
    let (a, b) = (
        line([0.0, 0.0], [10.0, 0.0]),
        line([10.0, 0.0], [10.0, 2.0]),
    );
    let e = joined(&a, &b, Side::Left, 3.0).unwrap_err();
    assert!(e.contains("inside corner") && e.contains("gouge"), "{e}");
    assert!(joined(&a, &b, Side::Left, 1.0).is_ok());
    // The same corner from the outside has room for any radius.
    assert!(joined(&a, &b, Side::Right, 3.0).is_ok());
}

#[test]
fn a_line_and_an_arc_cross_at_the_radius_from_both() {
    // Along +X to (10, 0), then counter-clockwise about (10, 10) from its lowest point: tangent.
    let a = line([0.0, 0.0], [10.0, 0.0]);
    let tangent = arc([10.0, 10.0], 10.0, -FRAC_PI_2, FRAC_PI_2);
    let (j, po, no) = joined(&a, &tangent, Side::Left, 3.0).unwrap();
    assert_eq!(j, Joint::Meet { ta: 1.0, tb: 0.0 });
    assert!(near(po.end(), no.start()));
    // Entered at an angle: the arc about (6, 3) of radius 5 also starts at (10, 0), and heads 53
    // degrees to the left of +X.
    let c = [6.0, 3.0];
    let steep = arc(c, 5.0, (-3.0f64).atan2(4.0), 1.0);
    assert!(near(steep.start(), [10.0, 0.0]));
    let (j, po, no) = joined(&a, &steep, Side::Left, 2.0).unwrap();
    let Joint::Meet { ta, tb } = j else {
        panic!("{j:?}");
    };
    let p = po.point(ta);
    assert!(near(p, no.point(tb)));
    // 2 mm above the line, and 5 - 2 mm from the arc's centre.
    assert!((p[1] - 2.0).abs() < 1e-9 && (dist(p, c) - 3.0).abs() < 1e-9);
    assert!(ta > 0.0 && ta < 1.0 && tb > 0.0 && tb < 1.0);
    // Arc to arc: tangent, and then at a corner of a quarter turn.
    let first = arc([0.0, 0.0], 10.0, -0.5, 0.5);
    let second = arc([4.0, 0.0], 6.0, 0.0, 1.0);
    assert!(near(first.end(), second.start()));
    assert_eq!(
        joined(&first, &second, Side::Left, 1.0).unwrap().0,
        Joint::Meet { ta: 1.0, tb: 0.0 }
    );
    let second = arc([10.0, -6.0], 6.0, FRAC_PI_2, 1.0);
    let (j, po, no) = joined(&first, &second, Side::Left, 1.0).unwrap();
    let Joint::Meet { ta, tb } = j else {
        panic!("{j:?}");
    };
    let p = po.point(ta);
    assert!(near(p, no.point(tb)));
    assert!((dist(p, [0.0, 0.0]) - 9.0).abs() < 1e-9 && (dist(p, [10.0, -6.0]) - 5.0).abs() < 1e-9);
}

#[test]
fn a_path_that_turns_back_is_refused() {
    let (a, b) = (line([0.0, 0.0], [10.0, 0.0]), line([10.0, 0.0], [0.0, 0.0]));
    for side in [Side::Left, Side::Right] {
        let e = joined(&a, &b, side, 1.0).unwrap_err();
        assert!(e.contains("turns back"), "{e}");
    }
}

#[test]
fn a_point_on_a_full_circle_is_its_start_or_its_end() {
    let full = arc([0.0, 0.0], 5.0, 0.0, TAU);
    assert_eq!(full.param([5.0, 0.0], false), Some(0.0));
    assert_eq!(full.param([5.0, 0.0], true), Some(1.0));
    assert_eq!(full.param([-5.0, 0.0], false), Some(0.5));
    // Clockwise, and less than a turn: a point past the end is off the arc.
    let cw = arc([0.0, 0.0], 5.0, 0.0, -PI);
    assert!((cw.param([0.0, -5.0], true).unwrap() - 0.5).abs() < 1e-12);
    assert_eq!(cw.param([0.0, 5.0], true), None);
    let l = line([0.0, 0.0], [10.0, 0.0]);
    assert_eq!(l.param([2.5, 0.0], true), Some(0.25));
    assert_eq!(l.param([10.5, 0.0], true), None);
}
