//! The uses of a transform that are not simulated: each one is an error. All programs are written
//! by us.

use super::{Severity, of, read, refused};

#[test]
fn what_is_not_simulated_is_an_error() {
    let go = "G0 X1. Y1. Z5.\n";
    for (control, body, part) in [
        // One at a time.
        ("fanuc", "G68 X0. Y0. R30.\nG51.1 X0.", "one at a time"),
        (
            "fanuc",
            "G51 X0. Y0. Z0. P2.\nG68 X0. Y0. R30.",
            "one at a time",
        ),
        ("fanuc", "G68 X0. Y0. R30.\nG16", "one at a time"),
        (
            "fanuc",
            "G68 X0. Y0. R30.\nG68 X0. Y0. R40.",
            "one at a time",
        ),
        ("haas", "G101 X0.\nG51 X0. Y0. Z0. P2.", "one at a time"),
        // Settings and meanings that no fact gives.
        ("fanuc", "G68 X0. Y0.", "no R"),
        ("fanuc", "G68 X0. Y0. R30", "no decimal point"),
        ("fanuc", "G68 X0. Y0. Z0. I0. J1. K0. R30.", "in space"),
        ("fanuc", "G91\nG68 X0. Y0. R30.", "in G91"),
        ("fanuc", "G18\nG68 X0. Z0. R30.", "outside the XY plane"),
        ("haas", "G68 X0. Y0. R400.", "over 360"),
        // Centroid: a setting gives a centre that is not written (CNC12 V4.20 p.225 and p.284).
        ("centroid", "G68 R30", "both X and Y"),
        ("centroid", "G68 X0 R30", "both X and Y"),
        ("centroid", "G68 Y0 R30", "both X and Y"),
        ("centroid", "G68 X0 Y0", "no R"),
        ("centroid", "G68 X0 Y0 R400", "over 360"),
        ("centroid", "G68.1", "G68.1"),
        ("haas", "G51 X0. Y0. Z0.", "no P"),
        ("haas", "G51 X0. Y0. Z0. P2", "no decimal point in P"),
        ("haas", "G51 X0. Y0. Z0. P0.", "outside 0.001"),
        ("haas", "G51 X0. Y0. Z0. P-1.", "outside 0.001"),
        ("fanuc", "G51 X0. Y0. P2.", "all of X, Y and Z"),
        ("fanuc", "G51 X0. Y0. Z0. I1. J2. K1.", "I, J or K"),
        ("haas", "G101 X5.", "not zero"),
        ("haas", "G101 Z0.", "with Z"),
        ("haas", "G0 G101 X0.", "another G code"),
        ("fanuc", "G51.1 X0.\nG51.1 X5.", "mirrored already"),
        ("fanuc", "G51.1 X0.\nG50.1", "no X or Y to cancel"),
        // Not allowed, or not known, under a transform.
        ("fanuc", "G68 X0. Y0. R30.\nG17", "G17 under"),
        ("haas", "G68 X0. Y0. R30.\nG18", "G18 under"),
        ("fanuc", "G68 X0. Y0. R30.\nG55", "G55 under"),
        ("haas", "G68 X0. Y0. R30.\nG28 Z6.", "G28 under"),
        ("fanuc", "G51.1 X0.\nG53 Z0.", "G53 under"),
        ("fanuc", "G16\nG28 X5. Y0.", "G28 under"),
        ("fanuc", "G16\nG0 X5.", "needs a radius"),
        ("fanuc", "G16\nG91 G0 X5. Y0.", "in G91"),
        ("fanuc", "G16\nG0 X5. Y0.\nG3 Y90. I-5. F100", "needs R"),
        (
            "fanuc",
            "G16\nG0 X5. Y0.\nG3 Y90. R5. I-8. J0. F100",
            "no I, J",
        ),
        // A cycle that drills no hole is not the first move.
        (
            "fanuc",
            "G68 X0. Y0. R90.\nG81 X2. Y3. R1. Z-2. K0 F100\nX4.",
            "both X and Y",
        ),
        (
            "haas",
            "G68 X0. Y0. R90.\nG81 X2. Y3. R1. Z-2. L0 F100\nX4.",
            "both X and Y",
        ),
        (
            "fanuc",
            "G16\nG81 X2. Y3. R1. Z-2. K0 F100\nY90.",
            "needs a radius",
        ),
        // Another code that takes the words of the block, or moves the tool.
        ("fanuc", "G53 G68 X0. Y0. R90.", "with G53"),
        ("haas", "G68 X0. Y0. R90. G53", "with G53"),
        ("haas", "G28 G51 X0. Y0. Z0. P2.", "with G28"),
        ("fanuc", "G30 G51.1 X0.", "with G30"),
        ("fanuc", "G53 G16", "with G53"),
        ("centroid", "G4 G51 X0 Y0 I2 J2", "with G4"),
        ("fanuc", "G51.1 X0.\nG50.1 X0. G4 P100", "with G4"),
        ("fanuc", "G53 G50.1 X0.", "with G53"),
        // FANUC: no polar coordinates in AI contour control, in either order.
        ("fanuc", "G05.1 Q1\nG16", "AI contour"),
        ("fanuc", "G05.1 Q1 G16", "AI contour"),
        ("fanuc", "G08 P1\nG16", "AI contour"),
        ("fanuc", "G16\nG05.1 Q1", "AI contour"),
        ("fanuc", "G16\nG08 P1", "AI contour"),
        // A centre so far away that the path loses its digits.
        (
            "fanuc",
            "G68 X1000000000000000000. Y0. R0.",
            "of its centre",
        ),
        ("haas", "G51 X0. Y-1000001. Z0. P2.", "of its centre"),
        ("fanuc", "G51.1 X1000001.", "of its centre"),
        (
            "centroid",
            "G51 X0 Y0 I2 J3\nG0 X1 Y1\nG2 X3 Y1 R1 F100",
            "uneven",
        ),
        ("centroid", "G51 X0 Y0 K-1", "outside 0.001"),
        (
            "centroid",
            "G51 X0 Y0 Z0 K2\nG0 X1 Y1 Z5\nG81 X1 Y1 Z-1 R1 F100",
            "Z scaled",
        ),
        (
            "haas",
            "G51 X0. Y0. Z0. P2.\nG81 X1. Y1. Z-1. R1. F100",
            "give Z in a move",
        ),
        (
            "haas",
            "G81 X1. Y1. Z-1. R1. F100\nG51 X0. Y0. Z0. P2.",
            "canned cycle",
        ),
        // An R too small for its chord, at the size that is cut or at the size that is written.
        (
            "centroid",
            "G51 X0 Y0 I500 J500\nG0 X0 Y0 Z5\nG2 X0.0024 Y0 R0.001 F100",
            "half the chord",
        ),
        (
            "haas",
            "G51 X0. Y0. Z0. P0.001\nG0 X0. Y0. Z5.\nG2 X2.4 Y0. R1. F100",
            "half the chord",
        ),
        // Cutter compensation with a transform, in either order.
        ("fanuc", "G68 X0. Y0. R30.\nG41 D1 G1 X5. Y5. F100", "G41"),
        ("fanuc", "G41 D1 G1 X5. Y5. F100\nG51.1 X0.", "G41"),
        // Controls whose facts do not give the code.
        ("linuxcnc", "G68 X0 Y0 R30", "G68"),
        ("tormach", "G51 X0 Y0 P2", "G51"),
        ("haas", "G16", "G16"),
        ("haas", "G51.1 X0.", "G51.1"),
        ("fanuc", "G101 X0.", "G101"),
    ] {
        refused(control, &format!("{go}{body}"), part);
    }
    // AI contour control that is off again, or that is on under a rotation, is allowed.
    for body in [
        "G05.1 Q1\nG05.1 Q0\nG16\nG05.1 Q0\nG0 X5. Y0. Z5.",
        "G08 P1\nG08 P0\nG16\nG0 X5. Y0. Z5.",
        "G05.1 Q1\nG68 X0. Y0. R30.\nG0 X5. Y0. Z5.",
    ] {
        let p = read("fanuc", body);
        assert!(of(&p, Severity::Error).is_empty(), "{body}: {:?}", p.issues);
    }
    // The safe-start line of many programs stays clean.
    for control in ["linuxcnc", "tormach", "fanuc", "centroid", "haas"] {
        let p = read(control, "G17 G40 G80 G49 G50 G69\nG0 X1. Y1. Z5.");
        assert!(p.issues.iter().all(|i| i.severity == Severity::Note));
    }
}

