//! Codes that share a block with a transform code, a centre right after a cancel, and X or Y in a
//! cycle block with a repeat count of 0 (#117). All programs are written by us.

use gcode_sim::interp::MoveKind;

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
    for (control, stop) in [("fanuc", "K0"), ("mach3", "L0")] {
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
    // In G91 a zero does not settle an axis that is open, and a next hole counts from it.
    let step = "G91 X20. Z-3. R-4. K0\n";
    for next in ["X0. K0\nY5.", "Y5.", "X5.", "X0. Y5."] {
        refused("fanuc", &format!("{drill}{step}{next}"), part);
    }
    clean("fanuc", &format!("{drill}{step}G90 X30. Z-2. R1."));
    clean("fanuc", &format!("{drill}G91 X0. Z-3. R-4. K0\nY5."));
    // A radius or an angle in polar coordinates.
    let polar = "G0 X0. Y0. Z5.\nG16\nG99 G81 X10. Y0. Z-2. R1. F100\n";
    refused("fanuc", &format!("{polar}X20. Y0. K0\nY45."), part);
    refused("fanuc", &format!("{polar}Y30. K0\nX12."), part);
    clean("fanuc", &format!("{polar}X10. Y0. K0\nY45."));
    clean("fanuc", &format!("{polar}X20. Y30. K0\nX20. Y45."));
}

/// The same number in another work offset is another place, so it is no word that changes nothing.
#[test]
fn a_k0_block_in_another_work_offset_leaves_its_x_open() {
    let cycle = "G99 G81 X10. Y0. Z-2. R1. F100";
    let part = "in a block with a repeat count of 0";
    for (control, stop) in [("fanuc", "K0"), ("mach3", "L0"), ("mach4", "L0")] {
        let go = format!("G54\nG0 X10. Y0. Z5.\nG55 {cycle} {stop}");
        refused(control, &format!("{go}\nY5."), part);
        clean(control, &format!("{go}\nX10. Y5."));
        // Back in the first offset the word is where the tool is.
        clean(control, &format!("{go}\nG54 X10. Y0. {stop}\nY5."));
        clean(
            control,
            &format!("G55\nG0 X10. Y0. Z5.\nG55 {cycle} {stop}\nY5."),
        );
    }
    let polar = "G54\nG0 X0. Y0. Z5.\nG16\nG99 G81 X10. Y0. Z-2. R1. F100\nG55 X10. Y0. K0\nY45.";
    refused("fanuc", polar, part);
}

/// 96-8210 Rev V p.465: an L0 on an X or Y move goes there and drills nothing.
#[test]
fn a_haas_l0_block_moves_in_x_and_y() {
    let drill = "G0 X0. Y0. Z5.\nG99 G81 X0. Y0. Z-2. R1. F100\n";
    for (body, end) in [
        ("X10. L0\nY5.", [10.0, 5.0, 1.0]),
        ("G91 X5. Z-3. R-4. L0\nX5.", [10.0, 0.0, 1.0]),
        ("X20. L0\nG80\nG0 Y5.\nG1 Z-1. F100", [20.0, 5.0, -1.0]),
    ] {
        clean("haas", &format!("{drill}{body}"));
        let p = read("haas", &format!("{drill}{body}"));
        assert_eq!(p.moves.last().unwrap().to, end, "{body}");
        // The move of the L0 block is a rapid at the height of the tool, and it drills nothing.
        let line = p.moves.iter().find(|m| m.to[0] > 0.0).unwrap().line;
        let own: Vec<_> = p.moves.iter().filter(|m| m.line == line).collect();
        assert_eq!(own.len(), 1, "{body}");
        assert_eq!((own[0].kind, own[0].to[2]), (MoveKind::Rapid, 1.0));
    }
    // It is the first move after a transform.
    let turned = "G0 X1. Y1. Z5.\nG68 X0. Y0. R90.\nG81 X2.";
    clean("haas", &format!("{turned} Y3. R1. Z-2. L0 F100\nX4."));
    refused(
        "haas",
        &format!("{turned} R1. Z-2. L0 F100"),
        "both X and Y",
    );
    // Only the data: nothing moves.
    let still = read("haas", &format!("{drill}Z-3. L0"));
    assert_eq!(still.moves.len(), read("haas", drill).moves.len());
}

/// LinuxCNC p.963 and PathPilot KB 1100MX p.16 refuse 0; the count is K on Centroid (CNC12 mill
/// manual p.259), where L is the dwell of G83 (p.267).
#[test]
fn a_repeat_count_that_the_control_does_not_take() {
    let drill = "G0 X0. Y0. Z5.\nG99 G81 X10. Y0. Z-2. R1. F100\n";
    for (control, block, part) in [
        ("linuxcnc", "X20. L0", "does not allow it"),
        ("tormach", "X20. L0", "does not allow it"),
        ("linuxcnc", "X20. L1.5", "not a whole number"),
        ("fanuc", "X20. K-1", "not a whole number"),
        ("haas", "X20. L0.4", "not a whole number"),
        ("centroid", "X20. K0", "no fact says"),
        ("centroid", "X20. L2", "L in G81"),
        // FANUC has the L in its Series 15 format only (B-64694EN-2/01 p.207).
        ("fanuc", "X20. L0", "L in G81"),
        ("fanuc", "G91 X5. Z-3. R0. L3", "L in G81"),
        ("fanuc", "X20. K2 L2", "L in G81"),
        ("fanuc", "G84.2 X20. K2", "K in G84.2"),
        // The number is 1 or 0 as a floating-point number only.
        ("haas", "X20. L1.00000000000000001", "not a whole number"),
        ("fanuc", "X20. K1.00000000000000001", "not a whole number"),
        ("centroid", "X20. L1.00000000000000001", "L in G81"),
        ("grblhal", "X20. L1.00000000000000001", "L (repeat)"),
    ] {
        refused(control, &format!("{drill}{block}"), part);
    }
    let holes = |control: &str, body: &str| {
        let p = read(control, &format!("{drill}{body}"));
        assert!(of(&p, Severity::Error).is_empty(), "{body}: {:?}", p.issues);
        p.moves.iter().filter(|m| m.to[2] < 0.0).count()
    };
    assert_eq!(holes("centroid", "G91 X2. Z-3. R-4. K3"), 4);
    assert_eq!(holes("centroid", "G83 X20. Q1. L2"), 2);
    assert_eq!(holes("linuxcnc", "X20. L1"), 2);
    assert_eq!(holes("fanuc", "X20. L1"), 2);
    assert_eq!(holes("fanuc", "X20. K1. L1"), 2);
}

/// Nothing is drilled, so an R or a Z that is kept from the other of G90 and G91 is not used yet.
#[test]
fn a_block_that_drills_nothing_does_not_check_the_levels() {
    let start = "G0 X0. Y0. Z5.\nG91 G99 G81 X5. Y0. Z-3. R-4. F100\n";
    clean("haas", &format!("{start}G90 X10. L0"));
    let p = read("haas", &format!("{start}G90 X10. L0"));
    let last = p.moves.last().unwrap();
    assert_eq!((last.kind, last.to), (MoveKind::Rapid, [10.0, 0.0, 1.0]));
    clean("haas", &format!("{start}G90 X10. L0\nX12. Z-2. R1."));
    clean("fanuc", &format!("{start}G90 X10. K0\nX12. Y0. Z-2. R1."));
    // A hole with these levels is refused.
    refused(
        "haas",
        &format!("{start}G90 X10. L0\nX12."),
        "kept from a block",
    );
    refused(
        "fanuc",
        &format!("{start}G90 X10. K0\nX12."),
        "kept from a block",
    );
}
