//! An axis that a scaling (G51) moved is not known after its end until a move in G90 gives it
//! (#117). All programs are written by us.

use super::{Severity, of, read, refused};

/// Each control that takes G51, with a scaling of X, Y and Z by 2 about zero.
const ALL_AXES: [(&str, &str); 3] = [
    ("haas", "G51 X0. Y0. Z0. P2."),
    ("fanuc", "G51 X0. Y0. Z0. P2."),
    ("centroid", "G51 X0. Y0. Z0. I2. J2. K2."),
];

/// The scaling moved the tool to X2 Y2 Z10 for X1 Y1 Z5, and has ended.
fn ended(start: &str) -> String {
    format!("{start}\nG0 X1. Y1. Z5.\nG50\n")
}

/// The one error of the program is that `axis` is not known, and it gives the line that repairs it.
fn open(control: &str, body: &str, axis: char) {
    let p = read(control, body);
    let errors = of(&p, Severity::Error);
    let [text] = errors[..] else {
        panic!("{control} {body}: {errors:?}");
    };
    let what = format!("where {axis} is after the scaling (G51) is not known");
    assert!(text.contains(&what), "{control} {body}: {text}");
    let repair = format!("G90 G0 {axis}...");
    assert!(text.contains(&repair), "{control} {body}: {text}");
}

fn clean(control: &str, body: &str) {
    let p = read(control, body);
    assert!(
        of(&p, Severity::Error).is_empty(),
        "{control} {body}: {:?}",
        p.issues
    );
}

#[test]
fn an_xy_move_does_not_make_z_known() {
    for (control, start) in ALL_AXES {
        let off = ended(start);
        for go in ["G91 G28 Z0.", "G91 G1 Z-1. F100", "G91 G30 Z0."] {
            open(control, &format!("{off}G0 X2. Y3.\n{go}"), 'Z');
            // Nor do more of them, an arc, or a new tool and work offset.
            for more in ["X4.\nG1 Y5. F100", "G2 X4. Y5. R9. F100", "T2 M6\nG55"] {
                open(control, &format!("{off}G0 X2. Y3.\n{more}\n{go}"), 'Z');
            }
        }
    }
}

#[test]
fn x_and_y_stay_open_too() {
    for (control, start) in ALL_AXES {
        let off = ended(start);
        for (axis, other) in [('X', "Y3."), ('Y', "X3.")] {
            for go in [format!("G28 {axis}0."), format!("G1 {axis}1. F100")] {
                open(control, &format!("{off}G0 {other} Z20.\nG91 {go}"), axis);
                // After a move of Z alone it is still the first move of X and Y.
                refused(control, &format!("{off}G0 Z20.\nG91 {go}"), "incremental");
            }
            // The start of an arc in XY.
            let arc = format!("{off}G0 {other} Z20.\nG2 X4. Y5. R9. F100");
            open(control, &arc, axis);
        }
    }
}

#[test]
fn a_cycle_does_not_make_z_known() {
    for (control, start) in ALL_AXES {
        let off = ended(start);
        let hole = "G98 G81 X4. Y5. Z-2. R1. F100\nG80";
        open(control, &format!("{off}G0 X2. Y3.\n{hole}"), 'Z');
        clean(control, &format!("{off}G0 X2. Y3.\nZ5.\n{hole}"));
    }
}

