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
        ("centroid", "G68 X0 Y0 R30", "G68"),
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
