//! Rebuilds parts whose shape is known by hand: the Labs test part LABS-TP1 from CamCraft's posted
//! programs, a pocket with an island, drilled holes, a cut through the stock, and a 3D surface
//! that must be reported as not rebuilt.

mod common;

use common::config;
use gcode_sim::dexel::Stock;
use gcode_sim::rebuild::outline::Piece;
use gcode_sim::rebuild::{Kind, Rebuilt, rebuild, script};
use gcode_sim::{Config, StockSpec};
use serde_json::Value;

const HEAD: &str = "G21 G90 G17\nT1 M6\nS8000 M3\nG0 Z5\n";

fn go(program: &str, cfg: &Config) -> (Rebuilt, Value) {
    let o = gcode_sim::run(program, "t.nc", None, cfg).unwrap();
    let r = rebuild(&o, cfg).unwrap();
    let s = script::script(&o.report, &r);
    (r, s)
}

fn commands(s: &Value, name: &str) -> Vec<Value> {
    let all = s["commands"].as_array().unwrap();
    all.iter()
        .filter(|c| c["command"] == name)
        .map(|c| c["params"].clone())
        .collect()
}

fn near(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

/// Each corner and arc middle of an outline, as the smallest and the largest X and Y.
fn extent(pieces: &[Piece]) -> [f64; 4] {
    let mut e = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    for p in pieces {
        let points = match *p {
            Piece::Line { from, to } => vec![from, to],
            Piece::Arc { from, mid, to, .. } => vec![from, mid, to],
            Piece::Circle { centre: c, radius } => {
                vec![
                    [c[0] - radius, c[1] - radius],
                    [c[0] + radius, c[1] + radius],
                ]
            }
        };
        for [x, y] in points {
            e = [e[0].min(x), e[1].min(y), e[2].max(x), e[3].max(y)];
        }
    }
    e
}

#[test]
fn the_labs_test_part_has_its_drawing_sizes() {
    // CamCraftLabs support/testpart/reference/SETUP.md: face 0.010 in, pad 1.250 x 0.750 in with
    // R0.125 corners, bore 0.375 in; both 0.100 in deep from the faced top.
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/testpart");
    for control in ["linuxcnc", "haas", "fanuc"] {
        let text = std::fs::read_to_string(format!("{dir}/{control}/{control}.nc")).unwrap();
        let mut cfg = config(control);
        cfg.tools.clear();
        cfg.stock = StockSpec::Box(Stock {
            min: [0.0, 0.0, -9.525],
            max: [50.8, 38.1, 0.0],
        });
        let (r, s) = go(&text, &cfg);
        assert!(r.matches, "{control}: {:?}", r.check);
        let kinds: Vec<Kind> = r.floors.iter().map(|f| f.kind).collect();
        assert_eq!(kinds.len(), 3, "{control}: {:?}", r.floors);
        assert_eq!(kinds[0], Kind::Face, "{control}");
        assert!(near(r.floors[0].z, -0.254, 1e-6));
        // One pass round the pad: a rim of stock stays outside it.
        let pad = r.floors.iter().find(|f| f.kind == Kind::Pocket).unwrap();
        assert!(near(pad.z, -2.794, 1e-6));
        assert_eq!(pad.islands.len(), 1);
        // Four sides and four corners, to the fourth decimal place of the inch program.
        assert_eq!(pad.islands[0].len(), 8, "{control}: {:?}", pad.islands[0]);
        let e = extent(&pad.islands[0]);
        assert!(near(e[2] - e[0], 31.75, 0.02) && near(e[3] - e[1], 19.05, 0.02));
        let bore = r.floors.iter().find(|f| f.kind == Kind::Bore).unwrap();
        let [Piece::Circle { centre, radius }] = bore.outline[..] else {
            panic!("{:?}", bore.outline)
        };
        assert!(near(2.0 * radius, 9.525, 0.02), "{radius}");
        assert!(near(centre[0], 25.4, 0.01) && near(centre[1], 19.05, 0.01));
        // Four corners inside; four outside, and the mark of the plunge beside the pad.
        assert_eq!(commands(&s, "sketch.arc.three_point").len(), 9);
        assert_eq!(commands(&s, "solid.cylinder").len(), 1);
    }
}

#[test]
fn a_pocket_keeps_its_exact_corners_and_its_island() {
    // The tool centre goes round a 24 x 24 square: a 30 x 30 pocket with R3 corners and an
    // 18 x 18 island with sharp corners.
    let p =
        format!("{HEAD}G0 X-12 Y-12\nG1 Z-3 F100\nG1 X12\nG1 Y12\nG1 X-12\nG1 Y-12\nG0 Z5\nM30\n");
    let (r, s) = go(&p, &config("linuxcnc"));
    assert!(r.matches, "{:?}", r.check);
    let [f] = &r.floors[..] else {
        panic!("{:?}", r.floors)
    };
    assert_eq!((f.kind, f.z, f.outline.len()), (Kind::Pocket, -3.0, 8));
    let arcs = f.outline.iter().filter_map(|p| match p {
        Piece::Arc { radius, centre, .. } => Some((*radius, centre[0].abs(), centre[1].abs())),
        _ => None,
    });
    assert_eq!(arcs.collect::<Vec<_>>(), [(3.0, 12.0, 12.0); 4]);
    for (ring, half) in [(&f.outline, 15.0), (&f.islands[0], 9.0)] {
        for v in extent(ring) {
            assert!(near(v.abs(), half, 1e-6), "{v}");
        }
    }
    assert_eq!(f.islands[0].len(), 4);
    // The cut takes the ring, not the island.
    let e = &commands(&s, "solid.extrude")[0];
    let x = e["profiles"][0]["point"][0].as_f64().unwrap();
    let y = e["profiles"][0]["point"][1].as_f64().unwrap();
    assert!(x.abs().max(y.abs()) > 9.0 && x.abs().max(y.abs()) < 15.0);
    assert_eq!(e["distance"], 4.0);
}

#[test]
fn drilled_holes_are_one_hole_each_with_their_point() {
    // A pecked hole, a through hole, and a hole that a later pocket takes away.
    let p = "G21 G90 G17\nT4 M6\nM3\nG0 X-10 Y0 Z5\nG98 G83 X-10 Y0 Z-6 R1 Q2 F100\nX10 Y0 Z-12\nX0 Y10 Z-2\nG80\nT5 M6\nM3\nG0 X0 Y10 Z5\nG1 Z-4 F100\nG0 Z5\nM30\n";
    let (r, s) = go(p, &config("linuxcnc"));
    assert!(r.matches, "{:?}", r.check);
    assert_eq!(r.holes.len(), 2, "{:?}", r.holes);
    let h = &r.holes[0];
    assert_eq!((h.centre, h.diameter, h.tip), ([-10.0, 0.0], 5.0, -6.0));
    assert!(near(
        h.shoulder,
        -6.0 + 2.5 / 59f64.to_radians().tan(),
        1e-9
    ));
    assert_eq!(r.floors.len(), 1);
    assert_eq!(r.floors[0].kind, Kind::Bore);
    // The through hole's point is under the stock: no cone for it.
    assert_eq!(commands(&s, "solid.cone").len(), 1);
    assert_eq!(commands(&s, "solid.cylinder").len(), 3);
}

#[test]
fn a_cut_through_the_stock_goes_out_of_its_bottom() {
    let p = format!("{HEAD}G0 X-5 Y0\nG1 Z-10.5 F100\nG1 X5\nG0 Z5\nM30\n");
    let (r, s) = go(&p, &config("linuxcnc"));
    assert!(r.matches && r.floors[0].through);
    assert_eq!(commands(&s, "solid.extrude")[0]["distance"], 12.0);
}

#[test]
fn a_cut_over_the_side_of_the_stock_ends_at_the_side() {
    // Along the -Y side at half the tool width, then round the +X -Y corner of the stock.
    let p = format!("{HEAD}G0 X-25 Y-20\nG1 Z-2 F100\nG1 X20\nG1 Y25\nG0 Z5\nM30\n");
    let (r, _) = go(&p, &config("linuxcnc"));
    assert!(r.matches, "{:?}", r.check);
    assert_eq!((r.floors.len(), r.floors[0].kind), (1, Kind::Step));
    assert_eq!(r.floors[0].outline.len(), 6, "{:?}", r.floors[0].outline);
    assert_eq!(extent(&r.floors[0].outline), [-20.0, -20.0, 20.0, 20.0]);
}

#[test]
fn a_cell_that_does_not_divide_the_stock_is_no_difference() {
    // 40 / 0.03 is 1333.3: the last column has its centre at X20.005, outside the stock.
    let p = format!("{HEAD}G0 X-25 Y0\nG1 Z-2 F100\nG1 X25\nG0 Z5\nM30\n");
    let mut cfg = config("linuxcnc");
    cfg.resolution = 0.03;
    let (r, _) = go(&p, &cfg);
    assert!(r.matches, "{:?}", r.check);
    assert!(near(r.check.simulated_mm3, 40.0 * 6.0 * 2.0, 3.0));
}

/// From the review of #80: 10.25 / 0.1 puts the centre of the last column on the stock maximum.
/// The features do not cut that column, so the check must not count it either.
#[test]
fn a_column_centre_on_the_stock_maximum_is_no_difference() {
    let p = format!("{HEAD}G0 X-4 Y2\nG1 Z-1 F100\nG1 X15\nG0 Z5\nM30\n");
    let mut cfg = config("linuxcnc");
    cfg.stock = StockSpec::Box(Stock {
        min: [0.0, 0.0, -5.0],
        max: [10.25, 4.0, 0.0],
    });
    let (r, _) = go(&p, &cfg);
    assert!(r.matches, "{:?}", r.check);
    assert_eq!(r.check.columns_off, 0, "{:?}", r.check);
}

/// From the review of #80: a resolution other than that of the simulation is an error, not a
/// panic.
#[test]
fn a_resolution_other_than_the_simulation_is_an_error() {
    let p = format!("{HEAD}G0 X-25 Y0\nG1 Z-2 F100\nG1 X25\nG0 Z5\nM30\n");
    let mut cfg = config("linuxcnc");
    let o = gcode_sim::run(&p, "t.nc", None, &cfg).unwrap();
    cfg.resolution = 0.05;
    let e = rebuild(&o, &cfg).err().unwrap();
    assert!(e.contains("resolution"), "{e}");
}

/// From the review of CamCraftLabs PR #706: where the circle crosses the slot, a sliver of a few cells stands at
/// the tip of the cusp, with all its points on the arc beside it. It is not a whole circle.
#[test]
fn a_sliver_beside_an_arc_is_no_circle() {
    let p = format!(
        "{HEAD}G0 X-4.478 Y-5.601\nG1 Z-6.5 F100\nG1 X-13.472 Y0.539\nG3 X-13.472 Y0.539 I7.856 J-2.812\nG0 Z5\nM30\n"
    );
    for resolution in [0.05, 0.1, 0.2] {
        let mut cfg = config("linuxcnc");
        cfg.resolution = resolution;
        let (r, _) = go(&p, &cfg);
        assert!(r.matches, "{resolution}: {:?}", r.check);
        let [f] = &r.floors[..] else {
            panic!("{resolution}: {:?}", r.floors)
        };
        assert_eq!(f.islands.len(), 2, "{resolution}: {:?}", f.islands);
        let whole = |i: &Vec<Piece>| matches!(i[..], [Piece::Circle { .. }]);
        assert!(!f.islands.iter().any(whole), "{:?}", f.islands);
    }
}

/// The case of the SolidCraft lane (tools/gcode-rebuild): one of each feature.
#[test]
fn the_plate_of_the_solidcraft_lane_matches() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/tools/gcode-rebuild");
    let read = |f: &str| std::fs::read_to_string(format!("{dir}/{f}")).unwrap();
    let mut cfg = config("linuxcnc");
    cfg.tools = gcode_sim::tools::parse_table(&read("plate.tools")).unwrap();
    cfg.stock = StockSpec::Box(Stock {
        min: [-30.0, -20.0, -10.0],
        max: [30.0, 20.0, 0.0],
    });
    let (r, _) = go(&read("plate.nc"), &cfg);
    assert!(r.matches, "{:?}", r.check);
    let z: Vec<f64> = r.floors.iter().map(|f| f.z).collect();
    assert_eq!(z, [-2.0, -3.0, -4.0, -6.0, -10.0]);
    assert_eq!(r.holes.len(), 3);
    // The countersink's full diameter is over the stock top.
    assert!(near(r.holes[2].shoulder, 0.5, 1e-9));
}

