//! An axis whose place is not known after the end of a rotation or a mirror, or after the start of a
//! mirror or a scaling, until a move in G90 gives it (#238). The end of a scaling is in
//! `after_scaling.rs` (#117). All programs are written by us.

use super::after_scaling::{clean, open};
use super::{Severity, of, read, refused};

/// Control, start, end. At X1 Y1 each of them has moved X and Y, or X alone.
const ROTATIONS: [(&str, &str, &str); 3] = [
    ("fanuc", "G68 X0. Y0. R90.", "G69"),
    ("haas", "G68 X0. Y0. R180.", "G69"),
    ("centroid", "G68 X0. Y0. R180.", "G69"),
];
const MIRRORS: [(&str, &str, &str); 3] = [
    ("fanuc", "G51.1 X0.", "G50.1 X0."),
    ("haas", "G101 X0.", "G100 X0."),
    // Centroid mirrors with a negative factor.
    ("centroid", "G51 X0. I-1.", "G50"),
];
const SCALINGS: [(&str, &str); 3] = [
    ("fanuc", "G51 X0. Y0. Z0. P2."),
    ("haas", "G51 X0. Y0. Z0. P2."),
    ("centroid", "G51 X0. Y0. Z0. I2. J2. K2."),
];

/// The transform has moved the tool, and has ended.
fn ended((_, start, end): (&str, &str, &str)) -> String {
    format!("{start}\nG0 X1. Y2. Z5.\n{end}\n")
}

fn warnings(control: &str, body: &str) -> usize {
    of(&read(control, body), Severity::Warning).len()
}

#[test]
fn after_a_rotation_ends_the_axis_that_is_left_out_is_open() {
    for case in ROTATIONS {
        let (control, off) = (case.0, ended(case));
        for (axis, first) in [('X', "G0 Y3."), ('Y', "G0 X3.")] {
            for go in [
                format!("G91 G1 {axis}1. F100"),
                format!("G91 G28 {axis}0."),
                "G2 X4. Y5. R9. F100".into(),
            ] {
                open(control, &format!("{off}{first}\n{go}"), axis);
                // Other moves, a new tool and a new height do not help.
                let more = "G0 Z20.\nT2 M6\nG0 Z5.";
                open(control, &format!("{off}{first}\n{more}\n{go}"), axis);
            }
        }
    }
}

#[test]
fn after_a_mirror_ends_its_axis_is_open() {
    for case in MIRRORS {
        let (control, off) = (case.0, ended(case));
        for go in ["G91 G1 X1. F100", "G91 G28 X0.", "G2 X4. Y5. R9. F100"] {
            open(control, &format!("{off}G0 Y3.\n{go}"), 'X');
        }
        // The mirror did not move Y.
        clean(control, &format!("{off}G0 X3.\nG91 G1 Y1. F100"));
    }
}

/// A G90 move that leaves the axis out is run, and this warning is all that the user gets for it.
#[test]
fn an_axis_that_the_first_move_after_the_end_leaves_out_has_a_warning() {
    let ends = ROTATIONS.into_iter().chain(MIRRORS).map(|c| (c, 'X', 0));
    for (case, axis, i) in ends.chain(ROTATIONS.map(|c| (c, 'Y', 1))) {
        let (control, off) = (case.0, ended(case));
        let first = if axis == 'X' { "G0 Y7." } else { "G0 X7." };
        let body = format!("{off}{first}\nG0 Z9.\n{first}");
        clean(control, &body);
        let p = read(control, &body);
        let text = format!("{axis} is not in the first move after a rotation, mirror or scaling");
        let warned = of(&p, Severity::Warning);
        let count = warned.iter().filter(|w| w.starts_with(&text)).count();
        assert_eq!(count, 1, "{control} {body}: {warned:?}");
        // It stays where the transform put it.
        let before = p.moves.iter().rev().nth(3).unwrap().to[i];
        assert_eq!(p.moves.last().unwrap().to[i], before, "{control} {body}");
    }
}

/// One of two mirrors ends: its axis is open, the other one is mirrored as before.
#[test]
fn the_end_of_one_of_two_mirrors_opens_its_axis_only() {
    for (control, on, x_off) in [
        ("fanuc", "G51.1 X0.\nG51.1 Y0.", "G50.1 X0."),
        ("haas", "G101 X0.\nG101 Y0.", "G100 X0."),
    ] {
        let off = format!("{on}\nG0 X1. Y2. Z5.\n{x_off}\n");
        open(control, &format!("{off}G0 Y3.\nG91 G1 X1. F100"), 'X');
        clean(control, &format!("{off}G0 X3.\nG91 G1 Y1. F100"));
    }
}

