//! Tapped holes (#16): the thread list of the report, the hole under a tap, its pitch, G33.1.
//! Provenance: our own programs; the thread sizes are the public ISO metric and inch ones.

mod common;

use common::{config, h};
use gcode_sim::dexel::Stock;
use gcode_sim::issue::Severity;
use gcode_sim::{Config, Outcome, StockSpec, tools};

/// T4 drills for M6x1, T7 for M3x0.5, T9 is as wide as the M6 tap; T8 is that tap.
const TABLE: &str = "1 flat 10\n4 drill 5 angle=118\n7 drill 2.5 angle=118\n8 tap 6 pitch=1\n9 drill 6.2 angle=118\nunits inch\n10 tap 0.25 tpi=20\n";

fn cfg(control: &str, table: &str) -> Config {
    Config {
        tools: tools::parse_table(table).unwrap(),
        ..config(control)
    }
}

fn run(control: &str, text: &str) -> Outcome {
    gcode_sim::run(text, "tap.nc", None, &cfg(control, TABLE)).unwrap()
}

/// `drill` makes a hole at X0 Y0 to `z`, then T8 comes in at S500 and runs `tap`.
fn drilled(drill: u32, z: &str, tap: &str) -> String {
    format!(
        "G21 G90 G17 G94\nT{drill} M6\nS2000 M3\nG0 X0. Y0. Z5.\nG81 X0. Y0. Z{z} R1. F100.\nG80\nT8 M6\nS500 M3\nG0 X0. Y0. Z5.\n{tap}\nG80\nG0 Z5.\nM30\n"
    )
}

fn errors(o: &Outcome) -> Vec<&'static str> {
    (o.report.issues.iter())
        .filter(|i| i.severity == Severity::Error)
        .map(|i| i.rule)
        .collect()
}

fn text(o: &Outcome, rule: &str) -> String {
    let found = o.report.issues.iter().find(|i| i.rule == rule);
    found.map(|i| i.text.clone()).unwrap_or_default()
}

const G84: &str = "G84 X0. Y0. Z-6. R1. F500.";

#[test]
fn a_drilled_and_tapped_hole_is_listed_and_passes() {
    for control in ["linuxcnc", "tormach", "fanuc", "centroid", "haas"] {
        let o = run(control, &drilled(4, "-9.", G84));
        assert!(o.report.pass, "{control}: {:?}", o.report.issues);
        let r = &o.report.run;
        assert_eq!((r.threads.len(), r.threads_count), (1, 1), "{control}");
        let t = &r.threads[0];
        assert_eq!((t.line, t.tool, t.code), (10, Some(8), "G84"));
        assert_eq!((t.x_mm, t.y_mm, t.bottom_z_mm), (0.0, 0.0, -6.0));
        assert!((t.depth_mm.unwrap() - 6.0).abs() < 1e-9);
        assert!((t.pitch_mm.unwrap() - 1.0).abs() < 1e-12);
        assert_eq!(t.diameter_mm, Some(6.0));
        // One warning says that the thread is not drawn, and the hole stays as drilled.
        assert_eq!(o.report.warnings, 1);
        assert!(text(&o, "thread-not-shown").starts_with("T8: 1 threads"));
        assert_eq!(h(&o.dexel, 2.75, 0.05), 0.0);
    }
}

#[test]
fn a_tap_with_no_hole_under_it_is_an_error() {
    let o = run("fanuc", &drilled(4, "-9.", "G84 X8. Y0. Z-6. R1. F500."));
    assert_eq!(errors(&o), ["thread-hole"]);
    assert!(text(&o, "thread-hole").contains("there is no hole"));
    assert!(!o.report.pass);
}

#[test]
fn a_tap_deeper_than_the_hole_is_an_error() {
    let o = run("haas", &drilled(4, "-5.", G84));
    assert_eq!(errors(&o), ["thread-hole"]);
    assert!(text(&o, "thread-hole").contains("too shallow"));
    // The drill's tip is below the tap's, but its cone is not yet at the full width there.
    let o = run("haas", &drilled(4, "-6.5", G84));
    assert_eq!(errors(&o), ["thread-hole"]);
    assert!(text(&o, "thread-hole").contains("minor diameter (4.917 mm)"));
}