#[test]
fn a_ramp_leaves_no_floor_of_its_own_when_it_is_cut_away() {
    // Down a ramp from X-8 to X8, then back along the floor.
    let p = format!("{HEAD}G0 X-8 Y0\nG1 Z0 F100\nG1 X8 Z-2\nG1 X-8\nG0 Z5\nM30\n");
    let (r, _) = go(&p, &config("linuxcnc"));
    assert!(r.matches && r.floors.len() == 1, "{:?}", r.floors);
    assert_eq!(r.floors[0].outline.len(), 4);
    // Left as it is, the ramp is a slope: not rebuilt, and the report says so.
    let (r, s) = go(&p.replace("G1 X-8\n", ""), &config("linuxcnc"));
    assert!(!r.matches);
    assert!(s["note"].as_str().unwrap().contains("not rebuilt: T1"));
}

/// One plunge of a flat tool at X0 Y0 to Z-2.
fn plunge(diameter: f64, side: f64, resolution: f64) -> Rebuilt {
    let mut cfg = config("linuxcnc");
    cfg.tools = gcode_sim::tools::parse_table(&format!("units mm\n1 flat {diameter}\n")).unwrap();
    cfg.stock = StockSpec::Size([side, side, 5.0]);
    cfg.resolution = resolution;
    go(&format!("{HEAD}G0 X0 Y0\nG1 Z-2 F100\nG0 Z5\nM30\n"), &cfg).0
}

