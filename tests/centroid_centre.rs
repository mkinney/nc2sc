//! #133: a Centroid G51 that does not give the centre of an axis that it scales or mirrors is an
//! error, because bit 4 of machine parameter 2 sets that centre. Provenance: our own programs; the
//! rule is in the Centroid M-Series Mill Operators Manual, CNC12 V4.20, printed p.219 and p.284.

mod common;

use common::{h, run};
use gcode_sim::issue::Severity;

/// The errors, as (rule, line, text), of a hole at X12 after this G51 (line 5), and its outcome.
fn hole_after(
    control: &str,
    g51: &str,
) -> (Vec<(&'static str, usize, String)>, gcode_sim::Outcome) {
    let p = format!(
        "G21 G90 G17\nT1 M6\nS1000 M3\nG0 X10. Y0. Z5.\n{g51}\nG0 X12. Y0. Z5.\nG1 Z-2. F100\nG0 Z5.\nG50\nM30\n"
    );
    let o = run(control, &p, None);
    let errors = o.report.issues.iter();
    let errors = errors.filter(|i| i.severity == Severity::Error);
    let errors = errors.map(|i| (i.rule, i.line, i.text.clone())).collect();
    (errors, o)
}

#[test]
fn a_g51_without_the_centre_of_a_scaled_axis_is_an_error() {
    for (g51, axis) in [
        ("G51 I-1", 'X'),
        ("G51 Y0 I-1", 'X'),
        ("G51 X0 J-1", 'Y'),
        ("G51 J2", 'Y'),
        ("G51 X0 I2 J2", 'Y'),
        ("G51 X0 Y0 K2", 'Z'),
        ("G51 I2 J2 K2", 'X'),
    ] {
        let (errors, _) = hole_after("centroid", g51);
        assert_eq!(errors.len(), 1, "{g51}: {errors:?}");
        let (rule, line, text) = &errors[0];
        assert_eq!((*rule, *line), ("not-simulated", 5), "{g51}");
        assert!(text.contains(&format!("G51 with no {axis} ")), "{text}");
        assert!(text.contains("parameter 2"), "{text}");
    }
}

#[test]
fn a_g51_with_the_centre_of_each_scaled_axis_runs() {
    // Mirrored about X0 the hole is at X-12, and about X10 at X8.
    for (g51, x) in [
        ("G51 X0 I-1", -12.0),
        ("G51 X10 I-1", 8.0),
        ("G51 X0 Y0 Z0 I-1 J1 K1", -12.0),
        // An axis with the factor 1 stays where it is about any centre.
        ("G51 Y0 J-1", 12.0),
        ("G51", 12.0),
        ("G51 I1 J1 K1", 12.0),
    ] {
        let (errors, o) = hole_after("centroid", g51);
        assert_eq!(errors, [], "{g51}");
        assert!((h(&o.dexel, x + 0.05, 0.05) + 2.0).abs() < 1e-6, "{g51}");
    }
}

#[test]
fn a_haas_g51_still_takes_the_position_of_the_tool() {
    // Haas 96-8210 p.387 to p.392: not a setting there.
    assert_eq!(hole_after("haas", "G51 P1.5").0, []);
}
