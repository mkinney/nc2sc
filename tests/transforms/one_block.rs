//! Codes that share a block with a transform code, a centre right after a cancel, and X or Y in a
//! cycle block with a repeat count of 0 (#117). All programs are written by us.

use super::{Severity, of, read, refused, same};

fn clean(control: &str, body: &str) {
    let p = read(control, body);
    assert!(of(&p, Severity::Error).is_empty(), "{body}: {:?}", p.issues);
}

#[test]
fn an_arc_as_the_first_move_under_polar_coordinates() {
    same(
        "fanuc",
        "G0 X1. Y1. Z5.\nG16\nG3 X2. Y90. R2. F100",
        "G0 X1. Y1. Z5.\nG3 X0. Y2. R2. F100",
        1e-9,
    );
    refused("fanuc", "G0 X1. Y1. Z5.\nG16\nG3 X2. R2. F100", "a radius");
}

#[test]
fn a_g80_in_the_block_of_the_g50_ends_the_cycle() {
    let drill = "G51 X0. Y0. Z0. P2.\nG0 X1. Y1. Z5.\nG99 G81 X1. Y1. Z-2. R1. F100\n";
    for end in ["G80 G50", "G50 G80", "G0 G80 G50"] {
        clean("haas", &format!("{drill}{end}\nG0 X2. Y2. Z5."));
    }
    refused("haas", &format!("{drill}G50"), "canned cycle in force");
}

#[test]
fn a_start_and_its_cancel_in_one_block() {
    let go = "G0 X1. Y1. Z5.\n";
    for (control, block) in [
        ("haas", "G68 X0. Y0. R90. G69"),
        ("haas", "G69 G68 X0. Y0. R90."),
        ("haas", "G51 X0. Y0. Z0. P2. G50"),
        ("haas", "G50 G51 X0. Y0. Z0. P2."),
        ("centroid", "G50 G51 X0 Y0 I2 J2"),
        ("fanuc", "G68 X0. Y0. R90. G69"),
        ("fanuc", "G51 X0. Y0. Z0. P2. G50"),
        ("fanuc", "G16 G15"),
        ("fanuc", "G50.1 G51.1 X0."),
        ("fanuc", "G51.1 X0. G50.1"),
    ] {
        refused(control, &format!("{go}{block}"), "which ends it");
    }
    // FANUC runs the last code of a group (D74F-0210-PB11/02.1 p.115).
    for (one, two) in [
        ("G69 G68 X0. Y0. R90.", "G69\nG68 X0. Y0. R90."),
        ("G50 G51 X0. Y0. Z0. P2.", "G50\nG51 X0. Y0. Z0. P2."),
        ("G15 G16", "G15\nG16"),
    ] {
        let end = "\nG0 X2. Y3. Z5.";
        same(
            "fanuc",
            &format!("{go}{one}{end}"),
            &format!("{go}{two}{end}"),
            0.0,
        );
    }
}

#[test]
fn a_centre_from_an_axis_that_a_cancel_left_loose() {
    let turned = "G68 X0. Y0. R90.\nG0 X5. Y0. Z5.\nG69\n";
    refused("haas", &format!("{turned}G68 R90."), "no fact says which X");
    refused(
        "haas",
        &format!("{turned}G68 X0. R90."),
        "no fact says which Y",
    );
    refused(
        "haas",
        "G51 X0. Y0. Z0. P2.\nG0 X1. Y1. Z5.\nG50\nG51 X0. Y0. P2.",
        "no fact says which Z",
    );
    // With its words, or after a G90 move, the centre is known.
    clean("haas", &format!("{turned}G68 X0. Y0. R90.\nG0 X6. Y1."));
    clean("haas", &format!("{turned}G0 X1. Y2.\nG68 R90.\nG0 X6. Y1."));
}

#[test]
fn a_z_beside_g43_and_g51_can_be_of_either() {
    for (control, block) in [
        ("haas", "G43 H1 Z5. G51 P2."),
        ("fanuc", "G43 H1 G51 X0. Y0. Z0. P2."),
        ("centroid", "G43 H1 G51 X0 Y0 Z5 K2"),
    ] {
        refused(control, &format!("G0 X1. Y1. Z9.\n{block}"), "with G43");
    }
    clean("centroid", "G0 X1 Y1 Z9\nG43 H1 G51 X0 Y0 I2 J2\nG0 X2 Y2");
}

#[test]
fn an_x_or_y_of_a_k0_block_that_the_next_hole_leaves_out() {
    let drill = "G0 X0. Y0. Z5.\nG99 G81 X10. Y0. Z-2. R1. F100\n";
    let part = "in a block with a repeat count of 0";
    for (control, stop) in [("fanuc", "K0"), ("haas", "L0"), ("linuxcnc", "L0")] {
        refused(control, &format!("{drill}X20. {stop}\nY5."), part);
        refused(control, &format!("{drill}Y20. {stop}\nX5."), part);
        // After another block that drills nothing too.
        refused(
            control,
            &format!("{drill}X20. {stop}\nY5. {stop}\nY6."),
            part,
        );
        // The next hole gives both, the word changes nothing, or no hole comes.
        for go in [
            "X20. {}\nX30. Y5.",
            "X10. {}\nY5.",
            "X10. Y0. {}\nX12.",
            "X20. {}\nG80",
        ] {
            clean(control, &format!("{drill}{}", go.replace("{}", stop)));
        }
    }
    // The usual form: the data first, the holes after it.
    clean(
        "fanuc",
        "G0 X10. Y0. Z5.\nG99 G81 X10. Y0. Z-2. R1. K0 F100\nX10.\nY5.\nX20.",
    );
    // A radius or an angle in polar coordinates.
    let polar = "G0 X0. Y0. Z5.\nG16\nG99 G81 X10. Y0. Z-2. R1. F100\n";
    refused("fanuc", &format!("{polar}X20. Y0. K0\nY45."), part);
    refused("fanuc", &format!("{polar}Y30. K0\nX12."), part);
    clean("fanuc", &format!("{polar}X10. Y0. K0\nY45."));
    clean("fanuc", &format!("{polar}X20. Y30. K0\nX20. Y45."));
}
