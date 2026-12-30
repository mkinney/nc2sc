//! Wrong programs that passed with no message (#166 to #169), and ordinary ones like them that must
//! stay free of findings. Each wrong one passed at 1f147a7.
//! Provenance: our own programs; the rules and their pages are in the modules named below.

mod common;

use common::TABLE;
use gcode_sim::dexel::Stock;
use gcode_sim::fixture::Fixture;
use gcode_sim::issue::Severity::{self, Error, Warning};
use gcode_sim::{Config, Outcome, StockSpec, tools};

/// Lines 1 to 7. The stock is 100 x 60 mm, Z0 to Z20.
const HEAD: &str =
    "%\nO1\nG21 G90 G17 G94 G40 G49 G80\nG54\nT1 M6\nS5000 M3\nG0 G43 H1 Z45. X0. Y0.\n";
const END: &str = "G0 Z45.\nM5\nM30\n%\n";

fn go(control: &str, lines: &str, fixtures: &[Fixture]) -> Outcome {
    let cfg = Config {
        stock: StockSpec::Box(Stock {
            min: [-50.0, -30.0, 0.0],
            max: [50.0, 30.0, 20.0],
        }),
        resolution: 0.5,
        tools: tools::parse_table(TABLE).unwrap(),
        ..common::config(control)
    };
    let program = format!("{HEAD}{lines}\n{END}");
    gcode_sim::run_with_fixtures(&program, "test.nc", None, &cfg, fixtures).unwrap()
}

/// The findings of a severity. The programs plunge with a flat end mill, which is not tested here,
/// and Mazak has a warning on each G49.
fn found(o: &Outcome, severity: Severity) -> Vec<(&'static str, usize)> {
    let issues = o.report.issues.iter().filter(|i| i.severity == severity);
    let told = issues.filter(|i| !matches!(i.rule, "feed-plunge" | "length-cancel"));
    told.map(|i| (i.rule, i.line)).collect()
}

fn clean(control: &str, lines: &str, fixtures: &[Fixture]) {
    let o = go(control, lines, fixtures);
    assert_eq!(found(&o, Error), [], "{control}: {lines}");
    assert_eq!(found(&o, Warning), [], "{control}: {lines}");
    assert!(o.report.pass, "{control}: {lines}");
}

// #166: `src/cycle_start.rs`.

/// At Z18, 2 mm in the stock, a cycle 30 mm away with R25.
const BELOW_R: &str = "G1 Z18. F300.\nG99 G81 X30. Y0. Z10. R25. F100.\nG80";

#[test]
fn a_cycle_below_r_moves_in_xy_through_the_stock_on_fanuc_and_haas() {
    for control in ["fanuc", "haas"] {
        let o = go(control, BELOW_R, &[]);
        assert_eq!(found(&o, Error), [("rapid-into-stock", 9)], "{control}");
        assert_eq!(found(&o, Warning), [], "{control}");
    }
}

#[test]
fn a_cycle_below_r_goes_up_first_on_the_rs274_controls() {
    for control in ["linuxcnc", "tormach", "mach3"] {
        clean(control, BELOW_R, &[]);
    }
}

#[test]
fn where_the_order_is_not_known_the_lower_path_is_run_with_a_warning() {
    for control in ["centroid", "mach4"] {
        let o = go(control, BELOW_R, &[]);
        assert_eq!(found(&o, Error), [("rapid-into-stock", 9)], "{control}");
        assert_eq!(found(&o, Warning), [("cycle", 9)], "{control}");
        // In the air both orders are free: no error.
        let o = go(
            control,
            "G0 Z22.\nG99 G81 X30. Y0. Z10. R25. F100.\nG80",
            &[],
        );
        assert_eq!(found(&o, Error), [], "{control}");
        assert_eq!(found(&o, Warning), [("cycle", 9)], "{control}");
        // Straight up over the hole there is one way only.
        clean(
            control,
            "G0 Z22.\nG99 G81 X0. Y0. Z10. R25. F100.\nG80",
            &[],
        );
    }
    let o = go("mazak", BELOW_R, &[]);
    assert_eq!(found(&o, Error), [("cycle", 9)]);
}

#[test]
fn g98_goes_back_below_r_and_from_there_to_the_next_hole_on_fanuc() {
    // The first hole starts straight above its place, in a slot that is cut before.
    let row = "G1 Z18. F300.\nG98 G81 X0. Y0. Z10. R25. F100.\nX30.\nG80";
    let o = go("fanuc", row, &[]);
    assert_eq!(found(&o, Error), [("rapid-into-stock", 10)]);
    clean("linuxcnc", row, &[]);
}

#[test]
fn an_ordinary_cycle_has_no_finding() {
    for control in ["fanuc", "haas", "centroid", "mach4", "linuxcnc"] {
        clean(control, "G98 G81 X30. Y0. Z10. R25. F100.\nX-30.\nG80", &[]);
    }
}

// #167: `src/g53_mode.rs`.

const G91_G53: &str = "G1 Z18. F300.\nG91 G53 G0 Z0.\nG90 G0 X40. Y0.";

#[test]
fn g53_in_g91_is_an_error_and_leaves_the_tool_where_it_is() {
    for control in [
        "fanuc", "haas", "centroid", "linuxcnc", "tormach", "mach3", "mach4",
    ] {
        let o = go(control, G91_G53, &[]);
        let want = [("machine-move", 9), ("rapid-into-stock", 10)];
        assert_eq!(found(&o, Error), want, "{control}");
        // The mode of the program before counts too.
        let o = go(control, "G91\nG53 G0 Z0.\nG90", &[]);
        assert_eq!(found(&o, Error), [("machine-move", 9)], "{control}");
    }
}