#[test]
fn a_hole_of_the_wrong_size_is_an_error() {
    let o = run("linuxcnc", &drilled(7, "-9.", G84));
    assert_eq!(errors(&o), ["thread-hole"]);
    assert!(text(&o, "thread-hole").contains("minor diameter"));
    let o = run("linuxcnc", &drilled(9, "-9.", G84));
    assert_eq!(errors(&o), ["thread-no-metal"]);
    assert_eq!(o.report.run.threads[0].depth_mm, None);
}

#[test]
fn a_through_hole_is_tapped_to_the_stock_bottom() {
    let o = run(
        "linuxcnc",
        &drilled(4, "-12.", "G84 X0. Y0. Z-11. R1. F500."),
    );
    assert!(o.report.pass, "{:?}", o.report.issues);
    assert!((o.report.run.threads[0].depth_mm.unwrap() - 10.0).abs() < 1e-9);
}

#[test]
fn a_tap_over_the_edge_of_the_stock_is_an_error() {
    // The stock ends at X20: the thread at X17.4 reaches X20.4 (its hole does not), at X22 it is
    // all outside.
    for x in ["17.4", "18.", "22."] {
        let p = drilled(4, "-9.", G84).replace("X0.", &format!("X{x}"));
        let o = run("linuxcnc", &p);
        assert_eq!(errors(&o), ["thread-hole"], "{x}");
        assert!(text(&o, "thread-hole").contains("inside the stock"));
    }
}

#[test]
fn the_stock_ends_at_its_own_side_not_at_the_side_of_its_last_cell() {
    // The last cell of 0.1 mm goes on to 20.1, past the stock's side at 20.01.
    for (axis, max) in [("X", [20.01, 20.0, 0.0]), ("Y", [20.0, 20.01, 0.0])] {
        for (at, want) in [("17.01", vec![]), ("17.05", vec!["thread-hole"])] {
            let mut c = cfg("linuxcnc", TABLE);
            c.resolution = 0.1;
            c.stock = StockSpec::Box(Stock {
                min: [-20.0, -20.0, -10.0],
                max,
            });
            let p = drilled(4, "-9.", G84).replace(&format!("{axis}0."), &format!("{axis}{at}"));
            let o = gcode_sim::run(&p, "tap.nc", None, &c).unwrap();
            assert_eq!(errors(&o), want, "{axis}{at}");
        }
    }
}

#[test]
fn the_pitch_of_the_program_must_be_the_taps() {
    let wrong = run("haas", &drilled(4, "-9.", "G84 X0. Y0. Z-6. R1. F400."));
    assert_eq!(errors(&wrong), ["thread-pitch"]);
    assert!((wrong.report.run.threads[0].pitch_mm.unwrap() - 0.8).abs() < 1e-12);
    // The bound is 1% of the tap's pitch, not of the larger one.
    for (f, want) in [
        ("504.95", vec![]),
        ("505.04", vec!["thread-pitch"]),
        ("495.05", vec![]),
        ("494.95", vec!["thread-pitch"]),
    ] {
        let p = drilled(4, "-9.", G84).replace("F500.", &format!("F{f}"));
        assert_eq!(errors(&run("haas", &p)), want, "{f}");
    }
    // Feed per turn: F is the pitch; the old F is dropped with the mode, so it must come again.
    let turn = run(
        "haas",
        &drilled(4, "-9.", "G95 G84 X0. Y0. Z-6. R1. F1.\nG94"),
    );
    assert!(turn.report.pass, "{:?}", turn.report.issues);
    let none = run("haas", &drilled(4, "-9.", "G95 G84 X0. Y0. Z-6. R1."));
    assert_eq!(errors(&none), ["thread-pitch"]);
    assert_eq!(none.report.run.threads[0].pitch_mm, None);
    // G96 makes S a surface speed: the pitch is not known.
    let css = run(
        "haas",
        &drilled(4, "-9.", "G96 S500\nG84 X0. Y0. Z-6. R1. F500."),
    );
    assert_eq!(css.report.run.threads[0].pitch_mm, None);
    // Centroid: Q is the lead of rigid tapping.
    let q = run(
        "centroid",
        &drilled(4, "-9.", "G84 X0. Y0. Z-6. R1. Q1. F90."),
    );
    assert!(q.report.pass, "{:?}", q.report.issues);
}

