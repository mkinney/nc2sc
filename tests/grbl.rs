//! The Grbl and grblHAL dialects (#3): arcs with I/J and R, the codes that Grbl does not have, its
//! one tool, and the cycles and tool change of grblHAL. Provenance: our own programs, with results
//! known by hand; the rules are those of `data/ncfacts/grbl.jsonl` and `grblhal.jsonl`.

mod common;

use common::{config, h, rules, run};
use gcode_sim::Outcome;
use gcode_sim::tools;

/// T2 is a 6 mm ball; its tip goes to Z-1.
const GRBL: &str = "G21 G90 G17 G91.1 G94\nT2\nM3 S1000\nG0 X10 Y0 Z5\n";
const HAL: &str = "G21 G90 G17\nT1 M6\nM3 S1000\nG0 X0 Y0 Z5\n";

fn errors(o: &Outcome) -> Vec<(&'static str, usize)> {
    let all = o.report.issues.iter();
    all.filter(|i| i.severity == gcode_sim::issue::Severity::Error)
        .map(|i| (i.rule, i.line))
        .collect()
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 0.01
}

#[test]
fn both_run_arcs_with_a_centre_and_with_a_radius() {
    let hal = "G21 G90 G17 G91.1\nT2 M6\nM3 S1000\nG0 X10 Y0 Z5\n";
    for (control, head) in [("grbl", GRBL), ("grblhal", hal)] {
        // Clockwise from (10,0) to (-10,0) passes (0,-10); counterclockwise passes (0,10).
        for (arc, y) in [
            ("G2 X-10 Y0 I-10 J0", -10.05),
            ("G2 X-10 Y0 R10", -10.05),
            ("G3 X-10 Y0 I-10 J0", 10.05),
            ("G3 X-10 Y0 R10", 10.05),
        ] {
            let p = format!("{head}G1 Z-1 F200\n{arc}\nG0 Z5\nM5\nM30\n");
            let o = run(control, &p, None);
            assert_eq!(errors(&o), [], "{control} {arc}: {:?}", o.report.issues);
            assert!(near(h(&o.dexel, 0.05, y), -1.0), "{control} {arc}");
            assert_eq!(h(&o.dexel, 0.05, -y), 0.0, "{control} {arc}");
        }
        // The larger arc: clockwise from (10,0) to (0,10) the long way passes (-10,0).
        let p = format!("{head}G1 Z-1 F200\nG2 X0 Y10 R-10\nG0 Z5\nM30\n");
        let o = run(control, &p, None);
        assert_eq!(errors(&o), [], "{control}");
        assert!(near(h(&o.dexel, -10.05, 0.05), -1.0), "{control}");
        // An arc that does not end on its circle.
        let p = format!("{head}G1 Z-1 F200\nG3 X-10.2 Y0 I-10 J0\nG0 Z5\nM30\n");
        assert_eq!(errors(&run(control, &p, None)), [("arc-radius", 6)]);
    }
}

#[test]
fn absolute_arc_centres_are_reported_on_grbl_and_run_on_grblhal() {
    let arc = "G0 X10 Y5\nG1 Z-1 F200\nG90.1\nG2 X-10 Y5 I0 J5\nG0 Z5\nM30\n";
    let o = run("grbl", &format!("{GRBL}{arc}"), None);
    assert!(errors(&o).contains(&("not-on-control", 7)));
    // The centre is (0,5), so the arc passes (0,-5).
    let o = run("grblhal", &format!("{HAL}{arc}"), None);
    assert_eq!(errors(&o), []);
    assert_eq!(h(&o.dexel, 0.05, -5.05), -1.0);
}

#[test]
fn grbl_refuses_each_block_with_a_code_it_does_not_have() {
    for line in [
        "G81 X0 Y0 Z-5 R1 F100",
        "G83 X0 Y0 Z-5 R1 Q1 F100",
        "G41 D1",
        "G43 H1",
        "G59.1",
        "G64",
        "G65 P100",
        "G5.1 X0 Y0 I1 J1",
        "G98",
        "M98 P100",
        "M62 P1",
        "O100",
        "G1 X0 Q5 F100",
    ] {
        let o = run("grbl", &format!("{GRBL}{line}\nG0 Z5\nM30\n"), None);
        assert_eq!(errors(&o), [("not-on-control", 5)], "{line}");
        // Nothing of the block is run.
        assert_eq!(o.report.run.moves, 2, "{line}");
    }
    // Its own codes that change no geometry stay clean.
    let own = "G61\nG40\nG49\nG43.1 Z0\nG54\nG94\nG4 P0.5\nM8\nM7\nM9\nM0\nM1\nG92.1\nG80\nG0 Z4\n";
    let o = run("grbl", &format!("{GRBL}{own}M2\n"), None);
    assert!(errors(&o).is_empty(), "{:?}", o.report.issues);
}