/// A cycle in force drills on the X, Y or R of a block (FANUC B-64694EN-2/01 p.48), and the transform
/// code takes the same words: an error, or a hole would be missing with nothing said.
#[test]
fn a_transform_code_under_a_canned_cycle_is_an_error() {
    let drill = "G0 X1. Y1. Z5.\nG99 G81 X1. Y1. Z-2. R1. F100\n";
    for (control, start, code) in [
        ("fanuc", "", "G68 X5. Y5. R0."),
        ("haas", "", "G68 X5. Y5. R0."),
        ("fanuc", "", "G51.1 X0. R3."),
        ("haas", "", "G101 X0."),
        ("fanuc", "", "G51 X0. Y0. Z0. P2."),
        ("haas", "", "G51 X0. Y0. Z0. P2."),
        ("centroid", "", "G51 X0 Y0 I2 J2"),
        ("fanuc", "G51.1 X0.\n", "G50.1 X0."),
        ("haas", "G101 X0.\n", "G100 X0."),
        // With no mirror in force too: its words are still those of a hole.
        ("fanuc", "", "G50.1 X0."),
        ("haas", "", "G100 X0."),
    ] {
        let name = code.split(' ').next().unwrap();
        let part = format!("{name} with a canned cycle in force");
        refused(control, &format!("{start}{drill}{code}\nX2. Y2."), &part);
        // After the G80 the words are its own.
        let p = read(
            control,
            &format!("{start}{drill}G80\n{code}\nG0 X2. Y2. Z5."),
        );
        assert!(of(&p, Severity::Error).is_empty(), "{code}: {:?}", p.issues);
    }
    // The codes of the same block count: one that ends the cycle, and one that starts it.
    for code in ["G51.1 X0.", "G50.1 X0."] {
        for end in ["G80", "G0"] {
            let p = read("fanuc", &format!("{drill}{end} {code}\nG0 X2. Y2. Z5."));
            assert!(of(&p, Severity::Error).is_empty(), "{code}: {:?}", p.issues);
        }
        let body = format!("G0 X1. Y1. Z5.\nG81 {code} Y1. Z-2. R1. F100");
        refused("fanuc", &body, "with a canned cycle in force");
    }
    // G16 takes no words, so the cycle goes on at the polar points.
    let p = read("fanuc", &format!("{drill}G16\nX2. Y90."));
    assert!(of(&p, Severity::Error).is_empty(), "{:?}", p.issues);
}

