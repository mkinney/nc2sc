//! Blocks that the control refuses or that have no one meaning, and rapids in Z.
//! Provenance: our own programs.

mod common;

use common::*;

/// The blocks of [`outline`] with one of them changed.
fn outline_with(old: &str, new: &str) -> String {
    let o = outline();
    assert!(o.contains(old), "{old}");
    o.replacen(old, new, 1)
}

#[test]
fn a_rapid_in_z_only_with_the_torch_on_is_an_error() {
    for (old, new) in [
        ("G16\n", "G16\nG0 Z10.\n"),
        // After G40, and with an X that is no move.
        ("G40\n", "G40\nG0 Z10.\n"),
        ("G40\n", "G40\nG0 X20. Z10.\n"),
        ("G40\n", "G40\nG91 G0 Z10.\nG90\n"),
    ] {
        let r = go(&[outline_with(old, new)]).report;
        assert_eq!(rules(&r), ["rapid-with-head-on"], "{new}: {:?}", r.issues);
        assert!(!r.pass);
    }
    // A feed in Z with the torch on, and a rapid in Z with it off, are right.
    for (old, new) in [
        ("G16\n", "G16\nG1 Z2. F2000.\n"),
        ("G15\n", "G15\nG0 Z10.\n"),
        ("M205\n", "M205\nG0 Z10.\n"),
    ] {
        let r = go(&[outline_with(old, new)]).report;
        assert_eq!(rules(&r), Vec::<&str>::new(), "{new}: {:?}", r.issues);
    }
}

#[test]
fn two_codes_of_one_modal_group_in_a_block_are_an_error() {
    for block in [
        "G0 G1 Y30. F2000.",
        "G1 G0 Y30. F2000.",
        "G1 G1 Y30. F2000.",
        "G80 G1 Y30. F2000.",
        "G20 G21",
        "G17 G17",
        "G90 G91",
        "G90.1 G91.1",
        "G93 G94",
        "G40 G41.1 D1.",
        "G43 G49",
        "G54 G55",
        "G61 G64",
        "G98 G99",
        "G4 G30 P1.",
        "G1 G30 X5.",
        "M0 M1",
        "M2 M30",
        "M48 M49",
        "M8 M9",
    ] {
        let new = format!("{block}\nG1 Y30. F2000.\n");
        let r = go(&[outline_with("G1 Y30. F2000.\n", &new)]).report;
        assert!(
            !r.pass && rules(&r).contains(&"modal-group"),
            "{block}: {:?}",
            r.issues
        );
    }
    // Different groups, and M7 with M8 (the control allows both), are right.
    for block in [
        "G21 G90 G17 G91.1 G94 G49 G98 G64",
        "M7 M8",
        "M8 M48",
        "G1 G4 P1.",
    ] {
        let r = go(&[outline_with("G16\n", &format!("{block}\nG16\n"))]).report;
        assert_eq!(rules(&r), Vec::<&str>::new(), "{block}: {:?}", r.issues);
    }
}

#[test]
fn a_dwell_does_not_hide_the_move_of_its_block() {
    // The rapid is seen, and a feed beside G4 cuts as it does alone.
    let r = go(&[outline_with("G40\n", "G40\nG4 P1. G0 X15.\nG1 X20.\n")]).report;
    // With the offset off, it goes from Y30.5 to Y30: into the part, which is loose by then.
    assert_eq!(
        rules(&r),
        ["cut-after-drop", "rapid-with-head-on"],
        "{:?}",
        r.issues
    );
    let plain = go(&[outline()]).report;
    let r = go(&[outline_with("X40.\n", "G4 P1. X40.\n")]).report;
    assert_eq!(rules(&r), Vec::<&str>::new(), "{:?}", r.issues);
    assert_eq!(r.cut_length_mm, plain.cut_length_mm);
    // The time is needed and is not below zero (UM10770 p.128).
    for (block, rule) in [("G4", "missing-word"), ("G4 P-1.", "bad-word")] {
        let r = go(&[outline_with("G16\n", &format!("{block}\nG16\n"))]).report;
        assert_eq!(rules(&r), [rule], "{block}: {:?}", r.issues);
    }
}

#[test]
fn axis_words_beside_a_code_that_stores_a_position_are_an_error() {
    for block in ["G0 G28.1 X15.", "G30.1 X15.", "G28.1 Z5."] {
        let r = go(&[outline_with("G40\n", &format!("G40\n{block}\n"))]).report;
        assert!(
            rules(&r).contains(&"not-interpreted"),
            "{block}: {:?}",
            r.issues
        );
    }
}

