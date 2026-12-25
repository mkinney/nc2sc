//! Right contours with a flat lead-in, the wrong programs beside them, and what leads and starts do to
//! a contour that closes (#156). The wrong last sides without a flat lead-in are in last_side.rs.
//! Provenance: our own programs.

mod common;

use common::*;
use gcode_sim::issue::Severity;
use nc2sc_sheet::codes::Jet;
use nc2sc_sheet::pieces::Kind;
use nc2sc_sheet::process::ProcessOptions;
use nc2sc_sheet::{Config, Report, run};

const NONE: [&str; 0] = [];

/// One cut from `at` with the codes of the control.
fn read(control: &str, kerf: f64, at: &str, path: &str) -> Report {
    let (first, last) = match control {
        "tormach-plasma" => ("G15\nG16\nG1 F2000.\n", "M205\nG30\n"),
        "waterjet-iso" => ("M10\nG4 P0.3\nM12\nG4 P0.8\nG1 F300.\n", "M13\nM11\n"),
        _ => ("M4 S800\nG1 F1000.\n", "M5\n"),
    };
    let mut process = ProcessOptions::default();
    if control == "waterjet-iso" {
        process.jet = Jet {
            water: Some([10, 11]),
            abrasive: Some([12, 13]),
        };
    }
    let cfg = Config {
        control: control.into(),
        sheet: None,
        kerf: Some(kerf),
        resolution: None,
        offset_path: true,
        process,
        ..config()
    };
    let text = format!("G21 G90 G94 G17 G40\nG0 {at}\n{first}{path}{last}M30\n");
    run(&text, "lead.nc", &cfg).unwrap().report
}

fn laser(at: &str, path: &str) -> Report {
    read("grbl-laser", 0.2, at, path)
}

fn has(r: &Report, severity: Severity, rule: &str) -> bool {
    let mut all = r.issues.iter();
    all.any(|i| i.severity == severity && i.rule == rule)
}

/// Round a plate of 20 by 15 mm from the middle of its upper side, and out.
const PLATE: &str = "X20.\nY0.\nX0.\nY15.\nX10.\nY18.\n";

#[test]
fn a_right_contour_with_a_flat_arc_passes() {
    for (control, kerf) in [
        ("grbl-laser", 0.2),
        ("waterjet-iso", 1.0),
        ("tormach-plasma", 1.5),
    ] {
        // From steep to very flat: 2 to 50 kerfs, on a plate that is large against them.
        for kerfs in [2.0, 5.0, 7.0, 15.0, 50.0] {
            let r = kerfs * kerf;
            let (w, h) = (300.0 * kerf, 200.0 * kerf);
            let at = format!("X{:.3} Y{:.3}", w / 2.0 - r, h + r);
            let path = format!(
                "G3 X{:.3} Y{h:.3} I{r:.3} J0.\nG1 X{w:.3}\nY0.\nX0.\nY{h:.3}\nX{:.3}\nY{:.3}\n",
                w / 2.0,
                w / 2.0,
                h + r
            );
            let got = read(control, kerf, &at, &path);
            assert_eq!(rules(&got), NONE, "{control} {kerfs}: {:?}", got.issues);
            assert!(got.pass);
            let part = of(&got, Kind::Part);
            assert_eq!(part.len(), 1);
            // The part is that of the contour alone: nothing is missing.
            let want = (w - kerf) * (h - kerf);
            assert!((part[0].area_mm2 - want).abs() < 0.5 * kerf * kerf);
            // It is not silent where the part is loose before the end.
            let said = has(&got, Severity::Note, "flat-lead-in");
            assert!(said || kerfs < 10.0, "{control} {kerfs}");
        }
    }
}