#[test]
fn g53_in_g91_is_a_warning_on_grblhal() {
    let o = go("grblhal", "G91 G53 G0 Z0.\nG90 G0 X40. Y0.", &[]);
    assert!(found(&o, Warning).contains(&("machine-move", 8)));
    assert!(!found(&o, Error).iter().any(|e| e.0 == "machine-move"));
}

#[test]
fn g53_in_g90_and_g28_in_g91_have_no_finding() {
    for control in [
        "fanuc", "haas", "centroid", "linuxcnc", "tormach", "mach3", "mach4",
    ] {
        clean(control, "G53 G0 Z0.\nG0 X40. Y0.", &[]);
        clean(control, "G91 G28 Z0.\nG90 G0 X40. Y0.", &[]);
        clean(control, "G91 G0 X5.\nG90 G53 G0 Z0.", &[]);
    }
}

// #168: `src/dogleg.rs`.

fn clamp() -> [Fixture; 1] {
    [Fixture::new([-5.0, -25.0, 0.0], [5.0, -15.0, 30.0]).unwrap()]
}

/// The straight line passes the clamp; at 45 degrees and then along X the tool goes into it.
const PAST_CLAMP: &str = "G0 X-40. Y0.\nG0 Z25.\nG0 X40. Y-20.";

#[test]
fn a_bent_rapid_through_a_clamp_is_found() {
    for control in ["haas", "fanuc"] {
        let o = go(control, PAST_CLAMP, &clamp());
        assert_eq!(found(&o, Error), [("rapid-dogleg", 10)], "{control}");
        assert_eq!(o.report.run.fixture_hits, 0, "the straight line is free");
    }
    for control in ["centroid", "mach4", "mazak"] {
        let o = go(control, PAST_CLAMP, &clamp());
        assert_eq!(found(&o, Error), [], "{control}");
        assert_eq!(found(&o, Warning), [("rapid-dogleg", 10)], "{control}");
    }
    for control in ["linuxcnc", "tormach", "mach3"] {
        clean(control, PAST_CLAMP, &clamp());
    }
}

#[test]
fn a_bent_rapid_through_the_stock_is_found() {
    // An L of two slots; the rapid goes back in it beside the straight line of 2 : 1.
    let slot = "G0 X-40. Y-20.\nG1 Z15. F300.\nX0. Y0.\nG0 X-40. Y-20.";
    let o = go("haas", slot, &[]);
    assert_eq!(found(&o, Error), [("rapid-dogleg", 11)]);
    clean("linuxcnc", slot, &[]);
}

#[test]
fn a_rapid_that_is_free_both_ways_has_no_finding() {
    for control in ["haas", "fanuc", "centroid"] {
        for free in [
            // Over all, in one axis at a time, and at 45 degrees past the clamp.
            "G0 X-40. Y0.\nG0 Z31.\nG0 X40. Y-20.",
            "G0 X-40. Y0.\nG0 Z25.\nG0 X40.\nG0 Y-20.",
            "G0 X-40. Y20.\nG0 Z25.\nG0 X-20. Y0.",
            // Down beside the stock, and up out of a slot while going back in it.
            "G0 X70. Y40.\nG0 Z5.\nG0 X60. Y0.",
            "G0 X-40. Y20.\nG1 Z18. F300.\nX-30.\nG0 X-35. Z45.",
        ] {
            clean(control, free, &clamp());
        }
    }
}

// #169: `src/motion.rs` and `src/g53_mode.rs`.

#[test]
fn a_feed_move_at_an_unknown_z_is_an_error() {
    for control in ["mach3", "linuxcnc", "fanuc", "haas", "mazak"] {
        // One error for the row of feed moves, and a new one after the next tool change.
        let lines = "T5 M6\nS1000 M3\nG1 X40. F300.\nG1 Y20.\nG0 Z45.\nT1 M6\nS1000 M3\nG1 X0.";
        let o = go(control, lines, &[]);
        let want = [("unknown-z", 10), ("unknown-z", 15)];
        assert_eq!(found(&o, Error), want, "{control}");
    }
    let o = go("fanuc", "T5 M6\nS1000 M3\nG2 X20. Y0. R10. F300.", &[]);
    assert!(!o.report.pass);
}

#[test]
fn a_rapid_or_a_cycle_after_a_tool_change_has_no_finding() {
    for control in ["linuxcnc", "fanuc", "haas", "centroid"] {
        clean(control, "T4 M6\nS1000 M3\nG0 X30. Y0.\nG0 Z45.", &[]);
        let drill = "T4 M6\nS1000 M3\nG0 G43 H4 X30. Y0.\nG99 G81 X30. Z10. R25. F100.\nG80";
        clean(control, drill, &[]);
    }
}

#[test]
fn a_machine_z_that_is_not_zero_is_a_warning() {
    let low = "G53 G0 Z-400.\nG0 X40.";
    for control in ["fanuc", "haas", "linuxcnc"] {
        let o = go(control, low, &[]);
        assert_eq!(found(&o, Error), [], "{control}");
        assert_eq!(found(&o, Warning), [("machine-height", 8)], "{control}");
        let o = go(control, &format!("{low}\nG1 X20. F100."), &[]);
        assert_eq!(found(&o, Error), [("unknown-z", 10)], "{control}");
    }
}
