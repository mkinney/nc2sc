//! A bar that is sawn off later (#208): `--cut-off` says where, and only the part before it is compared
//! with the model. The programs and the amounts are worked out by hand here.

mod common;

use common::bar::{START, go, setup, text};
use gcode_sim::model::Model;
use gcode_sim::rotary::{Bar, Indexed, Setup};

/// A slot 2 mm deep and 6 mm wide along the whole part, from beyond the free end (X0) to X-30: the
/// round end of the cutter goes to X-33, so it runs 13 mm past the part, which ends at X-20.
const SLOT: &str = "G0 X10. Y0.\nG0 Z8.\nG1 X-30. F300.\nG0 Z30.\n";

/// The square bar of 20 mm from X-20 to X0, with the slot when `slot` is true.
fn part(slot: bool) -> Model {
    if !slot {
        return common::block([-20.0, -10.0, -10.0], [0.0, 10.0, 10.0]);
    }
    // One closed solid: a U along X. The section, anticlockwise from X+.
    let yz = [
        [-10.0, -10.0],
        [10.0, -10.0],
        [10.0, 10.0],
        [3.0, 10.0],
        [3.0, 8.0],
        [-3.0, 8.0],
        [-3.0, 10.0],
        [-10.0, 10.0],
    ];
    // The section as triangles: left, right and the floor between them.
    let faces = [
        [0, 5, 6],
        [0, 6, 7],
        [0, 1, 4],
        [0, 4, 5],
        [1, 2, 3],
        [1, 3, 4],
    ];
    let at = |x: f64, k: usize| [x, yz[k][0], yz[k][1]];
    let mut tris = Vec::new();
    for [a, b, c] in faces {
        tris.push([at(0.0, a), at(0.0, b), at(0.0, c)]);
        tris.push([at(-20.0, a), at(-20.0, c), at(-20.0, b)]);
    }
    for k in 0..yz.len() {
        let n = (k + 1) % yz.len();
        tris.push([at(-20.0, k), at(-20.0, n), at(0.0, n)]);
        tris.push([at(-20.0, k), at(0.0, n), at(0.0, k)]);
    }
    Model::new(tris).unwrap()
}

fn cut(body: &str, cut_off: &[f64], model: &Model) -> Indexed {
    let given = Setup {
        cut_off: cut_off.to_vec(),
        ..setup(Bar::Square(20.0))
    };
    go("haas", &format!("{START}{body}M30\n"), &given, Some(model))
}

#[test]
fn a_cut_that_runs_on_into_the_bar_passes_when_it_is_sawn_off_there() {
    let model = part(true);
    // Without the option: the slot goes on past the part, where the model has nothing.
    let o = cut(SLOT, &[], &model);
    let d = o.report.deviation.as_ref().unwrap();
    assert!(!o.report.pass && d.undercut_columns > 0, "{d:?}");
    let o = cut(SLOT, &[-20.0], &model);
    let bar = o.report.bar.as_ref().unwrap();
    assert!(
        o.report.pass,
        "{:?} {:?}",
        o.report.issues, o.report.deviation
    );
    assert_eq!(bar.cut_off_x_mm, [-20.0]);
    assert_eq!(bar.compared_x_mm, Some([-20.0, 0.0]));
    assert!(text(&o, "cut-off").contains("from X-20 to X0 only"));
}

#[test]
fn a_fault_on_the_part_fails_with_a_cut_off_too() {
    // No slot at all: 2 mm are left on the part.
    let o = cut("G0 Z30.\n", &[-20.0], &part(true));
    let d = o.report.deviation.as_ref().unwrap();
    assert!(!o.report.pass && d.uncut_columns_over_tol > 0, "{d:?}");
    // A slot that the part does not have.
    let o = cut(SLOT, &[-20.0], &part(false));
    let d = o.report.deviation.as_ref().unwrap();
    assert!(!o.report.pass, "{d:?}");
    assert!((d.max_overcut.amount_mm - 2.0).abs() < 1e-6, "{d:?}");
    // The bar between the end of the part and a cut further on is still compared.
    let o = cut(SLOT, &[-25.0], &part(true));
    assert!(!o.report.pass, "{:?}", o.report.deviation);
}

#[test]
fn a_part_between_two_saw_cuts() {
    // The model is moved 10 mm along the bar, and the slot is cut over all of it.
    let mut model = part(true);
    model.place(1.0, [-10.0, 0.0, 0.0]);
    let o = cut(
        SLOT.replace("X-30.", "X-40.").as_str(),
        &[-10.0, -30.0],
        &model,
    );
    assert!(
        o.report.pass,
        "{:?} {:?}",
        o.report.issues, o.report.deviation
    );
    let bar = o.report.bar.as_ref().unwrap();
    assert_eq!(bar.compared_x_mm, Some([-30.0, -10.0]));
    // With one of them, the bar at the free end is still there.
    let o = cut(SLOT.replace("X-30.", "X-40.").as_str(), &[-30.0], &model);
    assert!(!o.report.pass);
}

#[test]
fn two_saw_cuts_on_one_side_of_the_part_are_told() {
    let idle = |o: &Indexed| {
        let all = o.report.issues.iter();
        all.filter(|i| i.rule == "cut-off-one-side").count()
    };
    // Both are at the left end of the part, in either order: X-20 is the one that counts.
    for cut_off in [[-20.0, -40.0], [-40.0, -20.0]] {
        let o = cut(SLOT, &cut_off, &part(true));
        assert!(text(&o, "cut-off-one-side").starts_with("X-40 "));
        assert_eq!(idle(&o), 1);
        let bar = o.report.bar.as_ref().unwrap();
        assert_eq!(bar.compared_x_mm, Some([-20.0, 0.0]));
        assert!(o.report.pass, "{:?}", o.report.issues);
    }
    // Both at the right end of a part from X-40 to X-20.
    let mut model = part(true);
    model.place(1.0, [-20.0, 0.0, 0.0]);
    let o = cut(SLOT, &[-10.0, -20.0], &model);
    assert!(text(&o, "cut-off-one-side").starts_with("X-10 "));
    let bar = o.report.bar.as_ref().unwrap();
    assert_eq!(bar.compared_x_mm, Some([-50.0, -20.0]));
    // One at each end, and one alone.
    assert_eq!(idle(&cut(SLOT, &[-20.0, -40.0], &model)), 0);
    assert_eq!(idle(&cut(SLOT, &[-20.0], &part(true))), 0);
}

#[test]
fn a_cut_off_through_the_part_is_an_error_and_counts_for_nothing() {
    let o = cut("G0 Z30.\n", &[-10.0], &part(true));
    assert!(text(&o, "cut-off-in-part").contains("both sides of X-10"));
    let bar = o.report.bar.as_ref().unwrap();
    assert_eq!(bar.compared_x_mm, Some([-50.0, 0.0]));
    assert!(!o.report.pass && o.report.errors == 1);
}