#[test]
fn after_a_mirror_or_a_scaling_starts_the_axis_that_is_left_out_is_open() {
    let at = "G0 X1. Y2. Z5.\n";
    for (control, start, _) in MIRRORS {
        for go in ["G91 G1 X1. F100", "G2 X4. Y5. R9. F100"] {
            open(control, &format!("{at}{start}\nG0 Y3.\n{go}"), 'X');
        }
        clean(control, &format!("{at}{start}\nG0 X3.\nG91 G1 Y1. F100"));
    }
    for (control, start) in SCALINGS {
        let on = format!("{at}{start}\n");
        for (axis, first) in [
            ('X', "G0 Y3. Z4."),
            ('Y', "G0 X3. Z4."),
            ('Z', "G0 X3. Y3."),
        ] {
            let go = format!("G91 G1 {axis}1. F100");
            open(control, &format!("{on}{first}\n{go}"), axis);
        }
    }
    // Only Haas takes a cycle with Z scaled. It goes back to the Z that it starts from.
    let hole = "G98 G81 X4. Y5. Z-2. R1. F100\nG80";
    let on = format!("{at}{}\nG0 X3. Y3.\n", SCALINGS[1].1);
    open("haas", &format!("{on}{hole}"), 'Z');
    clean("haas", &format!("{on}G0 Z4.\n{hole}"));
}

/// The start opens an axis, and the end does not make it known again.
#[test]
fn an_axis_that_the_start_opened_stays_open_after_the_end() {
    for (control, start) in SCALINGS {
        let body = format!("G0 X1. Y2. Z5.\n{start}\nG0 X3. Y3.\nG50\nG0 X2. Y3.\nG91 G28 Z0.");
        open(control, &body, 'Z');
    }
}

#[test]
fn a_centre_is_not_taken_from_an_open_axis() {
    // Centroid needs both X and Y on a G68 in any case.
    for case in [ROTATIONS[0], ROTATIONS[1], MIRRORS[0], MIRRORS[1]] {
        let (control, off) = (case.0, ended(case));
        let text = "with no X, whose place is not known since a rotation, mirror or scaling";
        refused(control, &format!("{off}G0 Y3.\nG68 R90."), text);
        clean(control, &format!("{off}G0 Y3.\nG0 X2.\nG68 R90."));
    }
}

/// What makes the axis known. A program that gives it at once has no new message.
#[test]
fn a_g90_move_that_gives_the_axis_makes_it_known() {
    let go = "G91 G1 X1. Y1. F100\nG2 X1. Y1. R1.\nG90 G0 Z20.\nG91 G28 X0. Y0.";
    for case in ROTATIONS.into_iter().chain(MIRRORS) {
        let (control, off) = (case.0, ended(case));
        let before = warnings(control, &format!("{}\nG0 X1. Y2. Z5.", case.1));
        let body = format!("{off}G0 X2. Y3.\n{go}");
        clean(control, &body);
        assert_eq!(warnings(control, &body), before, "{control} {body}");
        clean(control, &format!("{off}G0 Y3.\nG0 X2.\nG0 Y4.\n{go}"));
    }
    for (control, start) in SCALINGS {
        let body = format!("G0 X1. Y2. Z5.\n{start}\nG0 X3. Y3. Z4.\nG91 G1 X1. Y1. Z-1. F100");
        clean(control, &body);
    }
}

/// Where both values are the same there is no question: Z after a rotation or a mirror, an axis that
/// is at the centre, and a full turn.
#[test]
fn an_axis_that_the_change_did_not_move_is_known() {
    for case in ROTATIONS.into_iter().chain(MIRRORS) {
        let off = ended(case);
        clean(case.0, &format!("{off}G0 X2. Y3.\nG91 G1 Z-1. F100"));
        clean(case.0, &format!("{off}G91 G28 Z0."));
    }
    let go = "G0 Y3.\nG91 G1 X1. F100";
    for (control, start, end) in ROTATIONS {
        // Back at the centre of the rotation.
        clean(control, &format!("{start}\nG0 X0. Y0. Z5.\n{end}\n{go}"));
        let turn = start.replace("R90.", "R360.").replace("R180.", "R360.");
        clean(control, &format!("{turn}\nG0 X1. Y2. Z5.\n{end}\n{go}"));
    }
    for (control, start, end) in MIRRORS {
        // On the mirror line, at the start and at the end.
        clean(control, &format!("G0 X0. Y2. Z5.\n{start}\n{go}"));
        clean(control, &format!("{start}\nG0 X0. Y2. Z5.\n{end}\n{go}"));
    }
    // Haas: Z is the centre of the scaling when the program gives none.
    let body = "G0 X1. Y2. Z5.\nG51 X0. Y0. P2.\nG0 X3. Y3.\nG91 G1 Z-1. F100";
    clean("haas", body);
}