#[test]
fn the_programs_of_the_issue_pass() {
    let r = laser("X7. Y18.", &format!("G3 X10. Y15. I3. J0.\nG1 {PLATE}"));
    assert_eq!(rules(&r), NONE, "{:?}", r.issues);
    assert!(has(&r, Severity::Note, "flat-lead-in"));
    let two = "G3 X10. Y15. I3. J0.\nG1 X20.\nY0.\nX0.\nY15.\nX10.\nY18.\nX37.\nG3 X40. Y15. I3. J0.\nG1 X50.\nY0.\nX30.\nY15.\nX40.\nY18.\n";
    let r = laser("X7. Y18.", two);
    assert_eq!(rules(&r), NONE, "{:?}", r.issues);
    assert_eq!(of(&r, Kind::Part).len(), 2);
    // The same on plasma, with an arc of ten kerfs.
    let path = "G3 X50. Y60. I15. J0.\nG1 X100.\nY0.\nX0.\nY60.\nX50.\nY70.\n";
    let r = read("tormach-plasma", 1.5, "X35. Y75.", path);
    assert_eq!(rules(&r), NONE, "{:?}", r.issues);
}

#[test]
fn a_straight_flat_lead_in_passes() {
    for deg in [5.0_f64, 8.0, 12.0, 20.0] {
        let (s, c) = deg.to_radians().sin_cos();
        let at = format!("X{:.3} Y{:.3}", 10.0 - 6.0 * c, 15.0 + 6.0 * s);
        let r = laser(&at, &format!("X10. Y15.\n{PLATE}"));
        assert_eq!(rules(&r), NONE, "{deg}: {:?}", r.issues);
    }
}

#[test]
fn a_bent_flat_lead_in_stays_an_error() {
    // Its corner is three kerfs or one above the contour. The last side of a contour that starts at
    // that corner may have missed it: the two programs are the same path.
    for (at, corner) in [("X5. Y20.", "Y15.6"), ("X8. Y20.", "Y15.2")] {
        let r = laser(at, &format!("{corner}\nX10. Y15.\n{PLATE}"));
        assert_eq!(rules(&r), ["cut-after-drop"], "{corner}: {:?}", r.issues);
        assert!(r.issues[0].text.contains("a steeper lead-in avoids it"));
    }
    assert!(laser("X10. Y20.", &format!("Y15.\n{PLATE}")).pass);
}

#[test]
fn a_last_side_that_misses_the_flat_lead_in_is_an_error() {
    // Too low all the way, too low and back up on the first side, and below the first side for
    // 5 mm and back to the start under it.
    for last in [
        "Y14.85\nX14.\nY18.\n",
        "Y14.85\nX10.\nX14. Y15.\nY18.\n",
        "Y14.85\nX15.\nY14.92\nX10. Y15.\nY18.\n",
        "Y15.\nX10.\nX15. Y14.8\nY18.\n",
    ] {
        let path = format!("G3 X10. Y15. I3. J0.\nG1 X20.\nY0.\nX0.\n{last}");
        let r = laser("X7. Y18.", &path);
        assert!(!r.pass, "{last}: {:?}", r.issues);
        assert!(rules(&r).contains(&"cut-after-drop"), "{last}");
    }
    // The first of two contours is right, the second one is not.
    let two = "G3 X10. Y15. I3. J0.\nG1 X20.\nY0.\nX0.\nY15.\nX10.\nY18.\nX37.\nG3 X40. Y15. I3. J0.\nG1 X50.\nY0.\nX30.\nY14.85\nX44.\nY18.\n";
    let r = laser("X7. Y18.", two);
    assert_eq!(rules(&r), ["cut-after-drop"], "{:?}", r.issues);
}

/// Each contour starts at X20 Y30 behind a lead-in, and its last side comes in too low, by less than
/// the kerf of 1.5 mm, and goes back to the end of the first side, which is a point of the program.
#[test]
fn a_last_side_that_missed_the_start_is_never_taken_for_a_flat_lead_in() {
    let mut refused = 0;
    for (at, lead) in [
        ("X20. Y36.", "Y30.\n"),
        ("X17. Y33.", "G3 X20. Y30. I3. J0.\nG1\n"),
        ("X10. Y40.", "G3 X20. Y30. I10. J0.\nG1\n"),
        ("X10.152 Y31.736", "X20. Y30.\n"),
        ("X20. Y30.", ""),
    ] {
        for low in [0.5, 0.9, 1.4] {
            for side in [5.0, 9.0, 15.0] {
                let (y, x) = (30.0 - low, 20.0 + side);
                for step in ["Y25.\n", ""] {
                    let path =
                        format!("{lead}X{x}\n{step}X45.\nY0.\nX0.\nY{y}\nX20.\nX{x} Y30.\nY36.\n");
                    let r = read("grbl-laser", 1.5, at, &path);
                    let taken = r.issues.iter().any(|i| i.rule == "flat-lead-in");
                    assert!(!taken, "{at} {path}: {:?}", r.issues);
                    refused += usize::from(rules(&r).contains(&"cut-after-drop"));
                }
            }
        }
    }
    assert!(refused > 60, "{refused} of 90");
}