#[test]
fn a_cut_of_one_cell_that_is_left_out_is_a_difference() {
    let r = plunge(1.0, 3.0, 1.0);
    assert!(r.floors.is_empty(), "{:?}", r.floors);
    assert!(near(r.check.simulated_mm3, 2.0, 1e-9), "{:?}", r.check);
    assert!(!r.matches);
    assert_eq!(r.check.columns_off, 1);
    assert!(
        r.check.not_rebuilt[0].starts_with("T1 Flat"),
        "{:?}",
        r.check
    );
}

#[test]
fn a_bore_matches_in_a_grid_finer_than_two_micrometres() {
    let r = plunge(1.0, 1.2, 0.001);
    assert_eq!((r.floors.len(), r.floors[0].kind), (1, Kind::Bore));
    assert!(r.matches, "{:?}", r.check);
}

#[test]
fn a_very_large_stock_does_not_need_more_memory_than_its_grid() {
    // Four cells, and the tool covers the centre of each one.
    let r = plunge(1e10, 1e10, 5e9);
    assert_eq!((r.floors.len(), r.floors[0].kind), (1, Kind::Face));
    assert!(r.matches, "{:?}", r.check);
}

#[test]
fn a_ball_tool_is_reported_and_not_rebuilt() {
    let p = format!("{HEAD}T2 M6\nM3\nG0 X-5 Y0\nG1 Z-2 F100\nG1 X5\nG0 Z5\nM30\n");
    let (r, s) = go(&p, &config("linuxcnc"));
    assert!(!r.matches && r.floors.is_empty() && r.holes.is_empty());
    assert!(near(r.check.worst_mm, 2.0, 0.01), "{:?}", r.check);
    assert!(
        r.check.not_rebuilt[0].starts_with("T2 Ball"),
        "{:?}",
        r.check
    );
    // Only the stock is in the script.
    assert_eq!(s["commands"].as_array().unwrap().len(), 1);
}

