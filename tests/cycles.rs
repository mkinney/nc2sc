//! Canned cycles: a G81 hole pattern, G83 with pecks, G98/G99 return levels, incremental
//! repeats (FANUC K, Haas L) and sticky Z and R.

mod common;

use common::{h, run};
use gcode_sim::interp::MoveKind;

const HEAD: &str = "G21 G90 G17\nT4 M6\nS3000 M3\nG0 X0 Y0 Z5.\n";

/// The cone of the 118-degree drill, 5 mm, at distance `d` from the axis, bottom at `z`.
fn cone(z: f64, d: f64) -> f64 {
    z + d / 59f64.to_radians().tan()
}

#[test]
fn g81_hole_pattern_with_sticky_z_and_r() {
    let p = format!("{HEAD}G98 G81 X-10 Y-10 Z-5 R1 F100\nX10\nY10\nX-10\nG80\nG0 Z5\nM30\n");
    let o = run("centroid", &p, None);
    assert_eq!(o.report.errors, 0, "{:?}", o.report.issues);
    let d = &o.dexel;
    for (x, y) in [(-10.0, -10.0), (10.0, -10.0), (10.0, 10.0), (-10.0, 10.0)] {
        let r = (0.05f64).hypot(0.05);
        assert!((h(d, x, y) - cone(-5.0, r)).abs() < 1e-9, "hole at {x},{y}");
        let r = (2.05f64).hypot(0.05);
        assert!((h(d, x + 2.0, y) - cone(-5.0, r)).abs() < 1e-9);
        assert_eq!(h(d, x + 2.6, y), 0.0);
    }
    assert_eq!(h(d, 0.0, 0.0), 0.0);
    // Drill plunges are no warning; G98 returns each hole to the start level Z5.
    assert_eq!(o.report.run.feed_plunges, 0);
    assert_eq!(o.report.run.rapid_into_stock, 0);
}

#[test]
fn g98_and_g99_return_levels() {
    use gcode_sim::dialect::Dialect;
    use gcode_sim::interp::{Options, interpret};
    let opts = Options {
        chord_mm: 0.002,
        ..Options::default()
    };
    let d = Dialect::by_name("haas").unwrap();
    let last_z = |p: &str| interpret(p, &d, &opts).moves.last().map(|m| m.to[2]);
    let p98 = format!("{HEAD}G98 G81 X5 Y5 Z-5 R1 F100\n");
    assert_eq!(last_z(&p98), Some(5.0));
    let p99 = format!("{HEAD}G99 G81 X5 Y5 Z-5 R1 F100\n");
    assert_eq!(last_z(&p99), Some(1.0));
    // LinuxCNC: G98 goes to the higher of the start level and R (start Z0.5, R1).
    let low = "G21 G90 G17\nT4 M6\nM3\nG0 X0 Y0 Z0.5\nG98 G81 X5 Y5 Z-5 R1 F100\n";
    let lc = Dialect::by_name("linuxcnc").unwrap();
    let m = interpret(low, &lc, &opts).moves;
    assert_eq!(m.last().map(|m| m.to[2]), Some(1.0));
    // Haas returns to the start level as written (0.5).
    assert_eq!(last_z(low), Some(0.5));
}

#[test]
fn g83_peck_reaches_the_bottom() {
    let p = format!("{HEAD}G99 G83 X0 Y0 Z-8 R1 Q3 F80\nG80\nG0 Z5\n");
    let o = run("linuxcnc", &p, None);
    assert_eq!(o.report.errors, 0, "{:?}", o.report.issues);
    let r = (0.05f64).hypot(0.05);
    assert!((h(&o.dexel, 0.0, 0.0) - cone(-8.0, r)).abs() < 1e-9);
    // Through the 10 mm stock: the columns under the drill are empty.
    let p = format!("{HEAD}G99 G83 X0 Y0 Z-12 R1 Q3 F80\nG80\nG0 Z5\n");
    let o = run("linuxcnc", &p, None);
    assert_eq!(h(&o.dexel, 0.0, 0.0), -10.0);
    assert_eq!(h(&o.dexel, 2.0, 0.0), -10.0);
}

#[test]
fn incremental_repeats_fanuc_k_and_haas_l() {
    // From Z5: R is 4 below the start (Z1), the bottom 5 below R (Z-4); three holes 10 apart.
    let fanuc = format!("{HEAD}G91 G99 G81 X-10. R-4. Z-5. K3 F100\nG80 G90\n");
    let haas = format!("{HEAD}G91 G99 G81 X-10. R-4. Z-5. L3 F100\nG80 G90\n");
    for (control, p) in [("fanuc", fanuc), ("haas", haas)] {
        let o = run(control, &p, None);
        assert_eq!(o.report.errors, 0, "{control}: {:?}", o.report.issues);
        let r = (0.05f64).hypot(0.05);
        for x in [-10.0, -20.0, -30.0] {
            assert!(
                (h(&o.dexel, x, 0.0) - cone(-4.0, r)).abs() < 1e-9,
                "{control} {x}"
            );
        }
        assert_eq!(h(&o.dexel, 0.0, 0.0), 0.0);
    }
}

#[test]
fn cycle_moves_are_marked_and_retract_at_rapid() {
    use gcode_sim::dialect::Dialect;
    use gcode_sim::interp::{Options, interpret};
    let d = Dialect::by_name("fanuc").unwrap();
    let opts = Options {
        chord_mm: 0.002,
        ..Options::default()
    };
    let p = format!("{HEAD}G99 G81 X5 Y5 Z-5 R1 F100\nG80\n");
    let m = interpret(&p, &d, &opts).moves;
    let cyc: Vec<_> = m.iter().filter(|m| m.cycle).collect();
    assert_eq!(cyc.iter().filter(|m| m.kind == MoveKind::Feed).count(), 1);
    assert_eq!(cyc.last().map(|m| m.kind), Some(MoveKind::Rapid));
    // A cycle with no R in force is an error.
    let bad = format!("{HEAD}G81 X5 Y5 Z-5 F100\n");
    let p = interpret(&bad, &d, &opts);
    assert!(p.issues.iter().any(|i| i.rule == "cycle"));
}