/// A cycle block with a repeat count of 0 only stores its words, so it does not need Z; the next hole
/// does. Centroid refuses K0.
#[test]
fn a_cycle_block_that_drills_nothing_does_not_need_z() {
    for (control, start, none) in [
        ("haas", ALL_AXES[0].1, "L0"),
        ("fanuc", ALL_AXES[1].1, "K0"),
    ] {
        let off = format!("{}G0 X2. Y3.\n", ended(start));
        // In G91 the Z of the block is a depth from R, no move.
        for data in [
            format!("G98 G81 Z-2. R1. {none} F100"),
            format!("G98 G81 X4. Y5. Z-2. R1. {none} F100"),
            format!("G91 G98 G81 Z-3. R-4. {none} F100\nG90"),
        ] {
            let stored = format!("{off}{data}\n");
            clean(control, &format!("{stored}G80\nG0 Z20.\nG91 G1 Z-1. F100"));
            // Z stays open: for a hole of the same cycle, for a new one, and for a move in G91.
            for next in [
                "X6. Y7.\nG80",
                "G80\nG81 X6. Y7. Z-2. R1. F100\nG80",
                "G80\nG91 G1 Z-1. F100",
            ] {
                open(control, &format!("{stored}{next}"), 'Z');
            }
            let hole = "G0 Z20.\nG81 X6. Y7. Z-2. R1. F100\nG80";
            clean(control, &format!("{stored}{hole}"));
        }
        // A count of 1 is a hole.
        let one = none.replace('0', "1");
        let hole = format!("{off}G98 G81 X4. Y5. Z-2. R1. {one} F100\nG80");
        open(control, &hole, 'Z');
        let hole = format!("{off}G91 G98 G81 X4. Y5. Z-3. R-4. F100\nG80");
        open(control, &hole, 'Z');
    }
}

/// A G51 or G68 with no centre needs a move in G90 that names the axis, not just any move in G90.
#[test]
fn a_centre_is_not_taken_from_an_open_axis() {
    let off = ended(ALL_AXES[0].1);
    for (other, named, start, axis) in [
        ("G0 X2. Y3.", "G0 Z20.", "G51 X0. Y0. P2.", 'Z'),
        ("G0 Y3. Z20.", "G0 X2.", "G68 R90.", 'X'),
        ("G0 X2. Z20.", "G0 Y3.", "G68 R90.", 'Y'),
    ] {
        let part = format!("with no {axis}, after a scaling (G51) that moved {axis}");
        refused("haas", &format!("{off}{other}\n{start}"), &part);
        clean("haas", &format!("{off}{other}\n{named}\n{start}"));
    }
}

/// A G28 with no axis gives the program no value for Z.
#[test]
fn a_g28_with_no_axis_does_not_make_z_known() {
    for (control, start) in ALL_AXES {
        let body = format!("{}G0 X2. Y3.\nG28\nG91 G28 Z0.", ended(start));
        open(control, &body, 'Z');
    }
}

/// Centroid needs the subprogram before the call, the others after the main program.
fn with_sub(control: &str, main: &str, sub: &str) -> String {
    match control {
        "centroid" => format!("O9100\n{sub}M99\n{main}"),
        _ => format!("{main}\nM30\nO9100\n{sub}M99"),
    }
}

#[test]
fn the_end_of_a_subprogram_does_not_make_it_known() {
    for (control, start) in ALL_AXES {
        let go = "G0 X2. Y3.\nG91 G28 Z0.";
        // The scaling starts and ends in the subprogram, or only ends there, or the first move after
        // it is there.
        for (main, sub) in [
            (format!("M98 P9100\n{go}"), ended(start)),
            (
                format!("{start}\nG0 X1. Y1. Z5.\nM98 P9100\n{go}"),
                "G50\n".into(),
            ),
            (
                format!("{}M98 P9100\nG91 G28 Z0.", ended(start)),
                "G0 X2. Y3.\n".into(),
            ),
        ] {
            open(control, &with_sub(control, &main, &sub), 'Z');
        }
        let sub = format!("G90\n{}G0 X2. Y3. Z20.\n", ended(start));
        let main = "M98 P9100\nM98 P9100\nG91 G28 Z0.";
        clean(control, &with_sub(control, main, &sub));
    }
}

