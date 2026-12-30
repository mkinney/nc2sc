//! Cutter compensation (#1): the coordinate limit on the programmed path, and a lead-in with G0 on
//! Haas (#108).
//! Provenance: our own programs, with results known by hand; the rules are in `src/comp_words.rs`.

mod common;

use common::run;
use gcode_sim::Outcome;

/// The programmed X is past the limit of the simulation, and the offset brings the tool centre back
/// inside it. Without G41 the same X is an error too.
#[test]
fn a_programmed_end_past_the_coordinate_limit_is_an_error() {
    let text = "G21 G90 G17\nT1 M6\nM3 S1000\nG0 X0 Y0 Z5\nG41 D1 G1 X1000002 F100\nG1 Y15\nG40 X999990\nM30\n";
    let o = run("linuxcnc", text, None);
    let here = o.report.issues.iter().filter(|i| i.line == 5);
    let rules: Vec<_> = here.map(|i| i.rule).collect();
    assert_eq!(rules, ["cutter-comp", "out-of-range"]);
    assert!(!o.report.pass);
}

/// The Workbook (p.73) takes G0 or G1, 96-8210 (p.256) names G1 only: an error that says to use G1.
#[test]
fn a_g0_lead_in_on_haas_is_an_error() {
    for on in ["G41", "G42"] {
        // The G0 in the block of G41, still in force from an earlier block, and in the block after.
        for lead in ["{on} D1 G0 X10.", "{on} D1 X10.", "{on} D1\nG0 X10."] {
            let lead = lead.replace("{on}", on);
            let line = 4 + lead.lines().count();
            let o = haas(&lead);
            let told = o.report.issues.iter().filter(|i| i.rule == "cutter-comp");
            let told: Vec<_> = told.collect();
            assert_eq!(told.len(), 1, "{lead}: {:?}", o.report.issues);
            assert_eq!(told[0].line, line, "{lead}");
            assert_eq!(o.report.errors, 1, "{lead}: {:?}", o.report.issues);
            assert!(told[0].text.contains("use G1"), "{lead}: {}", told[0].text);
            assert!(!o.report.pass, "{lead}");
        }
    }
}

/// With G1 there is nothing to say; a G0 later on, or as the lead-out, is no lead-in.
#[test]
fn a_g1_lead_in_on_haas_is_followed() {
    for lead in [
        "G41 D1 G1 X10.",
        "G41 D1\nG1 X10.",
        "G41 D1 G1 X10.\nG0 Y5.",
    ] {
        let o = haas(lead);
        assert_eq!(o.report.errors, 0, "{lead}: {:?}", o.report.issues);
        let told = o.report.issues.iter().filter(|i| i.rule == "cutter-comp");
        assert_eq!(told.count(), 0, "{lead}: {:?}", o.report.issues);
    }
}

/// A 6 mm tool in air over X0 Y0; `lead` starts at line 5, with G0 in force.
fn haas(lead: &str) -> Outcome {
    let text = format!(
        "G21 G90 G17\nT1 M6\nM3 S1000\nG0 X0. Y0. Z5.\n{lead}\nG1 Y15. F100.\nG40 G0 X-10.\nM30\n"
    );
    run("haas", &text, None)
}
