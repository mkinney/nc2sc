//! The Okuma OSP control (#114): circles and helices that are right and were refused, the forms of
//! the block skip, and what the report says about G15 and G4.
//! Provenance: our own hand-written programs; the rules are from #114 and from ncfacts
//! `okuma-osp-p200m` (pages in `src/okuma_sources.rs`).

mod common;

use std::f64::consts::TAU;

use common::okuma::{HEAD_LINES, after_head, errors, refused};
use common::{h, rules};

#[test]
fn a_full_circle_with_a_third_axis_that_stays_is_cut() {
    for circle in [
        "G2 X0. Y0. Z-1. I5.",
        "G2 Z-1. I5.",
        "G91 G2 X0. Y0. Z0. I5.",
        "G91 G3 Z0. I5.",
    ] {
        let o = after_head(&format!("G1 Z-1. F100\n{circle}\n"));
        assert_eq!(errors(&o), [], "{circle}: {:?}", o.report.issues);
        assert_eq!(h(&o.dexel, 10.0, 0.05), -1.0, "{circle}");
        assert!((o.program.arcs[0].sweep.abs() - TAU).abs() < 1e-9);
    }
    let o = after_head("G18 G2 X0. Y0. Z5. I5. F100\n");
    assert_eq!(errors(&o), [], "{:?}", o.report.issues);
    // With a move of the third axis it is a helix of one turn, and the control refuses it.
    refused("G2 X0. Y0. Z4.999 I5. F100\n", "arc");
    refused("G91 G2 X0. Y0. Z-0.001 I5. F100\n", "arc");
    refused("G18 G2 X0. Y0.001 Z5. I5. F100\n", "arc");
}

/// The number of the third axis is the same, but it is one of another zero, so the axis may move.
#[test]
fn a_full_circle_with_a_third_axis_of_another_offset_may_be_a_helix() {
    for (before, circle) in [
        ("G15 H2\nG0 X0. Y0.\n", "G2 Z5. I5. F100"),
        ("G15 H2\nG0 X0. Y0.\n", "G2 X0. Y0. Z5. I5. F100"),
        ("G15 H2\nG0 X0. Z5.\n", "G18 G2 Y0. I5. F100"),
        // Another tool length offset moves Z too.
        ("G56 H2\n", "G2 Z5. I5. F100"),
        ("G56 H2\n", "G91 G2 Z0. I5. F100"),
        // No fact says that a Z in G91 takes the new length up.
        ("G56 H2\nG91 G0 Z0.\n", "G90 G2 X0. Y0. Z5. I5. F100"),
        ("G56 H2\nG91 G0 Z-1.\n", "G90 G2 X0. Y0. Z4. I5. F100"),
        // Nor after a return to the first length: the tool may have moved under the other one.
        (
            "G56 H2\nG91 G1 Z-6. F100\nG56 H1\n",
            "G90 G2 X0. Y0. Z-1. I5.",
        ),
        (
            "G56 H2\nG91 G1 Z-6. F100\nG56 H1\n",
            "G91 G2 X0. Y0. Z0. I5.",
        ),
        (
            "G56 H2\nG90 G0 Z5.\nG56 H1\nG91 G0 Z-1.\nG56 H2\n",
            "G90 G2 X0. Y0. Z4. I5. F100",
        ),
        (
            "G56 H2\nG91 G0 Z-1.\nG56 H1\nG0 Z0.\n",
            "G90 G2 X0. Y0. Z4. I5. F100",
        ),
        // No fact says that a move without Z leaves a new length alone.
        ("G56 H2\nG0 X0.\nG56 H1\n", "G2 X0. Y0. Z5. I5. F100"),
        ("G53\nG0 X0.\nG56 H1\n", "G91 G2 X0. Y0. Z0. I5. F100"),
    ] {
        let o = after_head(&format!("{before}{circle}\n"));
        let line = HEAD_LINES + before.lines().count() + 1;
        assert_eq!(errors(&o), [("arc", line)], "{before}{circle}");
        assert!(!o.report.pass);
    }
    for body in [
        // Z has moved in the new offset, or its word is an incremental zero, or it has no word.
        "G15 H2\nG0 X0. Y0. Z5.\nG2 Z5. I5. F100",
        "G15 H2\nG0 X0. Y0.\nG91 G2 Z0. I5. F100",
        "G15 H2\nG0 X0. Y0.\nG2 I5. F100",
        "G56 Z5. H2\nG2 Z5. I5. F100",
        // Whether the first Z in G91 took the length up or not, the zero moves nothing.
        "G56 H2\nG91 G0 Z-1.\nG2 X0. Y0. Z0. I5. F100",
        "G56 H2\nG91 G0 Z-1.\nG90 G0 Z4.\nG2 Z4. I5. F100",
        "G15 H1\nG56 H1\nG0 X0. Y0.\nG2 Z5. I5. F100",
        "G91 G1 Z-6. F100\nG90 G2 Z-1. I5.",
        // A Z in G90 settles it again, and a length that no move ran under changes nothing.
        "G56 H2\nG91 G1 Z-6. F100\nG56 H1\nG90 G0 Z-1.\nG2 X0. Y0. Z-1. I5.",
        "G56 H2\nG56 H1\nG2 X0. Y0. Z5. I5. F100",
    ] {
        let o = after_head(&format!("{body}\n"));
        assert_eq!(errors(&o), [], "{body}: {:?}", o.report.issues);
    }
}