#[test]
fn fanuc_g84_2_and_g84_3_are_tapping_cycles() {
    for (code, name) in [("G84.2", "G84.2"), ("G84.3", "G84.3"), ("G74", "G74")] {
        let good = format!("{code} X0. Y0. Z-6. R1. F500.");
        let o = run("fanuc", &drilled(4, "-9.", &good));
        assert!(o.report.pass, "{code}: {:?}", o.report.issues);
        assert_eq!(o.report.run.threads[0].code, name);
        let o = run("fanuc", &drilled(4, "-5.", &good));
        assert_eq!(errors(&o), ["thread-hole"], "{code}");
    }
}

#[test]
fn an_inch_tap_by_threads_per_inch() {
    let p = "G20 G90 G17\nT4 M6\nS2000 M3\nG0 X0. Y0. Z0.2\nG81 X0. Y0. Z-0.35 R0.05 F5.\nG80\nT10 M6\nS500 M3\nG0 X0. Y0. Z0.2\nG84 X0. Y0. Z-0.2 R0.05 F25.\nG80\nM30\n";
    let o = run("haas", p);
    // The 5 mm drill is wider than the minor diameter of 1/4-20 (4.976 mm).
    assert!(o.report.pass, "{:?}", o.report.issues);
    assert!((o.report.run.threads[0].pitch_mm.unwrap() - 1.27).abs() < 1e-12);
}

#[test]
fn g33_1_is_a_tapping_move() {
    for control in ["linuxcnc", "tormach"] {
        let o = run(control, &drilled(4, "-9.", "G0 Z1.\nG33.1 Z-6. K1."));
        assert!(o.report.pass, "{control}: {:?}", o.report.issues);
        let t = &o.report.run.threads[0];
        assert_eq!(
            (t.code, t.bottom_z_mm, t.pitch_mm),
            ("G33.1", -6.0, Some(1.0))
        );
        assert_eq!(o.report.run.rapid_into_stock, 0);
        let o = run(control, &drilled(4, "-5.", "G0 Z1.\nG33.1 Z-6. K1."));
        assert_eq!(errors(&o), ["thread-hole"]);
        let o = run(control, &drilled(4, "-9.", "G0 Z1.\nG33.1 Z-6. K1.25"));
        assert_eq!(errors(&o), ["thread-pitch"]);
    }
}

#[test]
fn a_g33_1_that_cannot_be_run_is_an_error() {
    for bad in [
        "G33.1 Z-6.",
        "G33.1 Z-6. K0",
        "G33.1 K1.",
        "G33.1 X2. Z-6. K1.",
        "G33.1 Z6. K1.",
        "G33.1 Z-6. K1.\nX5.",
    ] {
        let o = run("linuxcnc", &drilled(4, "-9.", &format!("G0 Z1.\n{bad}")));
        assert_eq!(errors(&o)[0], "rigid-tap", "{bad}: {:?}", o.report.issues);
        assert_eq!(o.report.run.rapid_into_stock, 0, "{bad}");
    }
    // A control with no such code still reports it as not interpreted.
    let o = run("fanuc", &drilled(4, "-9.", "G0 Z1.\nG33.1 Z-6. K1."));
    assert!(errors(&o).contains(&"code-not-interpreted"));
}

