//! Synthetic programs with results known by hand: a pocket, arcs both ways, the tool shapes,
//! a rapid into stock, a feed plunge, inch units and tools from CamCraft comments.

mod common;

use common::{h, rules, run};

const HEAD: &str = "G21 G90 G17\nT1 M6\nS8000 M3\nG0 Z5\n";

#[test]
fn pocket_floor_walls_and_corners() {
    // A 20 x 20 x 3 pocket with a 6 mm flat end mill: tool centre on the +-7 square.
    let mut p = String::from(HEAD);
    p.push_str("G0 X-7 Y-7\nG1 Z-3 F100\n");
    for y in [-7, -3, 1, 5, 7] {
        p.push_str(&format!("G1 X7 Y{y} F500\nG1 X-7 Y{y}\n"));
    }
    p.push_str("G1 X-7 Y-7\nG1 X7 Y-7\nG1 X7 Y7\nG1 X-7 Y7\nG1 X-7 Y-7\nG0 Z5\nM5\nM30\n");
    let o = run("linuxcnc", &p, None);
    let d = &o.dexel;
    assert_eq!(h(d, 0.0, 0.0), -3.0);
    assert_eq!(h(d, 9.95, 0.0), -3.0);
    assert_eq!(h(d, 10.05, 0.0), 0.0);
    assert_eq!(h(d, 0.0, -10.05), 0.0);
    // The corner keeps what a 3 mm radius cannot reach.
    assert_eq!(h(d, 9.85, 9.85), 0.0);
    assert_eq!(h(d, 9.0, 9.0), -3.0);
    let volume = o.report.run.removed_mm3;
    let expect = (400.0 - (36.0 - 9.0 * std::f64::consts::PI)) * 3.0;
    assert!(
        (volume - expect).abs() / expect < 0.01,
        "{volume} vs {expect}"
    );
    // The straight plunge at feed is reported, once.
    assert_eq!(o.report.run.feed_plunges, 1);
    assert!(rules(&o).contains(&("feed-plunge", 6)));
    assert_eq!(o.report.run.rapid_into_stock, 0);
    assert_eq!(o.report.errors, 0, "{:?}", o.report.issues);
}

#[test]
fn arcs_both_directions_and_r_forms() {
    // Ball tool, tip at Z-1: CW from (10,0) to (-10,0) passes (0,-10); CCW passes (0,10).
    let cw = format!(
        "{}T2 M6\nM3\nG0 X10 Y0\nG1 Z-1 F200\nG2 X-10 Y0 I-10 J0\nG0 Z5\n",
        HEAD
    );
    let o = run("fanuc", &cw, None);
    assert!((h(&o.dexel, 0.05, -10.05) + 1.0).abs() < 0.01);
    assert_eq!(h(&o.dexel, 0.05, 10.05), 0.0);
    let ccw = format!(
        "{}T2 M6\nM3\nG0 X10 Y0\nG1 Z-1 F200\nG3 X-10 Y0 R10\nG0 Z5\n",
        HEAD
    );
    let o = run("haas", &ccw, None);
    assert!((h(&o.dexel, 0.05, 10.05) + 1.0).abs() < 0.01);
    assert_eq!(h(&o.dexel, 0.05, -10.05), 0.0);
    // A negative R is the larger arc: CW from (10,0) to (0,10) the long way passes (0,-10).
    let big = format!(
        "{}T2 M6\nM3\nG0 X10 Y0\nG1 Z-1 F200\nG2 X0 Y10 R-10\nG0 Z5\n",
        HEAD
    );
    let o = run("centroid", &big, None);
    assert!((h(&o.dexel, -10.05, 0.05) + 1.0).abs() < 0.01);
    assert_eq!(h(&o.dexel, 7.05, 7.05), 0.0);
    // A full circle with I only.
    let full = format!("{}T1 M6\nM3\nG0 X5 Y0\nG1 Z-2 F200\nG3 I-5\nG0 Z5\n", HEAD);
    let o = run("linuxcnc", &full, None);
    assert_eq!(h(&o.dexel, -5.05, 0.05), -2.0);
    assert_eq!(h(&o.dexel, 0.05, 0.05), 0.0);
    assert_eq!(h(&o.dexel, 0.05, 7.95), -2.0);
}

#[test]
fn arc_radius_mismatch_is_refused_on_linuxcnc() {
    let p = format!(
        "{}M3\nG0 X10 Y0\nG1 Z-1 F200\nG3 X-10.2 Y0 I-10 J0\nG0 Z5\n",
        HEAD
    );
    let o = run("linuxcnc", &p, None);
    assert!(rules(&o).contains(&("arc-radius", 8)));
    // On FANUC a parameter sets the limit (#172): a warning.
    let o = run("fanuc", &p, None);
    let of_arc = |i: &&gcode_sim::issue::Issue| i.rule == "arc-radius";
    let found = o.report.issues.iter().find(of_arc).unwrap();
    assert_eq!(found.severity, gcode_sim::issue::Severity::Warning);
}