#[test]
fn a_subprogram_line_that_two_tools_ran_names_both() {
    // The ball (T2) and then the flat tool (T1) run the slot of O9. Only the ball's cut is left
    // out, but a column knows its line alone, so neither tool may be named as the one that cut it.
    let p = "O1\nG21 G90 G17\nT2 M6\nS8000 M3\nG0 X-5. Y-10. Z5.\nM98 P9\nT1 M6\nM3\nG0 X-5. Y10.\nM98 P9\nM30\nO9\nG1 Z-2. F100\nX5.\nG0 Z5.\nM99\n";
    let (r, _) = go(p, &config("fanuc"));
    let said = &r.check.not_rebuilt;
    assert!(!r.matches && said.len() == 1, "{said:?}");
    let both = "T1 Flat D6.000 or T2 Ball D6.000, lines ";
    assert!(said[0].starts_with(both), "{said:?}");
}

#[test]
fn a_program_with_errors_says_so_in_the_script() {
    let p = format!("{HEAD}G0 X0 Y0\nG0 Z-2\nG0 Z5\nM30\n");
    let (_, s) = go(&p, &config("linuxcnc"));
    assert!(s["note"].as_str().unwrap().contains("do not trust"));
}

#[test]
fn a_grbl_program_with_a_refused_arc_rebuilds_only_the_arc_that_runs() {
    // Grbl (#3): T1 with no M6, one circle of 8 mm radius, and an arc that Grbl refuses whole.
    let circle = "G21 G90 G17\nT1\nS8000 M3\nG0 Z5\nG0 X8 Y0\nG1 Z-2 F200\nG2 X8 Y0 I-8 J0\n";
    let cfg = config("grbl");
    let arcs = |refused: &str| {
        let p = format!("{circle}{refused}G0 Z5\nM30\n");
        let o = gcode_sim::run(&p, "t.nc", None, &cfg).unwrap();
        let errors = o.report.errors;
        (errors, rebuild(&o, &cfg).unwrap())
    };
    let (errors, clean) = arcs("");
    assert_eq!(errors, 0);
    assert!(clean.matches, "{:?}", clean.check);
    for refused in ["G2 X0 Y0 R1\n", "G2 X0 Y5 I-8 J0\n"] {
        let (errors, r) = arcs(refused);
        assert_eq!(errors, 1, "{refused}");
        assert!(r.matches, "{refused}: {:?}", r.check);
        assert_eq!(r.floors.len(), clean.floors.len(), "{refused}");
    }
}
