//! Equal holes in a row, a grid or a bolt circle are one hole and a pattern of it (#30), and the
//! rebuilt part with these copies is the simulated one.

mod common;

use common::config;
use gcode_sim::dexel::Stock;
use gcode_sim::rebuild::patterns::{Layout, Pattern, placed};
use gcode_sim::rebuild::{Rebuilt, rebuild, script};
use gcode_sim::{Config, StockSpec, tools};
use serde_json::Value;

fn block(half: f64) -> Config {
    let mut cfg = config("linuxcnc");
    cfg.stock = StockSpec::Box(Stock {
        min: [-half, -half, -10.0],
        max: [half, half, 0.0],
    });
    cfg
}

fn go(program: &str, cfg: &Config) -> (Rebuilt, Value) {
    let o = gcode_sim::run(program, "t.nc", None, cfg).unwrap();
    let r = rebuild(&o, cfg).unwrap();
    assert!(r.matches, "{:?}", r.check);
    // Each copy is where the program drills, well inside the 0.01 mm that #30 asks for.
    for (a, b) in r.holes.iter().zip(placed(&r.holes, &r.patterns)) {
        let off = (a.centre[0] - b.centre[0]).hypot(a.centre[1] - b.centre[1]);
        assert!(off <= 0.005, "{off}: {a:?}");
        assert_eq!((a.diameter, a.tip), (b.diameter, b.tip));
    }
    let s = script::script(&o.report, &r);
    (r, s)
}

/// Drills T4 (5 mm) at each place, to `z`.
fn drill(units: &str, places: &[[f64; 2]], z: f64) -> String {
    let mut p = format!("{units} G90 G17\nT4 M6\nS3000 M3\nG0 X0 Y0 Z5\n");
    for [x, y] in places {
        p.push_str(&format!("G0 X{x:.4} Y{y:.4}\nG1 Z{z:.4} F100\nG0 Z1.0\n"));
    }
    p.push_str("M30\n");
    p
}

fn mm(places: &[[f64; 2]]) -> String {
    drill("G21", places, -5.0)
}

fn commands<'a>(s: &'a Value, name: &str) -> Vec<&'a Value> {
    let all = s["commands"].as_array().unwrap().iter();
    all.filter(|c| c["command"] == name)
        .map(|c| &c["params"])
        .collect()
}

fn circle(centre: [f64; 2], r: f64, n: usize, start: f64) -> Vec<[f64; 2]> {
    let at = |k: usize| start.to_radians() + std::f64::consts::TAU * k as f64 / n as f64;
    (0..n)
        .map(|k| [centre[0] + r * at(k).cos(), centre[1] + r * at(k).sin()])
        .collect()
}

#[test]
fn a_grid_is_one_hole_and_a_pattern() {
    // 3 x 2 at 12 x 9 mm, drilled there and back.
    let places = [
        [-12.0, 0.0],
        [0.0, 0.0],
        [12.0, 0.0],
        [12.0, 9.0],
        [0.0, 9.0],
        [-12.0, 9.0],
    ];
    let (r, s) = go(&mm(&places), &block(20.0));
    assert_eq!(r.holes.len(), 6);
    let [p] = &r.patterns[..] else {
        panic!("{:?}", r.patterns)
    };
    let want = Layout::Grid {
        dir: [1.0, 0.0],
        count: 3,
        spacing: 12.0,
        dir2: [0.0, 1.0],
        count2: 2,
        spacing2: 9.0,
    };
    assert_eq!((&p.layout, &p.holes[..]), (&want, &[0, 1, 2, 5, 4, 3][..]));
    // One cylinder and one cone, and both are copied.
    let (cylinder, cone) = (commands(&s, "solid.cylinder"), commands(&s, "solid.cone"));
    assert_eq!((cylinder.len(), cone.len()), (1, 1));
    let [c] = commands(&s, "solid.pattern.rectangular")[..] else {
        panic!("{s}")
    };
    assert_eq!(c["features"][0], cylinder[0]["name"]);
    assert_eq!(c["features"][1], cone[0]["name"]);
    assert_eq!((&c["count1"], &c["spacing1"]), (&3.into(), &12.0.into()));
    assert_eq!((&c["count2"], &c["spacing2"]), (&2.into(), &9.0.into()));
    assert_eq!(c["dir2"], serde_json::json!([0.0, 1.0, 0.0]));
    assert!(
        r.brief().contains("pattern: Grid 3x2 of hole 1"),
        "{}",
        r.brief()
    );
}

#[test]
fn bolt_circles_of_an_inch_program_are_found_in_its_rounding() {
    // The program has 4 places of an inch: each hole is up to 0.0018 mm off its true place.
    for (n, r) in [
        (3, 0.5),
        (4, 0.5),
        (5, 0.6),
        (6, 0.5),
        (8, 0.61),
        (12, 0.65),
    ] {
        let places = circle([0.05, -0.03], r, n, 17.0);
        let (part, s) = go(&drill("G20", &places, -0.2), &block(20.0));
        let [Pattern { layout, holes, .. }] = &part.patterns[..] else {
            panic!("{n}: {:?}", part.patterns)
        };
        let Layout::Circle {
            centre,
            diameter,
            count,
        } = *layout
        else {
            panic!("{n}: {layout:?}")
        };
        assert_eq!((count, holes[0], holes.len()), (n, 0, n));
        assert!((diameter - 50.8 * r).abs() < 0.005, "{diameter}");
        assert!((centre[0] - 1.27).abs() < 0.002 && (centre[1] + 0.762).abs() < 0.002);
        assert_eq!(commands(&s, "solid.pattern.circular")[0]["count"], n);
        assert_eq!(commands(&s, "solid.cylinder").len(), 1);
    }
}