#[test]
fn a_second_scaling_does_not_make_it_known() {
    for (control, start) in ALL_AXES {
        let off = ended(start);
        let again = format!("{off}G0 X2. Y3.\n{start}\nG0 X1. Y1.\n");
        for end in ["", "G50\nG0 X2. Y3.\n"] {
            open(control, &format!("{again}{end}G91 G1 Z-1. F100"), 'Z');
        }
        clean(control, &format!("{again}Z5.\nG91 G1 Z-1. F100"));
        // Z under the second one is known, and it is open again after its end.
        let body = format!("{again}Z5.\nG50\nG0 X2. Y3.\nG91 G1 Z-1. F100");
        open(control, &body, 'Z');
    }
    // A second one of X and Y alone, and a centre that is taken from the position of the tool.
    let off = ended(ALL_AXES[2].1);
    let body = format!("{off}G0 X2. Y3.\nG51 X0. Y0. I2. J2.\nG0 X1. Y1.\nG91 G1 Z-1. F100");
    open("centroid", &body, 'Z');
    let off = ended(ALL_AXES[0].1);
    refused(
        "haas",
        &format!("{off}G0 X2. Y3.\nG51 X0. Y0. P2."),
        "no fact says which Z",
    );
}

#[test]
fn a_g90_move_that_gives_the_axis_makes_it_known() {
    for (control, start) in ALL_AXES {
        let off = ended(start);
        let warnings = |body: &str| of(&read(control, body), Severity::Warning).len();
        let before = warnings(&format!("{start}\nG0 X1. Y1. Z5."));
        for first in [
            "G0 X2. Y3. Z20.",
            "G0 Z20.\nX2. Y3.",
            "G1 X2. Y3. Z20. F100",
        ] {
            for go in [
                "G91 G28 Z0.",
                "G91 G1 Z-1. F100",
                "G91 G0 X1.\nG2 X1. Y1. R1. F100",
            ] {
                let body = format!("{off}{first}\n{go}");
                clean(control, &body);
                if first == "G0 X2. Y3. Z20." {
                    assert_eq!(warnings(&body), before, "{control} {body}");
                }
            }
        }
        // Also when it comes later, and by the way to a G28 or to a machine position. The warning of
        // the first move without Z is given once.
        let late = format!("{off}G0 X2. Y3.\nX4.\nY5.\nZ20.\nG91 G1 Z-1. F100");
        clean(control, &late);
        assert_eq!(warnings(&late), before + 1, "{late}");
        for home in ["G28 Z20.", "G53 G0 Z0."] {
            clean(control, &format!("{off}G0 X2. Y3.\n{home}\nG91 G28 Z0."));
        }
    }
}

#[test]
fn an_axis_that_the_scaling_did_not_move_is_not_open() {
    let go = "G0 X2. Y3.\nG91 G1 Z-1. F100";
    clean(
        "centroid",
        &format!("G0 Z5.\nG51 X0. Y0. I2. J2.\nG0 X1. Y1.\nG50\n{go}"),
    );
    // Haas scales Z by P too, here about Z5, where the tool is again at the end: the scaled and the
    // programmed Z are the same.
    for cut in ["", "G1 Z-1. F100\nG0 Z5.\n"] {
        let body = format!("G0 Z5.\nG51 X0. Y0. P2.\nG0 X1. Y1.\n{cut}G50\n");
        clean("haas", &format!("{body}{go}"));
    }
    let body = "G0 Z5.\nG51 X0. Y0. P2.\nG0 X1. Y1. Z7.\nG50\n";
    open("haas", &format!("{body}{go}"), 'Z');
    // X and Z alone: Y is not open.
    clean(
        "centroid",
        "G0 Y1. Z5.\nG51 X0. Z0. I2. K2.\nG0 X1. Z5.\nG50\nG0 X2. Z9.\nG91 G1 Y1. F100",
    );
}

/// Only a scaling: the first move after a rotation or a mirror is as before.
#[test]
fn a_rotation_and_a_mirror_are_as_before() {
    for (control, start, end) in [
        ("fanuc", "G68 X0. Y0. R90.", "G69"),
        ("fanuc", "G51.1 X0.", "G50.1 X0."),
        ("haas", "G101 X0.", "G100 X0."),
    ] {
        let p = read(
            control,
            &format!("{start}\nG0 X1. Y1. Z5.\n{end}\nG0 Y3.\nG91 G1 X1. F100"),
        );
        assert!(of(&p, Severity::Error).is_empty(), "{:?}", p.issues);
        let warned = of(&p, Severity::Warning);
        assert!(
            warned.iter().any(|t| t.starts_with("X is not in")),
            "{warned:?}"
        );
    }
}
