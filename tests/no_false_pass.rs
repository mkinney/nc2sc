//! A run that skipped something must not pass: header tool comments in inch, macros and other
//! blocks that the simulation does not follow, and a missing operation.

mod common;

use common::{block, config, facing, h, rules, run};
use gcode_sim::deviation::Region;
use gcode_sim::model::Model;

/// The 40 x 40 stock, 1 mm lower.
fn plate() -> Model {
    block([-20.0, -20.0, -10.0], [20.0, 20.0, -1.0])
}

#[test]
fn a_header_tool_comment_takes_the_unit_that_follows() {
    let comment = "(T1 test - FLAT END MILL D0.25)";
    let cut = "T1 M6\nM3\nG0 X0 Y0 Z0.2\nG1 Z-0.04 F10\nG1 X0.2\nG0 Z1\nM30\n";
    let mut cfg = config("tormach");
    cfg.tools.clear();
    for head in [
        format!("{comment}\nG20 G90\n"),
        format!("G20 G90\n{comment}\n"),
        format!("{comment} G20 G90\n"),
    ] {
        let o = gcode_sim::run(&format!("{head}{cut}"), "t.nc", None, &cfg).unwrap();
        assert_eq!(o.report.errors, 0, "{:?}", o.report.issues);
        // 6.35 mm, not 0.25 mm: the column 2 mm off the path is cut.
        assert!((h(&o.dexel, 0.05, 2.05) + 1.016).abs() < 1e-9, "{head}");
    }
    // The unit of the program wins over the control setting.
    cfg.units = Some(gcode_sim::issue::Units::Mm);
    let p = format!("{comment}\nG20 G90\n{cut}");
    let o = gcode_sim::run(&p, "t.nc", None, &cfg).unwrap();
    assert!((h(&o.dexel, 0.05, 2.05) + 1.016).abs() < 1e-9);
    // No G20/G21 at all: the control setting is the unit of the comment too.
    cfg.units = Some(gcode_sim::issue::Units::Inch);
    let o = gcode_sim::run(&format!("{comment}\nG90\n{cut}"), "t.nc", None, &cfg).unwrap();
    assert!((h(&o.dexel, 0.05, 2.05) + 1.016).abs() < 1e-9);
}

#[test]
fn a_skipped_macro_move_fails_the_run() {
    let p = "G21 G90\nT1 M6\nM3\nG0 X0 Y0 Z5\nG1 Z[ABS[-2]] F100\nM30\n";
    let o = run("linuxcnc", p, None);
    assert!(rules(&o).contains(&("macro", 5)));
    assert!(!o.report.pass);
    // The plunge is missing from the moves, so the deviation alone is clean.
    let p = format!(
        "{}G0 X0 Y0\nG1 Z-1\n#1=-5\nG1 Z[FIX[#1]] F100\nM30\n",
        facing(-1.0)
    );
    let o = run("linuxcnc", &p, Some(&plate()));
    assert!(o.deviation.as_ref().unwrap().pass);
    assert!(!o.report.pass);
}

#[test]
fn other_blocks_that_are_not_followed_fail_the_run() {
    let head = "G21 G90 G17\nT1 M6\nM3\nG0 X0 Y0 Z5.\n";
    for (control, line, rule) in [
        ("haas", "G12 I5 Z-2 F100", "code-not-interpreted"),
        ("fanuc", "G65 P9000 Z-2", "subprogram"),
        ("linuxcnc", "G65 P9000 Z-2", "code-not-interpreted"),
        ("fanuc", "G66 P9000 Z-2", "code-not-interpreted"),
        ("haas", "M97 P100", "subprogram"),
        ("fanuc", "M198 P100", "subprogram"),
        ("linuxcnc", "G38.2 Z-5 F50", "probe"),
        ("linuxcnc", "G5.1 X5 Y0 I2 J2", "code-not-interpreted"),
        ("tormach", "M72", "not-simulated"),
        ("linuxcnc", "G92 X0\nG92.1", "not-simulated"),
        ("haas", "G1 Z-1..5 F100", "word-format"),
        ("linuxcnc", "G80 X5", "no-motion-mode"),
        ("haas", "G1 Z-1 F100\nG2 X5 Y5 R5 L3", "arc-turns"),
        ("haas", "G28\nG1 Z-1 F100", "unknown-xy"),
    ] {
        let o = run(control, &format!("{head}{line}\nM30\n"), None);
        assert!(
            rules(&o).iter().any(|r| r.0 == rule),
            "{line}: {:?}",
            rules(&o)
        );
        assert!(!o.report.pass, "{line}");
    }
    // Codes with no effect on the path stay clean.
    let p = format!("{head}G64\nG97 S1000\nG94\nG54\nG43 H1 Z5.\nM8\nG0 Z5.\nM30\n");
    let o = run("haas", &p, None);
    assert!(o.report.pass, "{:?}", o.report.issues);
    for (control, line) in [("fanuc", "G5.1 Q1"), ("linuxcnc", "G92.1")] {
        let o = run(control, &format!("{head}{line}\nM30\n"), None);
        assert!(o.report.pass, "{line}: {:?}", o.report.issues);
    }
}

#[test]
fn a_missing_operation_fails_unless_another_setup_has_it() {
    let o = run("linuxcnc", "G21\nM30\n", Some(&plate()));
    let d = o.deviation.as_ref().unwrap();
    assert!(!d.pass && !o.report.pass);
    assert_eq!(d.uncut_columns_over_tol, 160_000);
    assert!((d.max_stock_left_uncut.amount_mm - 1.0).abs() < 1e-9);

    let mut cfg = config("linuxcnc");
    let go =
        |cfg: &gcode_sim::Config, p: &str| gcode_sim::run(p, "t.nc", Some(&plate()), cfg).unwrap();
    // Half of the plate given to another setup: the other half still fails.
    cfg.other_setup = vec![Region::new([-20.0, -20.0], [0.0, 20.0]).unwrap()];
    let d = go(&cfg, "G21\nM30\n").deviation.unwrap();
    assert!(!d.pass);
    assert_eq!(d.uncut_columns_over_tol, 80_000);
    assert_eq!(d.uncut_columns_excluded, 80_000);
    // All of it: the run passes, and the report names the region.
    cfg.other_setup = vec![Region::new([-20.0, -20.0], [20.0, 20.0]).unwrap()];
    let o = go(&cfg, "G21\nM30\n");
    assert!(o.report.pass);
    let json = serde_json::to_value(&o.report).unwrap();
    assert_eq!(json["deviation"]["other_setup"][0]["max"][0], 20.0);
    assert_eq!(json["deviation"]["uncut_columns_excluded"], 160_000);
    // A region hides neither a gouge nor a pass that this program left high.
    let gouge = format!("{}G0 X0 Y0\nG1 Z-1.5 F200\nG0 Z5\n", facing(-1.0));
    assert!(!go(&cfg, &gouge).report.pass);
    assert!(!go(&cfg, &facing(-0.9)).report.pass);
    assert!(Region::new([1.0, 0.0], [1.0, 5.0]).is_err());
    assert!(Region::new([f64::NAN, 0.0], [1.0, 5.0]).is_err());
}