#[test]
fn tormach_arc_radius_limit_is_in_the_program_unit() {
    // Tormach UM10564 24R Operator's Manual, PDF p. 173: 0.0002 in, or 0.002 mm (#45).
    let arc = |unit: &str, r: f64, d: f64| {
        let p = format!(
            "{unit} G90 G17 G91.1\nT1 M6\nM3\nG0 X{r} Y0 Z5\nG3 X0 Y{} I-{r} J0 F100\nG0 Z5\n",
            r + d
        );
        rules(&run("tormach", &p, None)).contains(&("arc-radius", 5))
    };
    assert!(!arc("G20", 1.0, 0.00014));
    assert!(!arc("G20", 1.0, 0.00019));
    assert!(arc("G20", 1.0, 0.00021));
    assert!(!arc("G21", 25.0, 0.0019));
    assert!(arc("G21", 25.0, 0.0021));
    assert!(arc("G21", 25.0, 0.0036));
}

#[test]
fn tormach_arc_exactly_at_the_limit_is_not_refused() {
    // The radii differ by exactly the limit: "more than" it is the error, not equal (#51).
    // The decimals are written out, so the only float error is the program's own.
    let refused = |unit: &str, r: &str, end: &str| {
        let p = format!(
            "{unit} G90 G17 G91.1\nT1 M6\nM3\nG0 X{r} Y0 Z5\nG3 X0 Y{end} I-{r} J0 F100\nG0 Z5\n"
        );
        rules(&run("tormach", &p, None)).contains(&("arc-radius", 5))
    };
    // At the limit: 0.0002 in, 0.002 mm, at small and large radii and both ways.
    for (r, end) in [
        ("0.3", "0.3002"),
        ("1.2345", "1.2347"),
        ("39.3701", "39.3699"),
    ] {
        assert!(!refused("G20", r, end), "G20 {r} -> {end}");
    }
    for (r, end) in [
        ("7.62", "7.622"),
        ("25.4", "25.398"),
        ("999.999", "1000.001"),
    ] {
        assert!(!refused("G21", r, end), "G21 {r} -> {end}");
    }
    // Clearly over the limit: 0.0003 in, 0.003 mm. Still refused.
    for (r, end) in [
        ("0.3", "0.3003"),
        ("1.2345", "1.2348"),
        ("39.3701", "39.3698"),
    ] {
        assert!(refused("G20", r, end), "G20 {r} -> {end}");
    }
    for (r, end) in [
        ("7.62", "7.623"),
        ("25.4", "25.397"),
        ("999.999", "1000.002"),
    ] {
        assert!(refused("G21", r, end), "G21 {r} -> {end}");
    }
}

#[test]
fn tormach_arc_with_a_far_centre_is_refused_not_passed() {
    // An arc 0.003 mm over the limit, its centre 1e12 mm away: refused (#52 review). With its
    // centre inside the 1e6 mm cap, the same arc is refused by the radius check.
    let issues = |i: &str| {
        let p = format!(
            "G21 G90 G17 G91.1\nT1 M6\nM3\nG0 X0 Y0 Z5\nG3 X0.003 Y10 I{i} J0 F100\nG0 Z5\n"
        );
        let o = run("tormach", &p, None);
        (o.report.errors, rules(&o))
    };
    let (errors, found) = issues("-1000000000000");
    assert!(errors > 0 && found.contains(&("arc", 5)), "{found:?}");
    let (errors, found) = issues("-999000");
    assert!(
        errors > 0 && found.contains(&("arc-radius", 5)),
        "{found:?}"
    );
}

#[test]
fn tormach_arc_at_the_limit_after_incremental_moves_is_not_refused() {
    // The start comes from G91 moves, whose sums are not exact in binary (#52 review): the radii
    // differ by exactly 0.002 mm and the arc passes, as it does from an absolute start.
    // The whole program must be clean, not only free of `arc-radius`: an error elsewhere (a
    // move past the coordinate cap, say) would hide whether the arc was checked at all.
    let clean = |moves: &str| {
        let p =
            format!("G21 G90 G17\nT1 M6\nM3\n{moves}G90 G90.1 G3 X0 Y0.102 I0 J0 F100\nG0 Z5\n");
        let o = run("tormach", &p, None);
        assert_eq!(o.report.errors, 0, "{moves}{:?}", rules(&o));
    };
    clean("G0 X0.1 Y0 Z5\n");
    clean("G0 X100.1 Y0 Z5\nG91 G0 X-100\n");
    clean("G0 X900000.1 Y0 Z5\nG91 G0 X-900000\n");
    // Twelve steps out to X900000.0988, inside the 1e6 mm cap, and back. The sums end 8.1e-11 mm
    // under X0.1, so the radii differ by 8.1e-11 mm more than the limit in f64.
    let mut chain = String::from("G0 X0.1 Y0 Z5\nG91\n");
    chain.push_str(&"G0 X74999.9999\n".repeat(12));
    chain.push_str(&"G0 X-74999.9999\n".repeat(12));
    clean(&chain);
    // 0.003 mm over is still refused after the same moves.
    let p = "G21 G90 G17\nT1 M6\nM3\nG0 X100.1 Y0 Z5\nG91 G0 X-100\nG90 G90.1 G3 X0 Y0.103 I0 J0 F100\n";
    assert!(rules(&run("tormach", p, None)).contains(&("arc-radius", 6)));
}

