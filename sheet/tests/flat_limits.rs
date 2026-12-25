//! Contours with a flat lead-in that stay refused: a small step far from the start, and a lead-out
//! that turns the path of the kerf's middle off too soon (#156). Provenance: our own programs, after
//! those of the review of #165.

mod common;

use common::*;
use nc2sc_sheet::{Config, Report};

fn plasma(kerf: f64, offset_path: bool, at: &str, path: &str) -> Report {
    let cfg = Config {
        kerf: Some(kerf),
        sheet: None,
        resolution: None,
        offset_path,
        ..config()
    };
    go_with(&[cut(at, &format!("G1 F2000.\n{path}"))], &cfg).report
}

/// A last side that is too low and steps up to its line 25 kerfs before the start, and one with a
/// square step. The same plate without the step is right.
#[test]
fn a_small_step_far_from_the_start_is_not_excused() {
    for (last, right) in [
        ("Y69.2\nX33.\nX35. Y70.\n", false),
        ("Y69.2\nX35.\nY70.\n", false),
        ("Y70.\n", true),
    ] {
        let path = format!("G3 X60. Y70. I10. J0.\nG1 X120.\nY0.\nX0.\n{last}X60.\nY80.\n");
        let r = plasma(1.0, true, "X50. Y80.", &path);
        assert_eq!(r.pass, right, "{last}: {:?}", r.issues);
        assert_eq!(rules(&r).contains(&"cut-after-drop"), !right, "{last}");
    }
}

/// With G41 the middle of the kerf turns off before the start when the lead-out leaves square to the
/// side. The contour is right and refused, and the error says why.
#[test]
fn the_error_names_the_lead_out_of_a_program_with_a_kerf_offset() {
    let lead = "G41.1 D1.5 X35. Y55.\nG3 X50. Y40. I15. J0.\nG1 X100.\nY0.\nX0.\nY40.\nX50.\n";
    let r = plasma(1.5, false, "X30. Y60.", &format!("{lead}Y50.\nG40 Y55."));
    assert_eq!(rules(&r), ["cut-after-drop"], "{:?}", r.issues);
    let text = &r.issues[0].text;
    assert!(text.contains("a lead-out square to the side"), "{text}");
    // The way out that it names.
    let away = format!("{lead}G3 X65. Y55. I0. J15.\nG1 G40 X70. Y60.");
    let r = plasma(1.5, false, "X30. Y60.", &away);
    assert!(r.pass, "{:?}", r.issues);
}