#[test]
fn a_tap_must_not_cut_outside_a_tapping_cycle() {
    // Feed steps of 0.5 um into solid metal (#59): each step alone is under the touch limit.
    let steps = "G91 G1 Z-0.0005 F500.\n".repeat(20);
    let o = run(
        "linuxcnc",
        &drilled(4, "-9.", &format!("G0 X8. Z0.\n{steps}G90 G0 Z5.")),
    );
    assert!(
        errors(&o).contains(&"tap-no-cycle"),
        "{:?}",
        o.report.issues
    );
    let o = run("linuxcnc", &drilled(4, "-9.", "G0 X8.\nG0 Z-2.\nG0 Z5."));
    assert!(errors(&o).contains(&"rapid-into-stock"));
}

#[test]
fn a_stopped_spindle_is_an_error_but_not_under_fanuc_m29() {
    let o = run("linuxcnc", &drilled(4, "-9.", &format!("M5\n{G84}")));
    assert_eq!(errors(&o), ["cut-spindle-off"]);
    let rigid = format!("M5\nM29 S500\n{G84}");
    let o = run("fanuc", &drilled(4, "-9.", &rigid));
    assert!(o.report.pass, "{:?}", o.report.issues);
    // On Haas M29 is an output relay, but the tapping cycle starts the spindle itself (#118).
    let o = run("haas", &drilled(4, "-9.", &rigid));
    assert!(o.report.pass, "{:?}", o.report.issues);
}

#[test]
fn a_spindle_with_no_speed_does_not_turn() {
    // K and Centroid's Q give the pitch without S, so only the spindle check can see it. With M3
    // and S0 the spindle stands still (LinuxCNC p.979 and p.995).
    for (control, tap) in [
        ("linuxcnc", "G0 Z1.\nG33.1 Z-6. K1."),
        ("tormach", "G0 Z1.\nG33.1 Z-6. K1."),
        ("centroid", "G84 X0. Y0. Z-6. R1. Q1. F90."),
    ] {
        let good = drilled(4, "-9.", tap);
        assert!(run(control, &good).report.pass, "{control}");
        let zero = good.replace("S500 M3", "S0 M3");
        let later = good.replace("S500 M3", "S500 M3\nS0");
        // No S at all: nothing says that the spindle turns.
        let none = good.replace("S500 ", "").replace("S2000 ", "");
        for p in [zero, later, none] {
            let o = run(control, &p);
            assert_eq!(errors(&o), ["cut-spindle-off"], "{control}: {p}");
            assert!(!o.report.pass);
        }
        // A speed after M3 with S0: the spindle turns from there.
        let on = good.replace("S500 M3", "S0 M3\nS500");
        assert!(run(control, &on).report.pass, "{control}");
    }
    // FANUC M29 does not turn the spindle at S0 either.
    let rigid = format!("M5\nM29 S0\n{G84}");
    let o = run("fanuc", &drilled(4, "-9.", &rigid));
    assert!(errors(&o).contains(&"cut-spindle-off"));
}

#[test]
fn a_tool_change_stops_the_spindle() {
    // M6 stops it (LinuxCNC p.606 and p.979, Haas 96-8210 p.471): the drill's M3 is not the tap's.
    let g33 = "G0 Z1.\nG33.1 Z-6. K1.";
    for (control, tap) in [("linuxcnc", g33), ("tormach", g33), ("haas", G84)] {
        let good = drilled(4, "-9.", tap);
        // The Haas cycle starts the spindle itself (Mill Programming Workbook 2015 p.82, #118).
        for spindle in ["T8 M6\nS500", "S500 M3\nT8 M6"] {
            let o = run(control, &good.replace("T8 M6\nS500 M3", spindle));
            if control == "haas" {
                assert!(o.report.pass, "{spindle}: {:?}", o.report.issues);
                continue;
            }
            assert_eq!(errors(&o), ["cut-spindle-off"], "{control}: {spindle}");
            assert!(text(&o, "cut-spindle-off").contains("tool change"));
        }
        // In one block the tool change comes first (LinuxCNC p.927).
        let same = good.replace("T8 M6\nS500 M3", "S500 M3 T8 M6");
        // Haas takes one M code in a block (96-8210 p.467, #148).
        let want: &[&str] = if control == "haas" {
            &["one-m-code"]
        } else {
            &[]
        };
        assert_eq!(errors(&run(control, &same)), want, "{control}");
    }
    for (rigid, want) in [
        ("T8 M6\nM29 S500", vec![]),
        ("M29 S500\nT8 M6", vec!["cut-spindle-off"]),
    ] {
        let p = drilled(4, "-9.", G84).replace("T8 M6\nS500 M3", rigid);
        assert_eq!(errors(&run("fanuc", &p)), want, "{rigid}");
    }
}