/// The last side is too low and its lead-out goes up through the start, or it rises to the start in
/// its last few kerfs: the path closes exactly, and the part has a step there that nobody wants. 0.2.0
/// refuses these, and the rule for flat lead-ins let them pass.
#[test]
fn a_step_beside_the_start_is_never_taken_for_a_flat_lead_in() {
    let mut refused = 0;
    for (at, lead) in [
        ("X20. Y50.", "G3 X30. Y40. I10. J0.\nG1\n"),
        ("X13. Y43.", "X30. Y40.\n"),
        ("X20. Y49.", "Y43.\nX30. Y40.\n"),
    ] {
        for sides in [
            "X60.\nY0.\nX0.\nY39.3\nX30.\nY46.\n",
            // It rises to the start in 4, 14 and 25 mm, and it comes back to it from below.
            "X60.\nY0.\nX0.\nY39.3\nX26.\nX30. Y40.\nY46.\n",
            "X60.\nY0.\nX0.\nY39.3\nX16.\nX30. Y40.\nY46.\n",
            "X60.\nY0.\nX0.\nY39.3\nX32.\nX30. Y40.\nY46.\n",
            "X60.\nY0.\nX0.\nY39.6\nX5.\nX30. Y40.\nY46.\n",
            // The last side slants over its whole length.
            "X60.\nY0.\nX0.\nY39.6\nX30. Y40.\nY46.\n",
            // The step with its corner rounded.
            "X60.\nY0.\nX0.\nY39.3\nX28.\nG3 X30. Y41.3 I0. J2.\nG1 Y46.\n",
            // The first side is the wrong one.
            "Y39.3\nX60.\nY0.\nX0.\nY40.\nX30.\nY46.\n",
        ] {
            let r = read("grbl-laser", 1.0, at, &format!("{lead}{sides}"));
            let taken = r.issues.iter().any(|i| i.rule == "flat-lead-in");
            assert!(!taken, "{at} {sides}: {:?}", r.issues);
            refused += usize::from(rules(&r).contains(&"cut-after-drop"));
        }
    }
    // As many as in 0.2.0: the strip of the others is under the limit of docs/sheet.md.
    assert_eq!(refused, 20, "of 24");
}

#[test]
fn a_flat_lead_in_does_not_excuse_a_missed_part_in_the_same_cut() {
    let first = "G3 X30. Y40. I10. J0.\nG1 X60.\nY0.\nX0.\nY40.\nX30.\nY60.\nX110.\nY40.\n";
    for (end, pass) in [("X110.\nY46.\n", true), ("X106.\nY46.\n", false)] {
        let path = format!("{first}X140.\nY0.\nX80.\nY40.\n{end}");
        let r = read("grbl-laser", 1.0, "X20. Y50.", &path);
        assert_eq!(r.pass, pass, "{end}: {:?}", r.issues);
        let parts = of(&r, Kind::Part).len();
        assert_eq!(parts, if pass { 2 } else { 1 }, "{end}");
        assert_eq!(rules(&r).contains(&"cut-after-drop"), !pass);
        assert!(!has(&r, Severity::Warning, "flat-lead-in"));
    }
}

