//! The cycles of the Mazak EIA/ISO control (#7) where a wrong reading drills to another depth: the
//! distance mode of Z and R, a word given twice, and the synchronous tapping codes. Provenance: our own programs,
//! written by hand; the pages are in `src/mazak.rs`.

mod common;

use common::{h, run};
use gcode_sim::Outcome;
use gcode_sim::issue::Severity;

const HEAD: &str =
    "O1000 (OWN TEST)\nG21 G90 G17 G40 G80 G94\nT1 M6\nG54\nS8000 M3\nG0 X10. Y0.\nG43 Z5. H1 M8\n";
/// The line of the first block after [`HEAD`].
const NEXT: usize = 8;

/// Runs `blocks` after [`HEAD`]; the errors as rule and line.
fn after_head(blocks: &str) -> (Outcome, Vec<(&'static str, usize)>) {
    let o = run("mazak", &format!("{HEAD}{blocks}\nG80\nM30\n"), None);
    let all = o.report.issues.iter();
    let errors = all.filter(|i| i.severity == Severity::Error);
    let errors = errors.map(|i| (i.rule, i.line)).collect();
    (o, errors)
}

fn clean(blocks: &str) -> Outcome {
    let (o, errors) = after_head(blocks);
    assert_eq!(errors, [], "{blocks}: {:?}", o.report.issues);
    o
}

fn refused(blocks: &str, rule: &'static str, line: usize) -> Outcome {
    let (o, errors) = after_head(blocks);
    assert!(
        errors.contains(&(rule, line)),
        "{blocks}: {:?}",
        o.report.issues
    );
    assert!(!o.report.pass, "{blocks}");
    o
}

#[test]
fn a_synchronous_tapping_code_is_an_error_and_drills_nothing() {
    for code in ["G84.2", "G84.3"] {
        let p = format!("{code} X0. Y0. Z-3. R1. F100.\nX5.");
        let o = refused(&p, "code-not-interpreted", NEXT);
        for x in [0.05, 5.05] {
            assert_eq!(h(&o.dexel, x, 0.05), 0.0, "{code} {x}");
        }
    }
}

#[test]
fn the_r_of_a_cycle_follows_the_distance_mode_before_it() {
    // p.38 and p.202: this R is a level (G90) and this Z a distance from it (G91).
    for block in [
        "G81 G90 R-1. G91 X-10. Y0. Z-5. F100.",
        "G81 X0. Y0. Z-3. G91 R-4. F100.",
        "G91 G81 R-4. G90 X0. Y0. Z-3. F100.",
    ] {
        let o = refused(block, "distance-mixed", NEXT);
        assert_eq!(h(&o.dexel, 0.05, 0.05), 0.0, "{block}");
    }
    refused(
        "G81 X0. Y0. Z-3. R1. F100.\nG90 R2. G91 X5.",
        "distance-mixed",
        NEXT + 1,
    );
    // The R of an arc is a radius, in both modes.
    clean("G1 Z-1. F200.\nG2 R10. G91 X-20.\nG90 G0 Z5.");
}

#[test]
fn kept_cycle_data_are_not_read_in_the_other_distance_mode() {
    // Z and R are levels in G90, and distances in G91 (p.202). No fact says what the control does
    // with kept levels at a G91 position: read as distances, this hole ended at Z1 with no message.
    let o = refused("G81 X0. Y0. Z-4. R0. F100.\nG91 X5.", "cycle", NEXT + 1);
    assert_eq!(h(&o.dexel, 0.05, 0.05), -4.0);
    refused("G91 G81 X-10. Z-5. R-4. F100.\nG90 X5.", "cycle", NEXT + 1);
    refused(
        "G81 X0. Y0. Z-4. R1. F100.\nG91 X5. R-4.",
        "cycle",
        NEXT + 1,
    );
    // Both given again, or the mode of the data again: no error.
    let o = clean("G81 X0. Y0. Z-4. R1. F100.\nG91 X5. Z-5. R-4.\nX5.");
    assert_eq!(h(&o.dexel, 5.05, 0.05), -4.0);
    let o = clean("G81 X0. Y0. Z-4. R1. F100.\nG91\nG90 X5.");
    assert_eq!(h(&o.dexel, 5.05, 0.05), -4.0);
}

#[test]
fn a_machine_move_with_a_cycle_or_an_arc_code_is_an_error() {
    // The block ran as the machine move only: no hole, no arc, and no check of the cycle's words.
    for block in [
        "G53 G81 X0. Y0. Z-4. R1. D1.",
        "G53 G81 X0. Y0. Z-4. R1.",
        "G28 G81 X0. Y0. Z6. R1.",
        "G30 G83 X0. Y0. Z6. R1. Q1.",
        "G53 G2 X0. Y0. R10.",
        "G28 G3 X0. Y0. I-5.",
    ] {
        let o = refused(block, "motion-codes", NEXT);
        assert_eq!(h(&o.dexel, 0.05, 0.05), 0.0, "{block}");
    }
    // G0 and G1 with a machine move stay good.
    clean("G53 G0 Z0.");
    clean("G0 G28 Z6.");
}

#[test]
fn the_cycle_words_of_a_block_that_does_not_run_the_cycle_are_an_error() {
    // These blocks lost the word with no message, and the next hole used the R before it.
    for block in [
        "G4 P100 R2.",
        "G4 X1. R2.",
        "G4 P100 D1.",
        "G4 P100 K1.",
        "G4 P100 L2",
        "G53 Z0. R2.",
        "G28 Z6. R2.",
        "G30 Z6. D1.",
        "G50.1 X0. R2.",
    ] {
        let p = format!("G81 X0. Y0. Z-4. R1. F100.\n{block}\nX5.");
        refused(&p, "cycle", NEXT + 1);
    }
    // A dwell between two holes, with its own words only.
    for dwell in ["G4 P100", "G4 X1."] {
        let o = clean(&format!("G81 X0. Y0. Z-4. R1. F100.\n{dwell}\nX5."));
        assert_eq!(h(&o.dexel, 5.05, 0.05), -4.0, "{dwell}");
    }
}

#[test]
fn a_repeat_count_or_an_offset_number_is_whole_as_written() {
    // The rest is lost in a floating-point number, so the text decides.
    for l in ["L1.00000000000000001", "L0.99999999999999999", "L1.5"] {
        let o = refused(&format!("G81 X0. Y0. R1. Z-4. {l}"), "cycle", NEXT);
        assert_eq!(h(&o.dexel, 0.05, 0.05), 0.0, "{l}");
    }
    for p in [
        "P300.00000000000000001",
        "P6.99999999999999999",
        "P-0.00000000000000001",
    ] {
        refused(&format!("G54.1 {p}"), "work-offset", NEXT);
    }
    for (p, l) in [("P7.0", "L1.0"), ("P7.", "L1."), ("P 007", "L 01")] {
        clean(&format!("G54.1 {p}\nG81 X0. Y0. R1. Z-4. {l} F100."));
    }
}

#[test]
fn a_word_given_twice_is_an_error_and_its_block_is_not_run() {
    for block in [
        "G91 G81 X-3. Z-5. R-4. L1 L3 F100.",
        "G91 G81 X2. Z-5. R-4. L1 L2.5 F100.",
        "G81 X0. X5. Y0. Z-4. R1. F100.",
        "G81 X0. Y0. Z-2. Z-4. R1. F100.",
        "G81 X0. Y0. Z-4. R1. R-1. F100.",
        "G1 X0. X5. Z-1. F100.",
        "G2 X-10. Y0. R10. R20. F100.",
        "G3 X-10. Y0. I-10. I-5. F100.",
        "G28 Z6. Z7.",
        "G4 X1. X2.",
    ] {
        let o = refused(block, "word-twice", NEXT);
        for x in [0.05, 5.05, 7.05, 12.05] {
            assert_eq!(h(&o.dexel, x, 0.05), 0.0, "{block} {x}");
        }
    }
    // The next hole does not use the Z or R of the refused block.
    refused("G81 X0. Y0. Z-2. Z-4. R1. F100.\nX5.", "cycle", NEXT + 1);
    // Two G or M codes, and an axis word in the block after, are no word given twice.
    clean("G90 G0 X0. M8 M3\nX5.");
}