#[test]
fn tool_shapes_cut_their_profile() {
    // One plunge each at X0 Y0 to Z-4, then read the profile 2 mm off the axis.
    let one = |t: u32| format!("G21 G90 G17\nT{t} M6\nM3\nG0 X0 Y0 Z5\nG1 Z-4 F100\nG0 Z5\n");
    let o = run("linuxcnc", &one(1), None);
    assert_eq!(h(&o.dexel, 2.05, 0.05), -4.0);
    let o = run("linuxcnc", &one(2), None);
    // Ball r 3 at d: lifts 3 - sqrt(9 - d^2).
    let d = (2.05f64).hypot(0.05);
    assert!((h(&o.dexel, 2.05, 0.05) - (-4.0 + 3.0 - (9.0 - d * d).sqrt())).abs() < 1e-6);
    let o = run("linuxcnc", &one(3), None);
    assert_eq!(h(&o.dexel, 3.95, 0.05), -4.0);
    let d = (4.55f64).hypot(0.05) - 4.0;
    assert!((h(&o.dexel, 4.55, 0.05) - (-4.0 + 1.0 - (1.0 - d * d).sqrt())).abs() < 1e-6);
    let o = run("linuxcnc", &one(4), None);
    let d = (2.05f64).hypot(0.05);
    assert!((h(&o.dexel, 2.05, 0.05) - (-4.0 + d / 59f64.to_radians().tan())).abs() < 1e-6);
    // The drill is meant to plunge.
    assert_eq!(o.report.run.feed_plunges, 0);
}

#[test]
fn rapid_into_stock_and_spindle_off_are_errors() {
    let p = format!(
        "{}M3\nG0 X0 Y0\nG0 Z-2\nG0 Z5\nM5\nG1 X5 Z-1 F100\nG0 Z5\n",
        HEAD
    );
    let o = run("tormach", &p, None);
    let r = rules(&o);
    assert!(r.contains(&("rapid-into-stock", 7)), "{r:?}");
    assert!(r.contains(&("cut-spindle-off", 10)), "{r:?}");
    assert!(!o.report.pass);
    // A rapid down to a level that is already cut is fine.
    let p = format!(
        "{}M3\nG0 X0 Y0\nG1 Z-2 F100\nG0 Z5\nG0 Z-1.9\nG0 Z5\n",
        HEAD
    );
    let o = run("tormach", &p, None);
    assert_eq!(o.report.run.rapid_into_stock, 0);
}

#[test]
fn inch_program_and_camcraft_tool_comments() {
    let p = "G20 G17 G90\n(T7 T7 quarter flat - FLAT END MILL D0.25)\nG53 G0 Z0\nT7 M6\nS9000 M3\nG0 X0 Y0\nG0 Z0.1\nG1 Z-0.1 F10\nG1 X0.5\nG0 Z1\nM30\n";
    let mut cfg = common::config("tormach");
    cfg.tools.clear();
    let o = gcode_sim::run(p, "t.nc", None, &cfg).unwrap();
    assert_eq!(o.report.errors, 0, "{:?}", o.report.issues);
    assert!((h(&o.dexel, 6.0, 0.05) + 2.54).abs() < 1e-9);
    assert!((h(&o.dexel, 0.05, 3.1) + 2.54).abs() < 1e-9);
    assert_eq!(h(&o.dexel, 0.05, 3.25), 0.0);
    assert!(o.report.run.tools[&7].starts_with("program comment"));
}

#[test]
fn codes_outside_the_control_facts_are_reported() {
    // G187 (Haas smoothness) is in the Haas facts and not in the Tormach facts.
    let facts = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data/ncfacts");
    let p = format!("{HEAD}G187 P1\nM3\nG0 X0 Y0\nG1 Z-1 F100\n");
    let mut cfg = common::config("tormach");
    cfg.facts_dir = Some(facts.clone());
    let o = gcode_sim::run(&p, "t.nc", None, &cfg).unwrap();
    assert!(
        rules(&o).contains(&("code-not-in-facts", 5)),
        "{:?}",
        rules(&o)
    );
    cfg.control = "haas".into();
    let o = gcode_sim::run(&p, "t.nc", None, &cfg).unwrap();
    assert!(!rules(&o).iter().any(|r| r.0 == "code-not-in-facts"));
}

#[test]
fn a_move_with_no_tool_shape_is_an_error() {
    let p = "G21 G90\nT9 M6\nM3\nG0 X0 Y0 Z5\nG1 Z-1 F100\n";
    let o = run("haas", p, None);
    assert!(rules(&o).contains(&("tool-unknown", 0)));
    assert!(!o.report.pass);
}