#[test]
fn g33_1_needs_a_turning_spindle_with_any_tool() {
    // LinuxCNC p.948. A 5 mm flat tool in the 5 mm hole: at Z-6 it meets no metal at all.
    let c = cfg("linuxcnc", "4 drill 5 angle=118\n8 flat 5");
    let run = |p: &str| gcode_sim::run(p, "tap.nc", None, &c).unwrap();
    for z in ["-6.", "-8."] {
        let good = drilled(4, "-9.", &format!("G0 Z1.\nG33.1 Z{z} K1."));
        assert_eq!(run(&good).report.errors, 0, "{z}");
        for spindle in ["S0 M3", "S500", "S500 M3\nM5"] {
            let o = run(&good.replace("S500 M3", spindle));
            assert!(errors(&o).contains(&"rigid-tap"), "{z} {spindle}");
            assert!(!o.report.pass);
        }
    }
}

#[test]
fn g33_1_with_another_motion_code_in_its_block_is_an_error() {
    for bad in [
        "G33.1 G0 Z1.",
        "G0 G33.1 Z-6. K1.",
        "G33.1 G80 K1.",
        "G33.1 G84 X0. Y0. Z-6. R1. F500.",
        "G53 G33.1 Z-6. K1.",
        "G33.1 G28 K1.",
    ] {
        for control in ["linuxcnc", "tormach"] {
            let o = run(control, &drilled(4, "-9.", &format!("G0 Z1.\n{bad}")));
            assert_eq!(errors(&o), ["rigid-tap"], "{control}: {bad}");
            assert_eq!(o.report.run.threads_count, 0, "{bad}");
        }
    }
}

#[test]
fn a_tool_of_another_shape_in_a_tapping_cycle_is_a_warning() {
    let o = gcode_sim::run(
        &drilled(4, "-9.", G84),
        "tap.nc",
        None,
        &cfg("linuxcnc", "4 drill 5 angle=118\n8 drill 6 angle=118"),
    )
    .unwrap();
    assert_eq!(o.report.errors, 0);
    assert!(text(&o, "tapping-tool").contains("`8 tap <diameter> pitch=<pitch>`"));
    assert_eq!(o.report.run.threads[0].diameter_mm, None);
}

#[test]
fn a_grid_too_coarse_for_the_hole_is_an_error() {
    let mut c = cfg("linuxcnc", TABLE);
    c.resolution = 4.0;
    let o = gcode_sim::run(&drilled(4, "-9.", G84), "tap.nc", None, &c).unwrap();
    assert!(text(&o, "thread-hole").contains("too coarse"));
    assert!(!o.report.pass);
}

#[test]
fn the_table_refuses_a_thread_tool_without_a_good_pitch() {
    for bad in [
        "8 tap 6",
        "8 threadmill 4",
        "8 tap 6 pitch=0",
        "8 tap 6 pitch=-1",
        "8 tap 6 pitch=6",
        "8 tap 6 pitch=nan",
        "8 tap 6 tpi=0",
    ] {
        assert!(tools::parse_table(bad).is_err(), "{bad}");
    }
}

#[test]
fn a_long_list_of_threads_is_cut_and_counted() {
    let holes = "X0. Y0.\n".repeat(1200);
    let o = run("linuxcnc", &drilled(4, "-9.", &format!("{G84}\n{holes}")));
    let r = &o.report.run;
    assert_eq!((r.threads.len(), r.threads_count), (1000, 1201));
}