#[test]
fn a_torch_code_in_a_block_with_any_move_is_an_error() {
    for block in [
        "G3 I-5. J0. M205",
        "G3 I-5. M205",
        "G3 J5. M205",
        "G2 X20. Y5. I-5. M205",
    ] {
        let r = go(&[cut("X5. Y5.", &format!("G1 X20. F100.\n{block}"))]).report;
        assert!(
            !r.pass && rules(&r).contains(&"order-not-known"),
            "{block}: {:?}",
            r.issues
        );
    }
    // Z and G30 too: whether the torch is on in the move is not known.
    for (old, new) in [
        ("G16\n", "G16 G0 Z10.\n"),
        ("G16\n", "G16 G30 Z5.\n"),
        ("M205\n", "G1 Z10. M205\n"),
    ] {
        let r = go(&[outline_with(old, new)]).report;
        assert!(
            !r.pass && rules(&r).contains(&"order-not-known"),
            "{new}: {:?}",
            r.issues
        );
    }
}

#[test]
fn an_arc_with_only_r_or_k_is_an_error() {
    for block in ["G3 R5.", "G3 K1."] {
        let r = go(&[cut("X5. Y5.", &format!("G1 X20. F100.\n{block}"))]).report;
        assert!(rules(&r).contains(&"arc"), "{block}: {:?}", r.issues);
    }
}

#[test]
fn an_arc_with_a_radius_and_a_centre_is_an_error() {
    for block in [
        "G2 X20. Y10. R5. I50. J20.",
        "G3 X20. Y10. R5. I5.",
        "G2 X20. Y10. J0. R5.",
    ] {
        let r = go(&[cut("X10. Y10.", &format!("{block} F500."))]).report;
        assert!(
            !r.pass && rules(&r).contains(&"arc"),
            "{block}: {:?}",
            r.issues
        );
    }
    // Each of the two alone is right.
    for block in ["G2 X20. Y10. R5.", "G2 X20. Y10. I5. J0."] {
        let r = go(&[cut("X10. Y10.", &format!("{block} F500."))]).report;
        assert_eq!(rules(&r), ["open-cut"], "{block}: {:?}", r.issues);
    }
}

#[test]
fn an_arc_word_that_no_move_takes_is_an_error() {
    // G2 is in force, but the block has no arc: nothing takes the word.
    for block in [
        "P3",
        "L2",
        "G2 P3",
        "M8 P3",
        "G30 I5.",
        "G30 R5.",
        "G28.1 R5.",
    ] {
        let blocks = format!("G2 X20. Y10. R5. F500.\nM205\n{block}\nG0 X50. Y50.\nG16\nG1 X60.");
        let r = go(&[cut("X10. Y10.", &blocks)]).report;
        assert!(
            !r.pass && rules(&r).contains(&"not-interpreted"),
            "{block}: {:?}",
            r.issues
        );
    }
    // The dwell takes its P, also with G2 in force.
    let r = go(&[cut("X10. Y10.", "G2 X20. Y10. R5. F500.\nG4 P3.")]).report;
    assert_eq!(rules(&r), ["open-cut"], "{:?}", r.issues);
}

#[test]
fn a_code_with_more_than_one_decimal_is_an_error() {
    for (old, new) in [
        ("G1 Y30.", "G1.01 Y30."),
        ("G1 Y30.", "G0.96 Y30."),
        ("G41.1", "G41.12"),
        ("M205\n", "M205.04\n"),
        ("G16\n", "G16.001\n"),
    ] {
        let r = go(&[outline_with(old, new)]).report;
        assert!(
            !r.pass && rules(&r).contains(&"not-interpreted"),
            "{new}: {:?}",
            r.issues
        );
    }
    // Zeros after the point change nothing.
    let r = go(&[outline_with("G1 Y30.", "G01.00 Y30.")]).report;
    assert_eq!(rules(&r), Vec::<&str>::new(), "{:?}", r.issues);
}

#[test]
fn a_p_d_or_h_word_that_no_code_of_the_block_takes_is_an_error() {
    for block in ["G1 X30. P2.", "G1 X30. D1.", "G1 X30. H1"] {
        let r = go(&[outline_with("X40.\n", &format!("{block}\nX40.\n"))]).report;
        assert_eq!(rules(&r), ["not-interpreted"], "{block}: {:?}", r.issues);
    }
}

#[test]
fn two_torch_codes_in_a_block_are_an_error() {
    for block in ["G16 M205", "G16 M203", "G15 G16"] {
        let r = go(&[outline_with("G16\n", &format!("{block}\n"))]).report;
        assert!(
            !r.pass && rules(&r).contains(&"order-not-known"),
            "{block}: {:?}",
            r.issues
        );
    }
}
