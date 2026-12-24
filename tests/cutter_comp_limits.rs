//! Cutter compensation (#1): the coordinate limit on the programmed path, and a lead-in with G0 on
//! Haas (#108).
//! Provenance: our own programs, with results known by hand; the rules are in `src/comp_words.rs`.

mod common;

use common::run;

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

/// The Workbook (p.73) takes G0 or G1, 96-8210 (p.256) names G1 only.
#[test]
fn a_g0_lead_in_on_haas_is_a_warning() {
    for (g, lines) in [("G0", vec![5]), ("G1", vec![])] {
        let text = format!(
            "G21 G90 G17\nT1 M6\nM3 S1000\nG0 X0. Y0. Z5.\nG41 D1 {g} X10. F100.\nG1 Y15.\nG40 X0.\nM30\n"
        );
        let o = run("haas", &text, None);
        assert_eq!(o.report.errors, 0, "{:?}", o.report.issues);
        let told = o.report.issues.iter().filter(|i| i.rule == "cutter-comp");
        assert_eq!(told.map(|i| i.line).collect::<Vec<_>>(), lines, "{g}");
    }
}
