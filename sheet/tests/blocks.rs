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