/// A word that may be a move, in the block of a code that takes its X and Y: an error, or the move
/// would be missing with nothing said.
#[test]
fn a_move_in_the_block_of_a_mirror_or_scaling_code_is_an_error() {
    let go = "G0 X5. Y0. Z5.\n";
    let (word, arc) = ("may be a move", "words of an arc");
    let mut passed = Vec::new();
    for (control, body, part) in [
        // G50.1 names its axes with zeros (D74F-0210-PB11/02.1 p.161).
        ("fanuc", "G1 G50.1 X0. Y0. Z-2. F100", word),
        ("fanuc", "G1 G50.1 X0. Y0. Z0. F100", word),
        ("fanuc", "G50.1 X0. Z50.", word),
        ("fanuc", "G0 G50.1 X0. Y0. Z50.", word),
        ("fanuc", "G0 G43 H1 Z5. G50.1 X0. Y0.", word),
        ("fanuc", "G51.1 X0.\nG0 X5. Y0. Z5.\nG50.1 X0. Z-2.", word),
        ("fanuc", "G50.1 X7.", word),
        ("fanuc", "G50.1 X0. Y7.", word),
        // An arc, by its centre or its R, also with the G2 of an earlier block.
        ("fanuc", "G2 G50.1 X0. Y0. I5. J0. F100", arc),
        ("fanuc", "G3 G50.1 X0. Y0. R5. F100", arc),
        ("fanuc", "G2 G51.1 X0. I5. J0. F100", arc),
        ("fanuc", "G2 G51.1 X0. Y0. R5. F100", arc),
        ("fanuc", "G2 G51 X0. Y0. Z0. P2. R5. F100", arc),
        ("haas", "G2 G51 X0. Y0. Z0. P2. R5. F100", arc),
        ("centroid", "G2 G51 X0 Y0 I2 J2 R5 F100", arc),
        ("fanuc", "G2 X6. Y1. R1. F100\nG50.1 X0. I5.", arc),
        ("fanuc", "G2 X6. Y1. R1. F100\nG51.1 X0. R5.", arc),
    ] {
        let p = read(control, &format!("{go}{body}"));
        if !of(&p, Severity::Error).iter().any(|t| t.contains(part)) {
            passed.push((control, body, p.issues));
        }
    }
    assert!(passed.is_empty(), "{passed:#?}");
    // Zeros alone name the axes, and an R with no arc in force is no move.
    for body in [
        "G50.1 X0. Y0. Z0.",
        "G80 G50.1 X0. Y0. Z0.",
        "G0 G50.1 X0.",
        "G51.1 X0.\nG50.1 X0.",
        "G51.1 X0. R5.",
    ] {
        let p = read("fanuc", &format!("{go}{body}\nG0 X1. Y1. Z5."));
        assert!(of(&p, Severity::Error).is_empty(), "{body}: {:?}", p.issues);
    }
}