#[test]
fn a_flat_lead_in_to_a_corner_and_to_a_round_part_passes() {
    // To the corner of a plate, where the last side comes in square to the first one.
    let r = read(
        "grbl-laser",
        1.0,
        "X-10. Y50.",
        "G3 X0. Y40. I10. J0.\nG1 X60.\nY0.\nX0.\nY46.\n",
    );
    assert!(r.pass, "{:?}", r.issues);
    // To a long side that ends at an inner corner.
    let ell = "G3 X30. Y40. I10. J0.\nG1 X60.\nY60.\nX90.\nY0.\nX0.\nY40.\nX30.\nY46.\n";
    let r = read("grbl-laser", 1.0, "X20. Y50.", ell);
    assert_eq!(rules(&r), NONE, "{:?}", r.issues);
    // To a disc of 20 and of 60 mm, with a lead-in of a larger radius.
    for (d, lead) in [(20.0, 30.0), (60.0, 80.0)] {
        let y = d / 2.0;
        let at = format!("X-{lead:.0}. Y{:.0}.", y + lead);
        let path = format!(
            "G3 X0. Y{y:.0}. I{lead:.0}. J0.\nG2 X0. Y{y:.0}. I0. J-{y:.0}.\nG1 X4. Y{:.0}.\n",
            y + 8.0
        );
        let r = read("grbl-laser", 1.0, &at, &path);
        assert_eq!(rules(&r), NONE, "{d}: {:?}", r.issues);
        assert_eq!(of(&r, Kind::Part).len(), 1);
    }
}

#[test]
fn leads_that_part_a_piece_of_their_own_are_a_warning() {
    let r = laser(
        "X4. Y18.",
        "X-2. Y17.\nX0. Y15.\nX20.\nY0.\nX0.\nY15.\nX3. Y17.\nX-1. Y20.\n",
    );
    assert_eq!(rules(&r), ["leads-cross"], "{:?}", r.issues);
    assert!(r.pass);
    assert_eq!(of(&r, Kind::Part).len(), 2);
    // Leads that only part, or that cross at the contour, leave no such piece.
    let r = laser("X-2. Y17.", "X0. Y15.\nX20.\nY0.\nX0.\nY15.\nY18.\n");
    assert_eq!(rules(&r), NONE, "{:?}", r.issues);
}

#[test]
fn a_start_at_an_inner_corner_is_a_note() {
    // The last side goes from its corner straight to the start, 3 mm inside of the outline.
    let r = laser("X10. Y12.", "Y15.\nX20.\nY0.\nX0.\nY15.\nX10. Y12.\n");
    assert_eq!(rules(&r), NONE, "{:?}", r.issues);
    assert!(has(&r, Severity::Note, "start-in-notch"));
    // A start at an outer corner, and one in the middle of a side, have none.
    for (at, path) in [
        ("X0. Y0.", "X20.\nY15.\nX0.\nY0.\n"),
        ("X10. Y15.", "X20.\nY0.\nX0.\nY15.\nX10.\n"),
    ] {
        let r = laser(at, path);
        assert!(!has(&r, Severity::Note, "start-in-notch"), "{at}");
    }
}

/// The same outline in the codes of plasma.
fn torch(at: &str) -> String {
    format!("G0 {at}\nG15\nG16\nG1 X10. Y15. F2000.\nX20.\nY0.\nX0.\nY15.\nX10.\nY20.\nM205\nG30\n")
}

fn plasma(body: &str) -> Report {
    let cfg = Config {
        sheet: None,
        resolution: None,
        offset_path: true,
        ..config()
    };
    let text = format!("G21 G90 G94 G17 G40\n{body}");
    run(&text, "torch.nc", &cfg).unwrap().report
}

#[test]
fn text_after_the_end_is_an_error() {
    let (one, two) = (torch("X10. Y20."), torch("X60. Y20."));
    let r = plasma(&format!("{one}M30\n{two}M30\n"));
    assert_eq!(rules(&r), ["after-end"], "{:?}", r.issues);
    assert!(!r.pass);
    let line = 3 + one.lines().count();
    assert_eq!(r.issues[0].line, line);
    // What cuts nothing is no program text, and a subprogram that nothing calls is a warning.
    let r = plasma(&format!("{one}M30\n%\n\n(end)\nM205\nM30\n"));
    assert_eq!(rules(&r), NONE, "{:?}", r.issues);
    let sub = "o<edge> sub\nG1 X5.\no<edge> endsub\n";
    let r = plasma(&format!("{one}M30\n{sub}"));
    assert_eq!(rules(&r), ["after-end"], "{:?}", r.issues);
    assert!(r.pass);
    let r = plasma(&format!("{one}M30\n{sub}G0 X5.\n"));
    assert_eq!(rules(&r), ["after-end"; 2], "{:?}", r.issues);
    assert!(!r.pass);
    // The waterjet.
    let jet = "M30\nG0 X60. Y20.\nM10\nM12\nG1 Y15.\nM13\nM11\n";
    let r = read(
        "waterjet-iso",
        1.0,
        "X10. Y20.",
        &format!("Y15.\n{PLATE}M13\nM11\n{jet}"),
    );
    assert_eq!(rules(&r), ["after-end"], "{:?}", r.issues);
}

