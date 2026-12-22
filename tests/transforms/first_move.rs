//! The first move after a transform starts or ends, and an R arc under scaling. All programs are
//! written by us.

use super::{Severity, of, read, refused, same};

#[test]
fn the_first_move_after_a_change_is_absolute_on_every_axis() {
    // Z too, though a rotation or a mirror does not touch it (FANUC B-64694EN-2/01 p.201).
    for (control, start, end) in [
        ("fanuc", "G68 X0. Y0. R90.", "G69"),
        ("haas", "G68 X0. Y0. R90.", "G69"),
        ("fanuc", "G51.1 X0.", "G50.1 X0."),
        ("haas", "G101 X0.", "G100 X0."),
        ("centroid", "G51 X0. Y0. I2. J2.", "G50"),
    ] {
        let on = format!("G0 X1. Y1. Z5.\n{start}");
        let off = format!("{on}\nG0 X2. Y3. Z5.\n{end}");
        for go in ["G0 Z1.", "G81 Z-2. R-1. F100"] {
            for before in [&on, &off] {
                let body = format!("{before}\nG91 {go}");
                refused(control, &body, "incremental Z in the first move");
            }
        }
        let body = format!("{off}\nG91 G28 Z1.");
        refused(control, &body, "incremental Z in the first move");
        // Once a move is absolute, the next one may be incremental. An incremental zero on G28
        // moves nothing on its way to the machine position.
        for go in [
            "G0 X2. Y3.\nG91 G0 Z1.",
            "G0 Z6.\nG91 G0 Z1.",
            "G91 G28 Z0.",
        ] {
            let p = read(control, &format!("{off}\n{go}"));
            assert!(of(&p, Severity::Error).is_empty(), "{go}: {:?}", p.issues);
        }
        // That G28 does not count as the first move.
        let body = format!("{off}\nG91 G28 Z0.\nG0 X1. Y1.");
        refused(control, &body, "incremental X in the first move");
    }
}

#[test]
fn an_arc_in_another_plane_is_still_an_arc_as_the_first_move() {
    refused(
        "fanuc",
        "G0 X1. Y1. Z5.\nG51.1 X0.\nG19 G2 Y3. Z5. R1. F100",
        "an arc as the first move",
    );
}

#[test]
fn a_rotation_after_a_scaling_needs_x_and_y_only() {
    let body = "G51 X0. Y0. Z0. P2.\nG0 X2. Y2. Z3.\nG50\nG68 X0. Y0. R90.\n";
    let p = read("haas", &format!("{body}G0 X2. Y3."));
    assert!(of(&p, Severity::Error).is_empty(), "{:?}", p.issues);
    // Z is left out after the G50: it stays at the scaled height, with a warning.
    let warned = of(&p, Severity::Warning);
    assert!(warned.len() == 1 && warned[0].starts_with("Z is not in"));
    let to = p.moves.last().unwrap().to;
    assert_eq!(to, [-3.0, 2.0, 6.0]);
    refused("haas", &format!("{body}G0 X2. Z3."), "both X and Y");
}

#[test]
fn an_incremental_zero_is_no_move_only_on_an_axis_that_was_left_alone() {
    // At programmed Z5 the tool is at Z10. No fact says from which of the two the control goes on
    // after the G50, so G91 G28 Z0. may first go down to Z5.
    for (control, start, end, home) in [
        ("haas", "G51 X0. Y0. Z0. P2.", "G50", "Z0."),
        ("fanuc", "G51 X0. Y0. Z0. P2.", "G50", "Z0."),
        ("centroid", "G51 X0 Y0 Z0 K2", "G50", "Z0"),
        ("fanuc", "G68 X0. Y0. R90.", "G69", "X0. Y0."),
        ("haas", "G101 X0.", "G100 X0.", "X0."),
    ] {
        let body = format!("{start}\nG0 X1. Y2. Z5.\n{end}\n");
        refused(
            control,
            &format!("{body}G91 G28 {home}"),
            "an incremental zero may move it too",
        );
        // An absolute move first, and the same G28 is good.
        let p = read(control, &format!("{body}G0 X1. Y2. Z20.\nG91 G28 {home}"));
        assert!(
            of(&p, Severity::Error).is_empty(),
            "{start}: {:?}",
            p.issues
        );
    }
}

#[test]
fn an_arc_centre_is_in_range_where_the_transform_puts_it() {
    let far = "the arc's centre or end is more than";
    for (control, start, arc) in [
        // The programmed centre is near X600000, the one that is cut near X1200000.
        (
            "haas",
            "G51 X0. Y0. Z0. P2.",
            "G0 X0. Y0. Z2.\nG2 X0. Y10. R600000. F100",
        ),
        // Mirrored at X900000, from X-150000 to X1950000.
        (
            "fanuc",
            "G51.1 X900000.",
            "G0 X899990. Y0. Z2.\nG3 X899990. Y10. R1049990. F100",
        ),
        // Turned from X900000 Y900000 to X0 Y1272792.
        (
            "fanuc",
            "G68 X0. Y0. R45.",
            "G0 X0. Y0. Z2.\nG3 X1. Y-1. I900000.5 J899999.5 F100",
        ),
    ] {
        refused(control, &format!("{start}\n{arc}"), far);
        let p = read(control, arc);
        assert!(of(&p, Severity::Error).is_empty(), "{arc}: {:?}", p.issues);
    }
    // The other planes too; Z of an XY arc has no centre, so a far Z centre of G51 is no fault.
    let xz = "G18 G0 X0. Y0. Z2.\nG2 X10. Z2. R600000. F100";
    refused("haas", &format!("G51 X0. Y0. Z0. P2.\n{xz}"), far);
    let p = read(
        "centroid",
        "G51 X0 Y0 Z900000 K3\nG0 X0 Y0 Z600000\nG2 X10 Y0 R5 F100",
    );
    assert!(of(&p, Severity::Error).is_empty(), "{:?}", p.issues);
}

#[test]
fn a_half_circle_with_r_can_be_scaled() {
    same(
        "haas",
        "G51 X0. Y0. Z0. P500.\nG0 X0. Y0. Z0.01\nG2 X0.3 Y0. R0.15 F100",
        "G0 X0. Y0. Z5.\nG2 X150. Y0. R75. F100",
        1e-6,
    );
}