#[test]
fn four_holes_in_a_square_are_a_grid_and_turned_a_bolt_circle() {
    let square = [[-9.0, -9.0], [9.0, -9.0], [9.0, 9.0], [-9.0, 9.0]];
    let (r, _) = go(&mm(&square), &block(20.0));
    assert!(matches!(
        r.patterns[0].layout,
        Layout::Grid {
            count: 2,
            count2: 2,
            ..
        }
    ));
    let (r, _) = go(&mm(&circle([0.0, 0.0], 12.0, 4, 0.0)), &block(20.0));
    assert!(matches!(
        r.patterns[0].layout,
        Layout::Circle { count: 4, .. }
    ));
}

#[test]
fn a_hole_off_the_pattern_is_not_moved_onto_it() {
    // The third hole of the row is 0.02 mm off: a pattern would move it.
    let (r, s) = go(&mm(&[[-12.0, 0.0], [0.0, 0.0], [12.02, 0.0]]), &block(20.0));
    assert!(r.patterns.is_empty(), "{:?}", r.patterns);
    assert_eq!(commands(&s, "solid.cylinder").len(), 3);
    // One of a bolt circle that is off, and one that is not there.
    let mut places = circle([0.0, 0.0], 14.0, 5, 0.0);
    places[2][1] += 0.02;
    let (r, _) = go(&mm(&places), &block(20.0));
    assert!(r.patterns.is_empty(), "{:?}", r.patterns);
    let (r, _) = go(&mm(&circle([0.0, 0.0], 14.0, 5, 0.0)[..4]), &block(20.0));
    assert!(r.patterns.is_empty(), "{:?}", r.patterns);
}

#[test]
fn a_small_tolerance_is_kept() {
    // 0.004 mm off: a pattern at the usual tolerance, none at 0.005 mm.
    let p = mm(&[[-12.0, 0.0], [0.0, 0.004], [12.0, 0.0]]);
    let mut cfg = block(20.0);
    assert_eq!(go(&p, &cfg).0.patterns.len(), 1);
    cfg.tolerance = 0.005;
    assert!(go(&p, &cfg).0.patterns.is_empty());
}

#[test]
fn holes_of_another_depth_or_tool_are_not_copies() {
    let mut p = mm(&[[-12.0, 0.0], [0.0, 0.0]]);
    p = p.replace("M30\n", "G0 X12 Y0\nG1 Z-4 F100\nG0 Z5\nM30\n");
    assert!(go(&p, &block(20.0)).0.patterns.is_empty());
    let mut cfg = block(20.0);
    cfg.tools = tools::parse_table("units mm\n4 drill 5 angle=118\n7 drill 5 angle=118\n").unwrap();
    let p = p.replace("G0 X12 Y0\nG1 Z-4", "T7 M6\nM3\nG0 X12 Y0\nG1 Z-5");
    let (r, _) = go(&p, &cfg);
    assert_eq!((r.holes.len(), r.patterns.len()), (3, 0));
}

/// The case of the SolidCraft lane: each pattern, a hole outside them, and countersinks.
#[test]
fn the_plate_of_holes_of_the_solidcraft_lane_matches() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/tools/gcode-rebuild");
    let read = |f: &str| std::fs::read_to_string(format!("{dir}/{f}")).unwrap();
    let mut cfg = config("linuxcnc");
    cfg.tools = tools::parse_table(&read("plate.tools")).unwrap();
    cfg.stock = StockSpec::Box(Stock {
        min: [-40.0, -30.0, -10.0],
        max: [40.0, 30.0, 0.0],
    });
    let (r, s) = go(&read("holes.nc"), &cfg);
    let names: Vec<String> = r.patterns.iter().map(Pattern::name).collect();
    assert_eq!(
        names,
        [
            "Circle 6x on D32 of hole 1 (lines 17-22)",
            "Grid 2x4 of hole 7 (lines 24-31)",
            "Row 4x of hole 16 (lines 35-38)",
            "Circle 6x on D32 of hole 20 (lines 45-50)",
        ]
    );
    assert_eq!(r.holes.len(), 25);
    // The round pocket, one hole of each drilled pattern, and the hole in no pattern.
    assert_eq!(commands(&s, "solid.cylinder").len(), 5);
}

/// 1,200 equal holes are searched in a moment and are one pattern.
#[test]
fn a_large_grid_is_one_pattern() {
    let places: Vec<[f64; 2]> = (0..1200)
        .map(|k| {
            [
                f64::from(k % 40) * 6.0 - 117.0,
                f64::from(k / 40) * 6.0 - 87.0,
            ]
        })
        .collect();
    let mut cfg = block(122.0);
    cfg.resolution = 0.5;
    let (r, _) = go(&mm(&places), &cfg);
    assert_eq!((r.holes.len(), r.patterns.len()), (1200, 1));
    assert_eq!(r.patterns[0].holes.len(), 1200);
}
