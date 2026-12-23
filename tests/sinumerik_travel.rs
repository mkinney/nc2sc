//! The travel of the machine (#18) on SINUMERIK (#5): its reader does not follow the work offsets
//! for the travel check, so the check is an error there, never one made with the wrong offset. The
//! program and the travel are made up for the test.

mod common;

use common::config;
use gcode_sim::issue::Severity;
use gcode_sim::travel::Travel;

#[test]
fn the_travel_check_is_an_error_on_sinumerik() {
    let program = "G17 G710 G90\nG55\nG0 X90. Y0. Z50.\nM30\n";
    let offsets = ["G54=0,0".to_string()];
    let mut cfg = config("sinumerik");
    cfg.travel = Travel::parse(Some("0,0,0,100,100,100"), &offsets, &[]).unwrap();
    let o = gcode_sim::run(program, "t.nc", None, &cfg).unwrap();
    let errors = o
        .report
        .issues
        .iter()
        .filter(|i| i.severity == Severity::Error);
    let travel: Vec<_> = errors
        .filter(|i| i.rule.starts_with("travel"))
        .map(|i| (i.rule, i.line))
        .collect();
    assert_eq!(travel, [("travel", 0)], "{:?}", o.report.issues);
    assert!(!o.report.pass);
    assert!(o.report.travel.is_none());
}
