//! Assumed drill and spot drill angles (#54): used only when asked for, never over an angle that
//! the program or the tool table gives, and each one named in the report as a warning.
//! Provenance: our own programs and checks.

mod common;

use std::process::Command;

use common::{config, h};
use gcode_sim::issue::Severity;
use gcode_sim::tools::{self, AssumedAngles};
use gcode_sim::{Config, Outcome};

/// A drill and a spot drill named in CamCraft comments, with a diameter and no angle.
const PROGRAM: &str = "(T6 T6 6mm spot drill - DRILL D6)
(T7 T7 5mm drill - DRILL D5)
G21 G90 G17
T6 M6
S2000 M3
G0 X-10 Y0 Z5
G81 X-10 Y0 Z-2 R1 F100
G80
T7 M6
S2000 M3
G0 X10 Y0 Z5
G81 X10 Y0 Z-8 R1 F100
G80
M30
";

const USUAL: AssumedAngles = AssumedAngles {
    drill: Some(118.0),
    spot: Some(90.0),
};

fn cfg(assumed: AssumedAngles, table: &str) -> Config {
    Config {
        tools: tools::parse_table(table).unwrap(),
        assumed,
        ..config("linuxcnc")
    }
}

fn run(c: &Config) -> Outcome {
    gcode_sim::run(PROGRAM, "angles.nc", None, c).unwrap()
}

fn texts(o: &Outcome, rule: &str) -> Vec<(Severity, String)> {
    let of_rule = o.report.issues.iter().filter(|i| i.rule == rule);
    of_rule.map(|i| (i.severity, i.text.clone())).collect()
}

#[test]
fn without_the_option_a_drill_with_no_angle_is_an_error_as_before() {
    let o = run(&cfg(AssumedAngles::default(), ""));
    assert_eq!(o.report.errors, 2);
    assert_eq!(texts(&o, "tool-unknown").len(), 2);
    assert!(texts(&o, "assumed-angle").is_empty());
}

#[test]
fn the_drill_angle_is_assumed_for_a_drill() {
    let only_drill = AssumedAngles {
        drill: Some(118.0),
        spot: None,
    };
    let o = run(&cfg(only_drill, ""));
    // The spot drill still has no shape; the drill cuts with a 118 degree point.
    let unknown = texts(&o, "tool-unknown");
    assert_eq!(unknown.len(), 1);
    assert!(unknown[0].1.starts_with("T6 "), "{unknown:?}");
    // A 5 mm drill at 118 degrees: the tip at Z-8, the full diameter 2.5 / tan(59) higher.
    let cone = 2.5 / 59f64.to_radians().tan();
    assert!((h(&o.dexel, 10.05, 0.05) + 8.0).abs() < 0.05);
    assert!((h(&o.dexel, 10.0 + 2.3, 0.05) - (-8.0 + 2.3 * cone / 2.5)).abs() < 0.1);
}

#[test]
fn the_spot_angle_is_assumed_for_a_spot_drill() {
    let only_spot = AssumedAngles {
        drill: None,
        spot: Some(90.0),
    };
    let o = run(&cfg(only_spot, ""));
    let unknown = texts(&o, "tool-unknown");
    assert_eq!(unknown.len(), 1);
    assert!(unknown[0].1.starts_with("T7 "), "{unknown:?}");
    // A 90 degree point 2 mm deep is a cone 4 mm across at the top (Z0).
    assert!((h(&o.dexel, -10.05, 0.05) + 2.0).abs() < 0.1);
    assert!((h(&o.dexel, -10.0 + 1.0, 0.05) + 1.0).abs() < 0.1);
    assert_eq!(h(&o.dexel, -10.0 + 2.2, 0.05), 0.0);
}

#[test]
fn the_report_names_every_tool_with_an_assumed_angle_in_one_warning() {
    let o = run(&cfg(USUAL, ""));
    assert_eq!(o.report.errors, 0);
    let warned = texts(&o, "assumed-angle");
    assert_eq!(warned.len(), 1, "{warned:?}");
    assert_eq!(warned[0].0, Severity::Warning);
    let text = &warned[0].1;
    assert!(text.contains("drill 118 degrees: T7"), "{text}");
    assert!(text.contains("spot drill 90 degrees: T6"), "{text}");
    let listed: Vec<(u32, &str, f64)> = (o.report.run.assumed_angles.iter())
        .map(|a| (a.tool, a.kind, a.angle_deg))
        .collect();
    assert_eq!(listed, [(6, "spot drill", 90.0), (7, "drill", 118.0)]);
}

#[test]
fn the_tools_list_overrides_an_assumed_angle() {
    let o = run(&cfg(USUAL, "units mm\n7 drill 5 angle=135\n"));
    let warned = texts(&o, "assumed-angle");
    assert_eq!(warned.len(), 1);
    assert!(
        warned[0].1.contains("spot drill 90 degrees: T6."),
        "{warned:?}"
    );
    assert!(!warned[0].1.contains("T7"), "{warned:?}");
    assert_eq!(o.report.run.assumed_angles.len(), 1);
    assert!(o.report.run.tools[&7].starts_with("tool table"));
    // 135 degrees: at 2.3 mm from the axis the cone is 2.3 / tan(67.5) above the tip.
    let rise = 2.3 / 67.5f64.to_radians().tan();
    assert!((h(&o.dexel, 10.0 + 2.3, 0.05) - (-8.0 + rise)).abs() < 0.1);
}

#[test]
fn the_engine_refuses_an_assumed_angle_out_of_range() {
    // The review of dbba8eb, finding 4: the Rust API, not only the command line and the page.
    for bad in [0.0, -1.0, 180.0, 200.0, f64::NAN, f64::INFINITY] {
        for assumed in [
            AssumedAngles {
                drill: Some(bad),
                spot: None,
            },
            AssumedAngles {
                drill: None,
                spot: Some(bad),
            },
        ] {
            let e = gcode_sim::run(PROGRAM, "angles.nc", None, &cfg(assumed, ""));
            let e = e
                .err()
                .unwrap_or_else(|| panic!("{assumed:?} was accepted"));
            assert!(e.contains("above 0 and below 180"), "{e}");
        }
    }
}

fn cli(extra: &[&str]) -> std::process::Output {
    let dir = std::env::temp_dir().join(format!("nc2sc-angles-{}", extra.join("_")));
    std::fs::create_dir_all(&dir).unwrap();
    let program = dir.join("angles.nc");
    std::fs::write(&program, PROGRAM).unwrap();
    let mut args = vec![program.to_str().unwrap(), "--control", "linuxcnc"];
    args.extend(["--stock", "40,40,10", "--format", "brief"]);
    args.extend(["--out", dir.to_str().unwrap()]);
    args.extend(extra);
    Command::new(env!("CARGO_BIN_EXE_gcode-sim"))
        .args(&args)
        .output()
        .unwrap()
}

#[test]
fn the_command_line_assumes_nothing_unless_asked_and_refuses_a_bad_angle() {
    let strict = cli(&[]);
    assert_eq!(strict.status.code(), Some(1), "the two drills are errors");
    let asked = cli(&["--drill-angle", "118", "--spot-angle", "90"]);
    assert_eq!(asked.status.code(), Some(0), "{asked:?}");
    for bad in ["0", "180", "-1", "x"] {
        let o = cli(&["--drill-angle", bad]);
        assert_eq!(o.status.code(), Some(2), "{bad}");
    }
    let o = cli(&["--spot-angle", "190"]);
    assert!(String::from_utf8_lossy(&o.stderr).contains("above 0 and below 180"));
}