/// The verdict with `text` below the end of a right program, and the lines of `text` that are named.
fn after(text: &str) -> (bool, Vec<usize>) {
    let one = torch("X10. Y20.");
    let end = one.lines().count() + 2;
    let r = plasma(&format!("{one}M30\n{text}"));
    assert!(rules(&r).iter().all(|rule| *rule == "after-end"), "{text}");
    // Not the notes: that on the size of the sheet has no line.
    let found = r.issues.iter().filter(|i| i.rule == "after-end");
    // The errors come first in the report.
    let mut lines: Vec<usize> = found.map(|i| i.line - end).collect();
    lines.sort_unstable();
    (r.pass, lines)
}

#[test]
fn a_subprogram_after_the_end_can_have_endsub_in_its_name() {
    for name in ["<edge>", "<sub_a>", "<endsub_cleanup>", "<EndSub>", "100"] {
        let sub = format!("o{name} sub\nG1 X5.\no{name} endsub\n");
        assert_eq!(after(&sub), (true, vec![1]), "{name}");
        // Text below it is still found.
        assert_eq!(after(&format!("{sub}G0 X5.\n")), (false, vec![1, 4]));
    }
}

#[test]
fn a_call_after_the_end_hides_no_text_below_it() {
    for name in [
        "<edge>",
        "<sub_a>",
        "<subpart>",
        "<endsub_cleanup>",
        "<EndSub>",
        "100",
    ] {
        let call = format!("o{name} call\nG0 X5.\n");
        assert_eq!(after(&call), (false, vec![1]), "{name}");
    }
}

#[test]
fn a_subprogram_after_the_end_ends_at_its_own_endsub_or_at_m99() {
    for name in ["<edge>", "<sub_a>", "<endsub_cleanup>", "<EndSub>", "100"] {
        let other = format!("o{name} sub\nG1 X5.\no<x> endsub\nG0 X5.\n");
        assert_eq!(after(&other), (false, vec![1]), "{name}");
    }
    // M99 closes one too, but not the text below it.
    let sub = "o1 sub\nG1 X5.\nM99\n";
    assert_eq!(after(sub), (true, vec![1]));
    assert_eq!(after(&format!("{sub}o1 endsub\n")), (true, vec![1]));
    assert_eq!(after(&format!("{sub}o2 sub\nM99\n")), (true, vec![1, 4]));
    assert_eq!(after(&format!("{sub}G0 X5.\n")), (false, vec![1]));
    for skipped in ["/M99", "N10 /M99"] {
        let sub = format!("o1 sub\nG1 X5.\n{skipped}\n");
        assert_eq!(after(&sub), (false, vec![1]), "{skipped}");
    }
    assert_eq!(after("o1 sub\nM99 (in/out)\n"), (true, vec![1]));
}

#[test]
fn plasma_in_inverse_time_and_with_a_stop_in_a_cut() {
    let one = torch("X10. Y20.");
    let r = plasma(&format!("G93\n{one}M30\n"));
    assert_eq!(rules(&r), ["inverse-time"; 6], "{:?}", r.issues);
    assert!(!r.pass);
    for m in ["M6", "M0", "M1"] {
        let body = one.replace("X0.\n", &format!("X0.\n{m}\n"));
        let r = plasma(&format!("{body}M30\n"));
        assert_eq!(rules(&r), ["stop-with-torch-on"], "{m}: {:?}", r.issues);
        assert!(r.pass);
        let r = plasma(&format!("{m}\n{one}{m}\nM30\n"));
        assert_eq!(rules(&r), NONE, "{m}: {:?}", r.issues);
    }
}
