//! The SINUMERIK dialect (#5): tools from comments, tapping, and the facts of its codes. The
//! programs are written by hand for these tests, from the facts in data/ncfacts.

mod common;

use std::path::PathBuf;

use common::{config, h, rules};
use gcode_sim::tools;

/// The comment after `;` gives a tool its shape; a tool that taps takes no assumed angle (#54).
#[test]
fn tools_from_comments_and_tapping() {
    let mut cfg = config("sinumerik");
    cfg.tools = tools::parse_table("units mm\n").unwrap();
    cfg.assumed.drill = Some(118.0);
    let with = |comment: &str, hole: &str| {
        let text =
            format!("G17 G90 G71\n{comment}\nT8 M6\nS900 M3\nG0 X0 Y0\nZ5\n{hole}\nG0 Z5\nM30\n");
        gcode_sim::run(&text, "test.mpf", None, &cfg).unwrap()
    };
    let plain = "; T8 6mm drill - DRILL D6";
    // Only `;` starts a comment here, so brackets in it change nothing.
    for comment in [
        plain,
        "; (T8 6mm drill - DRILL D6)",
        ";T8 6mm drill - DRILL D6 ",
    ] {
        let o = with(comment, "G1 Z-4 F100");
        assert_eq!(o.report.errors, 0, "{comment}: {:?}", o.report.issues);
        assert!((h(&o.dexel, 0.05, 0.05) + 4.0).abs() < 0.1);
    }
    // Any other comment of the tool still leaves it with no shape.
    for other in ["; T8 M6 tap", "; (T8) tap", "; T8 (long) - DRILL D6"] {
        let o = with(&format!("{plain}\n{other}"), "G1 Z-4 F100");
        assert!(o.report.errors > 0, "{other}");
    }
    for tap in [
        "G331 Z-4 K1",
        "G33 Z-4 K1",
        "G63 Z-4",
        "CYCLE84(5,0,1,-4)",
        "MCALL CYCLE840(5)",
    ] {
        let found = rules(&with(plain, tap));
        assert!(
            found.iter().any(|r| r.0 == "assumed-angle-tapping"),
            "{tap}: {found:?}"
        );
    }
}

/// `--facts`: each code that is run is in the facts of the control, but for M8 (no fact names it).
#[test]
fn the_codes_that_are_run_are_in_the_facts() {
    let mut cfg = config("sinumerik");
    cfg.facts_dir = Some(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data/ncfacts"));
    let codes = "G17 G90 G710 G94 G40 G54 G60 G601 G55 G56 G57 G505 G570 G602 G9 G603 G64 G93 G95 G4 G500 \
        G153 G53 G41 G42 G18 G19 M6 M3 M4 M5 M19 M40 M41 M42 M43 M44 M45 M0 M1 M7 M9 G0 G1 G2 G3 G91 G70 \
        G700 G71 M17";
    let program = codes.replace(' ', "\n");
    let o = gcode_sim::run(&program, "test.mpf", None, &cfg).unwrap();
    let mut found = rules(&o);
    assert!(found.iter().any(|r| r.0 == "cutter-comp"), "{found:?}");
    found.retain(|r| r.0 == "code-not-in-facts");
    assert_eq!(found, []);
    let o = gcode_sim::run("G71\nM8\n", "test.mpf", None, &cfg).unwrap();
    assert!(rules(&o).contains(&("code-not-in-facts", 2)));
}