/// The arc starts at a place of another offset and ends at one of the offset in force, so its shape
/// depends on the distance between the two (#114, #141).
#[test]
fn an_arc_from_a_place_of_another_offset_is_an_error() {
    for (before, arc) in [
        ("G56 H2\n", "G18 G2 X0. Y0. Z5. I5. F100"),
        ("G56 H2\n", "G18 G2 X10. Z5. I5. F100"),
        ("G56 H2\n", "G91 G18 G2 X10. Z0. I5. F100"),
        ("G15 H2\nG0 X0. Y0.\n", "G18 G2 X0. Y0. Z5. I5. F100"),
        ("G15 H2\nG0 Z5.\n", "G2 X0. Y0. Z5. I5. F100"),
        ("G15 H2\nG0 X0. Z5.\n", "G2 X10. Y0. I5. F100"),
        ("G0 Z5.\n", "G16 H2 G2 X10. Y0. I5. F100"),
    ] {
        let o = after_head(&format!("{before}{arc}\n"));
        let line = HEAD_LINES + before.lines().count() + 1;
        assert_eq!(errors(&o), [("arc", line)], "{before}{arc}");
    }
    for body in [
        "G56 H2\nG0 Z5.\nG18 G2 X10. Y0. Z5. I5. F100",
        "G56 H2\nG91 G0 Z0.\nG18 G2 X10. Z0. I5. F100",
        "G15 H2\nG0 X0. Y0.\nG2 X10. Y0. I5. F100",
        "G15 H2\nG0 X0. Y0.\nG91 G18 G2 X10. Z0. I5. F100",
        "G56 H2\nG2 X10. Y0. I5. F100",
    ] {
        let o = after_head(&format!("{body}\n"));
        assert_eq!(errors(&o), [], "{body}: {:?}", o.report.issues);
    }
}

#[test]
fn a_helix_a_hair_from_a_full_turn_is_not_one() {
    // The end is 2e-7 mm off the line from the centre through the start: 4e-8 radians.
    for (arc, sweep) in [
        ("G2 X0.001 Y0. Z4. I5. J0.001", -TAU),
        ("G3 X0.001 Y0. Z4. I5. J0.001", 0.0),
        ("G2 X0.002 Y0. Z4. I5. J0.001", -TAU),
        ("G91 G3 X0.001 Y0. Z-1. I5. J0.001", 0.0),
    ] {
        let o = after_head(&format!("{arc} F100\n"));
        assert_eq!(errors(&o), [], "{arc}: {:?}", o.report.issues);
        let got = o.program.arcs[0].sweep;
        assert!((got - sweep).abs() < 1e-6 && got != sweep, "{arc}: {got}");
    }
    // Float rounding of a slanted full turn is no such hair, also far from zero.
    for (from, arc) in [
        ("X0.1 Y0.2", "X0.106 Y0.208 I3. J4."),
        ("X900000.1 Y900000.2", "X900000.106 Y900000.208 I3. J4."),
        ("X0.1 Y0.2", "G91 X0.006 Y0.008 I300. J400."),
    ] {
        let o = after_head(&format!("G0 {from}\nG3 {arc} Z4. F100\n"));
        assert_eq!(errors(&o), [("arc", HEAD_LINES + 2)], "{from} {arc}");
    }
}

#[test]
fn a_block_skip_can_have_a_name_before_it_and_a_switch_after_it() {
    for block in [
        "N1 /G0 X5.",
        "N1/G0 X5.",
        "/1 G0 X5.",
        "/2 G0 X5.",
        "/3G0 X5.",
        "N12 /2 G0 X5. (a / b)",
    ] {
        let o = after_head(&format!("{block}\n"));
        assert_eq!(errors(&o), [], "{block}: {:?}", o.report.issues);
        let skip = ("block-skip", HEAD_LINES + 1);
        assert!(rules(&o).contains(&skip), "{block}");
        assert_eq!(o.program.moves.last().unwrap().to[0], 5.0, "{block}");
    }
    for block in [
        "/4 G0 X5.",
        "/12 G0 X5.",
        "/1.5 G0 X5.",
        "/1 /2 G0 X5.",
        "N1 G0 /X5.",
        "G0 /1 X5.",
    ] {
        refused(&format!("{block}\n"), "word-format");
    }
}

/// The H of G15, G16 and G56 is read, so the check for lost words (#170) says nothing of it. A word
/// that nothing takes is one error, and not a warning too.
#[test]
fn an_h_that_a_block_takes_is_not_called_lost() {
    let told = |body: &str| {
        let all = rules(&after_head(body)).into_iter();
        let found: Vec<_> = all.filter(|r| r.0 == "word-not-read").collect();
        found
    };
    for body in ["", "G56 H2 Z6.\n", "G15 H2 X5.\n", "G16 H3 X5.\n"] {
        assert_eq!(told(body), [], "{body}");
    }
    for word in ["H2", "P5", "Q5.", "D2"] {
        let one = [("word-not-read", HEAD_LINES + 1)];
        assert_eq!(told(&format!("G0 X5. {word}\n")), one, "{word}");
    }
}

#[test]
fn the_report_says_from_where_g15_holds_and_the_longest_dwell() {
    let o = after_head("");
    let s = o.report.control_sources.join("\n");
    assert!(
        s.contains("for its own block and the blocks after it"),
        "{s}"
    );
    assert!(s.contains("99999.999 s"), "{s}");
}