#[test]
fn grbl_has_one_tool() {
    let cut = "G0 X0 Y0\nG1 Z-1 F100\nG0 Z5\n";
    // A T with no M6 names the tool, also after the first move.
    let p = format!("G21 G90\nM3 S1000\nG0 Z5\nT1\n{cut}M30\n");
    let o = run("grbl", &p, None);
    assert_eq!(errors(&o), []);
    assert_eq!(h(&o.dexel, 2.05, 0.05), -1.0);
    // Another T changes nothing at the machine: T1 (6 mm) cuts on, not T5 (10 mm).
    let p = format!("G21 G90\nT1\nM3 S1000\nG0 Z5\n{cut}T5\n{cut}M30\n");
    let o = run("grbl", &p, None);
    assert_eq!(errors(&o), [("tool-change", 8)]);
    assert_eq!(h(&o.dexel, 4.05, 0.05), 0.0);
    // M6 is refused, and the report still shows the cut.
    let p = format!("G21 G90\nT1 M6\nM3 S1000\nG0 Z5\n{cut}M30\n");
    let o = run("grbl", &p, None);
    assert_eq!(errors(&o), [("not-on-control", 2)]);
    assert_eq!(h(&o.dexel, 0.05, 0.05), -1.0);
    // No T at all: tool 0, which the tool table gives.
    let p = format!("G21 G90\nM3 S1000\nG0 Z5\n{cut}M30\n");
    assert_eq!(errors(&run("grbl", &p, None)), [("tool-unknown", 0)]);
    let mut cfg = config("grbl");
    cfg.tools = tools::parse_table("0 flat 4").unwrap();
    let o = gcode_sim::run(&p, "t.nc", None, &cfg).unwrap();
    assert_eq!(errors(&o), []);
    assert_eq!(h(&o.dexel, 1.05, 0.05), -1.0);
}

#[test]
fn grblhal_runs_its_drilling_cycles_and_tool_change() {
    let head = "G21 G90 G17\nT4 M6\nM3 S1000\nG0 X0 Y0 Z5\n";
    for cycle in ["G83 X5 Y5 Z-6 R1 Q2 F100", "G81 X5 Y5 Z-6 R1 F100"] {
        let p = format!(
            "{head}G98 {cycle}\nX-5\nG80\nG0 Z5\nT1 M6\nM3\nG0 X10 Y-10\nG0 Z1\nG1 Z-2 F100\nG0 Z5\nM30\n"
        );
        let o = run("grblhal", &p, None);
        assert_eq!(errors(&o), [], "{cycle}: {:?}", o.report.issues);
        for x in [5.05, -4.95] {
            assert!(h(&o.dexel, x, 5.05) < -5.9, "{cycle}");
        }
        // T1 is the 6 mm flat end mill.
        assert_eq!(h(&o.dexel, 12.05, -9.95), -2.0);
    }
}

#[test]
fn what_the_grblhal_facts_do_not_cover_is_an_error() {
    for (line, rule) in [
        ("G74 Z-5 R1 F100", "code-not-interpreted"),
        ("G76 Z-5 R1 F100", "code-not-interpreted"),
        ("G84 Z-5 R1 F100", "code-not-interpreted"),
        ("G87 Z-5 R1 F100", "code-not-interpreted"),
        ("G88 Z-5 R1 F100", "code-not-interpreted"),
        ("G81 X1 Z-5 R1 L3 F100", "cycle"),
        ("G5.1 X5 Y0 I2 J2", "code-not-interpreted"),
        ("G1 Z-1 F100\nG2 X5 Y5 R5 P2", "arc-turns"),
        ("G51 X2", "not-simulated"),
        ("M72", "not-simulated"),
        ("G65 P100", "code-not-interpreted"),
        ("G41 D1", "cutter-comp"),
    ] {
        let o = run("grblhal", &format!("{HAL}{line}\nM30\n"), None);
        assert!(
            errors(&o).iter().any(|r| r.0 == rule),
            "{line}: {:?}",
            rules(&o)
        );
        assert!(!o.report.pass, "{line}");
    }
}

#[test]
fn the_report_names_the_pages_of_the_rules() {
    for (control, page) in [("grbl", "p.27"), ("grblhal", "p.13")] {
        let d = gcode_sim::dialect::Dialect::by_name(control).unwrap();
        assert!(d.sources.iter().any(|s| s.contains(page)), "{control}");
    }
}
